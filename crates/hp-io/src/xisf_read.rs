//! Lecture d'un fichier XISF, le format de PixInsight, codée à partir de la norme publique XISF 1.0.
//!
//! Un XISF « monolithique » (un seul fichier), c'est :
//! 1. une **signature** de 8 octets : `XISF0100` ;
//! 2. la **longueur de l'en-tête** (entier 32 bits petit-boutiste), puis 4 octets réservés ;
//! 3. l'**en-tête** : un document XML qui décrit l'image (taille, format des nombres, où sont les données) ;
//! 4. les **blocs de données**, à la position annoncée par l'en-tête (`location="attachment:position:taille"`).
//!
//! Parallèle PHP : l'en-tête se lit comme un `SimpleXMLElement`, et les données comme un `unpack()`.

use crate::fingerprint::hex;
use crate::xisf_codec::{self, Compression};
use crate::{ImageFile, ScaleReport, ScaleSource};
use hp_core::Image;
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use rayon::prelude::*;
use std::io::Read;
use std::path::Path;
use thiserror::Error;

/// Les 8 premiers octets d'un XISF 1.0 monolithique.
pub const SIGNATURE: &[u8; 8] = b"XISF0100";

/// Propriété où le lecteur range le motif de Bayer d'un élément `ColorFilterArray`.
pub const CFA_PATTERN: &str = "ColorFilterArray:pattern";

#[derive(Debug, Error)]
pub enum XisfError {
    #[error("lecture du fichier impossible : {0}")]
    Io(#[from] std::io::Error),
    #[error("ce fichier n'est pas un XISF valide : {0}")]
    Invalid(String),
    #[error("ce XISF ne contient pas d'image")]
    NoImage,
    #[error("XISF non pris en charge : {0}")]
    Unsupported(String),
    #[error("les données de l'image sont abîmées (somme de contrôle {0} incorrecte)")]
    Checksum(String),
}

fn invalid(msg: impl Into<String>) -> XisfError {
    XisfError::Invalid(msg.into())
}

/// Lit un fichier XISF depuis le disque.
pub fn read_xisf(path: &Path) -> Result<ImageFile, XisfError> {
    let bytes = std::fs::read(path)?;
    read_xisf_bytes(&bytes)
}

/// Format des nombres stockés (attribut `sampleFormat`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sample {
    U8,
    U16,
    U32,
    U64,
    F32,
    F64,
}

impl Sample {
    fn parse(s: &str) -> Result<Self, XisfError> {
        Ok(match s {
            "UInt8" => Sample::U8,
            "UInt16" => Sample::U16,
            "UInt32" => Sample::U32,
            "UInt64" => Sample::U64,
            "Float32" => Sample::F32,
            "Float64" => Sample::F64,
            other => return Err(XisfError::Unsupported(format!("format de pixel {other}"))),
        })
    }

    fn size(self) -> usize {
        match self {
            Sample::U8 => 1,
            Sample::U16 => 2,
            Sample::U32 | Sample::F32 => 4,
            Sample::U64 | Sample::F64 => 8,
        }
    }
}

/// Où sont rangées les données d'un bloc.
#[derive(Debug)]
enum Location {
    /// Dans le fichier, après l'en-tête : position et taille en octets.
    Attachment { pos: usize, size: usize },
    /// Dans l'en-tête même, en texte (base 64 ou hexadécimal).
    Text(Vec<u8>),
}

/// Ce que l'en-tête dit de l'image.
#[derive(Debug, Default)]
struct ImageDesc {
    image_type: Option<String>,
    history: Vec<String>,
    geometry: Option<(usize, usize, usize)>,
    sample: Option<Sample>,
    bounds: Option<(f64, f64)>,
    /// Valeur à retrancher à chaque pixel (« piédestal »), 0 par défaut.
    offset: f64,
    planar: bool,
    big_endian: bool,
    location: Option<String>,
    compression: Option<String>,
    subblocks: Option<String>,
    checksum: Option<String>,
    /// Texte de l'élément `Image` ou de son enfant `Data` (blocs « inline » ou « embedded »).
    text: String,
    text_encoding: Option<String>,
}

/// Les projets et les images XISF suivent le même contrat de pixels flottants.
pub fn read_project_frame(bytes: &[u8]) -> Result<ImageFile, XisfError> {
    read_xisf_bytes(bytes)
}

/// Lit un XISF déjà en mémoire.
pub fn read_xisf_bytes(bytes: &[u8]) -> Result<ImageFile, XisfError> {
    decode_xisf(bytes, Mode::Image)
}

/// Acquisitions et masters, dans les mêmes unités que `read_sensor_fits`.
/// La calibration a besoin des pixels manquants et d’une échelle commune à toute la série.
pub fn read_sensor_xisf(bytes: &[u8]) -> Result<ImageFile, XisfError> {
    decode_xisf(bytes, Mode::Sensor)
}

/// Bloc interne non compressé d'un projet planétaire. Le masque de couverture
/// est validé par le lecteur du projet, qui a besoin des NaN d'origine.
pub fn read_planetary_frame(bytes: &[u8]) -> Result<ImageFile, XisfError> {
    decode_xisf(bytes, Mode::Planetary)
}

enum Mode {
    Image,
    Sensor,
    Planetary,
}

/// Inventaire d’un dossier PixInsight. Limiter cette lecture facultative à
/// l’en-tête XML pour écarter les images dérivées avant de transférer leurs pixels.
pub fn read_xisf_keywords(mut input: impl Read) -> Result<Pairs, XisfError> {
    let mut prefix = [0; 16];
    input.read_exact(&mut prefix)?;
    let len = header_len(&prefix)?;
    if len > 2 * 1024 * 1024 {
        return Err(invalid("en-tête trop grand pour la lecture rapide"));
    }
    let mut xml = vec![0; len];
    input.read_exact(&mut xml)?;
    let (desc, mut header, _) = parse_xml(&xml)?;
    if let Some(kind) = desc.image_type {
        header.push(("IMAGETYP".into(), kind));
    }
    Ok(header)
}

fn header_len(bytes: &[u8]) -> Result<usize, XisfError> {
    if bytes.len() < 16 || &bytes[..8] != SIGNATURE {
        return Err(invalid("signature XISF0100 absente"));
    }
    Ok(u32::from_le_bytes(bytes[8..12].try_into().expect("4 octets")) as usize)
}

fn parse_xml(xml: &[u8]) -> Result<(ImageDesc, Pairs, Pairs), XisfError> {
    let xml = std::str::from_utf8(xml).map_err(|_| invalid("en-tête qui n'est pas de l'UTF-8"))?;
    parse_header(xml.trim_end_matches('\0'))
}

fn decode_xisf(bytes: &[u8], mode: Mode) -> Result<ImageFile, XisfError> {
    let len = header_len(bytes)?;
    let xml = bytes[16..].get(..len).ok_or_else(|| invalid("en-tête tronqué"))?;
    let (desc, mut header, properties) = parse_xml(xml)?;

    // --- 3. Les données ---
    let (w, h, c) = desc.geometry.ok_or_else(|| invalid("attribut geometry manquant"))?;
    let sample = desc.sample.ok_or_else(|| invalid("attribut sampleFormat manquant"))?;
    if matches!(mode, Mode::Planetary)
        && (w
            .checked_mul(h)
            .is_none_or(|n| n == 0 || n > hp_core::MAX_PLANETARY_PIXELS)
            || !matches!(c, 1 | 3)
            || sample != Sample::F32
            || !desc.planar
            || desc.big_endian
            || desc.bounds != Some((0., 1.))
            || desc.offset != 0.
            || desc.compression.is_some())
    {
        return Err(invalid("bloc planétaire incompatible"));
    }
    let keep = match c {
        1 => 1,
        c if c >= 3 => 3, // un 4e canal (transparence) est ignoré
        c => return Err(XisfError::Unsupported(format!("{c} canaux"))),
    };
    let location = parse_location(&desc)?;
    let stored = match &location {
        Location::Attachment { pos, size } => bytes
            .get(
                *pos..pos
                    .checked_add(*size)
                    .ok_or_else(|| invalid("taille de bloc excessive"))?,
            )
            .ok_or_else(|| invalid("bloc de données hors du fichier"))?,
        Location::Text(data) => &data[..],
    };
    if let Some(sum) = &desc.checksum {
        verify_checksum(sum, stored)?;
    }
    let size = w
        .checked_mul(h)
        .and_then(|n| n.checked_mul(c))
        .and_then(|n| n.checked_mul(sample.size()))
        .filter(|&n| n > 0 && n <= isize::MAX as usize)
        .ok_or_else(|| invalid("dimensions excessives"))?;
    let raw = match &desc.compression {
        Some(attr) => {
            let comp = Compression::parse(attr).map_err(XisfError::Unsupported)?;
            if comp.uncompressed != size {
                return Err(invalid("taille décompressée incompatible avec la géométrie"));
            }
            let subs = parse_subblocks(desc.subblocks.as_deref())?;
            xisf_codec::decompress(comp, stored, &subs).map_err(XisfError::Invalid)?
        }
        None => stored.to_vec(),
    };
    let raw = raw
        .get(..size)
        .ok_or_else(|| invalid("données trop courtes pour la taille annoncée"))?;
    let values = decode(raw, sample, desc.big_endian);
    let mut data = to_planes(values, w, h, c, keep, desc.planar);
    let scale = match mode {
        Mode::Planetary => ScaleReport::identity(ScaleSource::Header),
        Mode::Image => normalize(&mut data, sample, desc.bounds, desc.offset)?,
        Mode::Sensor => {
            // Une carte FITS recopiée peut décrire la brute avant conversion par PixInsight.
            header.retain(|(key, _)| !matches!(key.as_str(), "BITPIX" | "HPWHITE"));
            let bits = (sample.size() * 8) as i32;
            let floating = matches!(sample, Sample::F32 | Sample::F64);
            header.push(("BITPIX".into(), if floating { -bits } else { bits }.to_string()));
            if let Some(kind) = desc.image_type {
                header.push(("IMAGETYP".into(), kind));
            }
            header.extend(desc.history.into_iter().map(|line| ("HISTORY".into(), line)));
            let (low, high) = desc.bounds.unwrap_or((0., 1.));
            let offset = (low + desc.offset) as f32;
            let white = (high - low) as f32;
            if !offset.is_finite() || !hp_core::scale::valid_white(white) {
                return Err(invalid("échelle XISF invalide"));
            }
            if offset != 0. {
                data.par_iter_mut().for_each(|v| *v -= offset);
            }
            if desc.bounds.is_some() {
                header.push(("HPWHITE".into(), white.to_string()));
            } else if sample == Sample::U64 {
                header.push(("HPWHITE".into(), u64::MAX.to_string()));
            }
            ScaleReport {
                offset,
                ..ScaleReport::identity(ScaleSource::Sensor)
            }
        }
    };
    let image = Image::from_planes(w, h, keep, data).map_err(|e| invalid(e.to_string()))?;
    Ok(ImageFile {
        image,
        scale,
        header,
        properties,
    })
}

type Pairs = Vec<(String, String)>;

/// Parcourt l'en-tête XML : description de la première image, mots-clés FITS et propriétés.
fn parse_header(xml: &str) -> Result<(ImageDesc, Pairs, Pairs), XisfError> {
    let mut reader = Reader::from_str(xml);
    let mut desc: Option<ImageDesc> = None;
    let mut header = Vec::new();
    let mut properties = Vec::new();
    // Où on se trouve : dans la première image ? dans une propriété dont la valeur est le texte ?
    let mut in_image = false;
    let mut image_done = false;
    let mut text_prop: Option<String> = None;
    let mut text = String::new();

    loop {
        let event = reader.read_event().map_err(|e| invalid(format!("XML : {e}")))?;
        match event {
            Event::Start(ref e) | Event::Empty(ref e) => {
                let empty = matches!(event, Event::Empty(_));
                let a = attrs(e)?;
                match e.local_name().as_ref() {
                    // Les masters PixInsight peuvent aussi contenir des cartes de rejet.
                    // Leurs propriétés ne décrivent pas l’image principale.
                    "Image" if image_done => {
                        if !empty {
                            reader
                                .read_to_end(e.name())
                                .map_err(|e| invalid(format!("XML : {e}")))?;
                        }
                    }
                    "Image" => {
                        desc = Some(image_desc(&a)?);
                        in_image = !empty;
                        image_done = empty;
                    }
                    "Data" if in_image => {
                        if let Some(d) = desc.as_mut() {
                            d.text_encoding = get(&a, "encoding").map(str::to_string);
                            // Norme : pour un bloc « embedded », la compression est décrite sur l'élément Data.
                            if let Some(c) = get(&a, "compression") {
                                d.compression = Some(c.to_string());
                                d.subblocks = get(&a, "subblocks").map(str::to_string);
                            }
                        }
                    }
                    // Motif écrit dans un élément à part : rangé avec les propriétés.
                    "ColorFilterArray" if in_image => {
                        let size = |key| get(&a, key).unwrap_or("2") == "2";
                        let pattern = get(&a, "pattern").filter(|_| size("width") && size("height"));
                        properties.push((CFA_PATTERN.into(), pattern.unwrap_or("?").to_string()));
                    }
                    "FITSKeyword" if in_image => {
                        let name = get(&a, "name").unwrap_or_default().trim().to_string();
                        let value = unquote(get(&a, "value").unwrap_or_default());
                        // PixInsight place le texte des cartes HISTORY dans comment.
                        if name == "HISTORY"
                            && value.is_empty()
                            && let Some(comment) = get(&a, "comment")
                            && let Some(d) = desc.as_mut()
                        {
                            d.history.push(comment.to_owned());
                        }
                        header.push((name, value));
                    }
                    "Property" => {
                        let id = get(&a, "id").unwrap_or_default().to_string();
                        match get(&a, "value") {
                            Some(v) => properties.push((id, v.to_string())),
                            None if !empty => {
                                text_prop = Some(id);
                                text.clear();
                            }
                            None => {}
                        }
                    }
                    _ => {}
                }
            }
            Event::Text(t) => {
                let s = t.xml10_content();
                if text_prop.is_some() {
                    text.push_str(&s);
                } else if in_image && let Some(d) = desc.as_mut() {
                    d.text.push_str(&s);
                }
            }
            Event::GeneralRef(r) => {
                let c = match r.resolve_char_ref().ok().flatten() {
                    Some(c) => c,
                    None => match r.xml10_content().as_ref() {
                        "amp" => '&',
                        "lt" => '<',
                        "gt" => '>',
                        "quot" => '"',
                        "apos" => '\'',
                        _ => '?',
                    },
                };
                if text_prop.is_some() {
                    text.push(c);
                }
            }
            Event::End(e) => match e.local_name().as_ref() {
                "Property" => {
                    if let Some(id) = text_prop.take() {
                        // Norme : les espaces d'une chaîne font partie de sa valeur, on les garde.
                        properties.push((id, std::mem::take(&mut text)));
                    }
                }
                "Image" if in_image => {
                    in_image = false;
                    image_done = true;
                }
                _ => {}
            },
            Event::Eof => break,
            _ => {}
        }
    }
    Ok((desc.ok_or(XisfError::NoImage)?, header, properties))
}

/// Les attributs d'un élément, décodés (`&amp;` → `&`…).
fn attrs(e: &BytesStart) -> Result<Pairs, XisfError> {
    e.attributes()
        .map(|a| {
            let a = a.map_err(|e| invalid(format!("XML : {e}")))?;
            let key = a.key.local_name().as_ref().to_string();
            let value = a
                .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                .map_err(|e| invalid(format!("XML : {e}")))?
                .into_owned();
            Ok((key, value))
        })
        .collect()
}

fn get<'a>(a: &'a Pairs, key: &str) -> Option<&'a str> {
    a.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

/// Retire les apostrophes d'une valeur FITS (`'M51 '` → `M51`), comme le lecteur FITS.
fn unquote(v: &str) -> String {
    let v = v.trim();
    match v.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')) {
        Some(inner) => inner.replace("''", "'").trim().to_string(),
        None => v.to_string(),
    }
}

fn image_desc(a: &Pairs) -> Result<ImageDesc, XisfError> {
    let mut d = ImageDesc {
        image_type: get(a, "imageType").map(str::to_owned),
        planar: true,
        ..Default::default()
    };
    if let Some(g) = get(a, "geometry") {
        // « largeur:hauteur:canaux ». Une image à plus de deux dimensions n'est pas prise en charge.
        let parts: Vec<usize> = g
            .split(':')
            .map(|p| {
                p.trim()
                    .parse()
                    .map_err(|_| invalid(format!("geometry invalide : {g}")))
            })
            .collect::<Result<_, _>>()?;
        // Norme : « dim1:…:dimN:canaux ». On prend en charge les images à deux dimensions.
        d.geometry = Some(match parts[..] {
            [w, h, c] if w > 0 && h > 0 && c > 0 => (w, h, c),
            _ => {
                return Err(XisfError::Unsupported(format!(
                    "géométrie {g} (image à 2 dimensions attendue)"
                )));
            }
        });
    }
    if let Some(s) = get(a, "sampleFormat") {
        d.sample = Some(Sample::parse(s)?);
    }
    if let Some(b) = get(a, "bounds") {
        let mut it = b.split(':').map(|v| v.trim().parse::<f64>());
        if let (Some(Ok(lo)), Some(Ok(hi))) = (it.next(), it.next())
            && hi > lo
            && it.next().is_none()
        {
            d.bounds = Some((lo, hi));
        } else {
            return Err(invalid("bornes XISF invalides"));
        }
    }
    if let Some(o) = get(a, "offset") {
        d.offset = o
            .trim()
            .parse()
            .map_err(|_| invalid(format!("offset invalide : {o}")))?;
    }
    match get(a, "colorSpace") {
        None | Some("Gray") | Some("RGB") => {}
        Some(other) => return Err(XisfError::Unsupported(format!("espace de couleur {other}"))),
    }
    d.planar = !matches!(get(a, "pixelStorage"), Some("Normal"));
    d.big_endian = matches!(get(a, "byteOrder"), Some("big"));
    d.location = get(a, "location").map(str::to_string);
    d.compression = get(a, "compression").map(str::to_string);
    d.subblocks = get(a, "subblocks").map(str::to_string);
    d.checksum = get(a, "checksum").map(str::to_string);
    Ok(d)
}

/// `attachment:position:taille`, `inline:base64` ou `embedded`.
fn parse_location(d: &ImageDesc) -> Result<Location, XisfError> {
    let loc = d
        .location
        .as_deref()
        .ok_or_else(|| invalid("attribut location manquant"))?;
    let parts: Vec<&str> = loc.split(':').collect();
    let text = |encoding: &str| match encoding {
        "base64" => xisf_codec::base64_decode(&d.text).map_err(invalid),
        "hex" => xisf_codec::hex_decode(&d.text).map_err(invalid),
        other => Err(XisfError::Unsupported(format!("encodage {other}"))),
    };
    match parts[..] {
        ["attachment", pos, size] => {
            let num = |v: &str| v.parse().map_err(|_| invalid(format!("location invalide : {loc}")));
            Ok(Location::Attachment {
                pos: num(pos)?,
                size: num(size)?,
            })
        }
        ["inline", encoding] => Ok(Location::Text(text(encoding)?)),
        ["embedded"] => Ok(Location::Text(text(d.text_encoding.as_deref().unwrap_or("base64"))?)),
        _ => Err(XisfError::Unsupported(format!("emplacement des données {loc}"))),
    }
}

/// `subblocks="taille-compressée,taille-d'origine:…"` (gros blocs découpés).
fn parse_subblocks(attr: Option<&str>) -> Result<Vec<(usize, usize)>, XisfError> {
    let Some(attr) = attr else { return Ok(Vec::new()) };
    attr.split(':')
        .filter(|s| !s.trim().is_empty())
        .map(|pair| {
            let mut it = pair.split(',').map(|v| v.trim().parse::<usize>());
            match (it.next(), it.next()) {
                (Some(Ok(c)), Some(Ok(u))) => Ok((c, u)),
                _ => Err(invalid(format!("subblocks invalide : {attr}"))),
            }
        })
        .collect()
}

/// Vérifie la somme de contrôle (`checksum="sha1:…"`), calculée sur le bloc tel que stocké.
fn verify_checksum(attr: &str, data: &[u8]) -> Result<(), XisfError> {
    use sha2::Digest;
    let (algo, expected) = attr.split_once(':').ok_or_else(|| invalid("checksum invalide"))?;
    let algo = algo.to_ascii_lowercase().replace('-', "");
    let got = match algo.as_str() {
        "sha1" => hex(&sha1::Sha1::digest(data)),
        "sha256" => hex(&sha2::Sha256::digest(data)),
        "sha512" => hex(&sha2::Sha512::digest(data)),
        _ => return Ok(()), // algorithme facultatif non vérifié
    };
    if got.eq_ignore_ascii_case(expected.trim()) {
        Ok(())
    } else {
        Err(XisfError::Checksum(algo))
    }
}

/// Convertit les octets en `f32`, en parallèle. XISF est petit-boutiste par défaut.
fn decode(raw: &[u8], sample: Sample, big: bool) -> Vec<f32> {
    macro_rules! conv {
        ($t:ty, $n:expr) => {
            raw.par_chunks_exact($n)
                .map(|b| {
                    let b = b.try_into().unwrap();
                    (if big {
                        <$t>::from_be_bytes(b)
                    } else {
                        <$t>::from_le_bytes(b)
                    }) as f32
                })
                .collect()
        };
    }
    match sample {
        Sample::U8 => raw.par_iter().map(|&b| b as f32).collect(),
        Sample::U16 => conv!(u16, 2),
        Sample::U32 => conv!(u32, 4),
        Sample::U64 => conv!(u64, 8),
        Sample::F32 => conv!(f32, 4),
        Sample::F64 => conv!(f64, 8),
    }
}

/// Les bornes XISF définissent le noir et le blanc de référence après retrait
/// du piédestal. Elles ne limitent pas la dynamique des flottants.
fn normalize(
    data: &mut [f32],
    sample: Sample,
    bounds: Option<(f64, f64)>,
    offset: f64,
) -> Result<ScaleReport, XisfError> {
    let floating = matches!(sample, Sample::F32 | Sample::F64);
    if floating && bounds.is_none() {
        let offset = offset as f32;
        if !offset.is_finite() {
            return Err(invalid("piédestal XISF invalide"));
        }
        if offset != 0. {
            data.par_iter_mut().for_each(|x| *x -= offset);
        }
        return Ok(ScaleReport {
            offset,
            ..ScaleReport::estimated(data)
        });
    }
    let (lo, hi) = bounds.unwrap_or(match sample {
        Sample::U8 => (0.0, 255.0),
        Sample::U16 => (0.0, 65_535.0),
        Sample::U32 => (0.0, u32::MAX as f64),
        Sample::U64 => (0.0, u64::MAX as f64),
        Sample::F32 | Sample::F64 => (0.0, 1.0),
    });
    let (offset, divisor) = ((lo + offset) as f32, (hi - lo) as f32);
    if !offset.is_finite() || !hp_core::scale::valid_white(divisor) {
        return Err(invalid("échelle XISF invalide"));
    }
    let source = if bounds.is_some() {
        ScaleSource::Header
    } else {
        ScaleSource::Integer
    };
    Ok(ScaleReport::apply(data, source, offset, divisor, !floating))
}

/// Range les valeurs par plans (tout le rouge, puis tout le vert…), comme le moteur.
/// `keep` : nombre de canaux gardés (les premiers).
fn to_planes(values: Vec<f32>, w: usize, h: usize, c: usize, keep: usize, planar: bool) -> Vec<f32> {
    let plane = w * h;
    if planar {
        let mut v = values;
        v.truncate(plane * keep);
        return v;
    }
    // Stockage « normal » : les canaux d'un pixel sont côte à côte (R V B R V B…).
    let mut out = vec![0.0f32; plane * keep];
    out.par_chunks_mut(plane).enumerate().for_each(|(ch, dst)| {
        for (i, d) in dst.iter_mut().enumerate() {
            *d = values[i * c + ch];
        }
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Assemble un XISF à la main : signature, longueur, réservé, en-tête, puis `data` à la suite.
    fn build(image_tag: &str, data: &[u8]) -> Vec<u8> {
        // Position des données : juste après l'en-tête. On calcule sa longueur avec la position elle-même.
        let mut pos = 0;
        loop {
            let xml = format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?><xisf version=\"1.0\" xmlns=\"http://www.pixinsight.com/xisf\">{}\
                 <Metadata><Property id=\"XISF:CreatorApplication\" type=\"String\">Test &amp; Co</Property></Metadata></xisf>",
                image_tag.replace("POS", &pos.to_string())
            );
            if 16 + xml.len() == pos {
                let mut out = b"XISF0100".to_vec();
                out.extend_from_slice(&(xml.len() as u32).to_le_bytes());
                out.extend_from_slice(&[0; 4]);
                out.extend_from_slice(xml.as_bytes());
                out.extend_from_slice(data);
                return out;
            }
            pos = 16 + xml.len();
        }
    }

    #[test]
    fn uint16_interleaved_with_checksum() {
        // 2 pixels RVB rangés pixel par pixel : (0, 65535, 0) puis (65535, 0, 65535).
        let values: [u16; 6] = [0, 65535, 0, 65535, 0, 65535];
        let data: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
        use sha1::Digest;
        let sum = hex(&sha1::Sha1::digest(&data));
        let tag = format!(
            "<Image geometry=\"2:1:3\" sampleFormat=\"UInt16\" colorSpace=\"RGB\" pixelStorage=\"Normal\" \
             location=\"attachment:POS:12\" checksum=\"sha-1:{sum}\"><FITSKeyword name=\"OBJECT\" value=\"'NGC 7000 '\" comment=\"\"/></Image>"
        );
        let f = read_xisf_bytes(&build(&tag, &data)).unwrap();
        assert_eq!(f.image.channels(), 3);
        assert_eq!(f.image.plane(0), &[0.0, 1.0]);
        assert_eq!(f.image.plane(1), &[1.0, 0.0]);
        assert_eq!(f.header, vec![("OBJECT".to_string(), "NGC 7000".to_string())]);
        assert_eq!(f.properties[0].1, "Test & Co");

        // Un octet abîmé : la somme de contrôle le détecte.
        let mut bad = data.clone();
        bad[0] = 1;
        assert!(matches!(
            read_xisf_bytes(&build(&tag, &bad)),
            Err(XisfError::Checksum(_))
        ));
    }

    #[test]
    fn floating_bounds_and_pedestal_do_not_clip() {
        let data: Vec<u8> = [0.0f32, 3., 5.08, f32::NAN]
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        let tag = format!(
            r#"<Image geometry="4:1:1" sampleFormat="Float32" bounds="0:4" offset="1" colorSpace="Gray" location="inline:base64">{}</Image>"#,
            base64(&data)
        );
        let f = read_xisf_bytes(&build(&tag, &[])).unwrap();
        assert_eq!(f.image.data(), &[-0.25, 0.5, 1.02, 0.]);
        assert_eq!(f.scale.replaced_non_finite, 1);
        assert_eq!(f.scale.divisor, 4.);
        assert_eq!(f.scale.offset, 1.);
        let sensor = read_sensor_xisf(&build(&tag, &[])).unwrap();
        assert_eq!(&sensor.image.data()[..3], &[-1., 2., 4.08]);
        assert!(sensor.image.data()[3].is_nan());
        assert_eq!(sensor.scale.replaced_non_finite, 0);
        assert!(sensor.header.contains(&("HPWHITE".into(), "4".into())));
    }

    #[test]
    fn float64_with_bounds_inline_base64() {
        // Deux valeurs 0 et 100 dans un intervalle annoncé 0:100, encodées en base 64 dans l'en-tête.
        let bytes: Vec<u8> = [0.0f64, 100.0].iter().flat_map(|v| v.to_le_bytes()).collect();
        let b64 = base64(&bytes);
        let tag = format!(
            "<Image geometry=\"2:1:1\" sampleFormat=\"Float64\" bounds=\"0:100\" colorSpace=\"Gray\" location=\"inline:base64\">{b64}</Image>"
        );
        let f = read_xisf_bytes(&build(&tag, &[])).unwrap();
        assert_eq!(f.image.data(), &[0.0, 1.0]);
    }

    /// L'exemple de la norme XISF 1.0 (§ 10.6.4) : une image 6 × 6 RVB, compressée avec zlib
    /// et rangée en base 64 dans un élément Data. Tester sur l'exemple officiel vérifie
    /// qu'on lit les données comme PixInsight les écrit.
    #[test]
    fn example_from_the_standard() {
        let tag = "<Image geometry=\"6:6:3\" sampleFormat=\"UInt8\" colorSpace=\"RGB\" location=\"embedded\">\
                   <Data compression=\"zlib:108\" encoding=\"base64\">\
                   eJxjYGBg+A+GEPCfAYkJFQZSUPZ/KBtTBFMXOuc/AwCjKyPd\
                   </Data></Image>";
        let f = read_xisf_bytes(&build(tag, &[])).unwrap();
        assert_eq!((f.image.width(), f.image.height(), f.image.channels()), (6, 6, 3));
        // Les valeurs sont 0 ou 255 : une fois ramenées entre 0 et 1, seulement 0 ou 1.
        assert!(f.image.data().iter().all(|&v| v == 0.0 || v == 1.0));
        assert!(f.image.data().contains(&1.0));
    }

    #[test]
    fn rejects_garbage() {
        assert!(read_xisf_bytes(b"pas un xisf du tout").is_err());
        assert!(matches!(
            read_xisf_bytes(&build("<Metadata/>", &[])),
            Err(XisfError::NoImage)
        ));
    }

    fn base64(data: &[u8]) -> String {
        const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut s = String::new();
        for c in data.chunks(3) {
            let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
            for i in 0..4 {
                if i <= c.len() {
                    s.push(T[(n >> (18 - 6 * i) & 63) as usize] as char);
                } else {
                    s.push('=');
                }
            }
        }
        s
    }
}
