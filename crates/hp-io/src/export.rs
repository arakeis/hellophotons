//! Export de l'image finale (étape 10) : PNG et JPEG 8 bits, TIFF 16 bits, FITS et XISF 32 bits.
//!
//! Une image de travail garde ses valeurs en nombres à virgule (32 bits), de 0 à 1.
//! Les formats de partage n'acceptent que des entiers : 0 à 255 (8 bits) ou 0 à 65 535 (16 bits).
//! Pour passer de l'un à l'autre, on multiplie et on arrondit. En 8 bits, on ajoute un léger
//! **tramage** : un bruit de moins d'un niveau qui casse les bandes visibles dans les dégradés du ciel.

use crate::{SaveError, save_image};
use hp_core::Image;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use thiserror::Error;

/// Les formats d'export proposés à l'étape 10.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    Png,
    Jpeg,
    Tiff16,
    Fits,
    Xisf,
}

impl ExportFormat {
    pub fn extension(self) -> &'static str {
        match self {
            ExportFormat::Png => "png",
            ExportFormat::Jpeg => "jpg",
            ExportFormat::Tiff16 => "tif",
            ExportFormat::Fits => "fits",
            ExportFormat::Xisf => "xisf",
        }
    }

    /// Le nom montré à l'utilisateur (historique, panneau).
    pub fn label(self) -> &'static str {
        match self {
            ExportFormat::Png => "PNG",
            ExportFormat::Jpeg => "JPEG",
            ExportFormat::Tiff16 => "TIFF 16 bits",
            ExportFormat::Fits => "FITS 32 bits",
            ExportFormat::Xisf => "XISF 32 bits",
        }
    }

    /// `base` + « . » + l'extension. On ajoute l'extension au lieu de la remplacer :
    /// un nom comme « M51 v1.2 » garde son « .2 ».
    pub fn path(self, base: &Path) -> PathBuf {
        let mut s = base.as_os_str().to_owned();
        s.push(".");
        s.push(self.extension());
        PathBuf::from(s)
    }
}

#[derive(Debug, Error)]
pub enum ExportError {
    #[error("écriture impossible : {0}")]
    Io(#[from] io::Error),
    #[error("PNG : {0}")]
    Png(#[from] png::EncodingError),
    #[error("JPEG : {0}")]
    Jpeg(#[from] jpeg_encoder::EncodingError),
    #[error("TIFF : {0}")]
    Tiff(#[from] tiff::TiffError),
    #[error(transparent)]
    Save(#[from] SaveError),
    #[error("image trop grande pour le JPEG (65 535 pixels de côté au plus)")]
    TooLarge,
}

/// Un nombre pseudo-aléatoire entre 0 et 1, toujours le même pour un même indice
/// (l'export est reproductible : deux exports identiques donnent deux fichiers identiques).
fn noise(i: usize) -> f32 {
    // « SplitMix64 » : un mélange de bits simple et rapide.
    let mut z = (i as u64).wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 40) as f32 / (1u64 << 24) as f32
}

/// Pixels en 8 bits, entrelacés (R, V, B, R, V, B…), avec tramage.
/// `v × 255 + bruit`, puis on garde la partie entière : l'écart avec la vraie valeur reste
/// sous un niveau, et en moyenne il est nul (pas de dérive de luminosité).
pub fn to_u8(img: &Image) -> Vec<u8> {
    let (n, len) = (img.channels(), img.plane_len());
    (0..len * n)
        .into_par_iter()
        .map(|k| {
            let (i, c) = (k / n, k % n);
            let v = img.plane(c)[i].clamp(0.0, 1.0) * 255.0 + noise(k);
            v.floor().min(255.0) as u8
        })
        .collect()
}

/// Pixels en 16 bits, entrelacés, arrondis au plus proche (65 536 niveaux : pas besoin de tramage).
pub fn to_u16(img: &Image) -> Vec<u16> {
    let (n, len) = (img.channels(), img.plane_len());
    (0..len * n)
        .into_par_iter()
        .map(|k| (img.plane(k % n)[k / n].clamp(0.0, 1.0) * 65_535.0).round() as u16)
        .collect()
}

/// PNG 8 bits, marqué sRGB.
pub fn write_png<W: Write>(out: W, img: &Image) -> Result<(), ExportError> {
    let mut enc = png::Encoder::new(out, img.width() as u32, img.height() as u32);
    enc.set_color(if img.channels() == 1 {
        png::ColorType::Grayscale
    } else {
        png::ColorType::Rgb
    });
    enc.set_depth(png::BitDepth::Eight);
    enc.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
    let mut w = enc.write_header()?;
    w.write_image_data(&to_u8(img))?;
    w.finish()?;
    Ok(())
}

/// JPEG 8 bits, qualité de 1 à 100.
pub fn write_jpeg<W: Write>(out: W, img: &Image, quality: u8) -> Result<(), ExportError> {
    let (w, h) = (u16::try_from(img.width()), u16::try_from(img.height()));
    let (Ok(w), Ok(h)) = (w, h) else {
        return Err(ExportError::TooLarge);
    };
    let color = if img.channels() == 1 {
        jpeg_encoder::ColorType::Luma
    } else {
        jpeg_encoder::ColorType::Rgb
    };
    jpeg_encoder::Encoder::new(out, quality.clamp(1, 100)).encode(&to_u8(img), w, h, color)?;
    Ok(())
}

/// TIFF 16 bits sans compression.
pub fn write_tiff16<W: Write + io::Seek>(out: W, img: &Image) -> Result<(), ExportError> {
    use tiff::encoder::{TiffEncoder, colortype};
    let mut enc = TiffEncoder::new(out)?;
    let (w, h, data) = (img.width() as u32, img.height() as u32, to_u16(img));
    if img.channels() == 1 {
        enc.write_image::<colortype::Gray16>(w, h, &data)?;
    } else {
        enc.write_image::<colortype::RGB16>(w, h, &data)?;
    }
    Ok(())
}

/// Écrit l'image dans chaque format demandé : `base` + l'extension du format.
/// Les fichiers sont écrits en parallèle. Renvoie les chemins créés, dans l'ordre des formats.
pub fn export(
    base: &Path,
    img: &Image,
    header: &[(String, String)],
    formats: &[ExportFormat],
    jpeg_quality: u8,
) -> Result<Vec<PathBuf>, ExportError> {
    formats
        .par_iter()
        .map(|&f| {
            let path = f.path(base);
            match f {
                ExportFormat::Fits | ExportFormat::Xisf => save_image(&path, img, header)?,
                ExportFormat::Png => write_png(BufWriter::new(File::create(&path)?), img)?,
                ExportFormat::Jpeg => write_jpeg(BufWriter::new(File::create(&path)?), img, jpeg_quality)?,
                ExportFormat::Tiff16 => write_tiff16(BufWriter::new(File::create(&path)?), img)?,
            }
            Ok(path)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un dégradé en couleur, avec des valeurs hors de 0–1 aux bords.
    fn gradient(w: usize, h: usize, n: usize) -> Image {
        let mut data = Vec::with_capacity(w * h * n);
        for c in 0..n {
            for y in 0..h {
                for x in 0..w {
                    data.push((x as f32 / (w - 1) as f32) * 1.1 - 0.05 + 0.02 * c as f32 + 0.001 * y as f32);
                }
            }
        }
        Image::from_planes(w, h, n, data).unwrap()
    }

    fn expected_u8(img: &Image, k: usize) -> f32 {
        let n = img.channels();
        img.plane(k % n)[k / n].clamp(0.0, 1.0) * 255.0
    }

    #[test]
    fn tramage_ecart_sous_un_niveau_et_sans_derive() {
        let img = gradient(300, 40, 3);
        let q = to_u8(&img);
        let mut sum = 0.0f64;
        for (k, &v) in q.iter().enumerate() {
            let e = v as f32 - expected_u8(&img, k);
            assert!(e.abs() < 1.0, "écart {e} au pixel {k}");
            sum += e as f64;
        }
        // En moyenne, le tramage n'éclaircit ni n'assombrit (biais < 0,05 niveau).
        assert!((sum / q.len() as f64).abs() < 0.05);
        // Reproductible.
        assert_eq!(q, to_u8(&img));
    }

    #[test]
    fn png_relu_identique() {
        for n in [1, 3] {
            let img = gradient(64, 20, n);
            let mut buf = Vec::new();
            write_png(&mut buf, &img).unwrap();
            let dec = png::Decoder::new(io::Cursor::new(buf));
            let mut r = dec.read_info().unwrap();
            let mut px = vec![0; r.output_buffer_size().unwrap()];
            let info = r.next_frame(&mut px).unwrap();
            assert_eq!((info.width, info.height), (64, 20));
            assert_eq!(&px[..info.buffer_size()], &to_u8(&img)[..]);
            assert!(r.info().srgb.is_some(), "bloc sRGB absent");
        }
    }

    #[test]
    fn jpeg_relu_proche() {
        let img = gradient(96, 48, 3);
        let mut buf = Vec::new();
        write_jpeg(&mut buf, &img, 95).unwrap();
        let mut dec = jpeg_decoder::Decoder::new(io::Cursor::new(buf));
        let px = dec.decode().unwrap();
        let info = dec.info().unwrap();
        assert_eq!((info.width, info.height), (96, 48));
        let err: f64 = px
            .iter()
            .enumerate()
            .map(|(k, &v)| (v as f32 - expected_u8(&img, k)).abs() as f64)
            .sum::<f64>()
            / px.len() as f64;
        assert!(err < 2.0, "écart moyen {err} niveaux");
    }

    #[test]
    fn tiff16_relu_exact() {
        for n in [1, 3] {
            let img = gradient(50, 10, n);
            let mut buf = io::Cursor::new(Vec::new());
            write_tiff16(&mut buf, &img).unwrap();
            let back = crate::read_tiff_bytes(buf.get_ref()).unwrap().image;
            assert_eq!((back.width(), back.height(), back.channels()), (50, 10, n));
            for c in 0..n {
                for (a, b) in img.plane(c).iter().zip(back.plane(c)) {
                    let want = (a.clamp(0.0, 1.0) * 65_535.0).round() / 65_535.0;
                    assert!((want - b).abs() < 1e-6);
                }
            }
        }
    }

    #[test]
    fn export_ecrit_un_fichier_par_format() {
        let dir = std::env::temp_dir().join(format!("hp-export-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // Une image étirée est entre 0 et 1 : c'est ce qu'on exporte.
        let mut img = gradient(40, 30, 3);
        for c in 0..3 {
            img.plane_mut(c).iter_mut().for_each(|v| *v = v.clamp(0.0, 1.0));
        }
        let all = [
            ExportFormat::Png,
            ExportFormat::Jpeg,
            ExportFormat::Tiff16,
            ExportFormat::Fits,
            ExportFormat::Xisf,
        ];
        let files = export(&dir.join("M51"), &img, &[], &all, 92).unwrap();
        let names: Vec<_> = files
            .iter()
            .map(|p| p.file_name().unwrap().to_str().unwrap().to_owned())
            .collect();
        assert_eq!(names, ["M51.png", "M51.jpg", "M51.tif", "M51.fits", "M51.xisf"]);
        for p in &files {
            assert!(std::fs::metadata(p).unwrap().len() > 0);
        }
        // FITS et XISF gardent les 32 bits flottants tels quels.
        for p in &files[3..] {
            let back = crate::read_image(p).unwrap().image;
            assert_eq!(back.data(), img.data());
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
