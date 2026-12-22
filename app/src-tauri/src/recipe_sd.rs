//! Aperçus autonomes des résultats validés. Jamais utilisés comme entrée d'un traitement.
use base64::{Engine, engine::general_purpose::STANDARD};
use hp_core::{Image, recipe::SdPreview};
use hp_preview::DisplayStretch;
use jpeg_encoder::{ColorType, Encoder};
use rayon::prelude::*;
use std::sync::Arc;

use crate::project::Shown;

const LONG_EDGE: usize = 960;
const JPEG_QUALITY: u8 = 88;

pub fn shown(frame: &Shown, linear: bool) -> Option<Arc<SdPreview>> {
    encode(frame.image(), linear.then_some(&frame.stretch))
}

pub fn export(painted: &Image) -> Option<Arc<SdPreview>> {
    encode(painted, None)
}

// Réduction par aire avant l'étirement d'écran. Un échantillonnage ponctuel
// ferait disparaître des étoiles et rendrait les comparaisons trompeuses.
struct Span {
    start: usize,
    end: usize,
    first: f32,
    last: f32,
}
impl Span {
    fn axis(src: usize, dst: usize) -> Vec<Self> {
        (0..dst)
            .map(|i| {
                let lo = i * src;
                let hi = lo + src;
                Self {
                    start: lo / dst,
                    end: hi.div_ceil(dst),
                    first: 1. - (lo % dst) as f32 / dst as f32,
                    last: ((hi - 1) % dst + 1) as f32 / dst as f32,
                }
            })
            .collect()
    }
    fn sum(&self, line: &[f32]) -> f32 {
        if self.end == self.start + 1 {
            return line[self.start];
        }
        line[self.start] * self.first
            + line[self.end - 1] * self.last
            + line[self.start + 1..self.end - 1].iter().sum::<f32>()
    }
}

fn encode(img: &Image, stretch: Option<&DisplayStretch>) -> Option<Arc<SdPreview>> {
    let (w, h, c) = (img.width(), img.height(), img.channels());
    let long = w.max(h);
    let scaled = |n: usize| ((n * long.min(LONG_EDGE) + long / 2) / long).max(1);
    let (width, height) = (scaled(w), scaled(h));
    let cols = Span::axis(w, width);
    let rows = Span::axis(h, height);
    let norm = (width * height) as f32 / (w * h) as f32;
    let mut pixels = vec![0u8; width * height * c];
    pixels.par_chunks_mut(width * c).zip(&rows).for_each_init(
        || vec![0f32; width],
        |sums, (out, row)| {
            for ch in 0..c {
                let plane = img.plane(ch);
                sums.fill(0.);
                for y in row.start..row.end {
                    let weight = if y == row.start {
                        row.first
                    } else if y + 1 == row.end {
                        row.last
                    } else {
                        1.
                    };
                    let line = &plane[y * w..(y + 1) * w];
                    for (sum, col) in sums.iter_mut().zip(&cols) {
                        *sum += col.sum(line) * weight;
                    }
                }
                for (pixel, &sum) in out.chunks_exact_mut(c).zip(sums.iter()) {
                    let v = sum * norm;
                    pixel[ch] = match stretch {
                        Some(lut) => lut.apply(ch, v),
                        None => (v.clamp(0., 1.) * 255.).round() as u8,
                    };
                }
            }
        },
    );
    let mut jpeg = Vec::new();
    let color = if c == 1 { ColorType::Luma } else { ColorType::Rgb };
    if let Err(err) = Encoder::new(&mut jpeg, JPEG_QUALITY).encode(&pixels, width as u16, height as u16, color) {
        eprintln!("Aperçu de recette indisponible — {err}");
        return None;
    }
    let mut data_url = String::from("data:image/jpeg;base64,");
    STANDARD.encode_string(jpeg, &mut data_url);
    Some(Arc::new(SdPreview {
        width,
        height,
        screen_stretch: stretch.is_some(),
        data_url,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::{Project, file};
    use hp_core::{Params, Recipe};
    use hp_io::ExportFormat;

    fn decode(preview: &SdPreview) -> Vec<u8> {
        let bytes = STANDARD
            .decode(preview.data_url.strip_prefix("data:image/jpeg;base64,").unwrap())
            .unwrap();
        let mut decoder = jpeg_decoder::Decoder::new(bytes.as_slice());
        let data = decoder.decode().unwrap();
        let info = decoder.info().unwrap();
        assert_eq!(
            (info.width as usize, info.height as usize),
            (preview.width, preview.height)
        );
        data
    }

    #[test]
    fn proportional_area_reduction_preserves_light_and_small_images() {
        for (w, h, expected) in [
            (1921, 1081, (960, 540)),
            (600, 1800, (320, 960)),
            (1, 1, (1, 1)),
            (481, 360, (481, 360)),
        ] {
            let image = Image::from_planes(w, h, 1, vec![0.4; w * h]).unwrap();
            let preview = export(&image).unwrap();
            assert_eq!((preview.width, preview.height), expected);
            assert!(decode(&preview).iter().all(|&x| x.abs_diff(102) <= 1));
        }
        let striped = Image::from_planes(1920, 4, 1, (0..1920 * 4).map(|i| (i % 2) as f32).collect()).unwrap();
        assert!(decode(&export(&striped).unwrap()).iter().all(|&x| x.abs_diff(128) <= 1));
    }

    #[test]
    fn display_curve_adjustments_and_export_are_distinct() {
        let frame = |v| Image::from_planes(64, 64, 1, vec![v; 4096]).unwrap();
        let sky = Image::from_planes(64, 64, 1, (0..4096).map(|i| 0.006 + i as f32 / 512000.).collect()).unwrap();
        let mut p = Project::open("test.fits".into(), sky);
        let target = p.current.stretch.apply(0, 0.01);
        assert!(target > 30);
        p.skip(2).unwrap();
        p.apply(
            3,
            "gradient.integre",
            "Gradient",
            Params::Null,
            Shown::new(frame(0.01), false),
            1,
        );
        p.apply(
            3,
            "gradient.integre",
            "Gradient",
            Params::Null,
            Shown::new(frame(0.02), false),
            1,
        );
        p.apply(
            7,
            "stretch.ghs",
            "Étirement",
            Params::Null,
            Shown::new(frame(0.6), true),
            1,
        );
        let mut painted = Image::black(64, 64, 3).unwrap();
        painted.plane_mut(0).fill(1.);
        p.export_measured(&[ExportFormat::Png], &[], 1, &painted);
        let recipe = Recipe::from_json(&p.recipe.to_json()).unwrap();
        let entries = recipe.entries();
        let sd = |i: usize| entries[i].preview_sd.as_ref().unwrap();
        assert!(entries[1].preview_sd.is_none());
        assert!(sd(0).screen_stretch && sd(2).screen_stretch);
        assert!(decode(sd(2))[0].abs_diff(target) <= 1);
        assert_ne!(sd(2), sd(3));
        assert!(!sd(4).screen_stretch && !sd(5).screen_stretch);
        assert!(decode(sd(4))[0].abs_diff(153) <= 1);
        let rgb = decode(sd(5));
        assert!(rgb[0] > 250 && rgb[1] < 5 && rgb[2] < 5);
        assert_eq!(p.recipe, recipe);
    }

    #[test]
    fn archive_shares_jpegs_across_undo_and_redo() {
        let mut p = Project::open("test.fits".into(), Image::black(60, 40, 1).unwrap());
        let first = p.clone();
        p.apply(
            7,
            "stretch.ghs",
            "Étirement",
            Params::Null,
            Shown::new(Image::black(60, 40, 1).unwrap(), true),
            1,
        );
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.hellophotons");
        file::save(&path, std::slice::from_ref(&first), std::slice::from_ref(&p), 1, None).unwrap();
        let data = std::fs::read(&path).unwrap();
        let marker = b"data:image/jpeg;base64,";
        assert_eq!(data.windows(marker.len()).filter(|w| *w == marker).count(), 2);
        let (timeline, _, _) = file::load(&path).unwrap();
        assert_eq!(timeline.past[0].recipe, first.recipe);
    }
}
