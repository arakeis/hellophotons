//! Lecture d'un fichier FITS image.
//!
//! - L'en-tête est analysé par la crate `fitsrs`.
//! - Les données sont converties par nous, en parallèle : c'est la partie lourde
//!   (288 Mo pour une image 6 000 × 4 000 en couleur).

use fitsrs::hdu::header::Bitpix;
use fitsrs::{Fits, HDU, card::Value};
use hp_core::Image;
use rayon::prelude::*;
use std::io::Cursor;
use std::path::Path;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ReadError {
    #[error("lecture du fichier impossible : {0}")]
    Io(#[from] std::io::Error),
    #[error("ce fichier n'est pas un FITS valide : {0}")]
    NotFits(String),
    #[error("ce FITS ne contient pas d'image")]
    NoImage,
    #[error("forme d'image non prise en charge : {0:?} (attendu : largeur × hauteur, avec 1 ou 3 canaux)")]
    BadShape(Vec<u64>),
}

/// Un fichier image lu (FITS ou XISF) : l'image normalisée entre 0 et 1, et ce que dit l'en-tête.
#[derive(Debug)]
pub struct ImageFile {
    pub image: Image,
    /// Mots-clés FITS, dans l'ordre (`"EXPTIME"`, `"300.0"`…). Les chaînes sont sans apostrophes.
    /// Un XISF les contient aussi (éléments `FITSKeyword`). Servira à la pré-analyse.
    pub header: Vec<(String, String)>,
    /// Propriétés XISF (`"Instrument:Camera:Name"`, `"ZWO ASI2600MC Pro"`…). Vide pour un FITS.
    pub properties: Vec<(String, String)>,
}

/// Ancien nom, gardé pour les exemples.
pub type FitsFile = ImageFile;

/// Lit un fichier FITS depuis le disque.
pub fn read_fits(path: &Path) -> Result<FitsFile, ReadError> {
    // On lit tout le fichier d'un coup : c'est le plus rapide sur un disque moderne.
    let bytes = std::fs::read(path)?;
    read_fits_bytes(&bytes)
}

/// Lit un FITS déjà en mémoire.
pub fn read_fits_bytes(bytes: &[u8]) -> Result<FitsFile, ReadError> {
    read_primary(bytes, Scale::Auto)
}

/// Acquisitions et masters : conserver l'échelle physique, y compris les valeurs
/// négatives et les pixels manquants, pour une calibration entre plusieurs fichiers.
pub fn read_sensor_fits(bytes: &[u8]) -> Result<FitsFile, ReadError> {
    read_primary(bytes, Scale::Sensor)
}

/// Échange à échelle connue. Les flottants sont déjà dans l'unité de travail,
/// même si quelques étoiles dépassent 1. L'appelant valide les pixels non finis.
pub fn read_linear_fits(path: &Path) -> Result<FitsFile, ReadError> {
    read_primary(&std::fs::read(path)?, Scale::Linear)
}

enum Scale {
    Auto,
    Sensor,
    Linear,
}

fn read_primary(bytes: &[u8], scale: Scale) -> Result<FitsFile, ReadError> {
    let mut fits = Fits::from_reader(Cursor::new(bytes));
    let hdu = match fits.next() {
        Some(Ok(HDU::Primary(hdu))) => hdu,
        Some(Ok(_)) => return Err(ReadError::NoImage),
        Some(Err(e)) => return Err(ReadError::NotFits(e.to_string())),
        None => return Err(ReadError::NoImage),
    };
    let header = hdu.get_header();
    let x = header.get_xtension();
    let (w, h, c) = match *x.get_naxis() {
        [w, h] => (w as usize, h as usize, 1),
        [w, h, 1] => (w as usize, h as usize, 1),
        [w, h, 3] => (w as usize, h as usize, 3),
        ref other => return Err(ReadError::BadShape(other.to_vec())),
    };
    let bitpix = x.get_bitpix();
    let overflow = || ReadError::NotFits("dimensions excessives".into());
    let n = w.checked_mul(h).and_then(|n| n.checked_mul(c)).ok_or_else(overflow)?;
    let start = hdu.get_data_unit_byte_offset() as usize;
    let size = n.checked_mul(bitpix.byte_size()).ok_or_else(overflow)?;
    let raw = bytes
        .get(start..start.checked_add(size).ok_or_else(overflow)?)
        .ok_or_else(|| ReadError::NotFits("données tronquées".into()))?;

    // BZERO et BSCALE : la valeur physique vaut BZERO + BSCALE × valeur stockée.
    let num = |k: &str, default: f64| match header.get(k) {
        Some(Value::Integer { value, .. }) => *value as f64,
        Some(Value::Float { value, .. }) => *value,
        _ => default,
    };
    let (bzero, bscale) = (num("BZERO", 0.0), num("BSCALE", 1.0));

    let mut data = decode(raw, bitpix, bzero, bscale);
    if matches!(scale, Scale::Sensor) || (matches!(scale, Scale::Linear) && matches!(bitpix, Bitpix::F32 | Bitpix::F64))
    {
        if !matches!(bitpix, Bitpix::F32 | Bitpix::F64)
            && let Some(Value::Integer { value, .. }) = header.get("BLANK")
        {
            let blank = bzero as f32 + bscale as f32 * *value as f32;
            data.iter_mut().filter(|v| **v == blank).for_each(|v| *v = f32::NAN);
        }
    } else if matches!(header.get("HPSTACK"), Some(Value::Logical { value: true, .. })) {
        // Échelle linéaire commune déjà fixée à l'intégration. Un seul pixel
        // supérieur à 1 ne doit pas diviser le champ entier par 65 535.
        data.par_iter_mut().for_each(|v| {
            if !v.is_finite() {
                *v = 0.0
            }
        });
    } else {
        normalize(&mut data, bitpix);
    }
    let image = Image::from_planes(w, h, c, data).map_err(|e| ReadError::NotFits(e.to_string()))?;

    let header = header
        .iter()
        .map(|(k, v)| (k.to_string(), value_to_string(v)))
        .collect();
    Ok(ImageFile {
        image,
        header,
        properties: Vec::new(),
    })
}

/// Convertit les octets gros-boutistes en `f32`, en parallèle.
fn decode(raw: &[u8], bitpix: Bitpix, bzero: f64, bscale: f64) -> Vec<f32> {
    let (z, s) = (bzero as f32, bscale as f32);
    macro_rules! conv {
        ($t:ty, $n:expr) => {
            raw.par_chunks_exact($n)
                .map(|b| z + s * (<$t>::from_be_bytes(b.try_into().unwrap()) as f32))
                .collect()
        };
    }
    match bitpix {
        Bitpix::U8 => raw.par_iter().map(|&b| z + s * b as f32).collect(),
        Bitpix::I16 => conv!(i16, 2),
        Bitpix::I32 => conv!(i32, 4),
        Bitpix::I64 => conv!(i64, 8),
        Bitpix::F32 => conv!(f32, 4),
        Bitpix::F64 => conv!(f64, 8),
    }
}

/// Ramène les valeurs entre 0 et 1, l'échelle de travail du moteur.
///
/// - Entiers : on divise par la valeur maximale du type (65 535 pour un 16 bits non signé).
/// - Flottants : déjà entre 0 et 1 en général ; certains logiciels écrivent entre 0 et 65 535,
///   on le détecte au maximum de l'image.
/// - Les valeurs invalides (NaN) deviennent 0.
fn normalize(data: &mut [f32], bitpix: Bitpix) {
    let max = data
        .par_iter()
        .copied()
        .filter(|v| v.is_finite())
        .reduce(|| 0.0, f32::max);
    let full = match bitpix {
        Bitpix::U8 => 255.0,
        Bitpix::I16 => 65_535.0,
        Bitpix::I32 | Bitpix::I64 => max.max(1.0),
        Bitpix::F32 | Bitpix::F64 if max <= 1.0 => 1.0,
        Bitpix::F32 | Bitpix::F64 if max <= 65_535.0 => 65_535.0,
        Bitpix::F32 | Bitpix::F64 => max,
    };
    let k = 1.0 / full;
    data.par_iter_mut()
        .for_each(|v| *v = if v.is_finite() { (*v * k).clamp(0.0, 1.0) } else { 0.0 });
}

fn value_to_string(v: &Value) -> String {
    match v {
        Value::Integer { value, .. } => value.to_string(),
        Value::Float { value, .. } => value.to_string(),
        Value::Logical { value, .. } => if *value { "T" } else { "F" }.to_string(),
        Value::String { value, .. } => value.clone(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::write_fits;

    #[test]
    fn roundtrip_color_f32() {
        let data: Vec<f32> = (0..24).map(|i| i as f32 / 24.0).collect();
        let img = Image::from_planes(4, 2, 3, data).unwrap();
        let mut bytes = Vec::new();
        write_fits(&mut bytes, &img, &[("OBJECT", "'M51'")]).unwrap();
        let f = read_fits_bytes(&bytes).unwrap();
        assert_eq!(f.image, img);
        assert!(f.header.iter().any(|(k, v)| k == "OBJECT" && v.trim() == "M51"));
    }

    #[test]
    fn floats_in_adu_are_rescaled() {
        let img = Image::from_planes(2, 1, 1, vec![0.0, 65_535.0]).unwrap();
        let mut bytes = Vec::new();
        write_fits(&mut bytes, &img, &[]).unwrap();
        let f = read_fits_bytes(&bytes).unwrap();
        assert_eq!(f.image.data(), &[0.0, 1.0]);
        assert_eq!(read_primary(&bytes, Scale::Linear).unwrap().image, img);
    }

    #[test]
    fn unsigned_16_bits_with_bzero() {
        // Un 16 bits non signé est stocké signé avec BZERO = 32768 (convention FITS).
        let mut bytes = Vec::new();
        let mut header = String::new();
        for card in [
            "SIMPLE  =                    T",
            "BITPIX  =                   16",
            "NAXIS   =                    2",
            "NAXIS1  =                    2",
            "NAXIS2  =                    1",
            "BZERO   =                32768",
            "END",
        ] {
            header.push_str(&format!("{card:<80}"));
        }
        header.push_str(&" ".repeat(2880 - header.len()));
        bytes.extend_from_slice(header.as_bytes());
        bytes.extend_from_slice(&(-32768i16).to_be_bytes()); // 0
        bytes.extend_from_slice(&32767i16.to_be_bytes()); // 65535
        bytes.resize(2 * 2880, 0);
        let f = read_fits_bytes(&bytes).unwrap();
        assert_eq!(f.image.data(), &[0.0, 1.0]);
        assert_eq!(read_primary(&bytes, Scale::Linear).unwrap().image, f.image);
    }

    #[test]
    fn rejects_garbage() {
        assert!(read_fits_bytes(b"pas un fits").is_err());
    }
}
