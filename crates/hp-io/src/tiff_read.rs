//! Lecture d'un fichier TIFF (8, 16 ou 32 bits, mono ou couleur), avec la crate `tiff` (MIT).
//!
//! Le TIFF est un format d'image très répandu. Beaucoup de logiciels d'empilement savent
//! enregistrer en TIFF 16 bits ou 32 bits flottants. Il n'a pas d'en-tête astronomique :
//! l'objet, le capteur, etc. ne sont pas connus (la pré-analyse le dira).

use crate::fits_read::ImageFile;
use hp_core::Image;
use rayon::prelude::*;
use std::io::{Cursor, Read, Seek};
use std::path::Path;
use thiserror::Error;
use tiff::ColorType;
use tiff::decoder::{Decoder, DecodingResult, Limits};
use tiff::tags::Tag;

#[derive(Debug, Error)]
pub enum TiffError {
    #[error("lecture du fichier impossible : {0}")]
    Io(#[from] std::io::Error),
    #[error("ce fichier n'est pas un TIFF lisible : {0}")]
    Invalid(String),
    #[error("TIFF non pris en charge : {0}")]
    Unsupported(String),
}

impl From<tiff::TiffError> for TiffError {
    fn from(e: tiff::TiffError) -> Self {
        TiffError::Invalid(e.to_string())
    }
}

/// Lit un TIFF depuis le disque.
pub fn read_tiff(path: &Path) -> Result<ImageFile, TiffError> {
    let bytes = std::fs::read(path)?;
    read_tiff_bytes(&bytes)
}

/// Lit un TIFF déjà en mémoire. Seule la première image du fichier est lue.
pub fn read_tiff_bytes(bytes: &[u8]) -> Result<ImageFile, TiffError> {
    read_from(Cursor::new(bytes))
}

fn read_from<R: Read + Seek>(r: R) -> Result<ImageFile, TiffError> {
    // Les images d'astronomie dépassent souvent la limite par défaut (256 Mo).
    let mut dec = Decoder::new(r)?.with_limits(Limits::unlimited());
    let (w, h) = dec.dimensions()?;
    let (w, h) = (w as usize, h as usize);
    // Nombre de canaux stockés, et nombre de canaux gardés (la transparence est ignorée).
    let (stored, keep) = match dec.colortype()? {
        ColorType::Gray(_) => (1, 1),
        ColorType::GrayA(_) => (2, 1),
        ColorType::RGB(_) => (3, 3),
        ColorType::RGBA(_) => (4, 3),
        other => return Err(TiffError::Unsupported(format!("couleurs {other:?}"))),
    };
    // Rangement : « chunky » (R V B R V B…) par défaut, ou par plans (tout le R, puis le V…).
    let planar = dec.find_tag_unsigned::<u16>(Tag::PlanarConfiguration)? == Some(2);

    let mut result = DecodingResult::U8(Vec::new());
    dec.read_image_to_buffer(&mut result)?;
    let (mut values, full) = to_f32(result)?;
    if values.len() < w * h * stored {
        return Err(TiffError::Invalid("données incomplètes".into()));
    }
    // Ramène entre 0 et 1 : par la valeur maximale du type, ou, pour les flottants,
    // par le maximum de l'image s'il dépasse 1 (certains logiciels écrivent entre 0 et 65 535).
    let full = full.unwrap_or_else(|| {
        let max = values
            .par_iter()
            .copied()
            .filter(|v| v.is_finite())
            .reduce(|| 0.0, f32::max);
        if max <= 1.0 {
            1.0
        } else if max <= 65_535.0 {
            65_535.0
        } else {
            max
        }
    });
    let k = 1.0 / full;
    values
        .par_iter_mut()
        .for_each(|v| *v = if v.is_finite() { (*v * k).clamp(0.0, 1.0) } else { 0.0 });

    let plane = w * h;
    let data = if planar || stored == 1 {
        values.truncate(plane * keep);
        values
    } else {
        let mut out = vec![0.0f32; plane * keep];
        out.par_chunks_mut(plane).enumerate().for_each(|(c, dst)| {
            for (i, d) in dst.iter_mut().enumerate() {
                *d = values[i * stored + c];
            }
        });
        out
    };
    let image = Image::from_planes(w, h, keep, data).map_err(|e| TiffError::Invalid(e.to_string()))?;
    Ok(ImageFile {
        image,
        header: Vec::new(),
        properties: Vec::new(),
    })
}

/// Convertit les valeurs en `f32`. Renvoie aussi la valeur maximale du type (None pour les flottants).
fn to_f32(r: DecodingResult) -> Result<(Vec<f32>, Option<f32>), TiffError> {
    Ok(match r {
        DecodingResult::U8(v) => (v.into_par_iter().map(f32::from).collect(), Some(255.0)),
        DecodingResult::U16(v) => (v.into_par_iter().map(f32::from).collect(), Some(65_535.0)),
        DecodingResult::U32(v) => (v.into_par_iter().map(|x| x as f32).collect(), Some(u32::MAX as f32)),
        DecodingResult::F32(v) => (v, None),
        DecodingResult::F64(v) => (v.into_par_iter().map(|x| x as f32).collect(), None),
        _ => return Err(TiffError::Unsupported("format de pixel".into())),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiff::encoder::{TiffEncoder, colortype};

    #[test]
    fn rgb16_is_split_into_planes() {
        // 2 pixels : (0, 65535, 0) puis (65535, 0, 65535).
        let mut bytes = Cursor::new(Vec::new());
        TiffEncoder::new(&mut bytes)
            .unwrap()
            .write_image::<colortype::RGB16>(2, 1, &[0, 65535, 0, 65535, 0, 65535])
            .unwrap();
        let f = read_tiff_bytes(bytes.get_ref()).unwrap();
        assert_eq!(f.image.channels(), 3);
        assert_eq!(f.image.plane(0), &[0.0, 1.0]);
        assert_eq!(f.image.plane(1), &[1.0, 0.0]);
    }

    #[test]
    fn gray8_and_float32() {
        let mut bytes = Cursor::new(Vec::new());
        TiffEncoder::new(&mut bytes)
            .unwrap()
            .write_image::<colortype::Gray8>(2, 1, &[0, 255])
            .unwrap();
        assert_eq!(read_tiff_bytes(bytes.get_ref()).unwrap().image.data(), &[0.0, 1.0]);

        let mut bytes = Cursor::new(Vec::new());
        TiffEncoder::new(&mut bytes)
            .unwrap()
            .write_image::<colortype::Gray32Float>(2, 1, &[0.25, 0.5])
            .unwrap();
        assert_eq!(read_tiff_bytes(bytes.get_ref()).unwrap().image.data(), &[0.25, 0.5]);
    }

    #[test]
    fn rejects_garbage() {
        assert!(read_tiff_bytes(b"pas un tiff").is_err());
    }
}
