//! Les calculs d'empilement n'empruntent ni le verrou ni l'historique du traitement.
use crate::locks::RecoverMutex;
use hp_core::UiMessage;
use hp_stack::{self as stack, Calibrations, Frame, Plan, Preparation, headers};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    fs,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};
use tauri::{State, ipc::Channel};

#[path = "stack_archive.rs"]
mod archive;

pub struct StackState {
    current: Mutex<Option<Arc<AtomicBool>>>,
    index: Option<PathBuf>,
}

impl StackState {
    pub fn new(cache: Option<PathBuf>) -> Self {
        Self {
            current: Mutex::default(),
            index: cache.map(|dir| dir.join("calibration-library.json")),
        }
    }
}

/// Résultat affiché au moment du clic. Le bilan et les acquisitions peuvent
/// être hors ligne si le FITS a été retrouvé à un autre emplacement.
#[derive(Deserialize)]
pub struct StackInput {
    #[serde(default, rename = "filterChoice")]
    pub filter_choice: Option<hp_analyze::filter::FilterChoice>,
    hash: String,
    width: usize,
    height: usize,
    channels: usize,
    poses: usize,
    seconds: f64,
}

impl StackInput {
    pub fn read(&self, path: &std::path::Path) -> Result<hp_io::ImageFile, UiMessage> {
        use sha2::{Digest, Sha256};
        let bytes = fs::read(path).map_err(|e| {
            UiMessage::new(
                "error.stack.handoff.fitsUnreadable",
                format!("FITS inaccessible · {e}. Utilise « Retrouver le FITS… »."),
            )
            .detail(e)
        })?;
        // Analyser les octets contrôlés, sans rouvrir le chemin entre les deux.
        if format!("{:x}", Sha256::digest(&bytes)) != self.hash {
            return Err(UiMessage::new(
                "error.stack.handoff.fitsVersion",
                "Ce FITS ne correspond pas à la version du bilan. Utilise « Retrouver le FITS… ».",
            ));
        }
        let file = hp_io::read_fits_bytes(&bytes).map_err(UiMessage::from)?;
        let h = hp_analyze::HeaderInfo::read(&file.header, &file.properties);
        let im = &file.image;
        if self
            .filter_choice
            .as_ref()
            .is_some_and(|choice| !choice.valid_snapshot())
            || !file.header.iter().any(|(k, v)| k == "HPSTACK" && v == "T")
            || (im.width(), im.height(), im.channels()) != (self.width, self.height, self.channels)
            || self.poses < 2
            || h.frames.map(|n| n as usize) != Some(self.poses)
            || !self.seconds.is_finite()
            || h.total_s.is_none_or(|t| (t - self.seconds).abs() > 1e-8 * t.max(1.0))
        {
            return Err(UiMessage::new(
                "error.stack.handoff.fitsMetadata",
                "Les dimensions, les poses ou la durée du FITS linéaire ne correspondent pas au bilan.",
            ));
        }
        Ok(file)
    }
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum Request {
    Scan {
        paths: Vec<PathBuf>,
        library: Vec<PathBuf>,
    },
    Trail {
        frame: Frame,
    },
    Thumbnail {
        frame: Frame,
    },
    Changes {
        frames: Vec<Frame>,
    },
    Apply {
        frames: Vec<Frame>,
        changes: Vec<headers::Change>,
    },
    Calibration {
        frame: Box<Frame>,
        calibration: Calibrations,
        folder: PathBuf,
    },
    Prepare {
        plan: Plan,
    },
    Alignment {
        plan: Plan,
        prep: Preparation,
        index: usize,
        zone: usize,
    },
    Run {
        plan: Plan,
    },
    Report {
        path: PathBuf,
    },
    Save {
        path: PathBuf,
        project: Value,
    },
    Load {
        path: PathBuf,
    },
    Verify {
        path: PathBuf,
        hash: String,
    },
    Export {
        path: PathBuf,
        source: PathBuf,
        hash: String,
    },
}

fn load(path: &std::path::Path) -> stack::Result<Value> {
    let doc: Value = serde_json::from_slice(&stack::read_document(path)?).map_err(|_| {
        UiMessage::new(
            "error.stack.project.invalid",
            "Ce fichier n’est pas un projet d’empilement HelloPhotons.",
        )
    })?;
    if doc["format"] != "HelloPhotons.Stack/1" || !doc["project"]["frames"].is_array() {
        return Err(UiMessage::new(
            "error.stack.project.incompatible",
            "Projet d’empilement inconnu ou incompatible.",
        )
        .into());
    }
    archive::validate(&doc["project"])?;
    Ok(doc["project"].clone())
}

fn decorate_asides(value: &mut Value, preparation: &stack::Preparation) -> stack::Result<()> {
    if let Some(asides) = value["asides"].as_array_mut() {
        for (value, aside) in asides.iter_mut().zip(&preparation.asides) {
            if let Some(message) = &aside.reason_message {
                value["reasonMessage"] = serde_json::to_value(message)?;
            }
        }
    }
    Ok(())
}

fn execute(
    request: Request,
    channel: Channel<Value>,
    cancel: Arc<AtomicBool>,
    index: Option<PathBuf>,
) -> stack::Result<Value> {
    let _activity = matches!(
        &request,
        Request::Scan { .. } | Request::Prepare { .. } | Request::Run { .. } | Request::Calibration { .. }
    )
    .then(crate::power::during_stack);
    let folder = match &request {
        Request::Prepare { plan } | Request::Run { plan } => Some(plan.folder.clone()),
        Request::Calibration { folder, .. } => Some(folder.clone()),
        _ => None,
    };
    let last = Mutex::new(None::<(Instant, Option<u64>)>);
    let progress = |event: stack::ProgressEvent<'_>| -> stack::Result<()> {
        if cancel.load(Ordering::Relaxed) {
            return Err(UiMessage::new(
                "error.stack.operation.interrupted",
                "Opération interrompue. Au prochain lancement les fichiers conservés seront revérifiés.",
            )
            .into());
        }
        let mut disk = last.acquire();
        if disk.as_ref().is_none_or(|(t, _)| t.elapsed().as_secs() >= 4) {
            *disk = Some((Instant::now(), folder.as_deref().and_then(stack::free_space)));
        }
        let mut payload = serde_json::to_value(&event)?;
        payload["stage"] = event.stage_code.legacy().into();
        payload["message"] = event.legacy.into();
        payload["free"] = json!(disk.as_ref().unwrap().1);
        channel.send(payload)?;
        Ok(())
    };
    // Une vue perdue n'interrompt pas le calcul.
    let show = |view: stack::View| {
        let _ = channel.send(json!({ "view": view }));
    };
    let value = match request {
        Request::Scan { paths, library } => {
            let preview = |frame: &Frame, image: &str| {
                let _ = channel.send(json!({ "scanPreview": { "image": image, "fileName": frame.name() } }));
            };
            serde_json::to_value(stack::scan_indexed(
                &paths,
                &library,
                index.as_deref(),
                &progress,
                &preview,
            )?)?
        }
        Request::Trail { frame } => serde_json::to_value(stack::trail_preview(&frame)?)?,
        Request::Thumbnail { frame } => Value::String(stack::thumbnail(&frame)?),
        Request::Changes { frames } => serde_json::to_value(headers::preview(&frames)?)?,
        Request::Apply { frames, changes } => {
            let verified = headers::preview(&frames)?;
            if serde_json::to_value(&verified)? != serde_json::to_value(changes)? {
                return Err(UiMessage::new(
                    "error.stack.headers.previewChanged",
                    "L’aperçu a changé. Vérifie les corrections à nouveau.",
                )
                .into());
            }
            serde_json::to_value(headers::apply(&verified))?
        }
        Request::Calibration {
            frame,
            calibration,
            ref folder,
        } => serde_json::to_value(stack::calibration_preview(&frame, &calibration, folder, &progress)?)?,
        Request::Prepare { ref plan } => {
            let preparation = plan.prepare_with(&progress, Some(&show))?;
            let mut view = serde_json::to_value(&preparation)?;
            decorate_asides(&mut view, &preparation)?;
            view
        }
        Request::Alignment {
            plan,
            prep,
            index,
            zone,
        } => serde_json::to_value(stack::alignment_preview(&plan, &prep, index, zone, &progress)?)?,
        Request::Run { ref plan } => {
            let report = plan.run_with(&progress, Some(&show))?;
            let mut view = serde_json::to_value(&report)?;
            decorate_asides(&mut view["preparation"], &report.preparation)?;
            view
        }
        Request::Report { path } => serde_json::to_value(stack::load_report(&path)?)?,
        Request::Load { path } => load(&path)?,
        Request::Save { path, project } => {
            archive::validate(&project)?;
            if path.extension().is_none_or(|e| e != "hpstack") {
                return Err(UiMessage::new("error.stack.project.extension", "Utilise l’extension .hpstack.").into());
            }
            let replace = path.exists();
            if replace {
                load(&path)?;
            }
            let bytes = serde_json::to_vec(&json!({"format":"HelloPhotons.Stack/1","project":project}))?;
            stack::atomic_write(&path, &bytes, replace)?;
            Value::Null
        }
        Request::Verify { path, hash } => {
            if stack::file_hash(&path)? != hash {
                return Err(UiMessage::new(
                    "error.stack.handoff.fitsMismatch",
                    "Ce FITS ne correspond pas au bilan.",
                )
                .into());
            }
            Value::Null
        }
        Request::Export { path, source, hash } => {
            if hp_io::Format::from_path(&path) != Some(hp_io::Format::Fits) {
                return Err(
                    UiMessage::new("error.stack.export.fitsExtension", "Choisis un nouveau fichier .fits.").into(),
                );
            }
            let mut out = tempfile::NamedTempFile::new_in(path.parent().ok_or(UiMessage::new(
                "error.stack.export.invalidDestination",
                "Destination invalide",
            ))?)?;
            std::io::copy(&mut fs::File::open(source)?, &mut out)?;
            stack::sync_file(out.as_file())?;
            if stack::file_hash(out.path())? != hash {
                return Err(UiMessage::new(
                    "error.stack.export.copyMismatch",
                    "Le résultat a changé ou la copie est incomplète.",
                )
                .into());
            }
            stack::publish_new(out, &path).map_err(|e| {
                UiMessage::new(
                    "error.stack.export.copyFailed",
                    format!("Copie impossible. Choisis un nouveau nom. {e}"),
                )
                .detail(e)
            })?;
            Value::Null
        }
    };
    Ok(value)
}

fn stack_error(error: Box<dyn std::error::Error + Send + Sync>) -> UiMessage {
    stack::ui_error(error.as_ref())
}

#[tauri::command(rename = "stack_task")]
pub async fn stack_task_ipc(
    request: Request,
    progress: Channel<Value>,
    state: State<'_, StackState>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<Value, tauri::ipc::InvokeError> {
    native_messages.reply(stack_task(request, progress, state).await)
}

async fn stack_task(
    request: Request,
    progress: Channel<Value>,
    state: State<'_, StackState>,
) -> Result<Value, UiMessage> {
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut current = state.current.acquire();
        if current.is_some() {
            return Err(UiMessage::new("error.operation.busy", "Un calcul est déjà en cours."));
        }
        *current = Some(cancel.clone());
    }
    let index = state.index.clone();
    let result = tauri::async_runtime::spawn_blocking(move || execute(request, progress, cancel, index)).await;
    *state.current.acquire() = None;
    result.map_err(UiMessage::unknown)?.map_err(stack_error)
}

#[tauri::command]
pub fn stack_cancel(state: State<'_, StackState>) {
    if let Some(cancel) = state.current.acquire().as_ref() {
        cancel.store(true, Ordering::Relaxed)
    }
}

#[tauri::command]
pub async fn stack_cache(
    folder: PathBuf,
    token: Option<String>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<stack::CacheInfo, tauri::ipc::InvokeError> {
    let result = tauri::async_runtime::spawn_blocking(move || stack::stack_cache(&folder, token.as_deref()))
        .await
        .map_err(UiMessage::unknown)
        .and_then(|result| result.map_err(stack_error));
    native_messages.reply(result)
}

#[tauri::command]
pub async fn stack_space(folder: PathBuf) -> Option<u64> {
    tauri::async_runtime::spawn_blocking(move || stack::free_space(&folder))
        .await
        .ok()
        .flatten()
}

#[tauri::command]
pub async fn stack_folder(folder: PathBuf, readable: Option<bool>) -> bool {
    tauri::async_runtime::spawn_blocking(move || {
        // La bibliothèque exige de pouvoir lister le dossier, sans parcourir le NAS.
        if readable == Some(true) {
            folder.read_dir().is_ok()
        } else {
            folder.is_dir()
        }
    })
    .await
    .unwrap_or(false)
}

/// Résumé d'un projet récent. `None` : fichier absent, débranché ou illisible.
#[tauri::command]
pub async fn stack_recent(path: PathBuf) -> Option<stack::Card> {
    tauri::async_runtime::spawn_blocking(move || stack::card(&path).ok())
        .await
        .ok()
        .flatten()
}

/// Petite vue d'une image pour la pile. `None` : fichier absent ou modifié.
#[tauri::command]
pub async fn stack_tile(frame: Frame, portrait: Option<bool>, sky: Option<f32>) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || {
        if portrait == Some(true) {
            stack::portrait(&frame, sky).ok()
        } else {
            stack::tile(&frame).ok()
        }
    })
    .await
    .ok()
    .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handoff_checks_the_selected_integration_and_keeps_linear_pixels() {
        let image = hp_core::Image::from_planes(3, 2, 1, vec![-0.03, 0.125, 1.12, f32::NAN, 0.5, 0.1]).unwrap();
        let mut file = tempfile::NamedTempFile::new().unwrap();
        hp_io::write_fits(
            &mut file,
            &image,
            &[
                ("HPSTACK", "T"),
                ("NCOMBINE", "3"),
                ("LIVETIME", "360.5"),
                ("FILTER", "'Ha'"),
            ],
        )
        .unwrap();
        let mut input = StackInput {
            filter_choice: None,
            hash: stack::file_hash(file.path()).unwrap(),
            width: 3,
            height: 2,
            channels: 1,
            poses: 3,
            seconds: 360.5,
        };
        let loaded = input.read(file.path()).unwrap();
        assert_eq!(loaded.image.data(), &[-0.03, 0.125, 1.12, 0.0, 0.5, 0.1]);
        assert_eq!(
            hp_analyze::HeaderInfo::read(&loaded.header, &[]).filter.as_deref(),
            Some("Ha")
        );
        input.seconds = 360.;
        assert!(input.read(file.path()).is_err());
        input.seconds = 360.5;
        input.width = 4;
        assert!(input.read(file.path()).is_err());
        input.width = 3;
        input.channels = 3;
        assert!(input.read(file.path()).is_err());
        input.channels = 1;
        input.poses = 4;
        assert!(input.read(file.path()).is_err());
        input.poses = 3;
        input.hash = "0".repeat(64);
        assert!(input.read(file.path()).is_err());
    }
}
