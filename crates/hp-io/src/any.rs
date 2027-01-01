//! Ouvrir ou enregistrer une image sans se soucier du format : on regarde l'extension du fichier.

use crate::{ImageFile, ReadError, TiffError, WriteError, XisfError, XisfOptions};
use hp_core::Image;
use std::fs::File;
use std::io::BufWriter;
use std::path::Path;
use thiserror::Error;

/// Les formats que l'appli sait lire et écrire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Fits,
    Xisf,
    /// Lecture seulement.
    Tiff,
}

impl Format {
    /// Le format d'après l'extension (`.fits`, `.fit`, `.fts`, `.xisf`), en ignorant la casse.
    pub fn from_path(path: &Path) -> Option<Self> {
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        match ext.as_str() {
            "fits" | "fit" | "fts" => Some(Format::Fits),
            "xisf" => Some(Format::Xisf),
            "tif" | "tiff" => Some(Format::Tiff),
            _ => None,
        }
    }
}

#[derive(Debug, Error)]
pub enum OpenError {
    #[error(transparent)]
    Fits(#[from] ReadError),
    #[error(transparent)]
    Xisf(#[from] XisfError),
    #[error(transparent)]
    Tiff(#[from] TiffError),
    #[error("format de fichier non pris en charge (FITS, XISF ou TIFF attendu)")]
    UnknownFormat,
}

#[derive(Debug, Error)]
pub enum SaveError {
    #[error(transparent)]
    Fits(#[from] WriteError),
    #[error("écriture impossible : {0}")]
    Io(#[from] std::io::Error),
    #[error("format de fichier non pris en charge (FITS ou XISF attendu)")]
    UnknownFormat,
}

/// Ouvre un FITS, un XISF ou un TIFF.
pub fn read_image(path: &Path) -> Result<ImageFile, OpenError> {
    match Format::from_path(path) {
        Some(Format::Fits) => Ok(crate::read_fits(path)?),
        Some(Format::Xisf) => Ok(crate::read_xisf(path)?),
        Some(Format::Tiff) => Ok(crate::read_tiff(path)?),
        None => Err(OpenError::UnknownFormat),
    }
}

/// Mots-clés qui décrivent la forme des données : ils sont recalculés à l'écriture, jamais recopiés.
const STRUCTURAL: &[&str] = &["SIMPLE", "BITPIX", "EXTEND", "BZERO", "BSCALE", "HPWHITE", "END"];

fn keep(key: &str) -> bool {
    !(STRUCTURAL.contains(&key) || key.starts_with("NAXIS") || key.is_empty())
}

/// Enregistre une image en FITS (flottants 32 bits) ou en XISF, en gardant les mots-clés utiles.
pub fn save_image(path: &Path, img: &Image, header: &[(String, String)]) -> Result<(), SaveError> {
    let format = match Format::from_path(path) {
        Some(Format::Tiff) | None => return Err(SaveError::UnknownFormat),
        Some(f) => f,
    };
    let header: Vec<(String, String)> = header.iter().filter(|(k, _)| keep(k)).cloned().collect();
    let mut out = BufWriter::new(File::create(path)?);
    match format {
        Format::Xisf => crate::write_xisf(&mut out, img, &header, XisfOptions::default())?,
        Format::Tiff => unreachable!("refusé plus haut"),
        Format::Fits => {
            // FITS : on ne garde que les mots-clés que la norme accepte (8 caractères, ASCII).
            let values: Vec<(String, String)> = header
                .iter()
                .filter(|(k, v)| k.len() <= 8 && v.is_ascii() && v.len() <= 68)
                .map(|(k, v)| (k.clone(), crate::xisf_write::fits_value(v)))
                .collect();
            let refs: Vec<(&str, &str)> = values.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
            crate::write_fits(&mut out, img, &refs)?;
        }
    }
    use std::io::Write;
    out.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_and_reopen_both_formats() {
        let dir = std::env::temp_dir().join(format!("hp-io-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let img = Image::from_planes(3, 2, 3, (0..18).map(|i| (i as f32 - 1.) / 3.).collect()).unwrap();
        let header = vec![
            ("SIMPLE".to_string(), "T".to_string()),
            ("HPWHITE".to_string(), "65535".to_string()),
            ("NAXIS1".to_string(), "99".to_string()),
            ("OBJECT".to_string(), "M51".to_string()),
            ("EXPTIME".to_string(), "180".to_string()),
        ];
        for name in ["a.xisf", "b.FITS"] {
            let path = dir.join(name);
            save_image(&path, &img, &header).unwrap();
            let f = read_image(&path).unwrap();
            assert_eq!(f.image, img, "{name}");
            let get = |k: &str| {
                f.header
                    .iter()
                    .find(|(key, _)| key == k)
                    .map(|(_, v)| v.trim().to_string())
            };
            assert_eq!(get("OBJECT").as_deref(), Some("M51"), "{name}");
            assert_ne!(
                get("NAXIS1").as_deref(),
                Some("99"),
                "{name} : forme recalculée, pas recopiée"
            );
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn unknown_extension() {
        assert!(matches!(read_image(Path::new("x.png")), Err(OpenError::UnknownFormat)));
    }
}
