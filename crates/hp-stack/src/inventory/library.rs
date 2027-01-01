//! L’index est une aide à la lecture. Chaque import repart de la liste des
//! fichiers présents et de toutes les prises du projet, jamais d'un choix passé.
use super::*;
use cache::{Entry, Stamp};
use std::collections::BTreeMap;
use std::io::{Read, Write};

const VERSION: u32 = 1;
const MAX_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Default, Serialize, Deserialize)]
pub(super) struct Index {
    version: u32,
    entries: BTreeMap<PathBuf, Entry>,
    checksum: String,
}

impl Index {
    pub fn load(path: Option<&Path>) -> Self {
        path.and_then(Self::read).unwrap_or_default()
    }

    fn read(path: &Path) -> Option<Self> {
        let file = fs::File::open(path).ok()?;
        if file.metadata().ok()?.len() > MAX_BYTES {
            return None;
        }
        let mut bytes = vec![];
        file.take(MAX_BYTES).read_to_end(&mut bytes).ok()?;
        let index: Self = serde_json::from_slice(&bytes).ok()?;
        if index.version != VERSION || signature(&index.entries).ok()? != index.checksum {
            return None;
        }
        Some(index)
    }

    /// Ne publier qu’un inventaire terminé. Une panne de cache ne doit jamais
    /// rendre indisponible une acquisition, ni écrire sur le volume des images.
    pub fn save(mut self, path: &Path, files: &[(PathBuf, bool)]) -> Result<()> {
        let present: HashSet<_> = files.iter().filter(|(_, lib)| *lib).map(|(p, _)| p).collect();
        self.entries.retain(|p, _| present.contains(p));
        let checksum = signature(&self.entries)?;
        if self.checksum == checksum {
            return Ok(());
        }
        self.version = VERSION;
        self.checksum = checksum;
        let bytes = serde_json::to_vec(&self)?;
        if bytes.len() as u64 > MAX_BYTES {
            return Ok(());
        }
        let parent = path.parent().ok_or("index sans dossier")?;
        fs::create_dir_all(parent)?;
        let mut temp = tempfile::NamedTempFile::new_in(parent)?;
        temp.write_all(&bytes)?;
        temp.persist(path)?;
        Ok(())
    }

    pub fn measure(&mut self, path: &Path) -> Result<Frame> {
        let indexed = self
            .entries
            .get(path)
            .filter(|entry| entry.frame.path == path && entry.frame.valid_archive() && valid_hash(&entry.sample));
        let frame = cache::inspect(path, true, indexed)?;
        if let Some(entry) = cache::lookup(path)
            && entry.frame.hash == frame.hash
            && matches!(frame.kind, Kind::Dark | Kind::Bias | Kind::Flat | Kind::DarkFlat)
        {
            self.entries.insert(path.to_owned(), (*entry).clone());
        }
        Ok(frame)
    }

    /// Un en-tête ne suffit jamais à valider une image pour le calcul.
    /// En revanche, il suffit pour éviter de transférer une image incompatible.
    pub fn header(&mut self, path: &Path) -> Result<Frame> {
        if let Some(entry) = self.entries.get(path)
            && entry.frame.path == path
            && cache::matches(entry, &path.metadata()?)
        {
            return Ok(entry.frame.clone());
        }
        self.entries.remove(path);
        let mut file = fs::File::open(path)?;
        let before = file.metadata()?;
        let info = hp_io::read_fits_header(&mut file, before.len())?;
        let after = file.metadata()?;
        let stamp = Stamp::read(&after);
        if before.len() != after.len() || Stamp::read(&before) != stamp {
            return Err(
                UiMessage::new("error.stack.inventory.changed", "Fichier modifié pendant la lecture.")
                    .arg("frame", path.file_name().unwrap_or_default().to_string_lossy().as_ref())
                    .into(),
            );
        }
        let mut f = describe_header(
            path.to_owned(),
            &info.keywords,
            &[],
            info.width,
            info.height,
            info.channels,
        );
        f.bytes = before.len();
        f.library = true;
        if let Some(stamp) = stamp {
            self.entries.insert(
                path.to_owned(),
                Entry {
                    stamp,
                    frame: f.clone(),
                    sample: String::new(),
                    tile: None,
                },
            );
        }
        Ok(f)
    }
}

pub(super) enum Decision {
    Measure,
    Skip,
    CheckFlats,
}

fn duration_possible(a: &Frame, b: &Frame) -> bool {
    a.exposure <= 0. || b.exposure <= 0. || calibration::same_exposure(a.exposure, b.exposure)
}

pub(super) fn screen(f: &Frame, project: &[Frame]) -> Decision {
    use Decision::*;
    if matches!(f.kind, Kind::Light | Kind::Unknown | Kind::Result) {
        return Skip;
    }
    let lights = project
        .iter()
        .filter(|l| !l.library && !l.master && matches!(l.kind, Kind::Light | Kind::Unknown));
    // Un import de la bibliothèque seule ou sans brute identifiable reste exhaustif.
    if lights.clone().next().is_none() {
        return Measure;
    }
    let mut through_flat = false;
    for light in lights {
        // Un dark peut être utilisé à la durée du flat. La caméra ou l’offset
        // du flat peuvent manquer, mais ses dimensions et sa matrice doivent coïncider.
        if matches!(f.kind, Kind::Dark | Kind::DarkFlat) && light.same_sensor_layout(f) {
            through_flat = true;
        }
        let possible = match f.kind {
            // Le gain peut faire l’objet d’une dérogation explicite.
            Kind::Dark => light.compatible_except_gain(f) && duration_possible(f, light),
            Kind::DarkFlat => false,
            Kind::Flat | Kind::Bias => light.compatible(f),
            _ => false,
        };
        if possible {
            return Measure;
        }
    }
    if through_flat { CheckFlats } else { Skip }
}

pub(super) fn matches_flat(dark: &Frame, flat: &Frame) -> bool {
    !flat.master
        && matches!(flat.kind, Kind::Flat | Kind::Unknown)
        && flat.compatible(dark)
        && duration_possible(flat, dark)
}
