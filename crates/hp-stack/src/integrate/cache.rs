//! La maintenance ne visite que les fichiers du cache de ce volume. Un verrou
//! partagé protège aussi les mesures utilisées par plusieurs clés de projection.
use super::{Catalog, Result, UiMessage, atomic_write, digest, valid_hash};
use serde::Serialize;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const RETENTION: Duration = Duration::from_secs(30 * 86400);
const ECONOMIC: &str = "economic.v1";

fn linked(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return true;
        } // jonction ou autre point de réanalyse
    }
    meta.is_symlink()
}

fn regular(path: &Path) -> bool {
    path.symlink_metadata().is_ok_and(|m| m.is_file() && !linked(&m))
}

pub(super) fn directory(path: &Path) -> io::Result<PathBuf> {
    fs::create_dir_all(path)?;
    let meta = path.symlink_metadata()?;
    if !meta.is_dir() || linked(&meta) {
        return Err(io::Error::from(io::ErrorKind::InvalidInput));
    }
    Ok(path.to_owned())
}

fn gate(root: &Path) -> io::Result<File> {
    let path = root.join("maintenance.lock");
    if path.symlink_metadata().is_ok_and(|m| linked(&m) || !m.is_file()) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(path)
}

pub(super) fn access(folder: &Path, protect: Option<&str>) -> Result<File> {
    let root = directory(&folder.join(".hp-stack"))?;
    let lock = gate(&root)?;
    if let Some(key) = protect
        && lock.try_lock().is_ok()
    {
        // Ne jamais sacrifier la clé que le calcul s’apprête à reprendre.
        // La maintenance est facultative si un volume refuse de supprimer un fichier.
        let _ = sweep(&root, Some(key), None);
        lock.unlock()?;
    }
    lock.lock_shared()?;
    Ok(lock)
}

pub(super) fn retention(cache: &Path, economic: bool) -> Result<()> {
    let marker = cache.join(ECONOMIC);
    if economic {
        atomic_write(&marker, b"hp-stack", true)?;
    } else if regular(&marker) {
        fs::remove_file(marker)?;
    }
    Ok(())
}

#[derive(Default, Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CacheInfo {
    pub bytes: u64,
    pub token: String,
    pub released: u64,
}

fn stale(meta: &fs::Metadata, now: SystemTime) -> bool {
    meta.modified()
        .ok()
        .and_then(|t| now.duration_since(t).ok())
        .is_some_and(|age| age >= RETENTION)
}

fn scan(root: &Path, protect: Option<&str>, locks: &mut Vec<File>) -> io::Result<Vec<PathBuf>> {
    let now = SystemTime::now();
    let mut files = vec![];
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let dir = entry.path();
        let Some(name) = dir.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if name != "mesures" && !valid_hash(name) || protect == Some(name) {
            continue;
        }
        let meta = dir.symlink_metadata()?;
        if !meta.is_dir() || linked(&meta) {
            continue;
        }
        if name == "mesures" {
            // Les mesures peuvent servir à plusieurs calculs. Libération explicite uniquement.
            if protect.is_some() {
                continue;
            }
            for entry in fs::read_dir(&dir)? {
                let path = entry?.path();
                if path.extension().is_some_and(|s| s == "json")
                    && path.file_stem().and_then(|s| s.to_str()).is_some_and(valid_hash)
                    && regular(&path)
                    && path.metadata()?.len() <= 16 * 1024 * 1024
                    && serde_json::from_slice::<Catalog>(&fs::read(&path)?).is_ok()
                {
                    files.push(path);
                }
            }
            continue;
        }
        // Une ancienne version peut ne connaître que le verrou de sa clé.
        let lock = dir.join("calcul.lock");
        if !regular(&lock) {
            continue;
        }
        let lock = File::options().read(true).write(true).open(lock)?;
        if lock.try_lock().is_err() {
            continue;
        }
        let marker = dir.join(ECONOMIC);
        if protect.is_some()
            && !(regular(&marker)
                && marker.metadata()?.len() == 8
                && fs::read(&marker)? == b"hp-stack"
                && stale(&marker.metadata()?, now))
        {
            continue;
        }
        let start = files.len();
        for entry in fs::read_dir(&dir)? {
            let path = entry?.path();
            if path.extension().is_none_or(|s| s != "raw")
                || !regular(&path)
                || !path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .is_some_and(|s| s.parse::<usize>().is_ok_and(|i| i.to_string() == s))
            {
                continue;
            }
            let sha = path.with_extension("sha256");
            if !regular(&sha) || sha.metadata()?.len() != 64 || !fs::read_to_string(&sha).is_ok_and(|s| valid_hash(&s))
            {
                continue;
            }
            if protect.is_some() && (!stale(&path.metadata()?, now) || !stale(&sha.metadata()?, now)) {
                continue;
            }
            files.extend([path, sha]);
        }
        if files.len() > start {
            locks.push(lock);
        }
    }
    files.sort();
    Ok(files)
}

fn sweep(root: &Path, protect: Option<&str>, expected: Option<&str>) -> Result<CacheInfo> {
    let mut locks = vec![];
    let files = scan(root, protect, &mut locks)?;
    let mut info = CacheInfo::default();
    let mut stamp = Vec::new();
    for path in &files {
        let m = path.symlink_metadata()?;
        if !m.is_file() || linked(&m) {
            return Err(io::Error::from(io::ErrorKind::InvalidInput).into());
        }
        info.bytes += m.len();
        stamp.extend_from_slice(format!("{path:?} {} {:?}\n", m.len(), m.modified()?).as_bytes());
    }
    info.token = digest(&stamp);
    if expected.is_some_and(|token| token != info.token) {
        return Err(UiMessage::new(
            "error.stack.cache.changed",
            "Les fichiers de travail ont changé. Vérifie à nouveau le volume à libérer.",
        )
        .into());
    }
    if expected.is_some() || protect.is_some() {
        for path in files {
            if !regular(&path) || !regular_parent(&path) || !regular_parent(path.parent().unwrap()) {
                return Err(io::Error::from(io::ErrorKind::InvalidInput).into());
            }
            let size = path.metadata()?.len();
            fs::remove_file(&path)?;
            info.released += size;
        }
    }
    Ok(info)
}

fn regular_parent(path: &Path) -> bool {
    path.parent()
        .and_then(|dir| dir.symlink_metadata().ok())
        .is_some_and(|m| m.is_dir() && !linked(&m))
}

/// Sans jeton, mesurer seulement. Avec le jeton du bilan, revalider sous verrou.
pub fn stack_cache(folder: &Path, expected: Option<&str>) -> Result<CacheInfo> {
    if !folder.is_dir() {
        return Err(io::Error::from(io::ErrorKind::NotFound).into());
    }
    let root = folder.join(".hp-stack");
    if !root.try_exists()? {
        return Ok(CacheInfo::default());
    }
    let root = directory(&root)?;
    let lock = gate(&root)?;
    lock.try_lock()
        .map_err(|_| UiMessage::new("error.operation.busy", "Un calcul est déjà en cours."))?;
    sweep(&root, None, expected)
}
