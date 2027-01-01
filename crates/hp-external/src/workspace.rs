use std::{
    fs::{self, File},
    io,
    path::Path,
};

const PREFIX: &str = "hellophotons-external-";
const LOCK: &str = ".hp-exchange-v1";

pub(super) struct Directory {
    // Fermer le verrou avant le retrait du dossier sous Windows.
    _lock: File,
    temp: tempfile::TempDir,
}

impl Directory {
    pub fn new() -> io::Result<Self> {
        let temp = tempfile::Builder::new().prefix(PREFIX).tempdir()?;
        // Un autre lancement ne doit jamais voir le marqueur avant le verrou.
        let pending = tempfile::NamedTempFile::new_in(temp.path())?;
        pending.as_file().try_lock()?;
        let lock = pending.persist_noclobber(temp.path().join(LOCK))?;
        Ok(Self { _lock: lock, temp })
    }
    pub fn path(&self) -> &Path {
        self.temp.path()
    }
}

/// À appeler avant le lancement de Tauri et du laboratoire.
pub fn initialize() {
    #[cfg(unix)]
    super::process_tree::initialize();
    cleanup(&std::env::temp_dir());
}

fn ordinary(path: &Path, directory: bool) -> bool {
    let Ok(meta) = path.symlink_metadata() else {
        return false;
    };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return false;
        }
    }
    if directory { meta.is_dir() } else { meta.is_file() }
}

fn cleanup(root: &Path) {
    let Ok(items) = root.read_dir() else { return };
    for item in items.flatten() {
        let dir = item.path();
        if !item.file_name().to_string_lossy().starts_with(PREFIX) || !ordinary(&dir, true) {
            continue;
        }
        let marker = dir.join(LOCK);
        if !ordinary(&marker, false) {
            continue;
        }
        let Ok(lock) = File::options().write(true).open(&marker) else {
            continue;
        };
        if lock.try_lock().is_err() {
            continue;
        }
        // Ne pas effacer un fichier inconnu dans le répertoire temporaire partagé.
        let mut clean = true;
        for name in [
            "input.fits",
            "output.fits",
            "input.xisf",
            "output.xisf",
            "field.fits",
            "field.ini",
            "field.wcs",
            "field.log",
            "stdout.log",
            "stderr.log",
        ] {
            match fs::remove_file(dir.join(name)) {
                Ok(()) => {}
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(_) => clean = false,
            }
        }
        if clean {
            drop(lock);
            let _ = fs::remove_file(marker);
            let _ = fs::remove_dir(dir);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_abandoned_exchange_files_are_removed() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join(format!("{PREFIX}test"));
        fs::create_dir(&dir).unwrap();
        let lock = File::create_new(dir.join(LOCK)).unwrap();
        lock.try_lock().unwrap();
        fs::write(dir.join("input.fits"), [1]).unwrap();
        fs::write(dir.join("mine.fits"), [2]).unwrap();
        cleanup(root.path());
        assert!(dir.join("input.fits").exists());
        drop(lock);
        cleanup(root.path());
        assert!(!dir.join("input.fits").exists());
        assert!(dir.join("mine.fits").exists());
    }
}
