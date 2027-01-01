//! Les mesures imposent la lecture des pixels une première fois. Ensuite,
//! vérifier le fichier comme un SER, sans refaire les mesures sur le réseau.
//! Aucun pixel de calcul ni choix de l’utilisateur n’est conservé dans ce cache.
use super::*;
use std::collections::HashMap;
use std::io::{Cursor, Read, Seek};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::SystemTime;

const MAX_ENTRIES: usize = 2048;
const DOMAIN: &[u8] = b"stack-sampled-3pct-v1";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub(super) struct Stamp {
    modified: SystemTime,
    bytes: u64,
    #[cfg(unix)]
    identity: (u64, i64, i64),
}

impl Stamp {
    pub(super) fn read(meta: &fs::Metadata) -> Option<Self> {
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt;
        Some(Self {
            modified: meta.modified().ok()?,
            bytes: meta.len(),
            #[cfg(unix)]
            identity: (meta.ino(), meta.ctime(), meta.ctime_nsec()),
        })
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Entry {
    pub stamp: Stamp,
    pub sample: String,
    pub frame: Frame,
    pub tile: Option<String>,
}

static ENTRIES: LazyLock<Mutex<HashMap<PathBuf, Arc<Entry>>>> = LazyLock::new(Default::default);

pub(super) fn lookup(path: &Path) -> Option<Arc<Entry>> {
    ENTRIES.lock().ok()?.get(path).cloned()
}

#[cfg(test)]
pub(super) fn forget(path: &Path) {
    ENTRIES.lock().unwrap().remove(path);
}

fn remember(path: &Path, entry: Arc<Entry>) {
    if let Ok(mut entries) = ENTRIES.lock() {
        if entries.len() >= MAX_ENTRIES {
            entries.clear();
        }
        entries.insert(path.to_owned(), entry);
    }
}

pub(super) fn matches(entry: &Entry, meta: &fs::Metadata) -> bool {
    meta.len() == entry.frame.bytes && Stamp::read(meta).as_ref() == Some(&entry.stamp)
}

// Ne pas garder le verrou pendant une lecture SMB.
fn current(entry: &Entry, source: &mut fs::File) -> Result<bool> {
    Ok(matches(entry, &source.metadata()?)
        && hp_io::sampled_sha256(source, entry.frame.bytes, DOMAIN, || false)? == entry.sample
        && matches(entry, &source.metadata()?))
}

pub(super) fn inspect(path: &Path, library: bool, indexed: Option<&Entry>) -> Result<Frame> {
    let mut source = fs::File::open(path)?;
    let restored = indexed.filter(|entry| !entry.sample.is_empty());
    if let Some(entry) = lookup(path).or_else(|| restored.cloned().map(Arc::new)) {
        if current(&entry, &mut source)? {
            if restored.is_some() {
                remember(path, entry.clone());
            }
            return Ok(Frame {
                library,
                ..entry.frame.clone()
            });
        }
        source.rewind()?;
    }
    let before = source.metadata()?;
    let mut bytes = Vec::new();
    source.read_to_end(&mut bytes)?;
    let after = source.metadata()?;
    if before.len() != bytes.len() as u64 || before.len() != after.len() || Stamp::read(&before) != Stamp::read(&after)
    {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        return Err(UiMessage::new(
            "error.stack.inventory.changed",
            format!("{name} a changé. Relance l’inventaire."),
        )
        .arg("frame", name.as_ref())
        .into());
    }
    let (frame, image) = measured(path, &bytes, library)?;
    if let Some(stamp) = Stamp::read(&after) {
        let sample = hp_io::sampled_sha256(&mut Cursor::new(&bytes), frame.bytes, DOMAIN, || false)?;
        let tile = if frame.kind == Kind::Result {
            None
        } else {
            live::tile_from_image(&frame, &image).ok()
        };
        let entry = Arc::new(Entry {
            stamp,
            sample,
            frame: frame.clone(),
            tile,
        });
        remember(path, entry);
    }
    Ok(frame)
}

pub(crate) fn tile(frame: &Frame) -> Option<String> {
    let entry = lookup(&frame.path)?;
    if entry.frame.hash != frame.hash
        || entry.frame.kind != frame.kind
        || !matches(&entry, &frame.path.metadata().ok()?)
    {
        return None;
    }
    entry.tile.clone()
}

/// Un projet antérieur, un fichier déplacé ou retouché restent vérifiables
/// grâce à l’empreinte complète calculée en mémoire lors de la mesure initiale.
pub(crate) fn unchanged(frame: &Frame) -> Result<bool> {
    if let Some(entry) = lookup(&frame.path)
        && entry.frame.hash == frame.hash
        && current(&entry, &mut fs::File::open(&frame.path)?)?
    {
        return Ok(true);
    }
    Ok(file_hash(&frame.path)? == frame.hash)
}
