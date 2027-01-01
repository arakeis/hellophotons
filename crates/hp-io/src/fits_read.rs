//! Lecture d'un fichier FITS image.
//!
//! - L'en-tête est analysé par la crate `fitsrs`.
//! - Les données sont converties par nous, en parallèle : c'est la partie lourde
//!   (288 Mo pour une image 6 000 × 4 000 en couleur).

use crate::{ScaleReport, ScaleSource};
use fitsrs::hdu::header::Bitpix;
use fitsrs::{Fits, HDU, card::Value};
use hp_core::Image;
use rayon::prelude::*;
use std::io::{BufReader, Cursor, Read, Seek};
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

/// Image lue, conversion effectuée et métadonnées du fichier d'origine.
#[derive(Debug)]
pub struct ImageFile {
    pub image: Image,
    pub scale: ScaleReport,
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

/// Description du HDU primaire, vérifiée sans décoder ses pixels.
pub struct FitsHeader {
    pub width: usize,
    pub height: usize,
    pub channels: usize,
    pub keywords: Vec<(String, String)>,
}

type Primary = fitsrs::fits::HDU<fitsrs::hdu::header::extension::image::Image>;

/// Le tampon fait exactement un bloc FITS. Même l’en-tête d’un fichier
/// incompatible doit signaler des pixels tronqués.
pub fn read_fits_header(input: impl Read + Seek + std::fmt::Debug, len: u64) -> Result<FitsHeader, ReadError> {
    let (_, info, _) = primary(BufReader::with_capacity(2880, input), len)?;
    Ok(info)
}

fn primary(
    input: impl Read + Seek + std::fmt::Debug,
    len: u64,
) -> Result<(Primary, FitsHeader, std::ops::Range<usize>), ReadError> {
    let mut fits = Fits::from_reader(input);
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
    let end = start.checked_add(size).ok_or_else(overflow)?;
    if end as u64 > len {
        return Err(ReadError::NotFits("données tronquées".into()));
    }
    let info = FitsHeader {
        width: w,
        height: h,
        channels: c,
        keywords: header
            .iter()
            .map(|(k, v)| (k.to_string(), value_to_string(v)))
            .collect(),
    };
    Ok((hdu, info, start..end))
}

fn read_primary(bytes: &[u8], scale: Scale) -> Result<FitsFile, ReadError> {
    let (hdu, info, range) = primary(Cursor::new(bytes), bytes.len() as u64)?;
    let header = hdu.get_header();
    let bitpix = header.get_xtension().get_bitpix();
    let raw = &bytes[range];

    // BZERO et BSCALE : la valeur physique vaut BZERO + BSCALE × valeur stockée.
    let num = |k: &str, default: f64| match header.get(k) {
        Some(Value::Integer { value, .. }) => *value as f64,
        Some(Value::Float { value, .. }) => *value,
        _ => default,
    };
    let (bzero, bscale) = (num("BZERO", 0.0), num("BSCALE", 1.0));

    let mut data = decode(raw, bitpix, bzero, bscale);
    let floating = matches!(bitpix, Bitpix::F32 | Bitpix::F64);
    let scale = if matches!(scale, Scale::Sensor) {
        if !floating && let Some(Value::Integer { value, .. }) = header.get("BLANK") {
            let blank = bzero as f32 + bscale as f32 * *value as f32;
            data.iter_mut().filter(|v| **v == blank).for_each(|v| *v = f32::NAN);
        }
        ScaleReport::identity(ScaleSource::Sensor)
    } else if floating && matches!(scale, Scale::Linear) {
        ScaleReport::identity(ScaleSource::Linear)
    } else if floating && header.get("HPWHITE").is_some() {
        let white = num("HPWHITE", f64::NAN) as f32;
        if !hp_core::scale::valid_white(white) {
            return Err(ReadError::NotFits("blanc de référence HPWHITE invalide".into()));
        }
        ScaleReport::apply(&mut data, ScaleSource::Header, 0., white, false)
    } else if matches!(header.get("HPSTACK"), Some(Value::Logical { value: true, .. })) {
        // Les anciens empilements sont déjà convertis. HPSCALE indique
        // le facteur appliqué à l'intégration, à ne jamais réappliquer.
        ScaleReport::apply(&mut data, ScaleSource::Header, 0., 1., false)
    } else if floating {
        ScaleReport::estimated(&mut data)
    } else {
        let full = match bitpix {
            Bitpix::U8 => 255.0,
            Bitpix::I16 => 65_535.0,
            _ => data
                .par_iter()
                .copied()
                .filter(|v| v.is_finite())
                .reduce(|| 1.0, f32::max),
        };
        ScaleReport::apply(&mut data, ScaleSource::Integer, 0., full, true)
    };
    let image = Image::from_planes(info.width, info.height, info.channels, data)
        .map_err(|e| ReadError::NotFits(e.to_string()))?;
    Ok(ImageFile {
        image,
        scale,
        header: info.keywords,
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
        // Appliquer les coefficients avant de réduire la précision. En particulier
        // un stockage 64 bits peut dépasser f32 avant multiplication par BSCALE.
        Bitpix::F64 => raw
            .par_chunks_exact(8)
            .map(|b| (bzero + bscale * f64::from_be_bytes(b.try_into().unwrap())) as f32)
            .collect(),
    }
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
    fn primary_header_stops_before_pixels_and_checks_length() {
        let image = Image::black(90, 90, 1).unwrap();
        let mut bytes = vec![];
        let mut cards = vec![("HISTORY1", "'test'"); 40];
        cards.push(("INSTRUME", "'ASI290MC'"));
        write_fits(&mut bytes, &image, &cards).unwrap();
        let mut cursor = Cursor::new(&bytes);
        let info = read_fits_header(&mut cursor, bytes.len() as u64).unwrap();
        assert_eq!(cursor.position(), 5760);
        assert_eq!((info.width, info.height, info.channels), (90, 90, 1));
        assert_eq!(info.keywords, read_sensor_fits(&bytes).unwrap().header);
        assert!(matches!(
            read_fits_header(Cursor::new(&bytes), 5760 + 90 * 90 * 4 - 1),
            Err(ReadError::NotFits(_))
        ));
    }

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

    // Simule un ancien fichier ou un producteur tiers sans mot-clé HPWHITE.
    fn unmarked(img: &Image, extra: &[(&str, &str)]) -> Vec<u8> {
        let mut bytes = Vec::new();
        write_fits(&mut bytes, img, extra).unwrap();
        bytes[..2880]
            .as_chunks_mut::<80>()
            .0
            .iter_mut()
            .find(|card| card.starts_with(b"HPWHITE "))
            .unwrap()
            .fill(b' ');
        bytes
    }

    #[test]
    fn floats_in_adu_are_rescaled() {
        let img = Image::from_planes(2, 1, 1, vec![0.0, 65_535.0]).unwrap();
        let bytes = unmarked(&img, &[]);
        let f = read_fits_bytes(&bytes).unwrap();
        assert_eq!(f.image.data(), &[0.0, 1.0]);
        assert_eq!(f.scale.divisor, 65_535.);
        assert_eq!(read_primary(&bytes, Scale::Linear).unwrap().image, img);
        assert_eq!(read_sensor_fits(&bytes).unwrap().image, img);
    }

    #[test]
    fn slight_overshoot_and_isolated_peak_preserve_the_sky() {
        for peak in [1.02, 65_535., 1e9] {
            let img = Image::from_planes(3, 1, 1, vec![0., 0.5, peak]).unwrap();
            let f = read_fits_bytes(&unmarked(&img, &[])).unwrap();
            assert_eq!(f.image, img);
            assert_eq!(f.scale, ScaleReport::identity(ScaleSource::Estimated));
        }
    }

    #[test]
    fn declared_white_and_legacy_stack_override_estimation() {
        let img = Image::from_planes(3, 1, 1, vec![-0.1, 3., 5.]).unwrap();
        let mut bytes = Vec::new();
        write_fits(&mut bytes, &img, &[("HPWHITE", "65535")]).unwrap();
        assert_eq!(
            bytes[..2880]
                .as_chunks::<80>()
                .0
                .iter()
                .filter(|c| c.starts_with(b"HPWHITE "))
                .count(),
            1
        );
        let old = unmarked(&img, &[("HPSTACK", "T"), ("HPSCALE", "65535")]);
        for data in [bytes, old] {
            let f = read_fits_bytes(&data).unwrap();
            assert_eq!(f.image, img);
            assert_eq!(f.scale, ScaleReport::identity(ScaleSource::Header));
        }
    }

    #[test]
    fn white_applies_after_physical_scaling_and_only_on_import() {
        let img = Image::from_planes(3, 1, 1, vec![0., 1., 2.]).unwrap();
        let mut bytes = Vec::new();
        crate::write_fits_with_white(&mut bytes, &img, &[("BZERO", "-1"), ("BSCALE", "2")], 2.).unwrap();
        assert_eq!(read_fits_bytes(&bytes).unwrap().image.data(), &[-0.5, 0.5, 1.5]);
        assert_eq!(read_sensor_fits(&bytes).unwrap().image.data(), &[-1., 1., 3.]);
        let card = bytes[..2880]
            .as_chunks_mut::<80>()
            .0
            .iter_mut()
            .find(|c| c.starts_with(b"HPWHITE "))
            .unwrap();
        card.copy_from_slice(format!("{:<80}", "HPWHITE =                    0").as_bytes());
        assert!(read_fits_bytes(&bytes).is_err());
    }

    #[test]
    fn invalid_samples_are_reported_but_remain_missing_for_calibration() {
        let img = Image::from_planes(
            6,
            1,
            1,
            vec![-0.1, 0.5, 1.02, f32::NAN, f32::INFINITY, f32::NEG_INFINITY],
        )
        .unwrap();
        let bytes = unmarked(&img, &[]);
        let f = read_fits_bytes(&bytes).unwrap();
        assert_eq!(f.image.data(), &[-0.1, 0.5, 1.02, 0., 0., 0.]);
        assert_eq!(f.scale.replaced_non_finite, 3);
        assert!(read_sensor_fits(&bytes).unwrap().image.data()[3].is_nan());
    }

    #[test]
    fn fits64_physical_values_are_scaled_before_narrowing() {
        let mut bytes = unmarked(&Image::black(3, 1, 1).unwrap(), &[("BSCALE", "1.0E-40")]);
        let card = bytes[..2880]
            .as_chunks_mut::<80>()
            .0
            .iter_mut()
            .find(|c| c.starts_with(b"BITPIX "))
            .unwrap();
        card.copy_from_slice(format!("{:<80}", "BITPIX  =                  -64").as_bytes());
        for (i, v) in [0.0f64, 0.5e40, 1.02e40].into_iter().enumerate() {
            bytes[2880 + i * 8..2888 + i * 8].copy_from_slice(&v.to_be_bytes());
        }
        let f = read_fits_bytes(&bytes).unwrap();
        assert_eq!(f.image.data(), &[0., 0.5, 1.02]);
        assert_eq!(f.scale.replaced_non_finite, 0);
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
