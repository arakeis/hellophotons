//! Quels programmes externes l'application peut lancer, sans question supplémentaire.
//! Les emplacements d'installation habituels sont admis, comme en détection automatique.
//! Ailleurs, choisir le programme dans la fenêtre du système vaut accord. Cet accord est
//! écrit ici : la WebView peut demander un chemin, jamais l'autoriser elle-même.
use crate::locks::RecoverMutex;
use hp_core::UiMessage;
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Mutex,
};
use tauri::{AppHandle, Manager, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

static REGISTER: Mutex<()> = Mutex::new(());

/// Chemin réel vers empreinte. Les accords des versions qui affichaient une question
/// restent valables ; l'empreinte n'est plus exigée, une mise à jour garde l'accord.
type Chosen = BTreeMap<PathBuf, String>;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Tool {
    RcAstro,
    Graxpert,
    Starnet,
}

impl Tool {
    fn matches(self, path: &Path) -> bool {
        match self {
            Self::RcAstro => crate::rc_astro::executable_matches(path),
            Self::Graxpert => crate::graxpert::executable_matches(path),
            Self::Starnet => crate::starnet::executable_matches(path),
        }
    }

    fn standard_locations(self) -> Vec<PathBuf> {
        match self {
            Self::RcAstro => crate::rc_astro::candidates(),
            Self::Graxpert => crate::graxpert::candidates(),
            Self::Starnet => crate::starnet::candidates(),
        }
    }
}

fn register(app: &AppHandle) -> Result<PathBuf, UiMessage> {
    let root = app.path().app_local_data_dir().map_err(UiMessage::unknown)?;
    Ok(root.join("trusted-executables.json"))
}

fn read(file: &Path) -> Chosen {
    std::fs::read(file)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn remember(file: &Path, path: PathBuf) -> std::io::Result<()> {
    let _guard = REGISTER.acquire();
    let mut chosen = read(file);
    if chosen.contains_key(&path) {
        return Ok(());
    }
    chosen.insert(path, String::new());
    crate::starnet::save_local(file, &serde_json::to_vec(&chosen)?)
}

fn permitted(path: &Path, standard: &[PathBuf], chosen: &Chosen) -> bool {
    chosen.contains_key(path)
        || standard
            .iter()
            .any(|known| std::fs::canonicalize(known).is_ok_and(|known| known == path))
}

/// Le programme désigné par un lanceur de tests n'est pas un choix de la WebView.
fn tested(path: &Path) -> bool {
    std::env::var_os("HP_AUTOTEST").is_some()
        && std::env::var_os("HP_UI_STARNET").is_some()
        && std::env::var_os("HP_FILE").is_some_and(|file| std::fs::canonicalize(file).is_ok_and(|file| file == path))
}

/// Chemin réel si le programme peut être lancé, `None` s'il doit d'abord être choisi.
pub fn allowed(app: &AppHandle, tool: Tool, path: &Path) -> Option<PathBuf> {
    let path = std::fs::canonicalize(path).ok()?;
    let chosen = register(app).map(|file| read(&file)).unwrap_or_default();
    (permitted(&path, &tool.standard_locations(), &chosen) || tested(&path)).then_some(path)
}

/// Sélection par l'utilisateur dans la fenêtre du système, seule à donner un accord.
#[tauri::command]
pub async fn choose_external_program(
    tool: Tool,
    title: String,
    near: Option<PathBuf>,
    window: WebviewWindow,
) -> Result<Option<PathBuf>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let app = window.app_handle();
        let mut dialog = app.dialog().file().set_title(title).set_parent(&window);
        if let Some(folder) = near.as_deref().and_then(Path::parent).filter(|folder| folder.is_dir()) {
            dialog = dialog.set_directory(folder);
        }
        let Some(file) = dialog.blocking_pick_file() else {
            return Ok(None);
        };
        let mut path = file.into_path().map_err(|error| error.to_string())?;
        if matches!(tool, Tool::Graxpert) {
            path = crate::graxpert::inside_bundle(path);
        }
        if tool.matches(&path) {
            let real = std::fs::canonicalize(&path).map_err(|error| error.to_string())?;
            let file = register(app).map_err(|error| error.to_string())?;
            remember(&file, real).map_err(|error| error.to_string())?;
        }
        Ok(Some(path))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn program(dir: &Path, name: &str) -> PathBuf {
        std::fs::create_dir_all(dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, b"program").unwrap();
        std::fs::canonicalize(path).unwrap()
    }

    #[test]
    fn only_standard_or_natively_chosen_programs_may_start() {
        let temp = tempfile::tempdir().unwrap();
        let installed = program(&temp.path().join("bin"), "starnet2");
        let planted = program(&temp.path().join("downloads"), "starnet2");
        let standard = [temp.path().join("absent/starnet2"), installed.clone()];
        let file = temp.path().join("settings/trusted-executables.json");
        assert!(permitted(&installed, &standard, &read(&file)));
        assert!(!permitted(&planted, &standard, &read(&file)));
        remember(&file, planted.clone()).unwrap();
        assert!(permitted(&planted, &standard, &read(&file)));
    }

    #[test]
    fn a_choice_survives_an_update_and_earlier_agreements_remain() {
        let temp = tempfile::tempdir().unwrap();
        let earlier = program(&temp.path().join("earlier"), "rc-astro");
        let other = program(&temp.path().join("other"), "rc-astro");
        let file = temp.path().join("trusted-executables.json");
        let previous = Chosen::from([(earlier.clone(), "39efad8a".into())]);
        std::fs::write(&file, serde_json::to_vec(&previous).unwrap()).unwrap();
        remember(&file, other.clone()).unwrap();
        std::fs::write(&earlier, b"updated program").unwrap();
        assert!(permitted(&earlier, &[], &read(&file)));
        assert!(permitted(&other, &[], &read(&file)));
    }

    #[test]
    fn a_damaged_register_authorises_nothing() {
        let temp = tempfile::tempdir().unwrap();
        let path = program(temp.path(), "GraXpert");
        let file = temp.path().join("trusted-executables.json");
        std::fs::write(&file, b"{").unwrap();
        assert!(!permitted(&path, &[], &read(&file)));
    }
}
