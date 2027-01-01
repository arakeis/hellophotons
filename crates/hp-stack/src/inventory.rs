pub(crate) mod cache;
mod library;
#[cfg(test)]
mod library_tests;
use super::*;
use crate::ProgressData;
use crate::{ProgressEvent, Stage};
use chrono::{Duration, NaiveDateTime};
use std::collections::HashSet;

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
    /// Corrections explicitement attestées par l’historique de cette pose.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub applied: Vec<Kind>,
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
    /// Blanc physique déclaré par HPWHITE ou les bornes XISF.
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
        if let Some(white) = self.white
            && hp_io::Format::from_path(&self.path) == Some(hp_io::Format::Xisf)
        {
            return white;
        }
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
        let f = read_acquisition(&self.path, &b)?;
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
            &raw.applied,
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
            &self.applied,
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
                // Comme dans sameOptics, une déclaration du projet peut compléter
                // un filtre absent pour un master flat, sans effacer un nom connu.
                fn source(f: &Frame, master: bool) -> &str {
                    match &f.filter_choice {
                        Some(c) if !(master && c.raw.is_empty() && !c.confirmed) => &c.raw,
                        _ => &f.filter,
                    }
                }
                let master = self.kind == Kind::Flat && self.master || other.kind == Kind::Flat && other.master;
                source(self, master).eq_ignore_ascii_case(source(other, master))
                    && a.filter(|c| c.confirmed).map(|c| (&c.name, c.kind))
                        == b.filter(|c| c.confirmed).map(|c| (&c.name, c.kind))
            }
            _ => false,
        }
    }

    pub fn compatible(&self, other: &Self) -> bool {
        (self.gain.is_none() || other.gain.is_none() || self.gain == other.gain) && self.compatible_except_gain(other)
    }

    fn same_sensor_layout(&self, other: &Self) -> bool {
        self.width == other.width
            && self.height == other.height
            && self.channels == other.channels
            && self.bin == other.bin
            && self.bayer == other.bayer
    }

    pub(crate) fn compatible_except_gain(&self, other: &Self) -> bool {
        self.same_sensor_layout(other)
            && (self.camera.is_empty() || other.camera.is_empty() || self.camera.eq_ignore_ascii_case(&other.camera))
            && (self.offset.is_none() || other.offset.is_none() || self.offset == other.offset)
    }
}
/// Même décodage à l’inventaire, pour les aperçus, pendant le calcul et à la
/// reprise des informations de pointage dans le FITS final.
pub(crate) fn read_acquisition(path: &Path, bytes: &[u8]) -> Result<hp_io::ImageFile> {
    if hp_io::Format::from_path(path) != Some(hp_io::Format::Xisf) {
        return Ok(hp_io::read_sensor_fits(bytes)?);
    }
    let mut file = hp_io::read_sensor_xisf(bytes).map_err(UiMessage::from)?;
    // PixInsight conserve souvent les cartes du FITS d’origine. Les propriétés
    // de l’image complètent les champs absents, dans les unités du moteur.
    let info = hp_analyze::HeaderInfo::read(&file.header, &file.properties);
    let prop = |id: &str| {
        file.properties
            .iter()
            .find(|(k, _)| k == id)
            .map(|(_, v)| v.trim().to_owned())
            .filter(|v| !v.is_empty())
    };
    for (key, value) in [
        ("OBJECT", info.object),
        ("INSTRUME", info.camera),
        ("TELESCOP", info.telescope),
        ("DATE-OBS", info.date_obs),
        ("FILTER", info.filter),
        ("EXPTIME", info.exposure_s.map(|v| v.to_string())),
        ("FOCALLEN", info.focal_mm.map(|v| v.to_string())),
        ("XPIXSZ", info.pixel_um.map(|v| v.to_string())),
        ("RA", prop("Observation:Center:RA")),
        ("DEC", prop("Observation:Center:Dec")),
        ("XBINNING", prop("Instrument:Camera:XBinning")),
        ("YBINNING", prop("Instrument:Camera:YBinning")),
        ("GAIN", prop("Instrument:Camera:Gain")),
        ("OFFSET", prop("Instrument:Camera:Offset")),
        ("CCD-TEMP", prop("Instrument:Sensor:Temperature")),
        ("CREATOR", prop("XISF:CreatorApplication")),
    ] {
        if let Some(value) = value
            && !file.header.iter().any(|(k, v)| k == key && !v.trim().is_empty())
        {
            file.header.push((key.to_owned(), value));
        }
    }
    Ok(file)
}

fn describe(path: PathBuf, file: &hp_io::ImageFile) -> Frame {
    describe_header(
        path,
        &file.header,
        &file.properties,
        file.image.width(),
        file.image.height(),
        file.image.channels(),
    )
}

fn describe_header(
    path: PathBuf,
    header: &[(String, String)],
    properties: &[(String, String)],
    width: usize,
    height: usize,
    channels: usize,
) -> Frame {
    let key = |k: &str| {
        header
            .iter()
            .find(|(n, v)| n == k && !v.trim().is_empty())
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
    let bayer = match hp_analyze::bayer_pattern(channels, height, header, properties) {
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
    let mut applied = Vec::new();
    if kind == Kind::Light && hp_io::Format::from_path(&path) == Some(hp_io::Format::Xisf) {
        for (role, flag) in [
            (Kind::Dark, "ImageCalibration.masterDark.enabled"),
            (Kind::Bias, "ImageCalibration.masterBias.enabled"),
            (Kind::Flat, "ImageCalibration.masterFlat.enabled"),
        ] {
            if header.iter().any(|(key, value)| {
                key == "HISTORY"
                    && value
                        .trim()
                        .strip_prefix(flag)
                        .and_then(|v| v.strip_prefix(':'))
                        .is_some_and(|v| v.trim() == "true")
            }) {
                applied.push(role);
            }
        }
    }
    Frame {
        path,
        hash: String::new(),
        bytes: 0,
        kind,
        master,
        applied,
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
        width,
        height,
        channels,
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
    Ok(measured(path, b, library)?.0)
}

fn measured(path: &Path, b: &[u8], library: bool) -> Result<(Frame, Image)> {
    let image = read_acquisition(path, b)?;
    let mut f = describe(path.to_owned(), &image);
    f.hash = digest(b);
    f.bytes = b.len() as u64;
    f.library = library;
    if f.kind != Kind::Result {
        f.metrics = Some(measure::analyse(&image.image, &f, f.kind == Kind::Light || f.kind == Kind::Unknown).0);
    }
    Ok((f, image.image))
}

// Les suffixes WBPP indiquent une piste, jamais une preuve. Il faut aussi
// retrouver le nom de la source, la date exacte, la caméra et la durée.
fn wbpp_parent(stem: &str) -> Option<&str> {
    let (parent, step) = stem.rsplit_once('_')?;
    matches!(step, "c" | "d" | "r" | "cc" | "n").then_some(parent)
}

fn priority(path: &Path) -> u8 {
    if hp_io::Format::from_path(path) != Some(hp_io::Format::Xisf) {
        return 0;
    }
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
    if stem.starts_with("masterLight") || stem.starts_with("LN_Reference_Light") {
        return u8::MAX;
    }
    std::iter::successors(Some(stem), |s| wbpp_parent(s)).count().min(254) as u8
}

fn derived(path: &Path, frames: &[Frame]) -> Option<UiMessage> {
    let rank = priority(path);
    if rank <= 1 || !frames.iter().any(|f| f.kind == Kind::Light && !f.library) {
        return None;
    }
    let keys = hp_io::read_xisf_keywords(fs::File::open(path).ok()?).ok()?;
    let key = |name: &str| keys.iter().find(|(k, _)| k == name).map(|(_, v)| v.trim());
    match classify(key("IMAGETYP")?).0 {
        Kind::Result => Some(UiMessage::new("stack.inventory.integrated", "Image déjà empilée")),
        Kind::Light => {
            let when = key("DATE-OBS")?;
            let camera = key("INSTRUME")?;
            let time = key("EXPTIME")?.parse::<f64>().ok()?;
            if when.len() < 19 || camera.is_empty() || time <= 0. {
                return None;
            }
            let mut stem = path.file_stem()?.to_str()?;
            while let Some(parent) = wbpp_parent(stem) {
                if let Some(light) = frames.iter().find(|f| {
                    f.kind == Kind::Light
                        && !f.library
                        && f.date == when
                        && f.camera == camera
                        && f.exposure == time
                        && f.path.file_stem().is_some_and(|s| s == parent)
                }) {
                    return Some(
                        UiMessage::new(
                            "stack.inventory.processedCopy",
                            format!("Version traitée de {}", light.name()),
                        )
                        .arg("frame", light.name()),
                    );
                }
                stem = parent;
            }
            None
        }
        _ => None,
    }
}

fn visit(
    path: &Path,
    library: bool,
    files: &mut Vec<(PathBuf, bool)>,
    seen: &mut HashSet<PathBuf>,
    issues: &mut Vec<Problem>,
) -> Result<()> {
    // Le chemin réel évite les doublons. L'inventaire garde celui du dossier choisi.
    let real = path.canonicalize().map_err(plain)?;
    if !seen.insert(real.clone()) {
        return Ok(());
    }
    if path.is_dir() {
        for entry in path.read_dir().map_err(plain)? {
            let entry = entry?;
            let name = entry.file_name();
            if name.to_string_lossy().starts_with('.') {
                continue;
            }
            let ty = entry.file_type()?;
            if ty.is_symlink() {
                continue;
            }
            // Les fichiers auxiliaires (.xdrz, .xnml…) ne justifient pas plusieurs
            // allers-retours sur le partage. Le dossier parent a déjà été canonisé.
            if ty.is_file() {
                if hp_io::Format::from_path(&entry.path()).is_some() && seen.insert(real.join(name)) {
                    files.push((entry.path(), library));
                }
                continue;
            }
            if ty.is_dir()
                && let Err(e) = visit(&entry.path(), library, files, seen, issues)
            {
                issues.push(Problem::new(entry.path(), UiMessage::unknown(e)));
            }
        }
    } else if path.is_file() && hp_io::Format::from_path(path).is_some() {
        files.push((path.to_owned(), library))
    }
    Ok(())
}
pub fn scan(paths: &[PathBuf], library: &[PathBuf], progress: &Progress) -> Result<Inventory> {
    scan_with_preview(paths, library, progress, &|_, _| {})
}

/// Aperçu déjà calculé pendant la lecture : aucune relecture du fichier source.
/// La première image reconnue est remplacée au plus une fois, par une brute.
pub fn scan_with_preview(
    paths: &[PathBuf],
    library: &[PathBuf],
    progress: &Progress,
    show: &(dyn Fn(&Frame, &str) + Sync),
) -> Result<Inventory> {
    scan_indexed(paths, library, None, progress, show)
}

/// Le chemin de l’index est fourni par l’application, hors des dossiers sources.
pub fn scan_indexed(
    paths: &[PathBuf],
    library: &[PathBuf],
    index_path: Option<&Path>,
    progress: &Progress,
    show: &(dyn Fn(&Frame, &str) + Sync),
) -> Result<Inventory> {
    let mut output = Inventory::default();
    let mut preview_kind = None;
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
    files.sort_by_cached_key(|(p, lib)| (*lib, priority(p), p.clone()));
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
    let index_path = index_path.filter(|_| !library.is_empty());
    let mut index = library::Index::load(index_path);
    let mut pending = Vec::new();
    let mut for_flat = std::collections::VecDeque::new();
    let mut next = files.iter();
    let mut source = 0;
    let mut previous = None;
    let started = std::time::Instant::now();
    // Un en-tête parcouru compte une seule fois. Si un flat découvert plus
    // tard requiert ce dark, sa mesure fait partie de la vérification du flat.
    while let Some((item, revisit)) = for_flat
        .pop_front()
        .map(|item| (item, true))
        .or_else(|| next.next().map(|item| (item, false)))
    {
        let (path, lib) = item;
        let group = (path.parent(), *lib, revisit);
        if previous != Some(group) {
            previous = Some(group);
            source += 1;
        }
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        progress(ProgressEvent::inventory(
            files.len() - next.len() - 1,
            files.len(),
            Some(&name),
            tally(&output.frames),
            source,
            started.elapsed(),
        ))?;
        if !matches!(
            hp_io::Format::from_path(path),
            Some(hp_io::Format::Fits | hp_io::Format::Xisf)
        ) {
            if !lib {
                let message = UiMessage::new(
                    "stack.inventory.nonFitsUnknown",
                    "Format non pris en charge pour l’empilement",
                );
                output.issues.push(Problem::new(path.clone(), message));
            }
            continue;
        }
        // Une sélection explicite permet toujours de travailler sur des poses traitées.
        if !lib
            && !paths.contains(path)
            && let Some(message) = derived(path, &output.frames)
        {
            output.issues.push(Problem::new(path.clone(), message));
            continue;
        }
        let result = if *lib {
            if !revisit && hp_io::Format::from_path(path) == Some(hp_io::Format::Fits) {
                let info = match index.header(path) {
                    Ok(info) => info,
                    Err(e) => {
                        output.issues.push(Problem::new(path.clone(), ui_error(e.as_ref())));
                        continue;
                    }
                };
                match library::screen(&info, &output.frames) {
                    library::Decision::Skip => continue,
                    library::Decision::CheckFlats
                        if !output.frames.iter().any(|flat| library::matches_flat(&info, flat)) =>
                    {
                        pending.push((item, info));
                        continue;
                    }
                    _ => {}
                }
            }
            index.measure(path)
        } else {
            cache::inspect(path, false, None)
        };
        match result {
            Ok(f) if *lib && matches!(f.kind, Kind::Light | Kind::Result | Kind::Unknown) => continue,
            Ok(f) if hashes.insert(f.hash.clone()) => {
                if f.kind == Kind::Flat && !f.master {
                    pending.retain(|(item, dark)| {
                        let needed = library::matches_flat(dark, &f);
                        if needed {
                            for_flat.push_back(*item);
                        }
                        !needed
                    });
                }
                if f.kind != Kind::Result
                    && (preview_kind.is_none() || (preview_kind != Some(Kind::Light) && f.kind == Kind::Light))
                    && let Some(image) = cache::tile(&f)
                {
                    show(&f, &image);
                    preview_kind = Some(f.kind);
                }
                output.frames.push(f);
            }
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
        source,
        started.elapsed(),
    ))?;
    if let Some(path) = index_path {
        // L'index est facultatif. En cas d'échec, la session reste utilisable.
        let _ = index.save(path, &files);
    }
    Ok(output)
}
