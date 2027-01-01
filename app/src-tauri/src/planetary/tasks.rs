//! Calculs liés à la capture ouverte. Seul un résultat terminé remplace le cache.
mod experimental;
mod ranking;
pub(super) mod session;
use super::{Capture, PlanetaryState, encode};
use base64::{Engine, engine::general_purpose::STANDARD};
use hp_core::Job;
use hp_planetary::{
    quality::{Analysis, analyze_observed},
    stack::{Options, Stack, stack},
    trials::{Trial, compare_excluding},
    video::VideoReader,
};
use same_file::Handle;
use serde::Deserialize;
use serde_json::{Value, json};
pub use session::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use std::{
    collections::VecDeque,
    fs::File,
    sync::{Arc, Mutex},
    time::SystemTime,
};
use tauri::{
    State,
    ipc::{Channel, Response},
};
use uuid::Uuid;

struct Running {
    id: String,
    job: Job,
    pause: Arc<AtomicBool>,
}

struct Live {
    session_id: String,
    request_id: String,
    progress: Channel<Value>,
    pause: Arc<AtomicBool>,
}

#[derive(Default)]
struct Cache {
    closed: bool,
    sha256: Option<String>,
    running: Option<Running>,
    analysis: Option<(String, Arc<Analysis>)>,
    trials: Vec<(String, Arc<Trial>)>,
    pinned: Option<String>,
    stacks: VecDeque<(String, Arc<Stack>)>,
}
pub(super) struct Tasks {
    name: String,
    file: Handle,
    path: std::path::PathBuf,
    stamp: Option<(u64, SystemTime)>,
    cache: Mutex<Cache>,
}
fn stamp(file: &File) -> Option<(u64, SystemTime)> {
    let meta = file.metadata().ok()?;
    Some((meta.len(), meta.modified().ok()?))
}
impl Tasks {
    pub(super) fn new(file: &File, path: &std::path::Path) -> std::io::Result<Self> {
        Ok(Self {
            name: path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            path: path.into(),
            file: Handle::from_file(file.try_clone()?)?,
            stamp: stamp(file),
            cache: Mutex::default(),
        })
    }
    pub(super) fn close(&self) {
        if let Ok(mut c) = self.cache.lock() {
            c.closed = true;
            if let Some(running) = &c.running {
                running.job.cancel();
            }
        }
    }
    pub(super) fn check(&self) -> Result<(), String> {
        // Un descripteur reste lisible après déplacement ou remplacement du SER.
        if self.stamp.is_none()
            || stamp(self.file.as_file()) != self.stamp
            || !Handle::from_path(&self.path).is_ok_and(|current| current == self.file)
        {
            return Err("sourceChanged".into());
        }
        Ok(())
    }
}
impl PlanetaryState {
    fn capture(&self, id: &str) -> Result<Arc<Capture>, String> {
        self.0
            .lock()
            .map_err(|_| "unreadableFrame")?
            .as_ref()
            .filter(|s| s.id == id)
            .cloned()
            .ok_or_else(|| "missingSource".into())
    }
}

#[derive(Deserialize)]
#[serde(
    tag = "operation",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Task {
    Analyze {
        swap: bool,
        recover: bool,
        #[serde(default)]
        live: bool,
    },
    Compare {
        analysis_id: String,
        #[serde(default)]
        exclude: Vec<u32>,
    },
    /// Explicit, read-only experiment. Never replaces the pinned native Stack.
    ExperimentalCompare {
        analysis_id: String,
        percent: u8,
        #[serde(default)]
        exclude: Vec<u32>,
    },
    Save {
        save: Save,
    },
    Stack {
        analysis_id: String,
        options: Options,
        #[serde(default)]
        pin: bool,
    },
}
enum Output {
    Analysis(Analysis, String),
    Saved(session::Pending),
    Trials(Vec<Trial>),
    Stack(Stack, bool),
    Experimental(Value),
}

impl Live {
    fn scan(
        self,
        reader: &mut impl VideoReader,
        swap: bool,
        job: &Job,
        measure: &Job,
    ) -> Result<Analysis, hp_planetary::quality::Error> {
        let total = reader.description().readable;
        let mut batch = Vec::with_capacity(256);
        let mut last = None::<Instant>;
        // Un lot contient toutes les notes, mais au plus un aperçu toutes les 100 ms.
        // Le canal ne retient aucune trame brute. Un échec du rendu reste sans effet sur le tri.
        analyze_observed(reader, swap, measure, |index, item| {
            batch.push(item.map(|(_, m)| m.score));
            let due = last.is_none_or(|t| t.elapsed() >= Duration::from_millis(100));
            if due || batch.len() >= 256 || index + 1 == total {
                if due {
                    last = Some(Instant::now());
                }
                let frame = item.filter(|_| due).and_then(|(frame, m)| {
                    let p = frame.disk_preview(&m.disk, swap);
                    let png = encode(vec![], p.width, p.height, &p.rgb).ok()?;
                    Some(json!({"index":index, "ticks":frame.utc_ticks.map(|t| t.to_string()), "png":STANDARD.encode(png)}))
                });
                let _ = self.progress.send(json!({
                    "requestId":self.request_id,"sessionId":self.session_id,"fraction":job.progress(),
                    "scan":{"from":index+1-batch.len() as u32,"scores":batch,"frame":frame}
                }));
                batch.clear();
            }
            while self.pause.load(Ordering::Acquire) && !job.is_cancelled() {
                std::thread::sleep(Duration::from_millis(30));
            }
        })
    }
}

impl Capture {
    fn compute(&self, task: Task, job: &Job, stream: Live) -> Result<Output, String> {
        self.tasks.check()?;
        let mut reader = self.reader.lock().map_err(|_| "unreadableFrame")?;
        match task {
            Task::Analyze { swap, recover, live } => {
                let d = reader.description();
                if d.readable < d.declared && !recover {
                    return Err("partialFrames".into());
                }
                let (analysis, hash) = self.tasks.rank(&mut reader, swap, job, live.then_some(stream))?;
                return Ok(Output::Analysis(analysis, hash));
            }
            Task::Save { save } => {
                let (analysis, stack) = {
                    let cache = self.tasks.cache.lock().map_err(|_| "unreadableFrame")?;
                    let analysis = cache.analysis.as_ref().ok_or("missingAnalysis")?.1.clone();
                    let stack = cache
                        .stacks
                        .iter()
                        .find(|(id, _)| id == &save.stack_id)
                        .ok_or("missingStack")?
                        .1
                        .clone();
                    (analysis, stack)
                };
                return save
                    .prepare(&self.tasks, &mut reader, &analysis, &stack, job)
                    .map(Output::Saved);
            }
            Task::Stack { ref analysis_id, .. }
            | Task::Compare { ref analysis_id, .. }
            | Task::ExperimentalCompare { ref analysis_id, .. } => {
                let analysis = self
                    .tasks
                    .cache
                    .lock()
                    .map_err(|_| "unreadableFrame")?
                    .analysis
                    .as_ref()
                    .filter(|(id, _)| id == analysis_id)
                    .map(|(_, a)| Arc::clone(a))
                    .ok_or("missingAnalysis")?;
                // Une réécriture peut préserver la taille et la date. Ne pas
                // mélanger les mesures en cache avec de nouveaux pixels.
                self.tasks.verify_analysis(job)?;
                if let Task::Stack { options, pin, .. } = task {
                    stack(&mut *reader, &analysis, options, job).map(|s| Output::Stack(s, pin))
                } else if let Task::Compare { exclude, .. } = task {
                    compare_excluding(&mut *reader, &analysis, &exclude, job).map(Output::Trials)
                } else if let Task::ExperimentalCompare { percent, exclude, .. } = task {
                    return experimental::compare(&mut *reader, &analysis, percent, &exclude, job)
                        .map(Output::Experimental);
                } else {
                    unreachable!()
                }
            }
        }
        .map_err(|e| e.to_string())
    }
}

#[tauri::command]
pub async fn planetary_task(
    session_id: String,
    request_id: String,
    task: Task,
    progress: Channel<Value>,
    state: State<'_, PlanetaryState>,
) -> Result<Value, String> {
    let capture = state.capture(&session_id)?;
    let stream = Live {
        session_id: session_id.clone(),
        request_id: request_id.clone(),
        progress: progress.clone(),
        pause: Arc::default(),
    };
    let correlation = request_id.clone();
    let job = Job::with_progress(move |fraction| {
        let _ = progress.send(json!({"sessionId":session_id,"requestId":correlation,"fraction":fraction}));
    });
    {
        let mut cache = capture.tasks.cache.lock().map_err(|_| "unreadableFrame")?;
        if cache.closed {
            return Err("missingSource".into());
        }
        if cache.running.is_some() {
            return Err("busy".into());
        }
        cache.running = Some(Running {
            id: request_id.clone(),
            job: job.clone(),
            pause: stream.pause.clone(),
        });
    }
    let worker = Arc::clone(&capture);
    let result = tauri::async_runtime::spawn_blocking(move || {
        let _activity = (!matches!(&task, Task::Save { .. })).then(crate::power::during_stack);
        worker.compute(task, &job, stream)
    })
    .await;
    let mut cache = capture.tasks.cache.lock().map_err(|_| "unreadableFrame")?;
    let job = cache.running.take().ok_or("cancelled")?.job;
    if cache.closed || job.is_cancelled() {
        return Err("cancelled".into());
    }
    capture.tasks.check()?;
    let id = Uuid::new_v4().to_string();
    let mut report = match result.map_err(|_| "unreadableFrame")?? {
        Output::Saved(s) => s.publish()?,
        Output::Experimental(report) => report,
        Output::Analysis(a, hash) => {
            cache.sha256 = Some(hash);
            let report =
                json!({"analysisId":id,"usable":a.ranked().len(),"rejected":a.rejected().len(),"anchor":a.anchor()});
            cache.analysis = Some((id, Arc::new(a)));
            cache.trials.clear();
            cache.stacks.clear();
            cache.pinned = None;
            report
        }
        Output::Trials(items) => {
            let mut rows = Vec::new();
            cache.trials = items
                .into_iter()
                .map(|trial| {
                    let key = format!("{id}:{}", trial.rate);
                    let mut row = json!(trial);
                    row["stackId"] = json!(key);
                    rows.push(row);
                    (key, Arc::new(trial))
                })
                .collect();
            json!({"samples":rows})
        }
        Output::Stack(s, pin) => {
            let frames = s.contributions.len();
            let missing = s.coverage.iter().filter(|&&c| c < frames as u32).count();
            let fallback = s
                .contributions
                .iter()
                .filter_map(|m| m.field.as_ref())
                .flat_map(|f| &f.nodes)
                .filter(|n| n.is_none())
                .count();
            let report = json!({"stackId":id,"frames":frames,"reference":s.reference,"partialPixels":missing,"fallbackNodes":fallback,"options":s.options});
            if pin {
                cache.pinned = Some(id.clone())
            }
            cache.stacks.push_front((id, Arc::new(s)));
            // Garder le résultat à enregistrer même après les deux essais avancés.
            let pinned = cache.pinned.clone();
            let mut other = 0;
            cache.stacks.retain(|(key, _)| {
                if Some(key) == pinned.as_ref() {
                    return true;
                }
                other += 1;
                other <= 2
            });
            report
        }
    };
    report["sessionId"] = json!(capture.id);
    report["requestId"] = json!(request_id);
    Ok(report)
}

#[tauri::command]
pub fn planetary_pause(session_id: String, request_id: String, paused: bool, state: State<'_, PlanetaryState>) -> bool {
    if let Ok(capture) = state.capture(&session_id)
        && let Ok(cache) = capture.tasks.cache.lock()
        && let Some(running) = &cache.running
        && running.id == request_id
    {
        running.pause.store(paused, Ordering::Release);
        return true;
    }
    false
}

#[tauri::command]
pub fn planetary_cancel(session_id: String, request_id: String, state: State<'_, PlanetaryState>) {
    if let Ok(capture) = state.capture(&session_id)
        && let Ok(cache) = capture.tasks.cache.lock()
        && let Some(running) = &cache.running
        && running.id == request_id
    {
        running.job.cancel();
    }
}

#[tauri::command]
pub fn planetary_ranking(
    session_id: String,
    analysis_id: String,
    offset: usize,
    state: State<'_, PlanetaryState>,
) -> Result<Value, String> {
    let capture = state.capture(&session_id)?;
    capture.tasks.check()?;
    let cache = capture.tasks.cache.lock().map_err(|_| "unreadableFrame")?;
    let (_, a) = cache
        .analysis
        .as_ref()
        .filter(|(id, _)| id == &analysis_id)
        .ok_or("missingAnalysis")?;
    Ok(
        json!({"ranked":a.ranked().iter().skip(offset).take(256).collect::<Vec<_>>(),
        "rejected":a.rejected().iter().skip(offset).take(256).collect::<Vec<_>>()}),
    )
}

#[tauri::command]
pub async fn planetary_stack_preview(
    session_id: String,
    stack_id: String,
    state: State<'_, PlanetaryState>,
) -> Result<Response, String> {
    let capture = state.capture(&session_id)?;
    let (trial, result) = {
        let cache = capture.tasks.cache.lock().map_err(|_| "unreadableFrame")?;
        let trial = cache
            .trials
            .iter()
            .find(|(id, _)| id == &stack_id)
            .map(|(_, s)| Arc::clone(s));
        let full = cache
            .stacks
            .iter()
            .find(|(id, _)| id == &stack_id)
            .map(|(_, s)| Arc::clone(s));
        (trial, full)
    };
    tauri::async_runtime::spawn_blocking(move || {
        capture.tasks.check()?;
        if let Some(trial) = trial {
            let p = &trial.preview;
            return encode(Vec::new(), p.width, p.height, &p.rgb).map(Response::new);
        }
        let result = result.ok_or("missingStack")?;
        preview(&result.image).map(Response::new)
    })
    .await
    .map_err(|_| "unreadableFrame")?
}

fn rgb8(image: &hp_core::Image) -> Vec<u8> {
    let mut rgb = Vec::with_capacity(image.plane_len() * 3);
    for i in 0..image.plane_len() {
        for c in 0..3 {
            rgb.push((image.plane(c.min(image.channels() - 1))[i].clamp(0., 1.) * 255.).round() as u8);
        }
    }
    rgb
}

fn preview(image: &hp_core::Image) -> Result<Vec<u8>, String> {
    encode(Vec::new(), image.width() as u32, image.height() as u32, &rgb8(image))
}
