//! Documents ouverts par le système et propositions de noms sans collision.
use hp_io::ExportFormat;
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};
use tauri::{Manager, State};

// Le Finder peut transmettre les documents avant que la WebView écoute les événements.
pub struct LaunchProjects(Mutex<Vec<PathBuf>>);

fn project_path(path: PathBuf) -> Option<PathBuf> {
    if !path.extension()?.eq_ignore_ascii_case("hellophotons") || !path.is_file() {
        return None;
    }
    std::path::absolute(path).ok()
}

impl LaunchProjects {
    pub fn from_args() -> Self {
        // Les lanceurs Windows et Linux passent le chemin comme argument, sans shell.
        let paths = std::env::args_os()
            .skip(1)
            .filter_map(|arg| project_path(arg.into()))
            .collect();
        Self(Mutex::new(paths))
    }
}

#[tauri::command]
pub fn take_projects(queue: State<'_, LaunchProjects>) -> Vec<PathBuf> {
    std::mem::take(&mut *queue.0.lock().expect("file des projets"))
}

#[cfg(target_os = "macos")]
pub fn opened(app: &tauri::AppHandle, urls: Vec<tauri::Url>) {
    use tauri::Emitter;
    let paths = urls
        .into_iter()
        .filter_map(|url| url.to_file_path().ok())
        .filter_map(project_path);
    app.state::<LaunchProjects>()
        .0
        .lock()
        .expect("file des projets")
        .extend(paths);
    let _ = app.emit("projects-ready", ());
}

fn available(base: &Path, formats: &[ExportFormat], recipe: bool, clean: bool) -> Result<PathBuf, hp_core::UiMessage> {
    let name = base
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| hp_core::UiMessage::new("error.project.invalidName", "Nom de projet invalide"))?;
    let mut suffixes = vec![];
    if formats.is_empty() {
        suffixes.push(".hellophotons".to_owned());
    } else {
        for fmt in formats {
            suffixes.push(format!(".{}", fmt.extension()));
            if clean {
                suffixes.push(format!("-sans-annotations.{}", fmt.extension()));
            }
        }
        if recipe {
            suffixes.push(".recette.json".to_owned());
        }
    }
    for i in 1..=9999 {
        let stem = if i == 1 {
            name.to_owned()
        } else {
            format!("{name}_{i:02}")
        };
        let mut occupied = false;
        for suffix in &suffixes {
            match base.with_file_name(format!("{stem}{suffix}")).symlink_metadata() {
                Ok(_) => {
                    occupied = true;
                    break;
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => {
                    return Err(hp_core::UiMessage::new(
                        "error.project.checkName",
                        format!("Impossible de vérifier le nom du fichier — {e}"),
                    )
                    .detail(e));
                }
            }
        }
        if !occupied {
            return Ok(base.with_file_name(stem));
        }
    }
    Err(hp_core::UiMessage::new(
        "error.project.anotherName",
        "Choisis un autre nom de fichier.",
    ))
}

#[tauri::command(rename = "available_name")]
pub fn available_name_ipc(
    app: tauri::AppHandle,
    base: PathBuf,
    formats: Vec<ExportFormat>,
    recipe: bool,
    clean: bool,
    native_messages: crate::native_message::NativeMessages,
) -> Result<PathBuf, tauri::ipc::InvokeError> {
    native_messages.reply(available_name(app, base, formats, recipe, clean))
}

fn available_name(
    app: tauri::AppHandle,
    base: PathBuf,
    formats: Vec<ExportFormat>,
    recipe: bool,
    clean: bool,
) -> Result<PathBuf, hp_core::UiMessage> {
    let base = if base.is_absolute() {
        base
    } else {
        app.path()
            .document_dir()
            .ok()
            .filter(|dir| dir.is_dir())
            .map_or_else(|| app.path().home_dir(), Ok)
            .map_err(|e| e.to_string())?
            .join(base)
    };
    if !base.parent().is_some_and(Path::is_dir) {
        return Err(hp_core::UiMessage::new(
            "error.project.saveFolderUnavailable",
            "Dossier d’enregistrement indisponible.",
        ));
    }
    available(&base, &formats, recipe, clean)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_project_files_are_forwarded() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("Étoiles du 12.HELLOPHOTONS");
        assert!(project_path(p.clone()).is_none());
        std::fs::write(&p, []).unwrap();
        assert_eq!(project_path(p.clone()).unwrap(), p);
        let other = p.with_extension("fits");
        std::fs::write(&other, []).unwrap();
        assert!(project_path(other).is_none());
        let folder = p.with_extension("dossier.hellophotons");
        std::fs::create_dir(&folder).unwrap();
        assert!(project_path(folder).is_none());
    }

    #[test]
    fn names_cover_all_export_files_without_touching_projects() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().join("M42.v1");
        for suffix in [".hellophotons", ".tif", "_02.recette.json", "_03-sans-annotations.jpg"] {
            std::fs::write(dir.path().join(format!("M42.v1{suffix}")), "intact").unwrap();
        }
        assert_eq!(
            available(&base, &[], false, false).unwrap(),
            dir.path().join("M42.v1_02")
        );
        assert_eq!(available(&base, &[ExportFormat::Png], false, false).unwrap(), base);
        assert_eq!(
            available(&base, &[ExportFormat::Jpeg, ExportFormat::Tiff16], true, true).unwrap(),
            dir.path().join("M42.v1_04")
        );
        assert_eq!(
            std::fs::read_to_string(dir.path().join("M42.v1.hellophotons")).unwrap(),
            "intact"
        );
    }
}
