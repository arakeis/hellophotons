//! Réduction du grain sur l'image linéaire par décomposition à trous.
//! Contexte : Starck et Murtagh (1998), https://doi.org/10.1086/316124 .
//! Variante HelloPhotons, pas une reproduction de leur estimateur itératif complet :
//! médiane des amplitudes absolues par bande sur les références de ciel, luminance/chroma,
//! seuillage atténué et protections interéchelles empiriques. Voir docs/lots/LOT-10.md
//! et docs/REFERENCES-SCIENTIFIQUES.md pour les sources et les adaptations.
use hp_analyze::{
    Frame,
    noise::{self, References},
};
use hp_core::{Advice, Context, Image, Job, Level, ObjectKind, Params, Process, ProcessError, stats::median_in_place};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::OnceLock;

use crate::local_contrast::{blur, luminance};

const SCALES: usize = 5;
// Deux pixels de chaque côté à chaque lissage. Ce support vaut pour l'aperçu et les tuiles.
const MARGIN: usize = 2 * ((1 << SCALES) - 1);
const TILE: usize = 384;
const GREEN_WEIGHT: f32 = 0.7152;

pub struct Denoise;

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub intensity: u8,
    pub protection: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            intensity: 60,
            protection: 70,
        }
    }
}

impl Settings {
    pub fn parse(params: &Params) -> Result<Self, ProcessError> {
        let mut settings: Self = if params.is_null() {
            Self::default()
        } else {
            serde_json::from_value(params.clone()).map_err(|e| ProcessError::BadParams(e.to_string().into()))?
        };
        settings.intensity = settings.intensity.min(100);
        settings.protection = settings.protection.min(100);
        Ok(settings)
    }

    pub fn suggested(ctx: &Context, reliable: bool) -> Self {
        Self {
            intensity: if reliable { 60 } else { 35 },
            protection: if ctx.object == ObjectKind::Nebula || ctx.narrowband {
                80
            } else {
                70
            },
        }
    }
}

pub fn advice(references: &References) -> Advice {
    if !references.reliable {
        return Advice::localized(
            Level::Available,
            hp_core::UiMessage::new("advice.noise.uncertain.title", "Bruit du ciel incertain"),
            hp_core::UiMessage::new(
                "advice.noise.uncertain.sentence",
                "La loupe permet de vérifier un réglage prudent sur le fond et les détails de l’objet.",
            ),
        );
    }
    if references.snr.is_some_and(|snr| snr < 22.0) {
        Advice::localized(
            Level::Recommended,
            hp_core::UiMessage::new("advice.noise.visible.title", "Grain visible dans le fond"),
            hp_core::UiMessage::new(
                "advice.noise.visible.sentence",
                "Compare le fond à 100 % et vérifie aussi un détail faible avant d’appliquer.",
            ),
        )
    } else {
        Advice::localized(
            Level::Available,
            hp_core::UiMessage::new("advice.noise.measured.title", "Bruit du fond mesuré"),
            hp_core::UiMessage::new(
                "advice.noise.measured.sentence",
                "Compare les deux côtés de la loupe pour voir si la correction apporte quelque chose.",
            ),
        )
    }
}

impl Process for Denoise {
    fn id(&self) -> &'static str {
        "noise.integre"
    }
    fn done_label(&self) -> &'static str {
        "Bruit réduit"
    }

    fn history_label(&self, _: &Image, params: &Params) -> String {
        let s = Settings::parse(params).unwrap_or_default();
        format!("Bruit réduit (intégré, {} %, détails {} %)", s.intensity, s.protection)
    }

    fn advise(&self, img: &Image, ctx: &Context) -> Advice {
        if ctx.stretched {
            return Advice::localized(
                Level::Unavailable,
                hp_core::UiMessage::new("advice.noise.linear.title", "Image déjà étirée"),
                hp_core::UiMessage::new(
                    "advice.noise.linear.sentence",
                    "Cette étape se fait sur l’image linéaire.",
                ),
            );
        }
        match noise::references(img, &Job::new()) {
            Ok(references) => advice(&references),
            Err(_) => Advice::localized(
                Level::Available,
                hp_core::UiMessage::new("advice.noise.checkGrain.title", "Bruit du ciel incertain"),
                hp_core::UiMessage::new("advice.noise.checkGrain.sentence", "Vérifie le grain dans la loupe."),
            ),
        }
    }

    fn default_params(&self, img: &Image, ctx: &Context) -> Params {
        json!(Settings::suggested(
            ctx,
            noise::references(img, &Job::new()).is_ok_and(|r| r.reliable)
        ))
    }

    fn run(&self, img: &Image, params: &Params, job: &Job) -> Result<Image, ProcessError> {
        let settings = Settings::parse(params)?;
        if settings.intensity == 0 {
            job.step(1.0)?;
            return Ok(img.clone());
        }
        let basis = Basis::prepare(img, job)?;
        apply(img, &basis, settings, job)
    }
}

pub struct Basis {
    pub references: References,
    sigma: [[f32; SCALES]; 3],
    quality: OnceLock<crate::noise_quality::Checks>,
}

impl Basis {
    pub fn prepare(img: &Image, job: &Job) -> Result<Self, ProcessError> {
        let references = noise::references(img, job)?;
        let mut samples = Vec::new();
        for &frame in &references.frames {
            let halo = expanded(img, frame);
            let mut metrics = [[0.0; SCALES]; 3];
            let work = components(img, halo);
            for (c, data) in work.into_iter().enumerate() {
                bands(data, halo.width, halo.height, |scale, fine, coarse| {
                    let mut details: Vec<_> = positions(frame, halo).map(|i| (fine[i] - coarse[i]).abs()).collect();
                    metrics[c][scale] = 1.4826 * median_in_place(&mut details);
                });
                job.step(0.20)?;
            }
            samples.push(metrics);
        }
        let floor = if references.reliable { 1e-8 } else { 1e-7 };
        let sigma = std::array::from_fn(|c| {
            std::array::from_fn(|scale| {
                let mut values: Vec<_> = samples.iter().map(|sample| sample[c][scale]).collect();
                median_in_place(&mut values).max(floor)
            })
        });
        Ok(Self {
            references,
            sigma,
            quality: OnceLock::new(),
        })
    }
    pub fn quality(&self, img: &Image) -> &crate::noise_quality::Checks {
        self.quality
            .get_or_init(|| crate::noise_quality::Checks::prepare(img, &self.references))
    }
}

fn expanded(img: &Image, frame: Frame) -> Frame {
    let x = frame.x.saturating_sub(MARGIN);
    let y = frame.y.saturating_sub(MARGIN);
    Frame {
        x,
        y,
        width: (frame.x + frame.width + MARGIN).min(img.width()) - x,
        height: (frame.y + frame.height + MARGIN).min(img.height()) - y,
    }
}

fn positions(frame: Frame, halo: Frame) -> impl Iterator<Item = usize> {
    let x = frame.x - halo.x;
    let y = frame.y - halo.y;
    (y..y + frame.height).flat_map(move |row| {
        let start = row * halo.width + x;
        start..start + frame.width
    })
}

pub fn extract(img: &Image, frame: Frame) -> Image {
    let data = (0..img.channels())
        .flat_map(|c| {
            let plane = img.plane(c);
            (frame.y..frame.y + frame.height).flat_map(move |y| {
                let start = y * img.width() + frame.x;
                plane[start..start + frame.width].iter().copied()
            })
        })
        .collect();
    Image::from_planes(frame.width, frame.height, img.channels(), data).expect("zone valide")
}

fn components(img: &Image, halo: Frame) -> Vec<Vec<f32>> {
    let planes: Vec<_> = (0..img.channels()).map(|c| img.plane(c)).collect();
    let mut out = vec![Vec::with_capacity(halo.width * halo.height); planes.len()];
    for i in positions(halo, Frame::full(img)) {
        let finite = |v: f32| if v.is_finite() { v } else { 0.0 };
        let r = finite(planes[0][i]);
        if planes.len() == 1 {
            out[0].push(r);
        } else {
            let g = finite(planes[1][i]);
            let b = finite(planes[2][i]);
            let l = luminance([r, g, b]);
            out[0].push(l);
            out[1].push(r - l);
            out[2].push(b - l);
        }
    }
    out
}

fn bands(mut fine: Vec<f32>, width: usize, height: usize, mut band: impl FnMut(usize, &[f32], &[f32])) {
    let mut scratch = vec![0.0; fine.len()];
    let mut coarse = vec![0.0; fine.len()];
    for scale in 0..SCALES {
        blur(&fine, &mut scratch, &mut coarse, width, height, 1 << scale);
        band(scale, &fine, &coarse);
        std::mem::swap(&mut fine, &mut coarse);
    }
}

pub fn region(img: &Image, basis: &Basis, settings: Settings, frame: Frame) -> Image {
    let mut output = extract(img, frame);
    if settings.intensity == 0 {
        return output;
    }
    let halo = expanded(img, frame);
    let strength = settings.intensity as f32 / 100.0;
    let protect = settings.protection as f32 / 100.0;
    let mut guide = vec![0.0; output.plane_len()];
    let mut structure = vec![0.0; output.plane_len()];
    let mut deltas = vec![vec![0.0; output.plane_len()]; img.channels()];
    for (c, data) in components(img, halo).into_iter().enumerate() {
        bands(data, halo.width, halo.height, |scale, fine, coarse| {
            let sigma = basis.sigma[c][scale];
            let scale_weight = [1.0, 0.95, 0.80, 0.60, 0.45][scale];
            let threshold = sigma * if c == 0 { 2.8 } else { 3.6 };
            for (p, i) in positions(frame, halo).enumerate() {
                let detail = fine[i] - coarse[i];
                let significance = detail.abs() / sigma;
                if c == 0 && scale >= 1 {
                    let coherent = ((significance - 2.5) / 4.0).clamp(0.0, 1.0);
                    guide[p] = f32::max(guide[p], coherent);
                    if scale <= 2 {
                        structure[p] = f32::max(structure[p], ((detail / sigma - 5.0) / 7.0).clamp(0.0, 1.0));
                    }
                }
                // Le seuillage doux s'efface progressivement quand le coefficient est significatif.
                let taper = (1.0 - (significance - 2.5) / (4.0 - 2.0 * protect)).clamp(0.0, 1.0);
                deltas[c][p] -= detail.signum() * detail.abs().min(threshold) * taper * scale_weight;
            }
        });
    }
    let rgb = img.channels() == 3;
    for i in 0..output.plane_len() {
        if (0..img.channels()).any(|c| !output.plane(c)[i].is_finite() || output.plane(c)[i] >= 0.985) {
            continue;
        }
        let mix = strength * (1.0 - protect * guide[i] * 0.86) * (1.0 - 0.98 * structure[i]);
        let l = deltas[0][i] * mix;
        if rgb {
            let r = deltas[1][i] * mix;
            let b = deltas[2][i] * mix;
            output.plane_mut(0)[i] += l + r;
            output.plane_mut(1)[i] += l - (0.2126 * r + 0.0722 * b) / GREEN_WEIGHT;
            output.plane_mut(2)[i] += l + b;
        } else {
            output.plane_mut(0)[i] += l;
        }
    }
    output
}

pub fn apply(img: &Image, basis: &Basis, settings: Settings, job: &Job) -> Result<Image, ProcessError> {
    let mut out = img.clone();
    if settings.intensity != 0 {
        let total = img.height().div_ceil(TILE) * img.width().div_ceil(TILE);
        let mut count = 0;
        for y in (0..img.height()).step_by(TILE) {
            for x in (0..img.width()).step_by(TILE) {
                job.step(0.20 + 0.79 * count as f32 / total as f32)?;
                let frame = Frame {
                    x,
                    y,
                    width: TILE.min(img.width() - x),
                    height: TILE.min(img.height() - y),
                };
                let tile = region(img, basis, settings, frame);
                for c in 0..img.channels() {
                    for (dy, row) in tile.plane(c).chunks_exact(frame.width).enumerate() {
                        let start = (y + dy) * img.width() + x;
                        out.plane_mut(c)[start..start + frame.width].copy_from_slice(row);
                    }
                }
                count += 1;
            }
        }
    }
    job.step(1.0)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene(size: usize, channels: usize) -> Image {
        let mut rng = 9u32;
        let mut pixels = Vec::new();
        for channel in 0..channels {
            for y in 0..size {
                for x in 0..size {
                    let uniform = |rng: &mut u32| {
                        *rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
                        (*rng >> 8) as f32 / 16777216.0
                    };
                    let noise = ((0..6).map(|_| uniform(&mut rng)).sum::<f32>() - 3.0) * 0.001414;
                    let stars = (x as f32 - 305.0).powi(2) + (y as f32 - 160.0).powi(2);
                    let filament =
                        (-0.5 * ((x as f32 - 230.0) / 1.65).powi(2) - 0.5 * ((y as f32 - 290.0) / 54.0).powi(2)).exp()
                            * 0.006;
                    pixels.push(0.043 + noise + 0.24 * (-stars / 7.0).exp() + filament * (1.0 - 0.2 * channel as f32));
                }
            }
        }
        Image::from_planes(size, size, channels, pixels).unwrap()
    }

    fn mean(image: &Image, frame: Frame) -> f32 {
        positions(frame, Frame::full(image))
            .map(|i| image.plane(0)[i])
            .sum::<f32>()
            / (frame.width * frame.height) as f32
    }

    fn rms(image: &Image, frame: Frame) -> f32 {
        let bg = mean(image, frame);
        (positions(frame, Frame::full(image))
            .map(|i| (image.plane(0)[i] - bg).powi(2))
            .sum::<f32>()
            / (frame.width * frame.height) as f32)
            .sqrt()
    }

    fn star(image: &Image) -> (f32, f32) {
        let mut flux = 0.0;
        let mut moment = 0.0;
        let bg = mean(
            image,
            Frame {
                x: 350,
                y: 120,
                width: 30,
                height: 80,
            },
        );
        for y in 153..=167usize {
            for x in 298..=312usize {
                let r2 = x.abs_diff(305).pow(2) + y.abs_diff(160).pow(2);
                if r2 <= 36 {
                    let value = image.plane(0)[y * image.width() + x] - bg;
                    flux += value;
                    moment += value * r2 as f32;
                }
            }
        }
        (flux, (moment / flux).sqrt())
    }

    #[test]
    fn keeps_an_isolated_star_and_faint_filament_while_reducing_grain() {
        let source = scene(420, 1);
        let basis = Basis::prepare(&source, &Job::new()).unwrap();
        assert!(basis.references.reliable);
        let corrected = apply(&source, &basis, Settings::default(), &Job::new()).unwrap();
        let sky = Frame {
            x: 30,
            y: 40,
            width: 135,
            height: 145,
        };
        let filament = Frame {
            x: 229,
            y: 262,
            width: 3,
            height: 56,
        };
        let background = Frame { x: 213, ..filament };
        let contrast = |image| mean(image, filament) - mean(image, background);
        let remaining = rms(&corrected, sky) / rms(&source, sky);
        let (flux, width) = star(&source);
        let (new_flux, new_width) = star(&corrected);
        let detail = contrast(&corrected) / contrast(&source);
        eprintln!(
            "grain {remaining:.3}, filament {detail:.3}, flux {:.3}, largeur {:.3}",
            new_flux / flux,
            new_width / width
        );
        assert!(remaining <= 0.50, "{remaining}");
        assert!(detail > 0.88, "{detail}");
        assert!((new_flux / flux - 1.0).abs() < 0.04);
        assert!((new_width / width - 1.0).abs() < 0.04);
    }

    #[test]
    fn region_matches_full_rgb_result_at_tile_boundary_and_image_edge() {
        let source = scene(420, 3);
        let basis = Basis::prepare(&source, &Job::new()).unwrap();
        let settings = Settings::default();
        let corrected = apply(&source, &basis, settings, &Job::new()).unwrap();
        for frame in [
            Frame {
                x: 360,
                y: 342,
                width: 49,
                height: 68,
            },
            Frame {
                x: 0,
                y: 0,
                width: 98,
                height: 70,
            },
        ] {
            assert_eq!(extract(&corrected, frame), region(&source, &basis, settings, frame));
        }
        let flat = Settings {
            intensity: 0,
            ..settings
        };
        assert_eq!(source, apply(&source, &basis, flat, &Job::new()).unwrap());
        let job = Job::new();
        job.cancel();
        assert!(matches!(
            apply(&source, &basis, settings, &job),
            Err(ProcessError::Cancelled)
        ));
    }
}
