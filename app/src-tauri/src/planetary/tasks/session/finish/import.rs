use super::*;

const UNSUPPORTED: &str = "unsupportedStack";
const LIMIT: usize = hp_core::MAX_PLANETARY_PIXELS;
#[derive(Serialize, Deserialize, PartialEq, Debug, Clone, Copy)]
#[serde(rename_all = "camelCase")]
pub enum Stage {
    Raw,
    Processed,
    Unknown,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct External {
    name: String,
    sha256: String,
    provenance: String,
    stage: Stage,
    format: String,
    keywords: Vec<(String, String)>,
}

pub(super) enum Origin {
    Video(Box<Saved>),
    External(External),
}

fn text_ok(text: &str, max: usize) -> bool {
    !text.trim().is_empty() && text.chars().count() <= max && !text.chars().any(char::is_control)
}
fn identity(name: &str, hash: &str) -> bool {
    text_ok(name, 255) && !name.contains(['/', '\\']) && hash.len() == 64 && hash.bytes().all(|c| c.is_ascii_hexdigit())
}

const KEYS: [&str; 5] = ["OBJECT", "DATE-OBS", "INSTRUME", "TELESCOP", "FILTER"];
fn valid_key(k: &str, v: &str) -> bool {
    KEYS.contains(&k) && text_ok(v, 64) && v.is_ascii() && !v.contains('\'')
}

fn load(path: &Path, max_bytes: u64) -> Result<(hp_io::ImageFile, String, String, String), String> {
    let bytes = part(path, max_bytes).map_err(|_| UNSUPPORTED)?;
    let name = path.file_name().and_then(|v| v.to_str()).ok_or(UNSUPPORTED)?.to_owned();
    let sha256 = digest(&bytes);
    if !identity(&name, &sha256) {
        return Err(UNSUPPORTED.into());
    }
    let (frame, format) = if bytes.starts_with(b"SIMPLE  ") {
        let mut frame = hp_io::read_sensor_fits(&bytes).map_err(|_| UNSUPPORTED)?;
        let key = |key: &str| frame.header.iter().find(|(k, _)| k == key).map(|(_, v)| v.trim());
        let depth = key("BITPIX").ok_or(UNSUPPORTED)?.to_owned();
        if key("BAYERPAT").is_some()
            || key("BSCALE").is_some_and(|v| v.parse::<f64>() != Ok(1.))
            || key("BZERO")
                .is_some_and(|v| !matches!((depth.as_str(), v.parse::<f64>()), ("16", Ok(32768.)) | (_, Ok(0.))))
        {
            return Err(UNSUPPORTED.into());
        }
        let scale = match depth.as_str() {
            "8" => 255.,
            "16" => 65535.,
            "-32" | "-64" => 1.,
            _ => return Err(UNSUPPORTED.into()),
        };
        for v in frame.image.data_mut() {
            *v /= scale
        }
        (frame, format!("FITS {depth}"))
    } else {
        (
            hp_io::read_planetary_tiff(&bytes).map_err(|_| UNSUPPORTED)?,
            "TIFF".to_string(),
        )
    };
    if frame.image.plane_len() > LIMIT
        || frame
            .image
            .data()
            .iter()
            .any(|v| !v.is_nan() && !(0.0..=1.).contains(v))
    {
        return Err(UNSUPPORTED.into());
    }
    Ok((frame, name, sha256, format))
}

impl External {
    pub(super) fn open(path: &Path, provenance: String, stage: Stage) -> Result<Root, String> {
        let (frame, name, sha256, format) = load(path, 50 << 20)?;
        let keywords = frame.header.into_iter().filter(|(k, v)| valid_key(k, v)).collect();
        let image = frame.image;
        let mask: Vec<_> = image
            .plane(0)
            .iter()
            .flat_map(|v| u32::from(v.is_finite()).to_le_bytes())
            .collect();
        let e = Self {
            name,
            sha256,
            provenance,
            stage,
            format,
            keywords,
        };
        e.validate(&image, &mask)?;
        Ok(Root {
            origin: Origin::External(e),
            image,
            mask,
            psf: None,
        })
    }
    pub(super) fn validate(&self, image: &Image, mask: &[u8]) -> Result<(), String> {
        if !identity(&self.name, &self.sha256)
            || !text_ok(&self.provenance, 240)
            || !matches!(
                self.format.as_str(),
                "TIFF" | "FITS 8" | "FITS 16" | "FITS -32" | "FITS -64"
            )
            || self.keywords.len() > KEYS.len()
            || !self.keywords.iter().all(|(k, v)| valid_key(k, v))
            || image.plane_len() > LIMIT
            || mask.len() != image.plane_len() * 4
            || !mask.contains(&1)
        {
            return Err(UNSUPPORTED.into());
        }
        for (i, b) in mask.as_chunks::<4>().0.iter().enumerate() {
            let n = u32::from_le_bytes(*b);
            for c in 0..image.channels() {
                let v = image.plane(c)[i];
                if !matches!(n, 0 | 1) || (n == 0 && !v.is_nan()) || (n == 1 && !(0.0..=1.).contains(&v)) {
                    return Err(UNSUPPORTED.into());
                }
            }
        }
        Ok(())
    }
    pub(super) fn info(&self) -> Value {
        json!({"name":self.name,"external":{"format":self.format,"stage":self.stage,"provenance":self.provenance}})
    }
    pub(super) fn keywords(&self) -> Vec<(String, String)> {
        let mut keys: Vec<_> = self
            .keywords
            .iter()
            .map(|(k, v)| (k.clone(), format!("'{v}'")))
            .collect();
        keys.push(("HPSHA256".into(), format!("'{}'", self.sha256)));
        keys.push(("HPSTATE".into(), format!("'{:?}'", self.stage)));
        keys
    }
    pub(super) fn linear(&self) -> bool {
        self.stage == Stage::Raw
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Psf {
    version: u8,
    name: String,
    sha256: String,
    setup: String,
    image_scale: f32,
    psf_scale: f32,
    samples: Vec<f32>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Measurement {
    path: PathBuf,
    setup: String,
    image_scale: f32,
    psf_scale: f32,
    compatible: bool,
}
impl Psf {
    pub(super) fn open(m: Measurement) -> Result<Self, String> {
        if !m.compatible || !text_ok(&m.setup, 240) {
            return Err("psfSetup".into());
        }
        let (frame, name, sha256, _) = load(&m.path, 1 << 20).map_err(|_| "badPsf")?;
        let image = frame.image;
        if image.channels() != 1 || image.width() != image.height() {
            return Err("badPsf".into());
        }
        let psf = Self {
            version: 1,
            name,
            sha256,
            setup: m.setup,
            image_scale: m.image_scale,
            psf_scale: m.psf_scale,
            samples: image.data().to_vec(),
        };
        psf.kernel()?;
        Ok(psf)
    }
    pub(super) fn kernel(&self) -> Result<engine::Kernel, String> {
        if self.version != 1 || !identity(&self.name, &self.sha256) || !text_ok(&self.setup, 240) {
            return Err(BAD.into());
        }
        engine::Kernel::measured(&self.samples, self.image_scale, self.psf_scale).map_err(|e| e.to_string())
    }
    pub(super) fn info(&self) -> Value {
        json!({"name":self.name,"setup":self.setup,"imageScale":self.image_scale,"psfScale":self.psf_scale,"sha256":self.sha256})
    }
}
