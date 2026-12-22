//! Les calculs d'empilement n'empruntent ni le verrou ni l'historique du traitement.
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

#[derive(Default)]
pub struct StackState(Mutex<Option<Arc<AtomicBool>>>);

/// Résultat affiché au moment du clic. Le bilan et les acquisitions peuvent
/// être hors ligne si le FITS a été retrouvé à un autre emplacement.
#[derive(Deserialize)]
pub struct StackInput {
    hash: String,
    width: usize,
    height: usize,
    channels: usize,
    poses: usize,
    seconds: f64,
}

impl StackInput {
    pub fn read(&self, path: &std::path::Path) -> Result<hp_io::ImageFile, String> {
        use sha2::{Digest, Sha256};
        let bytes = fs::read(path).map_err(|e| format!("FITS inaccessible · {e}. Utilise « Retrouver le FITS… »."))?;
        // Analyser les octets contrôlés, sans rouvrir le chemin entre les deux.
        if format!("{:x}", Sha256::digest(&bytes)) != self.hash {
            return Err("Ce FITS ne correspond pas à la version du bilan. Utilise « Retrouver le FITS… ».".into());
        }
        let file = hp_io::read_fits_bytes(&bytes).map_err(|e| e.to_string())?;
        let h = hp_analyze::HeaderInfo::read(&file.header, &file.properties);
        let im = &file.image;
        if !file.header.iter().any(|(k, v)| k == "HPSTACK" && v == "T")
            || (im.width(), im.height(), im.channels()) != (self.width, self.height, self.channels)
            || self.poses < 2
            || h.frames.map(|n| n as usize) != Some(self.poses)
            || !self.seconds.is_finite()
            || h.total_s.is_none_or(|t| (t - self.seconds).abs() > 1e-8 * t.max(1.0))
        {
            return Err("Les dimensions, les poses ou la durée du FITS linéaire ne correspondent pas au bilan.".into());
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
        frame: Frame,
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
    let doc: Value = serde_json::from_slice(&stack::read_document(path)?)
        .map_err(|_| "Ce fichier n’est pas un projet d’empilement HelloPhotons.")?;
    if doc["format"] != "HelloPhotons.Stack/1" || !doc["project"]["frames"].is_array() {
        return Err("Projet d’empilement inconnu ou incompatible.".into());
    }
    Ok(doc["project"].clone())
}

fn execute(request: Request, channel: Channel<Value>, cancel: Arc<AtomicBool>) -> stack::Result<Value> {
    let folder = match &request {
        Request::Prepare { plan } | Request::Run { plan } => Some(plan.folder.clone()),
        Request::Calibration { folder, .. } => Some(folder.clone()),
        _ => None,
    };
    let last = Mutex::new(None::<(Instant, Option<u64>)>);
    let progress = |stage: &str, n: usize, total: usize, message: &str| -> stack::Result<()> {
        if cancel.load(Ordering::Relaxed) {
            return Err(
                "Opération interrompue. Au prochain lancement les fichiers conservés seront revérifiés.".into(),
            );
        }
        let mut disk = last.lock().unwrap();
        if disk.as_ref().is_none_or(|(t, _)| t.elapsed().as_secs() >= 4) {
            *disk = Some((Instant::now(), folder.as_deref().and_then(stack::free_space)));
        }
        channel.send(json!({"stage":stage,"n":n,"total":total,"message":message,"free":disk.as_ref().unwrap().1}))?;
        Ok(())
    };
    // Une vue perdue n'interrompt pas le calcul.
    let show = |view: stack::View| {
        let _ = channel.send(json!({ "view": view }));
    };
    let value = match request {
        Request::Scan { paths, library } => serde_json::to_value(stack::scan(&paths, &library, &progress)?)?,
        Request::Trail { frame } => serde_json::to_value(stack::trail_preview(&frame)?)?,
        Request::Thumbnail { frame } => Value::String(stack::thumbnail(&frame)?),
        Request::Changes { frames } => serde_json::to_value(headers::preview(&frames)?)?,
        Request::Apply { frames, changes } => {
            let verified = headers::preview(&frames)?;
            if serde_json::to_value(&verified)? != serde_json::to_value(changes)? {
                return Err("L’aperçu a changé. Vérifie les corrections à nouveau.".into());
            }
            serde_json::to_value(headers::apply(&verified))?
        }
        Request::Calibration {
            frame,
            calibration,
            ref folder,
        } => serde_json::to_value(stack::calibration_preview(&frame, &calibration, folder, &progress)?)?,
        Request::Prepare { ref plan } => serde_json::to_value(plan.prepare_with(&progress, Some(&show))?)?,
        Request::Alignment {
            plan,
            prep,
            index,
            zone,
        } => serde_json::to_value(stack::alignment_preview(&plan, &prep, index, zone, &progress)?)?,
        Request::Run { ref plan } => serde_json::to_value(plan.run_with(&progress, Some(&show))?)?,
        Request::Report { path } => serde_json::to_value(stack::load_report(&path)?)?,
        Request::Load { path } => load(&path)?,
        Request::Save { path, project } => {
            if path.extension().is_none_or(|e| e != "hpstack") {
                return Err("Utilise l’extension .hpstack.".into());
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
                return Err("Ce FITS ne correspond pas au bilan.".into());
            }
            Value::Null
        }
        Request::Export { path, source, hash } => {
            if hp_io::Format::from_path(&path) != Some(hp_io::Format::Fits) {
                return Err("Choisis un nouveau fichier .fits.".into());
            }
            let mut out = tempfile::NamedTempFile::new_in(path.parent().ok_or("Destination invalide")?)?;
            std::io::copy(&mut fs::File::open(source)?, &mut out)?;
            out.as_file().sync_all()?;
            if stack::file_hash(out.path())? != hash {
                return Err("Le résultat a changé ou la copie est incomplète.".into());
            }
            stack::publish_new(out, &path).map_err(|e| format!("Copie impossible. Choisis un nouveau nom. {e}"))?;
            Value::Null
        }
    };
    Ok(value)
}

#[tauri::command]
pub async fn stack_task(
    request: Request,
    progress: Channel<Value>,
    state: State<'_, StackState>,
) -> Result<Value, String> {
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut current = state.0.lock().unwrap();
        if current.is_some() {
            return Err("Un calcul est déjà en cours.".into());
        }
        *current = Some(cancel.clone());
    }
    let result = tauri::async_runtime::spawn_blocking(move || execute(request, progress, cancel)).await;
    *state.0.lock().unwrap() = None;
    result.map_err(|e| e.to_string())?.map_err(|e| e.to_string())
}

#[tauri::command]
pub fn stack_cancel(state: State<'_, StackState>) {
    if let Some(cancel) = state.0.lock().unwrap().as_ref() {
        cancel.store(true, Ordering::Relaxed)
    }
}

#[tauri::command]
pub async fn stack_space(folder: PathBuf) -> Option<u64> {
    tauri::async_runtime::spawn_blocking(move || stack::free_space(&folder))
        .await
        .ok()
        .flatten()
}

#[tauri::command]
pub async fn stack_folder(folder: PathBuf) -> bool {
    tauri::async_runtime::spawn_blocking(move || folder.is_dir())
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
