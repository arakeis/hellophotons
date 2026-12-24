//! Petit cache de réponses Gaia par requête céleste, indépendant des images et des projets.
//! Une panne du cache ne doit jamais empêcher l'étalonnage en ligne.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, FileTimes},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::Mutex,
    time::SystemTime,
};

const LIMIT: u64 = 128 * 1024 * 1024;
// TOP 10000 : une réponse normale tient largement dans cette limite.
const ENTRY_LIMIT: u64 = 4 * 1024 * 1024;
static ACCESS: Mutex<()> = Mutex::new(());

#[derive(Serialize, Deserialize)]
struct Entry {
    query: String,
    csv: String,
    digest: String,
}

pub(super) struct Cache {
    root: PathBuf,
    limit: u64,
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

impl Cache {
    pub(super) fn new(root: &Path) -> Self {
        Self {
            root: root.into(),
            limit: LIMIT,
        }
    }

    fn path(&self, query: &str) -> PathBuf {
        self.root.join(format!("{}.json", digest(query.as_bytes())))
    }

    // Deux instances éventuelles partagent le plafond et les écritures temporaires.
    // Si le cache est occupé, continuer en ligne au lieu de bloquer l'annulation.
    fn lock_directory(&self) -> std::io::Result<File> {
        fs::create_dir_all(&self.root)?;
        let file = File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(self.root.join(".lock"))?;
        file.try_lock().map_err(std::io::Error::other)?;
        Ok(file)
    }

    /// La date de modification sert de date de dernière utilisation (LRU persistant).
    pub(super) fn load(&self, query: &str) -> Option<String> {
        let _guard = ACCESS.lock().ok()?;
        let _directory = self.lock_directory().ok()?;
        self.trim(self.limit).ok()?;
        let path = self.path(query);
        let read = || -> Option<Entry> {
            let file = File::open(&path).ok()?;
            if file.metadata().ok()?.len() > ENTRY_LIMIT {
                return None;
            }
            let mut bytes = Vec::new();
            file.take(ENTRY_LIMIT + 1).read_to_end(&mut bytes).ok()?;
            if bytes.len() as u64 > ENTRY_LIMIT {
                return None;
            }
            let entry: Entry = serde_json::from_slice(&bytes).ok()?;
            (entry.query == query && entry.digest == digest(entry.csv.as_bytes())).then_some(entry)
        };
        let Some(entry) = read() else {
            let _ = fs::remove_file(path);
            return None;
        };
        if let Ok(file) = File::options().write(true).open(path) {
            let _ = file.set_times(FileTimes::new().set_modified(SystemTime::now()));
        }
        Some(entry.csv)
    }

    pub(super) fn store(&self, query: &str, csv: &str) {
        let _ = self.write(query, csv);
    }

    fn write(&self, query: &str, csv: &str) -> std::io::Result<()> {
        let _guard = ACCESS.lock().map_err(|_| std::io::Error::other("cache verrouillé"))?;
        // Ne pas mémoriser les réponses vides, ni les réponses anormalement volumineuses.
        if csv.len() as u64 > ENTRY_LIMIT || csv.lines().skip(1).all(|line| line.trim().is_empty()) {
            return Ok(());
        }
        let bytes = serde_json::to_vec(&Entry {
            query: query.into(),
            csv: csv.into(),
            digest: digest(csv.as_bytes()),
        })?;
        let size = bytes.len() as u64;
        if size > ENTRY_LIMIT || size > self.limit {
            return Ok(());
        }
        let _directory = self.lock_directory()?;
        let path = self.path(query);
        // Réserver aussi la place de l'écriture temporaire avant la publication atomique.
        self.trim(self.limit - size)?;
        let mut file = tempfile::Builder::new()
            .prefix(".gaia-")
            .suffix(".tmp")
            .tempfile_in(&self.root)?;
        file.write_all(&bytes)?;
        file.as_file().sync_all()?;
        file.persist(path).map_err(|e| e.error)?;
        Ok(())
    }

    fn trim(&self, budget: u64) -> std::io::Result<()> {
        let entries = match fs::read_dir(&self.root) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error),
        };
        let mut files = Vec::new();
        let mut total = 0_u64;
        for entry in entries {
            let entry = entry?;
            let name = entry.file_name();
            let name = name.to_string_lossy();
            let is_cache_file = name
                .strip_suffix(".json")
                .is_some_and(|stem| stem.len() == 64 && stem.bytes().all(|c| c.is_ascii_hexdigit()));
            // Nettoyer aussi les temporaires laissés par un arrêt brutal.
            let is_temporary = name.starts_with(".gaia-") && name.ends_with(".tmp");
            if !is_cache_file && !is_temporary {
                continue;
            }
            let metadata = entry.path().symlink_metadata()?;
            if !metadata.is_file() {
                continue;
            }
            if is_temporary {
                fs::remove_file(entry.path())?;
                continue;
            }
            total = total.saturating_add(metadata.len());
            files.push((
                metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                entry.path(),
                metadata.len(),
            ));
        }
        files.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
        for (_, path, size) in files {
            if total <= budget {
                break;
            }
            fs::remove_file(path)?;
            total = total.saturating_sub(size);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CSV: &str = "source_id,ra,dec\n42,1,2\n";

    #[test]
    fn persists_and_separates_fields_and_catalogue_modes() {
        let dir = tempfile::tempdir().unwrap();
        Cache::new(dir.path()).store("field A broadband", CSV);
        let reopened = Cache::new(dir.path());
        assert_eq!(reopened.load("field A broadband").as_deref(), Some(CSV));
        assert!(reopened.load("field B broadband").is_none());
        assert!(reopened.load("field A spectral").is_none());
    }

    #[test]
    fn evicts_least_recently_used_and_respects_budget_including_temporary_write() {
        let dir = tempfile::tempdir().unwrap();
        let mut cache = Cache::new(dir.path());
        cache.store("A", CSV);
        let size = fs::metadata(cache.path("A")).unwrap().len();
        cache.limit = size * 2;
        cache.store("B", CSV);
        File::options()
            .write(true)
            .open(cache.path("A"))
            .unwrap()
            .set_times(FileTimes::new().set_modified(SystemTime::UNIX_EPOCH))
            .unwrap();
        // Lire A le remet devant B sans dépendre de la précision de l'horloge du disque.
        cache.load("A").unwrap();
        File::options()
            .write(true)
            .open(cache.path("B"))
            .unwrap()
            .set_times(FileTimes::new().set_modified(SystemTime::UNIX_EPOCH))
            .unwrap();
        cache.store("C", CSV);
        assert!(cache.path("A").exists());
        assert!(!cache.path("B").exists());
        assert!(cache.path("C").exists());
        let total: u64 = fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().metadata().unwrap().len())
            .sum();
        assert!(total <= cache.limit);
    }

    #[test]
    fn corrupt_truncated_or_mismatched_entries_are_misses() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path());
        cache.store("A", CSV);
        let path = cache.path("A");
        let valid = fs::read(&path).unwrap();
        for bytes in [
            b"{incomplete".to_vec(),
            valid.iter().copied().take(valid.len() / 2).collect(),
        ] {
            fs::write(&path, bytes).unwrap();
            assert!(cache.load("A").is_none());
            assert!(!path.exists());
        }
        let mut entry: Entry = serde_json::from_slice(&valid).unwrap();
        entry.csv.push_str("43,3,4\n");
        fs::write(&path, serde_json::to_vec(&entry).unwrap()).unwrap();
        assert!(cache.load("A").is_none());
        entry.csv = CSV.into();
        entry.query = "B".into();
        fs::write(&path, serde_json::to_vec(&entry).unwrap()).unwrap();
        assert!(cache.load("A").is_none());
    }

    #[test]
    fn unavailable_empty_and_oversized_cache_do_not_block() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("file");
        fs::write(&file, "unrelated").unwrap();
        let cache = Cache::new(&file);
        cache.store("A", CSV);
        assert!(cache.load("A").is_none());
        assert_eq!(fs::read_to_string(file).unwrap(), "unrelated");
        let cache = Cache {
            root: dir.path().join("cache"),
            limit: 1,
        };
        cache.store("A", CSV);
        assert!(!cache.root.exists());
        let cache = Cache::new(&cache.root);
        cache.store("A", "source_id,ra,dec\n");
        assert!(!cache.root.exists());
        cache.store("A", &"x".repeat(ENTRY_LIMIT as usize + 1));
        assert!(!cache.root.exists());
    }

    #[test]
    fn cleans_crash_leftovers_and_oversized_cache_without_touching_other_files() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path());
        let temporary = dir.path().join(".gaia-crash.tmp");
        fs::write(&temporary, "unfinished").unwrap();
        fs::write(dir.path().join("keep.txt"), "keep").unwrap();
        let oversized = cache.path("A");
        File::create(&oversized).unwrap().set_len(LIMIT + 1).unwrap();
        assert!(cache.load("B").is_none());
        assert!(!temporary.exists());
        assert!(!oversized.exists());
        assert!(dir.path().join("keep.txt").exists());
    }

    #[test]
    fn another_instance_holding_the_cache_is_not_interrupted() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path());
        cache.store("A", CSV);
        let lock = cache.lock_directory().unwrap();
        let temporary = dir.path().join(".gaia-active.tmp");
        fs::write(&temporary, "active writer").unwrap();
        let other = Cache::new(dir.path());
        assert!(other.load("A").is_none());
        other.store("B", CSV);
        assert!(temporary.exists());
        assert!(!other.path("B").exists());
        drop(lock);
        assert_eq!(other.load("A").as_deref(), Some(CSV));
        assert!(!temporary.exists());
    }
}
