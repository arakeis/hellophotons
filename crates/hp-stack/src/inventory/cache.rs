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

struct Entry {
    modified: SystemTime,
    sample: String,
    frame: Frame,
    tile: Option<String>,
}

static ENTRIES: LazyLock<Mutex<HashMap<PathBuf, Arc<Entry>>>> = LazyLock::new(Default::default);

fn lookup(path: &Path) -> Option<Arc<Entry>> {
    ENTRIES.lock().ok()?.get(path).cloned()
}

fn matches(entry: &Entry, meta: &fs::Metadata) -> bool {
    meta.len() == entry.frame.bytes && meta.modified().ok() == Some(entry.modified)
}

// Ne pas garder le verrou pendant une lecture SMB.
fn current(entry: &Entry, source: &mut fs::File) -> Result<bool> {
    Ok(matches(entry, &source.metadata()?)
        && hp_io::sampled_sha256(source, entry.frame.bytes, DOMAIN, || false)? == entry.sample
        && matches(entry, &source.metadata()?))
}

pub(super) fn inspect(path: &Path, library: bool) -> Result<Frame> {
    let mut source = fs::File::open(path)?;
    if let Some(entry) = lookup(path) {
        if current(&entry, &mut source)? {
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
    if before.len() != bytes.len() as u64
        || before.len() != after.len()
        || before.modified().ok() != after.modified().ok()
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
    if let Ok(modified) = after.modified() {
        let sample = hp_io::sampled_sha256(&mut Cursor::new(&bytes), frame.bytes, DOMAIN, || false)?;
        let tile = if frame.kind == Kind::Result {
            None
        } else {
            live::tile_from_image(&frame, &image).ok()
        };
        let entry = Arc::new(Entry {
            modified,
            sample,
            frame: frame.clone(),
            tile,
        });
        if let Ok(mut entries) = ENTRIES.lock() {
            if entries.len() >= MAX_ENTRIES {
                entries.clear();
            }
            entries.insert(path.to_owned(), entry);
        }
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
