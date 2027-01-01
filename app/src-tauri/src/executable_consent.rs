//! Un nom de fichier ne prouve pas qu'un programme a été choisi par l'utilisateur.
//! L'accord natif est lié au chemin réel et au contenu, hors du stockage WebView.
use crate::locks::RecoverMutex;
use hp_core::UiMessage;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::File,
    io::{Read, Write},
    path::PathBuf,
    sync::Mutex,
};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};

static PROMPT: Mutex<()> = Mutex::new(());

fn fingerprint(path: &std::path::Path) -> Result<String, UiMessage> {
    let mut input = File::open(path).map_err(UiMessage::unknown)?;
    let mut digest = Sha256::new();
    let mut buffer = [0; 65536];
    loop {
        let n = input.read(&mut buffer).map_err(UiMessage::unknown)?;
        if n == 0 {
            break;
        }
        digest.update(&buffer[..n]);
    }
    Ok(format!("{:x}", digest.finalize()))
}

pub async fn approve(app: AppHandle, path: PathBuf, english: bool) -> Result<PathBuf, UiMessage> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = PROMPT.acquire();
        let path = std::fs::canonicalize(path).map_err(UiMessage::unknown)?;
        let hash = fingerprint(&path)?;
        let root = app.path().app_local_data_dir().map_err(UiMessage::unknown)?;
        let file = root.join("trusted-executables.json");
        let mut trusted: BTreeMap<PathBuf, String> = std::fs::read(&file).ok()
            .and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        if trusted.get(&path) != Some(&hash) {
            let message = if english {
                format!("Allow this external program to run?\n\n{}\n\nOnly allow a program you installed. This confirmation will be requested again if its contents change.", path.display())
            } else {
                format!("Autoriser le lancement de ce programme externe ?\n\n{}\n\nAutorise uniquement un programme que tu as installé. Cette confirmation sera redemandée si son contenu change.", path.display())
            };
            if !app.dialog().message(message).title("HelloPhotons").buttons(MessageDialogButtons::YesNo).blocking_show() {
                return Err(UiMessage::unknown(if english { "External program not authorized." } else { "Programme externe non autorisé." }));
            }
            // Un remplacement pendant la confirmation ne bénéficie pas de l'accord.
            if fingerprint(&path)? != hash { return Err(UiMessage::unknown("Le programme a changé pendant la confirmation.")); }
            trusted.insert(path.clone(), hash);
            std::fs::create_dir_all(&root).map_err(UiMessage::unknown)?;
            let mut out = tempfile::NamedTempFile::new_in(&root).map_err(UiMessage::unknown)?;
            out.write_all(&serde_json::to_vec(&trusted).map_err(UiMessage::unknown)?).map_err(UiMessage::unknown)?;
            out.as_file().sync_all().map_err(UiMessage::unknown)?;
            out.persist(file).map_err(UiMessage::unknown)?;
        }
        Ok(path)
    }).await.map_err(UiMessage::unknown)?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replacing_an_executable_invalidates_its_content_approval() {
        let f = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(f.path(), b"previous program").unwrap();
        let previous = fingerprint(f.path()).unwrap();
        std::fs::write(f.path(), b"changed program").unwrap();
        assert_ne!(previous, fingerprint(f.path()).unwrap());
    }
}
