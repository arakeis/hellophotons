//! Racine planétaire indépendante de la capture et de l'historique ciel profond.
mod import;
mod series;
mod social;
use super::super::{PlanetaryState, preview};
use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use hp_planetary::{
    finish::{self as engine, Recipe},
    quality::Disk,
    selection::Selection,
    stack::stack,
};
use import::{External, Measurement, Origin, Psf, Stage};
pub use series::*;
use std::sync::{Arc, Mutex};
use tauri::{State, ipc::Channel};

const MAGIC: &[u8; 8] = b"HPROJ\x03\0\0";
const BAD: &str = "invalidFinishProject";
const FAILED: &str = "finishWrite";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Metadata {
    kind: String,
    recipe: Recipe,
    stack_sha256: String,
    #[serde(default)]
    external: bool,
    #[serde(default)]
    psf: Option<Psf>,
    #[serde(default)]
    passes: u8,
}
struct Root {
    origin: Origin,
    psf: Option<Psf>,
    image: Image,
    mask: Vec<u8>,
}
impl Root {
    fn raw(&self) -> Result<Vec<u8>, String> {
        let e = match &self.origin {
            Origin::Video(e) => e,
            Origin::External(e) => return Self::fits_with(&self.image, e.keywords()),
        };
        fits(
            &self.image,
            e.contributions.len(),
            e.options.selection.percent,
            e.reference,
            &e.sha256,
        )
    }

    fn fits_with(image: &Image, keys: Vec<(String, String)>) -> Result<Vec<u8>, String> {
        let mut bytes = Vec::new();
        let pairs: Vec<_> = keys.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        hp_io::write_fits(&mut bytes, image, &pairs).map_err(|_| FAILED)?;
        Ok(bytes)
    }
    fn linear(&self) -> bool {
        match &self.origin {
            Origin::Video(_) => true,
            Origin::External(e) => e.linear(),
        }
    }
    fn selected_psf(&self, passes: u8) -> Result<Option<&Psf>, String> {
        if passes == 0 {
            return Ok(None);
        }
        if passes > 8 || !self.linear() {
            return Err("psfSetup".into());
        }
        Ok(Some(self.psf.as_ref().ok_or("badPsf")?))
    }
    fn render(&self, image: &Image, recipe: &Recipe, passes: u8, job: &Job) -> Result<Image, String> {
        let kernel = self.selected_psf(passes)?.map(Psf::kernel).transpose()?;
        engine::render_with_psf(image, recipe, kernel.as_ref().map(|k| (k, passes)), job).map_err(|e| e.to_string())
    }
    fn project(&self, recipe: Recipe, passes: u8) -> Result<Vec<u8>, String> {
        recipe.validate(self.image.channels()).map_err(|_| BAD)?;
        let meta = Metadata {
            kind: "planetary".into(),
            recipe,
            stack_sha256: digest(&self.raw()?),
            external: matches!(self.origin, Origin::External(_)),
            passes,
            psf: self.selected_psf(passes)?.cloned(),
        };
        let header = serde_json::to_vec(&meta).map_err(|_| FAILED)?;
        let proof = match &self.origin {
            Origin::Video(e) => serde_json::to_vec(e),
            Origin::External(e) => serde_json::to_vec(e),
        }
        .map_err(|_| FAILED)?;
        let mut frame = Vec::new();
        hp_io::write_xisf(&mut frame, &self.image, &[], Default::default()).map_err(|_| FAILED)?;
        let mut bytes = MAGIC.to_vec();
        for block in [&header, &proof, &self.mask, &frame] {
            bytes.extend_from_slice(&u32::try_from(block.len()).map_err(|_| FAILED)?.to_le_bytes());
            bytes.extend_from_slice(block);
        }
        let hash = Sha256::digest(&bytes);
        bytes.extend_from_slice(&hash);
        Ok(bytes)
    }

    fn decode(bytes: &[u8]) -> Result<(Self, Recipe, u8), String> {
        let (body, hash) = bytes
            .split_at_checked(bytes.len().checked_sub(32).ok_or(BAD)?)
            .ok_or(BAD)?;
        let mut rest = body.strip_prefix(MAGIC).ok_or(BAD)?;
        if &Sha256::digest(body)[..] != hash {
            return Err(BAD.into());
        }
        let mut block = |limit: usize| {
            let (prefix, data) = rest.split_first_chunk::<4>().ok_or(BAD)?;
            let n = u32::from_le_bytes(*prefix) as usize;
            if n > limit {
                return Err(BAD);
            }
            let (value, tail) = data.split_at_checked(n).ok_or(BAD)?;
            rest = tail;
            Ok(value)
        };
        let meta: Metadata = serde_json::from_slice(block(65536)?).map_err(|_| BAD)?;
        if meta.kind != "planetary" {
            return Err(BAD.into());
        }
        let origin = if meta.external {
            Origin::External(serde_json::from_slice(block(65536)?).map_err(|_| BAD)?)
        } else {
            Origin::Video(serde_json::from_slice(block(384 << 20)?).map_err(|_| BAD)?)
        };
        let mask = block(MAX_MASK_BYTES)?.to_vec();
        let image = hp_io::read_planetary_frame(block(26 << 20)?).map_err(|_| BAD)?.image;
        if !rest.is_empty() {
            return Err(BAD.into());
        }
        match &origin {
            Origin::External(e) => e.validate(&image, &mask)?,
            Origin::Video(e) => validate(e, &image, &mask)?,
        }
        meta.recipe.validate(image.channels()).map_err(|_| BAD)?;
        if meta.psf.is_some() != (meta.passes > 0) {
            return Err(BAD.into());
        }
        let root = Self {
            origin,
            mask,
            image,
            psf: meta.psf,
        };
        if let Some(psf) = root.selected_psf(meta.passes)? {
            psf.kernel()?;
        }
        if digest(&root.raw()?) != meta.stack_sha256 {
            return Err(BAD.into());
        }
        Ok((root, meta.recipe, meta.passes))
    }

    fn from_session(path: &Path) -> Result<Self, String> {
        let (evidence, image, mask) = read(path)?;
        Ok(Self {
            origin: Origin::Video(Box::new(evidence)),
            image,
            mask,
            psf: None,
        })
    }

    fn from_stack(
        capture: &crate::planetary::Capture,
        id: &str,
        corrections: Vec<Correction>,
        job: &Job,
    ) -> Result<Self, String> {
        let tasks = &capture.tasks;
        let mut reader = capture.reader.lock().map_err(|_| CHANGED)?;
        let (a, s) = {
            let cache = tasks.cache.lock().map_err(|_| CHANGED)?;
            let a = cache.analysis.as_ref().ok_or("missingAnalysis")?.1.clone();
            let s = cache
                .stacks
                .iter()
                .find(|(key, _)| key == id)
                .ok_or("missingStack")?
                .1
                .clone();
            (a, s)
        };
        let e = snapshot(tasks, &mut reader, &a, &s, corrections, job)?;
        let proof = serde_json::to_vec(&e).map_err(|_| BAD)?;
        let evidence = serde_json::from_slice(&proof).map_err(|_| BAD)?;
        let mask: Vec<_> = s.coverage.iter().flat_map(|v| v.to_le_bytes()).collect();
        validate(&evidence, &s.image, &mask)?;
        if tasks.cache.lock().map_err(|_| CHANGED)?.closed {
            return Err("missingSource".into());
        }
        Ok(Self {
            origin: Origin::Video(Box::new(evidence)),
            psf: None,
            mask,
            image: s.image.clone(),
        })
    }

    // Deux références propres aux groupes. Les images restent en plein champ,
    // les centres fournis servent uniquement au cadrage de comparaison.
    fn halves(&self, source: &Path, job: &Job) -> Result<[(Stack, Disk); 2], String> {
        let Origin::Video(e) = &self.origin else {
            return Err(CHANGED.into());
        };
        let file = File::open(source).map_err(|_| CHANGED)?;
        let tasks = Tasks::new(&file, source).map_err(|_| CHANGED)?;
        let mut reader = SerReader::open(file).map_err(|_| CHANGED)?;
        if reader.description() != &e.description {
            return Err(CHANGED.into());
        }
        tasks.source_fingerprint(e, job)?;
        let selected = e.options.selection.resolve(&e.analysis).map_err(|_| BAD)?;
        if selected.len() < 2 {
            return Err("invalidSelection".into());
        }
        let mut build = |parity: usize, part: &Job| {
            let mut options = e.options.clone();
            let indices: std::collections::BTreeSet<_> =
                selected.iter().skip(parity).step_by(2).map(|s| s.index).collect();
            options.selection = Selection {
                percent: 100,
                include: vec![],
                exclude: e
                    .analysis
                    .ranked()
                    .iter()
                    .filter(|m| !indices.contains(&m.index))
                    .map(|m| m.index)
                    .collect(),
            };
            let half = stack(&mut reader, &e.analysis, options, part).map_err(|err| err.to_string())?;
            Ok::<_, String>((half, selected[parity].disk))
        };
        let pair = [build(0, &job.segment(0., 0.5))?, build(1, &job.segment(0.5, 1.))?];
        tasks.check()?;
        Ok(pair)
    }

    fn export(&self, recipe: Recipe, passes: u8, tiff: bool, job: &Job) -> Result<Vec<u8>, String> {
        let result = self.render(&self.image, &recipe, passes, job)?;
        if tiff {
            let mut out = std::io::Cursor::new(Vec::new());
            hp_io::write_tiff16(&mut out, &result).map_err(|_| FAILED)?;
            return Ok(out.into_inner());
        }
        let mut keys = match &self.origin {
            Origin::Video(e) => vec![
                ("NCOMBINE".into(), e.contributions.len().to_string()),
                ("HPKEEP".into(), e.options.selection.percent.to_string()),
                ("HPREF".into(), e.reference.to_string()),
                ("HPSHA256".into(), format!("'{}'", e.sha256)),
            ],
            Origin::External(e) => e.keywords(),
        };
        let settings = if let Some(psf) = self.selected_psf(passes)? {
            keys.push((
                "HPPSF".into(),
                format!("'{}'", psf.info()["sha256"].as_str().ok_or(BAD)?),
            ));
            keys.push(("HPRLITER".into(), passes.to_string()));
            serde_json::to_vec(&(recipe, psf, passes))
        } else {
            serde_json::to_vec(&recipe)
        }
        .map_err(|_| FAILED)?;
        let revision = match recipe.version {
            engine::Version::V1 => "1",
            engine::Version::V2 => "2",
        };
        keys.extend([
            ("HPFINISH".into(), "T".into()),
            ("HPFREV".into(), revision.into()),
            ("HPRAW".into(), format!("'{}'", digest(&self.raw()?))),
            ("HPRECIPE".into(), format!("'{}'", digest(&settings))),
        ]);
        Self::fits_with(&result, keys)
    }
}

#[derive(Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum FinishSource {
    External {
        path: PathBuf,
        provenance: String,
        stage: Stage,
    },
    Stack {
        session_id: String,
        stack_id: String,
        corrections: Vec<Correction>,
    },
    Session {
        path: PathBuf,
    },
    Project {
        path: PathBuf,
    },
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum FinishAction {
    Psf {
        measurement: Measurement,
    },
    Preview {
        recipe: Recipe,
        #[serde(default)]
        passes: u8,
    },

    Check {
        recipe: Recipe,
        path: PathBuf,
        #[serde(default)]
        passes: u8,
    },
    Save {
        recipe: Recipe,
        path: PathBuf,
        #[serde(default)]
        passes: u8,
        #[serde(default)]
        replace: bool,
    },
    Raw {
        path: PathBuf,
        #[serde(default)]
        replace: bool,
    },
    Export {
        recipe: Recipe,
        path: PathBuf,
        #[serde(default)]
        passes: u8,
        #[serde(default)]
        replace: bool,
    },
    Close,
}

#[derive(Default)]
pub struct FinishState {
    root: Arc<Mutex<Option<(String, Root)>>>,
    running: Mutex<Option<(String, Job)>>,
}

impl FinishState {
    fn start(&self, id: String, progress: Channel<f32>) -> Result<Job, String> {
        let mut running = self.running.lock().map_err(|_| BAD)?;
        if running.is_some() {
            return Err("busy".into());
        }
        let job = Job::with_progress(move |value| {
            let _ = progress.send(value);
        });
        *running = Some((id, job.clone()));
        Ok(job)
    }
    fn end(&self) {
        if let Ok(mut running) = self.running.lock() {
            running.take();
        }
    }
}

#[tauri::command]
pub fn planetary_finish_cancel(request_id: String, finish: State<'_, FinishState>) {
    if let Ok(running) = finish.running.lock()
        && let Some((id, job)) = running.as_ref()
        && *id == request_id
    {
        job.cancel();
    }
}

#[tauri::command]
pub async fn planetary_project(path: PathBuf) -> bool {
    tauri::async_runtime::spawn_blocking(move || {
        let mut signature = [0u8; 8];
        File::open(path)
            .and_then(|mut file| file.read_exact(&mut signature))
            .is_ok()
            && &signature == MAGIC
    })
    .await
    .unwrap_or(false)
}

#[tauri::command]
pub async fn planetary_finish_open(
    source: FinishSource,
    state: State<'_, PlanetaryState>,
    request_id: String,
    progress: Channel<f32>,
    finish: State<'_, FinishState>,
) -> Result<Value, String> {
    let slot = finish.root.clone();
    let capture = match &source {
        FinishSource::Stack { session_id, .. } => Some(state.capture(session_id)?),
        _ => None,
    };
    let job = finish.start(request_id, progress)?;
    let result = tauri::async_runtime::spawn_blocking(move || {
        let mut active = slot.try_lock().map_err(|_| "busy")?;
        let (root, recipe, passes) = match source {
            FinishSource::External {
                path,
                provenance,
                stage,
            } => (External::open(&path, provenance, stage)?, Recipe::default(), 0),
            FinishSource::Stack {
                stack_id, corrections, ..
            } => {
                let capture = capture.as_deref().ok_or(CHANGED)?;
                (
                    Root::from_stack(capture, &stack_id, corrections, &job.segment(0., 0.85))?,
                    Recipe::default(),
                    0,
                )
            }
            FinishSource::Session { path } => (Root::from_session(&path)?, Recipe::default(), 0),
            FinishSource::Project { path } => Root::decode(&part(&path, 419 << 20)?)?,
        };
        let id = uuid::Uuid::new_v4().to_string();
        let mut report = match &root.origin {
            Origin::Video(e) => {
                json!({"name":e.name,"count":e.contributions.len(),"percent":e.options.selection.percent,
                "disk":root.disk().ok()})
            }
            Origin::External(e) => e.info(),
        };
        let alignment = engine::suggest(&root.image, &job.segment(0.85, 0.98)).map_err(|e| e.to_string())?;
        let fields = json!({"alignment":alignment,"gains":engine::suggest_gains(&root.image),
            "finishId":id,"recipe":recipe,"psf":root.psf.as_ref().map(Psf::info),"passes":passes,
            "channels":root.image.channels(),"width":root.image.width(),"height":root.image.height(),
            "raw":STANDARD.encode(preview(&root.image)?)});
        report
            .as_object_mut()
            .ok_or(BAD)?
            .extend(fields.as_object().ok_or(BAD)?.clone());
        job.step(1.).map_err(|_| "cancelled")?;
        *active = Some((id, root));
        Ok(report)
    })
    .await;
    finish.end();
    result.map_err(|_| BAD)?
}

fn export_error(error: std::io::Error) -> &'static str {
    match error.kind() {
        std::io::ErrorKind::AlreadyExists => "finishExists",
        std::io::ErrorKind::PermissionDenied => "finishDenied",
        _ => write_error(error, FAILED),
    }
}

// Le partage refuse le renommage exclusif et les liens physiques. Réserver
// le nom sans écraser, puis relire la copie des octets déjà validés.
fn publish_exclusive(path: &Path, verified: &[u8]) -> std::io::Result<()> {
    use same_file::Handle;
    use std::io::Error;
    let mut file = File::create_new(path)?;
    let result = (|| {
        file.write_all(verified)?;
        sync_file(&file)?;
        file.rewind()?;
        let mut buf = vec![0; 1024 * 1024];
        for chunk in verified.chunks(buf.len()) {
            file.read_exact(&mut buf[..chunk.len()])?;
            if buf[..chunk.len()] != *chunk {
                return Err(Error::other("export verification failed"));
            }
        }
        if file.metadata()?.len() != verified.len() as u64 {
            return Err(Error::other("export length mismatch"));
        }
        Ok(())
    })();
    // N’effacer que notre propre fichier si le nom a été réattribué entre-temps.
    let original = Handle::from_file(file)?;
    if original != Handle::from_path(path)? {
        return Err(Error::other("export destination changed"));
    }
    if result.is_err() {
        let _ = fs::remove_file(path);
    }
    result
}

fn publish(path: &Path, extension: &str, bytes: Vec<u8>) -> Result<Value, String> {
    publish_selected(path, extension, bytes, false)
}

fn publish_selected(path: &Path, extension: &str, bytes: Vec<u8>, replace: bool) -> Result<Value, String> {
    if path.extension().and_then(|s| s.to_str()) != Some(extension) {
        return Err(FAILED.into());
    }
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().ok_or(FAILED)?).map_err(export_error)?;
    tmp.write_all(&bytes)
        .and_then(|_| sync_file(tmp.as_file()))
        .map_err(|e| write_error(e, FAILED))?;
    let saved = part(tmp.path(), 419 << 20)?;
    if saved != bytes {
        return Err(FAILED.into());
    }
    drop(bytes);
    let mut report = json!({"path":path});
    if extension == "png" {
        let (width, height) = social::verify(&saved)?;
        report = json!({"path":path,"width":width,"height":height,"bytes":saved.len()});
    } else if extension == "hellophotons" {
        Root::decode(&saved)?;
    } else if extension == "tif" || extension == "tiff" {
        hp_io::read_planetary_tiff(&saved).map_err(|_| FAILED)?;
    } else {
        hp_io::read_sensor_fits(&saved).map_err(|_| FAILED)?;
    }
    // Le sélecteur système a déjà demandé confirmation pour ce chemin exact.
    // Remplacer seulement après la relecture et la validation du temporaire.
    if replace {
        tmp.persist(path).map_err(|e| export_error(e.error))?;
        return Ok(report);
    }
    if let Err(e) = tmp.persist_noclobber(path) {
        match e.error.kind() {
            std::io::ErrorKind::Unsupported => publish_exclusive(path, &saved).map_err(export_error)?,
            _ => return Err(export_error(e.error).into()),
        }
    }
    Ok(report)
}

#[tauri::command]
pub async fn planetary_finish(
    finish_id: String,
    action: FinishAction,
    request_id: String,
    progress: Channel<f32>,
    finish: State<'_, FinishState>,
) -> Result<Value, String> {
    let slot = finish.root.clone();
    let job = finish.start(request_id, progress)?;
    let result = tauri::async_runtime::spawn_blocking(move || {
        let mut active = slot.try_lock().map_err(|_| "busy")?;
        let (_, root) = active
            .as_mut()
            .filter(|(id, _)| id == &finish_id)
            .ok_or("missingFinish")?;
        match action {
            FinishAction::Psf { measurement } => {
                if !root.linear() {
                    return Err("psfSetup".into());
                }
                let psf = Psf::open(measurement)?;
                let info = psf.info();
                root.psf = Some(psf);
                Ok(info)
            }
            FinishAction::Check { recipe, path, passes } => {
                recipe.validate(root.image.channels()).map_err(|_| BAD)?;
                let mut views = Vec::new();
                for (i, (s, disk)) in root.halves(&path, &job.segment(0., 0.9))?.into_iter().enumerate() {
                    let part = job.segment(0.9 + 0.05 * i as f32, 0.95 + 0.05 * i as f32);
                    let image = root.render(&s.image, &recipe, passes, &part)?;
                    views.push(
                        json!({"disk":disk,"count":s.contributions.len(),"preview":STANDARD.encode(preview(&image)?)}),
                    );
                }
                Ok(json!({"halves":views}))
            }
            FinishAction::Preview { recipe, passes } => {
                let image = root.render(&root.image, &recipe, passes, &job)?;
                Ok(json!({"preview":STANDARD.encode(preview(&image)?)}))
            }
            FinishAction::Save {
                recipe,
                path,
                passes,
                replace,
            } => publish_selected(&path, "hellophotons", root.project(recipe, passes)?, replace),
            FinishAction::Raw { path, replace } => publish_selected(&path, "fits", root.raw()?, replace),
            FinishAction::Export {
                recipe,
                path,
                passes,
                replace,
            } => {
                let ext = path.extension().and_then(|v| v.to_str()).ok_or(FAILED)?;
                let bytes = match ext {
                    "png" => {
                        let image = root.render(&root.image, &recipe, passes, &job.segment(0., 0.9))?;
                        social::encode(&image, root.disk().ok(), &job)?
                    }
                    "fits" | "tif" | "tiff" => root.export(recipe, passes, ext != "fits", &job)?,
                    _ => return Err(FAILED.into()),
                };
                job.step(1.).map_err(|_| "cancelled")?;
                publish_selected(&path, ext, bytes, replace)
            }
            FinishAction::Close => {
                *active = None;
                Ok(Value::Null)
            }
        }
    })
    .await;
    finish.end();
    result.map_err(|_| BAD)?
}

#[cfg(test)]
mod review;
