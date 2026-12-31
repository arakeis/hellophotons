//! Lecture d'un fichier TIFF (8, 16 ou 32 bits, mono ou couleur), avec la crate `tiff` (MIT).
//!
//! Le TIFF est un format d'image très répandu. Beaucoup de logiciels d'empilement savent
//! enregistrer en TIFF 16 bits ou 32 bits flottants. Il n'a pas d'en-tête astronomique :
//! l'objet, le capteur, etc. ne sont pas connus (la pré-analyse le dira).

use crate::{ImageFile, ScaleReport, ScaleSource};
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
    let expected = w.checked_mul(h).and_then(|n| n.checked_mul(stored));
    if !matches!(expected, Some(n) if n > 0 && n <= values.len()) {
        return Err(TiffError::Invalid("données incomplètes".into()));
    }
    let plane = w * h;
    let mut data = if planar || stored == 1 {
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
    // Ignorer la transparence avant de mesurer le blanc commun aux canaux.
    let scale = match full {
        Some(white) => ScaleReport::apply(&mut data, ScaleSource::Integer, 0., white, true),
        None => ScaleReport::estimated(&mut data),
    };
    let image = Image::from_planes(w, h, keep, data).map_err(|e| TiffError::Invalid(e.to_string()))?;
    Ok(ImageFile {
        image,
        scale,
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
    fn floating_tiff_preserves_overflow_and_ignores_alpha() {
        let mut bytes = Cursor::new(Vec::new());
        TiffEncoder::new(&mut bytes)
            .unwrap()
            .write_image::<colortype::Gray32Float>(3, 1, &[0., 0.5, 1.02])
            .unwrap();
        assert_eq!(read_tiff_bytes(bytes.get_ref()).unwrap().image.data(), &[0., 0.5, 1.02]);

        let mut bytes = Cursor::new(Vec::new());
        TiffEncoder::new(&mut bytes)
            .unwrap()
            .write_image::<colortype::RGBA32Float>(2, 1, &[-0.1, 0.5, 1.02, 65535., f32::NAN, 1., 0., 65535.])
            .unwrap();
        let f = read_tiff_bytes(bytes.get_ref()).unwrap();
        assert_eq!(f.image.data(), &[-0.1, 0., 0.5, 1., 1.02, 0.]);
        assert_eq!(f.scale.replaced_non_finite, 1);
        assert_eq!(f.scale.divisor, 1.);
    }

    #[test]
    fn wide_float_tiff_uses_one_scale_without_clipping() {
        let mut bytes = Cursor::new(Vec::new());
        TiffEncoder::new(&mut bytes)
            .unwrap()
            .write_image::<colortype::Gray64Float>(4, 1, &[0., 32767.5, 65535., 131070.])
            .unwrap();
        let f = read_tiff_bytes(bytes.get_ref()).unwrap();
        assert_eq!(f.image.data(), &[0., 0.5, 1., 2.]);
        assert_eq!(f.scale.divisor, 65_535.);
    }

    #[test]
    fn rejects_garbage() {
        assert!(read_tiff_bytes(b"pas un tiff").is_err());
    }
}
