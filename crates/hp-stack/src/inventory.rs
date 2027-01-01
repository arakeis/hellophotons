use super::*;
use crate::ProgressData;
use crate::{ProgressEvent, Stage};
use chrono::{Duration, NaiveDateTime};
use std::collections::HashSet;
use std::io::Read;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Light,
    Dark,
    Flat,
    DarkFlat,
    Bias,
    Unknown,
    Result,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Frame {
    pub path: PathBuf,
    pub hash: String,
    pub bytes: u64,
    pub kind: Kind,
    pub master: bool,
    pub object: String,
    pub filter: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter_choice: Option<hp_analyze::filter::FilterChoice>,
    pub camera: String,
    pub date: String,
    pub night: String,
    pub exposure: f64,
    pub temp: Option<f64>,
    pub gain: Option<f64>,
    pub offset: Option<f64>,
    pub focal: Option<f64>,
    pub bin: [usize; 2],
    pub width: usize,
    pub height: usize,
    pub channels: usize,
    pub bayer: String,
    pub bits: i32,
    /// Blanc physique déclaré par les FITS flottants récents.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub white: Option<f32>,
    pub creator: String,
    pub library: bool,
    pub metrics: Option<Metrics>,
}

/// Contrôle de données enregistrées, sans exiger la présence des acquisitions.
pub fn valid_hash(hash: &str) -> bool {
    hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit())
}

impl Frame {
    pub fn valid_archive(&self) -> bool {
        valid_hash(&self.hash)
            && self.width > 0
            && self.height > 0
            && self.width.checked_mul(self.height).is_some()
            && matches!(self.channels, 1 | 3)
            && self.bin.iter().all(|n| *n > 0)
            && self.white.is_none_or(hp_core::scale::valid_white)
            && self.exposure.is_finite()
            && self.exposure >= 0.
            && [self.temp, self.gain, self.offset, self.focal]
                .iter()
                .flatten()
                .all(|n| n.is_finite())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Problem {
    pub path: PathBuf,
    pub reason: String,
    #[serde(rename = "reasonMessage", default, skip_serializing_if = "Option::is_none")]
    pub reason_message: Option<UiMessage>,
}

impl Problem {
    fn new(path: PathBuf, message: UiMessage) -> Self {
        Self {
            path,
            reason: message.to_string(),
            reason_message: Some(message),
        }
    }
}
#[derive(Default, Serialize, Deserialize)]
pub struct Inventory {
    pub frames: Vec<Frame>,
    pub issues: Vec<Problem>,
}

fn classify(kind: &str) -> (Kind, bool) {
    let v = kind.to_ascii_lowercase().replace([' ', '-', '_'], "");
    let master = v.contains("master");
    let k = if v.contains("darkflat") || v.contains("flatdark") {
        Kind::DarkFlat
    } else if v.contains("dark") {
        Kind::Dark
    } else if v.contains("bias") || v.contains("offset") {
        Kind::Bias
    } else if v.contains("flat") {
        Kind::Flat
    } else if v.contains("stack") || v.contains("integrat") || master {
        Kind::Result
    } else if v.contains("light") || v.contains("object") {
        Kind::Light
    } else {
        Kind::Unknown
    };
    (k, master)
}
impl Frame {
    pub fn name(&self) -> String {
        self.path.file_name().unwrap_or_default().to_string_lossy().into_owned()
    }
    pub fn scale(&self) -> f32 {
        match self.bits {
            8 => 255.,
            16 => 65535.,
            32 | 64 => 4294967295.,
            _ => self.white.unwrap_or(1.),
        }
    }
    /// Les données flottantes plus anciennes ne précisent pas toujours leur unité.
    pub(crate) fn white_for(&self, samples: &[f32]) -> f32 {
        if self.bits < 0 && self.white.is_none() {
            hp_core::scale::estimate_white(samples)
        } else {
            self.scale()
        }
    }
    pub fn load(&self) -> Result<Image> {
        let b = fs::read(&self.path).map_err(|e| {
            UiMessage::new(
                "error.stack.inventory.unreadablePath",
                format!("{} · {e}", self.path.display()),
            )
            .arg("path", self.path.to_string_lossy().as_ref())
            .detail(e)
        })?;
        if digest(&b) != self.hash {
            return Err(UiMessage::new(
                "error.stack.inventory.changed",
                format!("{} a changé. Relance l’inventaire.", self.name()),
            )
            .arg("frame", self.name())
            .into());
        }
        let f = hp_io::read_sensor_fits(&b)?;
        let raw = describe(self.path.clone(), &f);
        if (
            raw.width,
            raw.height,
            raw.channels,
            raw.bits,
            raw.white,
            raw.bin,
            &raw.bayer,
            &raw.camera,
            raw.gain,
            raw.offset,
            raw.exposure,
        ) != (
            self.width,
            self.height,
            self.channels,
            self.bits,
            self.white,
            self.bin,
            &self.bayer,
            &self.camera,
            self.gain,
            self.offset,
            self.exposure,
        ) {
            return Err(UiMessage::new(
                "error.stack.inventory.sensorMetadata",
                format!(
                    "{} · Métadonnées du capteur incohérentes. Relance l’inventaire.",
                    self.name()
                ),
            )
            .arg("frame", self.name())
            .into());
        }
        Ok(f.image)
    }
    /// Le nom de regroupement reste nécessaire. Une fiche ou un alias ne
    /// peut que restreindre les rapprochements, jamais les élargir.
    pub fn same_filter(&self, other: &Self) -> bool {
        use hp_analyze::filter::{Resolver, Status};
        let usable = |f: &Frame| {
            let choice = f.filter_choice.as_ref();
            if choice.is_some_and(|c| !c.valid_snapshot()) {
                return false;
            }
            if choice.is_some_and(|c| c.record.is_some()) {
                return true;
            }
            if let Some(snapshot) = choice.and_then(|c| c.snapshot.as_ref()) {
                return snapshot.status != Status::Ambiguous;
            }
            Resolver::builtins().resolve(Some(&f.filter)).status != Status::Ambiguous
        };
        if !self.filter.eq_ignore_ascii_case(&other.filter) || !usable(self) || !usable(other) {
            return false;
        }
        let a = self.filter_choice.as_ref();
        let b = other.filter_choice.as_ref();
        match (a.and_then(|c| c.record.as_ref()), b.and_then(|c| c.record.as_ref())) {
            (Some(x), Some(y)) => {
                x == y
                    && a.and_then(|c| c.snapshot.as_ref()?.definition.as_ref())
                        == b.and_then(|c| c.snapshot.as_ref()?.definition.as_ref())
            }
            (None, None) => {
                let left = a.map_or(self.filter.as_str(), |c| c.raw.as_str());
                let right = b.map_or(other.filter.as_str(), |c| c.raw.as_str());
                left.eq_ignore_ascii_case(right)
                    && a.filter(|c| c.confirmed).map(|c| (&c.name, c.kind))
                        == b.filter(|c| c.confirmed).map(|c| (&c.name, c.kind))
            }
            _ => false,
        }
    }

    pub fn compatible(&self, other: &Self) -> bool {
        (self.gain.is_none() || other.gain.is_none() || self.gain == other.gain) && self.compatible_except_gain(other)
    }

    pub(crate) fn compatible_except_gain(&self, other: &Self) -> bool {
        self.width == other.width
            && self.height == other.height
            && self.channels == other.channels
            && self.bin == other.bin
            && self.bayer == other.bayer
            && (self.camera.is_empty() || other.camera.is_empty() || self.camera.eq_ignore_ascii_case(&other.camera))
            && (self.offset.is_none() || other.offset.is_none() || self.offset == other.offset)
    }
}
fn describe(path: PathBuf, file: &hp_io::ImageFile) -> Frame {
    let key = |k: &str| {
        file.header
            .iter()
            .find(|(n, _)| n == k)
            .map(|(_, s)| s.trim().to_owned())
            .unwrap_or_default()
    };
    let first = |ks: &[&str]| ks.iter().map(|k| key(k)).find(|x| !x.is_empty()).unwrap_or_default();
    let num = |k: &str| key(k).parse::<f64>().ok().filter(|x| x.is_finite());
    let (mut kind, mut master) = classify(&first(&["IMAGETYP", "FRAME", "OBSTYPE"]));
    let combined = num("NCOMBINE").or(num("STACKCNT")).unwrap_or(0.) > 1.;
    if key("HPSTACK") == "T" {
        kind = Kind::Result
    } else if !master && combined {
        // Certains logiciels gardent le type des images et comptent les poses réunies.
        if matches!(kind, Kind::Dark | Kind::Flat | Kind::DarkFlat | Kind::Bias) {
            master = true
        } else {
            kind = Kind::Result
        }
    }
    let date = key("DATE-OBS");
    let night = date
        .get(..19)
        .and_then(|d| NaiveDateTime::parse_from_str(&d.replace(' ', "T"), "%Y-%m-%dT%H:%M:%S").ok())
        .map(|dt| {
            (dt - Duration::hours(if kind == Kind::Light { 12 } else { 0 }))
                .date()
                .to_string()
        })
        .unwrap_or_else(|| date.chars().take(10).collect());
    let bayer = match hp_analyze::bayer_pattern(
        file.image.channels(),
        file.image.height(),
        &file.header,
        &file.properties,
    ) {
        Ok(Some(pattern)) => String::from_utf8_lossy(&pattern).into_owned(),
        Ok(None) => String::new(),
        // Conserver les motifs non pris en charge pour les signaler dans le récapitulatif.
        Err(_) => {
            let value = first(&["BAYERPAT", "COLORTYP"]).to_ascii_uppercase().replace(' ', "");
            match value.as_str() {
                "" => "ColorFilterArray:pattern".into(),
                "RGGB" | "BGGR" | "GBRG" | "GRBG" => format!("{value} (CFA / XBAYROFF / YBAYROFF)"),
                _ => value,
            }
        }
    };
    let object = first(&["OBJECT", "OBJNAME"]);
    Frame {
        path,
        hash: String::new(),
        bytes: 0,
        kind,
        master,
        object,
        filter: key("FILTER"),
        filter_choice: None,
        camera: key("INSTRUME"),
        date,
        night,
        exposure: num("EXPTIME").or(num("EXPOSURE")).unwrap_or(0.),
        temp: num("CCD-TEMP"),
        gain: num("GAIN"),
        offset: num("OFFSET"),
        focal: num("FOCALLEN"),
        bin: [
            num("XBINNING").unwrap_or(1.) as usize,
            num("YBINNING").unwrap_or(1.) as usize,
        ],
        width: file.image.width(),
        height: file.image.height(),
        channels: file.image.channels(),
        bayer,
        bits: num("BITPIX").unwrap_or(-32.) as i32,
        white: num("HPWHITE")
            .map(|v| v as f32)
            .filter(|&v| hp_core::scale::valid_white(v)),
        creator: first(&["CREATOR", "SWCREATE", "PROGRAM"]),
        library: false,
        metrics: None,
    }
}
pub fn inspect(path: &Path, library: bool) -> Result<Frame> {
    inspect_bytes(path, &fs::read(path)?, library)
}

/// Mesurer une acquisition déjà ouverte par l'appelant. Le chemin sert uniquement à l'inventaire.
pub fn inspect_bytes(path: &Path, b: &[u8], library: bool) -> Result<Frame> {
    let image = hp_io::read_sensor_fits(b)?;
    let mut f = describe(path.to_owned(), &image);
    f.hash = digest(b);
    f.bytes = b.len() as u64;
    f.library = library;
    if f.kind != Kind::Result {
        f.metrics = Some(measure::analyse(&image.image, &f, f.kind == Kind::Light || f.kind == Kind::Unknown).0);
    }
    Ok(f)
}
fn visit(
    path: &Path,
    library: bool,
    files: &mut Vec<(PathBuf, bool)>,
    seen: &mut HashSet<PathBuf>,
    issues: &mut Vec<Problem>,
) -> Result<()> {
    // Le chemin réel évite les doublons. L'inventaire garde celui du dossier choisi.
    if !seen.insert(path.canonicalize().map_err(plain)?) {
        return Ok(());
    }
    if path.is_dir() {
        for entry in path.read_dir().map_err(plain)? {
            let entry = entry?;
            if entry.file_name().to_string_lossy().starts_with('.') || entry.file_type()?.is_symlink() {
                continue;
            }
            if let Err(e) = visit(&entry.path(), library, files, seen, issues) {
                issues.push(Problem::new(entry.path(), UiMessage::unknown(e)));
            }
        }
    } else if path.is_file() && hp_io::Format::from_path(path).is_some() {
        files.push((path.to_owned(), library))
    }
    Ok(())
}
pub fn scan(paths: &[PathBuf], library: &[PathBuf], progress: &Progress) -> Result<Inventory> {
    let mut output = Inventory::default();
    let mut seen = HashSet::new();
    let mut files = vec![];
    for (input, lib) in [(paths, false), (library, true)] {
        for path_ref in input {
            let path = path_ref.to_string_lossy();
            progress(ProgressEvent::new(
                Stage::Folders,
                0,
                0,
                path.to_string(),
                ProgressData::Folder { path: &path },
            ))?;
            if let Err(e) = visit(path_ref, lib, &mut files, &mut seen, &mut output.issues) {
                output.issues.push(Problem::new(path_ref.clone(), ui_error(e.as_ref())));
            }
        }
    }
    files.sort_by_key(|(p, lib)| (*lib, p.clone()));
    let mut hashes = HashSet::new();
    // Compte par type, après le message. La bibliothèque n'y figure que si elle est lue seule.
    let tally = |frames: &[Frame]| {
        [
            Kind::Light,
            Kind::Dark,
            Kind::Flat,
            Kind::DarkFlat,
            Kind::Bias,
            Kind::Unknown,
            Kind::Result,
        ]
        .map(|k| {
            frames
                .iter()
                .filter(|f| f.kind == k && (!f.library || paths.is_empty()))
                .count()
        })
    };
    for (i, (path, lib)) in files.iter().enumerate() {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        progress(ProgressEvent::inventory(
            i,
            files.len(),
            Some(&name),
            tally(&output.frames),
        ))?;
        if hp_io::Format::from_path(path) != Some(hp_io::Format::Fits) {
            if !lib {
                let mut buffer = vec![0; 65536];
                let len = fs::File::open(path)
                    .and_then(|mut f| f.read(&mut buffer))
                    .unwrap_or_default();
                let data = String::from_utf8_lossy(&buffer[..len]);
                let author = ["PixInsight", "HelloPhotons", "Siril"].into_iter().find(|s| {
                    data.split("Creation:Application")
                        .nth(1)
                        .is_some_and(|v| v.chars().take(220).collect::<String>().contains(s))
                });
                let message = match author {
                    Some(author) => {
                        UiMessage::new("stack.inventory.nonFits", format!("Hors inventaire FITS · {author}"))
                            .arg("author", author)
                    }
                    None => UiMessage::new("stack.inventory.nonFitsUnknown", "Hors inventaire FITS · à identifier"),
                };
                output.issues.push(Problem::new(path.clone(), message));
            }
            continue;
        }
        match inspect(path, *lib) {
            Ok(f) if *lib && matches!(f.kind, Kind::Light | Kind::Result | Kind::Unknown) => continue,
            Ok(f) if hashes.insert(f.hash.clone()) => output.frames.push(f),
            Ok(_) => output.issues.push(Problem::new(
                path.clone(),
                UiMessage::new("stack.inventory.duplicate", "Doublon identique"),
            )),
            Err(e) => output.issues.push(Problem::new(path.clone(), ui_error(e.as_ref()))),
        }
    }
    progress(ProgressEvent::inventory(
        files.len(),
        files.len(),
        None,
        tally(&output.frames),
    ))?;
    Ok(output)
}
