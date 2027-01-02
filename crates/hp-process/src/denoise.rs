//! Réduction du grain sur l'image linéaire par décomposition à trous.
//! Contexte : Starck et Murtagh (1998), https://doi.org/10.1086/316124 .
//! Variante HelloPhotons, pas une reproduction de leur estimateur itératif complet :
//! médiane des amplitudes absolues par bande sur les références de ciel, luminance/chroma,
//! seuillage atténué et protections interéchelles empiriques.
//!
//! Version 2 :
//! - le bruit est mesuré par zone de 64 pixels, pas une seule fois pour toute l'image ;
//! - avant chaque lissage, un pixel très écarté de ses voisins est remplacé par leur médiane.
//!   Une étoile ne s'étale donc plus dans les grandes couches, où elle protégeait le grain
//!   autour d'elle (principe de la transformée médiane-ondelettes, Starck, Murtagh et Bertero,
//!   Handbook of Mathematical Methods in Imaging, 2011) ;
//! - les creux plus profonds que le grain normal de leur zone sont remontés (`hollows`).
//!
//! La version 1 reste dans `legacy`. Voir docs/PLAN-POINTS-NOIRS.md, docs/lots/LOT-10.md
//! et docs/REFERENCES-SCIENTIFIQUES.md pour les mesures, les sources et les adaptations.
mod hollows;
pub mod legacy;
mod median;

use hp_analyze::{
    Frame,
    noise::{self, References},
};
use hp_core::{Advice, Context, Image, Job, Level, ObjectKind, Params, Process, ProcessError, stats::median_in_place};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::OnceLock;

use crate::local_contrast::{blur, luminance};

use hollows::{ZONE, Zones};

pub const ID: &str = "noise.integre.v2";

const SCALES: usize = 5;
// À chaque couche, deux pas pour la médiane des voisins, puis deux pour le lissage.
const MARGIN: usize = 4 * ((1 << SCALES) - 1);
/// Hauteur des bandes calculées l'une après l'autre : un nombre entier de zones de bruit.
const STRIP: usize = 16 * ZONE;
/// Un pixel plus loin que cela de la médiane de ses voisins ne se propage pas dans les couches suivantes.
const APART: f32 = 5.0;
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
        ID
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

pub struct Basis {
    pub references: References,
    /// Bruit de chaque couche dans les références de ciel.
    sigma: [[f32; SCALES]; 3],
    /// Écart à la médiane des voisins au-delà duquel un pixel est mis à part.
    apart: [[f32; SCALES]; 3],
    /// Bruit de la couche la plus fine, zone par zone : les vrais détails y pèsent le moins.
    zones: Vec<Zones>,
    floor: f32,
    quality: OnceLock<crate::noise_quality::Checks>,
}

impl Basis {
    pub fn prepare(img: &Image, job: &Job) -> Result<Self, ProcessError> {
        let references = noise::references(img, job)?;
        let floor = if references.reliable { 1e-8 } else { 1e-7 };
        let frames = &references.frames;
        let halos: Vec<Frame> = frames.iter().map(|&f| expanded(img, f, MARGIN)).collect();
        let mut work: Vec<Vec<Vec<f32>>> = halos.iter().map(|&halo| components(img, halo)).collect();
        // Niveau typique d'une mesure : sa médiane dans chaque référence, puis la médiane des références.
        let typical = |value: &dyn Fn(usize, usize) -> f32| {
            let mut levels: Vec<f32> = (0..frames.len())
                .map(|n| {
                    let mut v: Vec<f32> = positions(frames[n], halos[n]).map(|i| value(n, i)).collect();
                    1.4826 * median_in_place(&mut v)
                })
                .collect();
            median_in_place(&mut levels)
        };
        let (mut sigma, mut apart) = ([[floor; SCALES]; 3], [[0.0; SCALES]; 3]);
        for c in 0..img.channels() {
            let mut fine: Vec<Vec<f32>> = work.iter_mut().map(|planes| std::mem::take(&mut planes[c])).collect();
            for scale in 0..SCALES {
                let middle: Vec<Vec<f32>> = fine
                    .iter()
                    .zip(&halos)
                    .map(|(plane, halo)| median::neighbours(plane, halo.width, 1 << scale))
                    .collect();
                apart[c][scale] = APART * typical(&|n, i| (fine[n][i] - middle[n][i]).abs()).max(1e-8);
                let coarse: Vec<Vec<f32>> = fine
                    .iter()
                    .zip(&halos)
                    .map(|(plane, halo)| {
                        let mut layers = Layers::new(plane.clone(), halo.width);
                        layers.descend(scale, apart[c][scale]);
                        layers.coarse
                    })
                    .collect();
                sigma[c][scale] = typical(&|n, i| (fine[n][i] - coarse[n][i]).abs()).max(floor);
                fine = coarse;
            }
        }
        // Le bruit par zone demande la première couche de toute l'image.
        let mut raw = vec![Vec::new(); img.channels()];
        for y in (0..img.height()).step_by(STRIP) {
            job.step(0.20 * y as f32 / img.height() as f32)?;
            let strip = Frame {
                x: 0,
                y,
                width: img.width(),
                height: STRIP.min(img.height() - y),
            };
            let halo = expanded(img, strip, 4);
            for (c, data) in components(img, halo).into_iter().enumerate() {
                let mut layers = Layers::new(data, halo.width);
                layers.descend(0, apart[c][0]);
                raw[c].extend(hollows::levels(strip, |i| layers.detail(i), halo));
            }
        }
        job.step(0.20)?;
        Ok(Self {
            references,
            sigma,
            apart,
            zones: raw.into_iter().map(|v| Zones::smoothed(v, img.width())).collect(),
            floor,
            quality: OnceLock::new(),
        })
    }

    pub fn quality(&self, img: &Image) -> &crate::noise_quality::Checks {
        self.quality
            .get_or_init(|| crate::noise_quality::Checks::prepare(img, &self.references))
    }
}

/// Une composante de l'image (luminance ou écart de couleur), descendue couche par couche.
struct Layers {
    fine: Vec<f32>,
    coarse: Vec<f32>,
    calm: Vec<f32>,
    scratch: Vec<f32>,
    width: usize,
}

impl Layers {
    fn new(fine: Vec<f32>, width: usize) -> Self {
        Self {
            coarse: vec![0.0; fine.len()],
            calm: vec![0.0; fine.len()],
            scratch: vec![0.0; fine.len()],
            fine,
            width,
        }
    }

    /// Calcule `coarse` : les pixels mis à part sont remplacés, puis l'image est lissée.
    fn descend(&mut self, scale: usize, apart: f32) {
        let (w, h) = (self.width, self.fine.len() / self.width);
        median::replace_outliers(&self.fine, &mut self.calm, w, 1 << scale, apart);
        blur(&self.calm, &mut self.scratch, &mut self.coarse, w, h, 1 << scale);
    }

    fn detail(&self, i: usize) -> f32 {
        self.fine[i] - self.coarse[i]
    }

    fn next(&mut self) {
        std::mem::swap(&mut self.fine, &mut self.coarse);
    }
}

fn expanded(img: &Image, frame: Frame, margin: usize) -> Frame {
    let x = frame.x.saturating_sub(margin);
    let y = frame.y.saturating_sub(margin);
    Frame {
        x,
        y,
        width: (frame.x + frame.width + margin).min(img.width()) - x,
        height: (frame.y + frame.height + margin).min(img.height()) - y,
    }
}

/// Luminance, puis écarts du rouge et du bleu à la luminance.
fn components(img: &Image, halo: Frame) -> Vec<Vec<f32>> {
    let finite = |v: f32| if v.is_finite() { v } else { 0.0 };
    let at = |p: usize| (halo.y + p / halo.width) * img.width() + halo.x + p % halo.width;
    let size = halo.width * halo.height;
    if img.channels() == 1 {
        let plane = img.plane(0);
        return vec![(0..size).into_par_iter().map(|p| finite(plane[at(p)])).collect()];
    }
    let [r, g, b] = [0, 1, 2].map(|c| img.plane(c));
    let light: Vec<f32> = (0..size)
        .into_par_iter()
        .map(|p| luminance([r, g, b].map(|plane| finite(plane[at(p)]))))
        .collect();
    let apart = |plane: &[f32]| {
        light
            .par_iter()
            .enumerate()
            .map(|(p, l)| finite(plane[at(p)]) - l)
            .collect()
    };
    let (red, blue) = (apart(r), apart(b));
    vec![light, red, blue]
}

/// Les couches réduites selon le bruit de leur zone, avant la limite des creux.
fn smoothed(img: &Image, basis: &Basis, settings: Settings, frame: Frame) -> Image {
    let mut output = extract(img, frame);
    let halo = expanded(img, frame, MARGIN);
    let strength = settings.intensity as f32 / 100.0;
    let protect = settings.protection as f32 / 100.0;
    let size = output.plane_len();
    let width = frame.width;
    let mut guide = vec![0.0f32; size];
    let mut structure = vec![0.0f32; size];
    let mut deltas = vec![vec![0.0f32; size]; img.channels()];
    for (c, data) in components(img, halo).into_iter().enumerate() {
        let mut layers = Layers::new(data, halo.width);
        let zones = basis.zones[c].columns(frame.x, width);
        for scale in 0..SCALES {
            layers.descend(scale, basis.apart[c][scale]);
            let level = basis.sigma[c][scale] / basis.sigma[c][0];
            let weight = [1.0, 0.95, 0.80, 0.60, 0.45][scale];
            let cut = if c == 0 { 2.8 } else { 3.6 };
            deltas[c]
                .par_chunks_exact_mut(width)
                .zip(guide.par_chunks_exact_mut(width))
                .zip(structure.par_chunks_exact_mut(width))
                .enumerate()
                .for_each_init(
                    || vec![0.0f32; width],
                    |sigma, (y, ((delta, guide), structure))| {
                        zones.row(frame.y + y, sigma);
                        let start = (frame.y - halo.y + y) * halo.width + frame.x - halo.x;
                        let fine = &layers.fine[start..start + width];
                        let coarse = &layers.coarse[start..start + width];
                        for x in 0..width {
                            let sigma = (level * sigma[x]).max(basis.floor);
                            let detail = fine[x] - coarse[x];
                            let significance = detail.abs() / sigma;
                            if c == 0 && scale >= 1 {
                                let coherent = ((significance - 2.5) / 4.0).clamp(0.0, 1.0);
                                guide[x] = f32::max(guide[x], coherent);
                                if scale <= 2 {
                                    let bright = ((detail / sigma - 5.0) / 7.0).clamp(0.0, 1.0);
                                    structure[x] = f32::max(structure[x], bright);
                                }
                            }
                            // Le seuillage doux s'efface progressivement quand le coefficient est significatif.
                            let taper = (1.0 - (significance - 2.5) / (4.0 - 2.0 * protect)).clamp(0.0, 1.0);
                            delta[x] -= detail.signum() * detail.abs().min(cut * sigma) * taper * weight;
                        }
                    },
                );
            layers.next();
        }
    }
    let mix = |i: usize| strength * (1.0 - protect * guide[i] * 0.86) * (1.0 - 0.98 * structure[i]);
    let usable = |v: f32| v.is_finite() && v < 0.985;
    if let [l] = deltas.as_slice() {
        output.data_mut().par_iter_mut().enumerate().for_each(|(i, v)| {
            if usable(*v) {
                *v += l[i] * mix(i);
            }
        });
        return output;
    }
    let (red, rest) = output.data_mut().split_at_mut(size);
    let (green, blue) = rest.split_at_mut(size);
    red.par_iter_mut()
        .zip(green)
        .zip(blue)
        .enumerate()
        .for_each(|(i, ((red, green), blue))| {
            if [*red, *green, *blue].into_iter().all(usable) {
                let mix = mix(i);
                let [l, r, b] = [0, 1, 2].map(|c| deltas[c][i] * mix);
                *red += l + r;
                *green += l - (0.2126 * r + 0.0722 * b) / GREEN_WEIGHT;
                *blue += l + b;
            }
        });
    output
}

/// Une zone du résultat, identique aux mêmes pixels de l'image entière.
pub fn region(img: &Image, basis: &Basis, settings: Settings, frame: Frame) -> Image {
    if settings.intensity == 0 {
        return extract(img, frame);
    }
    let window = hollows::reach(frame, img.width(), img.height());
    let mut output = smoothed(img, basis, settings, window);
    hollows::raise(&mut output, window, frame, [img.width(), img.height()]);
    let inside = Frame {
        x: frame.x - window.x,
        y: frame.y - window.y,
        ..frame
    };
    extract(&output, inside)
}

pub fn apply(img: &Image, basis: &Basis, settings: Settings, job: &Job) -> Result<Image, ProcessError> {
    let mut out = img.clone();
    if settings.intensity != 0 {
        for y in (0..img.height()).step_by(STRIP) {
            job.step(0.20 + 0.65 * y as f32 / img.height() as f32)?;
            let strip = Frame {
                x: 0,
                y,
                width: img.width(),
                height: STRIP.min(img.height() - y),
            };
            let result = smoothed(img, basis, settings, strip);
            for c in 0..img.channels() {
                let start = y * img.width();
                out.plane_mut(c)[start..start + result.plane_len()].copy_from_slice(result.plane(c));
            }
        }
        job.step(0.85)?;
        let full = Frame::full(img);
        hollows::raise(&mut out, full, full, [img.width(), img.height()]);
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

    /// Ciel bruité plus large que haut, ou l'inverse, avec une étoile, un trait sombre et un bord vide.
    fn sky(width: usize, height: usize, channels: usize) -> Image {
        let mut rng = 5u32;
        let data = (0..channels * width * height)
            .map(|i| {
                let (x, y) = (i % width, i / width % height);
                let noise = (0..6)
                    .map(|_| {
                        rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
                        (rng >> 8) as f32 / 16777216.0
                    })
                    .sum::<f32>()
                    - 3.0;
                let star = (x as f32 - 90.0).powi(2) + (y as f32 - 120.0).powi(2);
                let line = if (x, y / 60) == (40, 3) { 0.010 } else { 0.0 };
                if y < 12 {
                    return 0.0;
                }
                0.05 + 0.0014 * noise + 0.3 * (-star / 6.0).exp() - line
            })
            .collect();
        Image::from_planes(width, height, channels, data).unwrap()
    }

    #[test]
    fn region_matches_the_whole_image_across_strips_and_noise_zones() {
        for (channels, height) in [(1, STRIP + 150), (3, 300)] {
            let source = sky(201, height, channels);
            let basis = Basis::prepare(&source, &Job::new()).unwrap();
            for intensity in [25, 100] {
                let settings = Settings {
                    intensity,
                    ..Settings::default()
                };
                let whole = apply(&source, &basis, settings, &Job::new()).unwrap();
                for (x, y) in [(0, 0), (62, 61), (201 - 48, height - 48), (30, height - 180)] {
                    let frame = Frame {
                        x,
                        y,
                        width: 48,
                        height: 48,
                    };
                    assert_eq!(extract(&whole, frame), region(&source, &basis, settings, frame));
                }
            }
        }
    }

    #[test]
    fn deep_pits_rise_while_dark_lines_and_empty_borders_stay() {
        for channels in [1, 3] {
            let mut source = sky(200, 300, channels);
            let pits = [(60, 60), (120, 90), (150, 220), (77, 260)];
            for c in 0..channels {
                for (x, y) in pits {
                    source.plane_mut(c)[y * 200 + x] -= 0.012;
                }
            }
            let basis = Basis::prepare(&source, &Job::new()).unwrap();
            let settings = Settings::default();
            let result = apply(&source, &basis, settings, &Job::new()).unwrap();
            let before = smoothed(&source, &basis, settings, Frame::full(&source));
            for c in 0..channels {
                let plane = result.plane(c);
                // Le lissage déborde à peine sur le vide, comme en version 1. La limite des creux n'y ajoute rien.
                assert_eq!(plane[..12 * 200], before.plane(c)[..12 * 200]);
                assert!(plane[..12 * 200].iter().all(|v| v.abs() < 0.0014));
                assert!(plane.iter().zip(before.plane(c)).all(|(after, before)| after >= before));
                for (x, y) in pits {
                    assert!(plane[y * 200 + x] > 0.046, "creux {x},{y} : {}", plane[y * 200 + x]);
                }
                let line = (185..235).map(|y| plane[y * 200 + 40]).sum::<f32>() / 50.0;
                let source_line = (185..235).map(|y| source.plane(c)[y * 200 + 40]).sum::<f32>() / 50.0;
                let kept = (0.05 - line) / (0.05 - source_line);
                assert!(kept > 0.7, "trait sombre gardé à {kept}");
            }
        }
    }

    #[test]
    fn the_first_version_keeps_its_own_regions_and_result() {
        let source = sky(420, 400, 3);
        let job = Job::new();
        let basis = legacy::Basis::prepare(&source, &job).unwrap();
        let settings = Settings::default();
        let whole = legacy::run(&source, &json!(settings), &job).unwrap();
        let frame = Frame {
            x: 370,
            y: 350,
            width: 40,
            height: 50,
        };
        assert_eq!(extract(&whole, frame), legacy::region(&source, &basis, settings, frame));
        assert_ne!(whole, Denoise.run(&source, &json!(settings), &job).unwrap());
        // Au-delà du réglage proposé, l'image témoin ne bouge plus.
        let witness = |intensity| legacy::witness(&source, &Context::default(), intensity, &job).unwrap();
        assert_eq!(witness(0), source);
        assert_ne!(witness(30), witness(60));
        assert_eq!(witness(100), witness(60));
    }
}
