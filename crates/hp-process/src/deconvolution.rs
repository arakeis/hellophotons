//! Richardson–Lucy régularisée sur la luminance, avec une PSF mesurée sur les étoiles.
//! Base : Richardson (1972), https://doi.org/10.1364/JOSA.62.000055 ;
//! Lucy (1974), https://doi.org/10.1086/111605 . Régularisation apparentée à RL-TV :
//! Dey et al. (2006), https://doi.org/10.1002/jemt.20294 (contexte 3D microscopique).
//! Nos différences 2D entre voisins, coefficient adaptatif, support et seuillage de
//! correction ne reproduisent pas cet algorithme à l'identique. Voir docs/lots/LOT-11.md
//! et docs/REFERENCES-SCIENTIFIQUES.md, notamment pour le rejeu V1 et le dosage V2.
use hp_core::UiMessage;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use hp_analyze::{
    Frame,
    psf::{self, Psf},
};
use hp_core::{Advice, Context, Image, Job, Level, ObjectKind, Params, Process, ProcessError, stats::median_in_place};
use rayon::prelude::*;
use rustfft::{Fft, FftPlanner, num_complex::Complex32};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{
    denoise::extract,
    local_contrast::{blur, luminance},
};

const SIDE: usize = 512;
const RADIUS: usize = 8;
const MAX_TURNS: usize = 6;
// Deux convolutions et un filtre B3 (rayon 2) par tour, plus le support
// initial des masques. La loupe utilise exactement les mêmes tuiles.
const MARGIN: usize = (2 * RADIUS + 2) * MAX_TURNS + 38;
const TILE: usize = SIDE - 2 * MARGIN;

pub struct Deconvolution;

pub const LEGACY_ID: &str = "sharp.deconvolution";
pub const ID: &str = "sharp.deconvolution.v2";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Revision {
    V1,
    Multiscale,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub strength: u8,
    pub protect_stars: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            strength: 50,
            protect_stars: true,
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
        settings.strength = settings.strength.min(100);
        Ok(settings)
    }
}

pub fn diagnosis(psf: Option<Psf>, object: ObjectKind) -> Advice {
    let Some(psf) = psf else {
        return Advice::localized(
            Level::Available,
            hp_core::UiMessage::new("advice.sharp.uncertain.title", "Flou difficile à mesurer"),
            hp_core::UiMessage::new(
                "advice.sharp.uncertain.sentence",
                "Trop peu d’étoiles isolées donnent une mesure cohérente. Tu peux passer cette étape.",
            ),
        );
    };
    let recommended = object == ObjectKind::Galaxy && psf.fwhm >= 2.5;
    let width = format!("{:.1}", psf.fwhm).replace('.', ",");
    Advice::localized(
        if recommended {
            Level::Recommended
        } else {
            Level::Available
        },
        UiMessage::new(
            "advice.sharp.fwhm.title",
            format!("Largeur des étoiles (FWHM) · {width} px"),
        )
        .arg("width", (f64::from(psf.fwhm) * 10.0).round() / 10.0),
        UiMessage::new(
            "advice.sharp.fwhm.sentence",
            format!(
                "{} étoiles retenues. Compare les détails et le contour des étoiles dans la loupe.",
                psf.count
            ),
        )
        .arg("count", psf.count),
    )
}

impl Process for Deconvolution {
    fn id(&self) -> &'static str {
        ID
    }
    fn done_label(&self) -> &'static str {
        "Netteté améliorée"
    }
    fn history_label(&self, _: &Image, params: &Params) -> String {
        let settings = Settings::parse(params).unwrap_or_default();
        format!("Netteté améliorée (déconvolution, {} %)", settings.strength)
    }
    fn advise(&self, _: &Image, ctx: &Context) -> Advice {
        if ctx.stretched {
            Advice::localized(
                Level::Unavailable,
                hp_core::UiMessage::new("advice.sharp.linear.title", "Image déjà étirée"),
                hp_core::UiMessage::new(
                    "advice.sharp.linear.sentence",
                    "La déconvolution utilise l’image linéaire.",
                ),
            )
        } else {
            Advice::localized(
                Level::Available,
                hp_core::UiMessage::new("advice.sharp.measure.title", "Mesurer la netteté"),
                hp_core::UiMessage::new(
                    "advice.sharp.measure.sentence",
                    "La largeur des étoiles permet d’estimer le flou.",
                ),
            )
        }
    }
    fn default_params(&self, _: &Image, _: &Context) -> Params {
        json!(Settings::default())
    }
    fn run(&self, img: &Image, params: &Params, job: &Job) -> Result<Image, ProcessError> {
        run(img, params, job, Revision::Multiscale)
    }
}

/// Rejeu des recettes antérieures au masque multi-échelle et au dosage linéaire.
pub fn run_v1(img: &Image, params: &Params, job: &Job) -> Result<Image, ProcessError> {
    run(img, params, job, Revision::V1)
}

fn run(img: &Image, params: &Params, job: &Job, revision: Revision) -> Result<Image, ProcessError> {
    let settings = Settings::parse(params)?;
    let area = Frame {
        x: 0,
        y: 0,
        width: img.width(),
        height: img.height(),
    };
    let psf = if settings.strength == 0 {
        None
    } else {
        psf::measure(img, job)?
    };
    apply_revision(img, area, psf, settings, job, revision)
}

fn luma(img: &Image, index: usize) -> f32 {
    let value = if img.channels() == 1 {
        img.plane(0)[index]
    } else {
        luminance([img.plane(0)[index], img.plane(1)[index], img.plane(2)[index]])
    };
    if value.is_finite() { value } else { 0.0 }
}

/// Une même estimation et les mêmes tuiles servent à l’aperçu et au résultat complet.
pub fn apply(img: &Image, area: Frame, psf: Option<Psf>, settings: Settings, job: &Job) -> Result<Image, ProcessError> {
    apply_revision(img, area, psf, settings, job, Revision::Multiscale)
}

fn apply_revision(
    img: &Image,
    area: Frame,
    psf: Option<Psf>,
    settings: Settings,
    job: &Job,
    revision: Revision,
) -> Result<Image, ProcessError> {
    job.step(0.0)?;
    if settings.strength == 0 {
        let result = if area.width == img.width() && area.height == img.height() {
            img.clone()
        } else {
            extract(img, area)
        };
        job.step(1.0)?;
        return Ok(result);
    }
    let restoration = restore(img, area, psf, settings, job, revision)?;
    // Le gain historique inclut déjà le dosage.
    let result = restoration.blend(
        img,
        if revision == Revision::V1 {
            100
        } else {
            settings.strength
        },
    );
    job.step(1.0)?;
    Ok(result)
}

/// Une carte de gain par zone, indépendante du curseur en V2. Elle doit
/// rester attachée à l'image source dont proviennent les pixels et la PSF.
pub struct Restoration {
    area: Frame,
    protect_stars: bool,
    gain: Vec<f32>,
}

impl Restoration {
    pub fn prepare(
        img: &Image,
        area: Frame,
        psf: Option<Psf>,
        protect_stars: bool,
        job: &Job,
    ) -> Result<Self, ProcessError> {
        restore(
            img,
            area,
            psf,
            Settings {
                strength: 100,
                protect_stars,
            },
            job,
            Revision::Multiscale,
        )
    }

    pub fn matches(&self, area: Frame, protect_stars: bool) -> bool {
        self.area == area && self.protect_stars == protect_stars
    }

    pub fn blend(&self, img: &Image, strength: u8) -> Image {
        let mut result = extract(img, self.area);
        let fraction = f32::from(strength.min(100)) / 100.0;
        result.data_mut().par_iter_mut().enumerate().for_each(|(i, value)| {
            let gain = self.gain[i % self.gain.len()];
            *value *= if strength >= 100 {
                gain
            } else {
                1.0 + fraction * (gain - 1.0)
            };
        });
        result
    }
}

fn restore(
    img: &Image,
    area: Frame,
    psf: Option<Psf>,
    settings: Settings,
    job: &Job,
    revision: Revision,
) -> Result<Restoration, ProcessError> {
    let psf = psf.ok_or_else(|| {
        ProcessError::Failed(hp_core::UiMessage::new(
            "error.sharp.referencesInsufficient",
            "Étoiles de référence insuffisantes pour la déconvolution.",
        ))
    })?;
    let width = img.width();
    let height = img.height();
    let stride = ((width * height) / 16000).max(1);
    let mut sky: Vec<_> = (0..img.plane_len()).step_by(stride).map(|i| luma(img, i)).collect();
    sky.sort_unstable_by(f32::total_cmp);
    let floor = sky[sky.len() / 4].max(0.0);
    let bright = sky[(sky.len() - 1) * 99 / 100].max(floor);
    let mut differences: Vec<_> = (1..img.plane_len())
        .step_by(stride)
        .filter(|i| i % width != 0)
        .map(|i| (luma(img, i) - luma(img, i - 1)).abs())
        .collect();
    let noise = (1.048 * median_in_place(&mut differences)).max(1.0e-7);
    let operator = Operator::new(psf);
    // En V2, restaurer une seule cible. Le curseur dose uniquement le mélange
    // avec l'original, sans atténuer une seconde fois les faibles intensités.
    let strength = match revision {
        Revision::V1 => f32::from(settings.strength.min(100)) / 100.0,
        Revision::Multiscale => 1.0,
    };
    let (left, top) = (area.x / TILE, area.y / TILE);
    let right = (area.x + area.width).div_ceil(TILE);
    let bottom = (area.y + area.height).div_ceil(TILE);
    let total = (right - left) * (bottom - top);
    let progress = AtomicUsize::new(0);

    // Les bandes sont indépendantes. Les marges couvrent le support cumulé des itérations.
    let mut gain = vec![1.0; area.width * area.height];
    let mut rows = gain.as_mut_slice();
    let mut bands = Vec::with_capacity(bottom - top);
    for ty in top..bottom {
        let y0 = (ty * TILE).max(area.y);
        let y1 = ((ty + 1) * TILE).min(area.y + area.height);
        let (band, rest) = rows.split_at_mut((y1 - y0) * area.width);
        rows = rest;
        bands.push((ty, y0, y1, band));
    }
    bands.into_par_iter().try_for_each(|(ty, y0, y1, band)| {
        let mut buffers = Buffers::new();
        for tx in left..right {
            let origin_x = (tx * TILE) as isize - MARGIN as isize;
            let origin_y = (ty * TILE) as isize - MARGIN as isize;
            for (i, value) in buffers.observed.iter_mut().enumerate() {
                let x = (origin_x + (i % SIDE) as isize).clamp(0, width as isize - 1) as usize;
                let y = (origin_y + (i / SIDE) as isize).clamp(0, height as isize - 1) as usize;
                *value = luma(img, y * width + x).max(noise * 0.01);
            }
            buffers.prepare_support(psf, floor, bright, noise, settings.protect_stars, revision);
            operator.solve(&mut buffers, strength * MAX_TURNS as f32, noise, job)?;
            for y in y0..y1 {
                for x in (tx * TILE).max(area.x)..((tx + 1) * TILE).min(area.x + area.width) {
                    let i = (y as isize - origin_y) as usize * SIDE + (x as isize - origin_x) as usize;
                    let old = buffers.observed[i];
                    let delta = (buffers.estimate[i] - old).clamp(-0.15 * old, 0.45 * old);
                    let corrected = floor.min(old).max(old + strength * delta);
                    band[(y - y0) * area.width + x - area.x] = corrected / old;
                }
            }
            let done = progress.fetch_add(1, Ordering::Relaxed) + 1;
            job.step(0.75 + 0.22 * done as f32 / total as f32)?;
        }
        Ok::<_, ProcessError>(())
    })?;
    Ok(Restoration {
        area,
        protect_stars: settings.protect_stars,
        gain,
    })
}

struct Operator {
    forward: Arc<dyn Fft<f32>>,
    inverse: Arc<dyn Fft<f32>>,
    kernel: Vec<f32>,
}

struct Buffers {
    observed: Vec<f32>,
    estimate: Vec<f32>,
    field: Vec<Complex32>,
    transpose: Vec<Complex32>,
    scratch: Vec<Complex32>,
    support: Vec<f32>,
    near: Vec<f32>,
    far: Vec<f32>,
    work: Vec<f32>,
    correction: Vec<f32>,
}

impl Buffers {
    fn new() -> Self {
        Self {
            observed: vec![0.0; SIDE * SIDE],
            estimate: vec![0.0; SIDE * SIDE],
            field: vec![Complex32::default(); SIDE * SIDE],
            transpose: vec![Complex32::default(); SIDE * SIDE],
            scratch: Vec::new(),
            support: vec![0.0; SIDE * SIDE],
            near: vec![0.0; SIDE * SIDE],
            far: vec![0.0; SIDE * SIDE],
            work: vec![0.0; SIDE * SIDE],
            correction: vec![0.0; SIDE * SIDE],
        }
    }

    fn prepare_support(
        &mut self,
        psf: Psf,
        floor: f32,
        bright: f32,
        noise: f32,
        protect_stars: bool,
        revision: Revision,
    ) {
        blur(&self.observed, &mut self.work, &mut self.near, SIDE, SIDE, 1);
        blur(&self.near, &mut self.work, &mut self.far, SIDE, SIDE, 2);
        // Détecter les structures sur des couches déjà lissées : une pointe
        // de bruit ne doit pas devenir son propre masque de signal.
        for i in 0..self.support.len() {
            self.support[i] = ramp((self.near[i] - self.far[i]).abs() / noise, 0.6, 2.4)
                * ramp((self.near[i] - floor) / noise, 1.0, 6.0);
        }
        if revision == Revision::Multiscale {
            // Le lissage supplémentaire révèle les structures étendues peu
            // contrastées. Réutiliser estimate avant son initialisation par solve.
            blur(&self.far, &mut self.work, &mut self.estimate, SIDE, SIDE, 4);
            for i in 0..self.support.len() {
                let extended = ramp((self.far[i] - self.estimate[i]).abs() / noise, 0.30, 1.2)
                    * ramp((self.far[i] - floor) / noise, 1.5, 6.0);
                // Ne pas compter deux fois une structure visible aux deux échelles.
                self.support[i] = self.support[i].max(extended);
            }
        }
        if !protect_stars {
            return;
        }
        // Un pic compact brillant, ou un plateau saturé, protège aussi ses
        // ailes. Le rayon suit la PSF, avec une transition radiale douce.
        self.correction.fill(0.0);
        let radius = (5.0 * psf.fwhm).ceil().clamp(6.0, 30.0) as usize;
        let contrast = (bright - floor).max(12.0 * noise);
        for y in 2..SIDE - 2 {
            for x in 2..SIDE - 2 {
                let i = y * SIDE + x;
                let peak = self.observed[i];
                let saturated = peak >= 0.985;
                let compact = self.near[i] - self.far[i] > 3.0 * noise;
                let horizontal = self.near[i] - 0.5 * (self.near[i - 2] + self.near[i + 2]);
                let vertical = self.near[i] - 0.5 * (self.near[i - 2 * SIDE] + self.near[i + 2 * SIDE]);
                // Une crête de nébulosité peut aussi être brillante et fine,
                // sans être une source ponctuelle : garder sa restauration.
                let pointlike = horizontal.min(vertical) > 0.12 * horizontal.max(vertical).max(noise);
                let is_peak = (-1_isize..=1).all(|dy| {
                    (-1_isize..=1).all(|dx| peak >= self.observed[i.wrapping_add_signed(dy * SIDE as isize + dx)])
                });
                if !saturated && !(compact && pointlike && is_peak) {
                    continue;
                }
                let amount = if saturated {
                    1.0
                } else {
                    // Une nébulosité brillante peut fixer le centile global
                    // au-dessus du pic stellaire. Le contraste local doit alors
                    // protéger ses ailes même si ce pic est inférieur au centile.
                    let local = ramp((self.near[i] - self.far[i]) / noise, 3.0, 12.0);
                    0.99 * ramp((peak - bright) / contrast, 0.0, 2.0).max(local)
                };
                if amount == 0.0 {
                    continue;
                }
                for yy in y.saturating_sub(radius)..=(y + radius).min(SIDE - 1) {
                    for xx in x.saturating_sub(radius)..=(x + radius).min(SIDE - 1) {
                        let distance = ((xx as f32 - x as f32).powi(2) + (yy as f32 - y as f32).powi(2)).sqrt();
                        // Protéger ensemble le cœur et les ailes. Une forte
                        // différence de protection entre eux creusait un anneau.
                        let weight = amount * (1.0 - ramp(distance, 3.0 * psf.fwhm, radius as f32));
                        let j = yy * SIDE + xx;
                        self.correction[j] = self.correction[j].max(weight);
                    }
                }
            }
        }
        for (support, &star) in self.support.iter_mut().zip(&self.correction) {
            *support *= 1.0 - star;
        }
    }
}

fn ramp(value: f32, low: f32, high: f32) -> f32 {
    let t = ((value - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Operator {
    fn new(psf: Psf) -> Self {
        let mut planner = FftPlanner::new();
        let mut op = Self {
            forward: planner.plan_fft_forward(SIDE),
            inverse: planner.plan_fft_inverse(SIDE),
            kernel: Vec::new(),
        };
        let mut b = Buffers::new();
        for dy in -(RADIUS as isize)..=RADIUS as isize {
            for dx in -(RADIUS as isize)..=RADIUS as isize {
                let weight = psf::moffat((dx * dx + dy * dy) as f32, psf.fwhm, psf.beta);
                let x = dx.rem_euclid(SIDE as isize) as usize;
                let y = dy.rem_euclid(SIDE as isize) as usize;
                b.field[y * SIDE + x].re = weight;
            }
        }
        let sum: f32 = b.field.iter().map(|value| value.re).sum();
        transform(&op.forward, &mut b);
        op.kernel = b
            .field
            .iter()
            .map(|value| value.re / (sum * (SIDE * SIDE) as f32))
            .collect();
        op
    }

    fn convolve(&self, buffers: &mut Buffers) {
        transform(&self.forward, buffers);
        for (value, &weight) in buffers.field.iter_mut().zip(&self.kernel) {
            *value *= weight;
        }
        transform(&self.inverse, buffers);
    }

    // effort vaut six en V2 ; seul le rejeu V1 utilise une fraction d'itération.
    // La pénalisation somme les différences régularisées vers quatre voisins ;
    // elle n'est pas une transcription générale de div(grad u / |grad u|).
    fn solve(&self, b: &mut Buffers, effort: f32, noise: f32, job: &Job) -> Result<(), ProcessError> {
        b.estimate.copy_from_slice(&b.observed);
        for turn in 0..effort.ceil() as usize {
            job.step(0.75)?;
            for (field, &value) in b.field.iter_mut().zip(&b.estimate) {
                *field = Complex32::new(value, 0.0);
            }
            self.convolve(b);
            for (blurred, &observed) in b.field.iter_mut().zip(&b.observed) {
                *blurred = Complex32::new(observed / blurred.re.max(noise * 0.01), 0.0);
            }
            self.convolve(b);
            // Divergence du gradient normalisé pour pénaliser les variations de l’ordre du grain.
            let flux = |delta: f32| delta / (delta * delta + noise * noise).sqrt();
            for y in 1..SIDE - 1 {
                for x in 1..SIDE - 1 {
                    let i = y * SIDE + x;
                    let old = b.estimate[i];
                    let divergence: f32 = [i - SIDE, i + SIDE, i - 1, i + 1]
                        .iter()
                        .map(|&index| flux(b.estimate[index] - old))
                        .sum();
                    // Un coefficient constant multipliait le grain par la
                    // luminosité locale : dans les halos, le frein pouvait
                    // osciller d’un pixel à l’autre. Le produit luminosité ×
                    // coefficient reste ici au plus à 0,15 fois le bruit.
                    let regularization = 0.025_f32.min(0.15 * noise / old.max(noise));
                    let proposed = old * (b.field[i].re.max(0.0) / (1.0 - regularization * divergence));
                    b.correction[i] = proposed - old;
                }
            }
            // Régulariser la correction elle-même : conserver sa composante
            // lisse, atténuer la couche fine sous le niveau du bruit mesuré.
            blur(&b.correction, &mut b.work, &mut b.near, SIDE, SIDE, 1);
            let fraction = (effort - turn as f32).min(1.0);
            for y in 1..SIDE - 1 {
                for x in 1..SIDE - 1 {
                    let i = y * SIDE + x;
                    let detail = b.correction[i] - b.near[i];
                    let regularized = b.near[i] + detail.signum() * (detail.abs() - 0.5 * noise).max(0.0);
                    b.estimate[i] = (b.estimate[i] + fraction * b.support[i] * regularized).max(noise * 0.01);
                }
            }
        }
        Ok(())
    }
}

fn transform(fft: &Arc<dyn Fft<f32>>, b: &mut Buffers) {
    b.scratch.resize(fft.get_inplace_scratch_len(), Complex32::default());
    fft.process_with_scratch(&mut b.field, &mut b.scratch);
    transpose(&b.field, &mut b.transpose);
    fft.process_with_scratch(&mut b.transpose, &mut b.scratch);
    transpose(&b.transpose, &mut b.field);
}

fn transpose(from: &[Complex32], to: &mut [Complex32]) {
    const BLOCK: usize = 16;
    for y0 in (0..SIDE).step_by(BLOCK) {
        for x0 in (0..SIDE).step_by(BLOCK) {
            for y in y0..y0 + BLOCK {
                for x in x0..x0 + BLOCK {
                    to[x * SIDE + y] = from[y * SIDE + x];
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn star_field(width: usize, height: usize) -> Image {
        let mut img = Image::from_planes(width, height, 1, vec![0.06; width * height]).unwrap();
        for cy in (32..height - 24).step_by(56) {
            for cx in (32..width - 24).step_by(56) {
                for dy in -12_isize..=12 {
                    for dx in -12_isize..=12 {
                        let x = cx.wrapping_add_signed(dx);
                        let y = cy.wrapping_add_signed(dy);
                        img.plane_mut(0)[y * width + x] += 0.18 * psf::moffat((dx * dx + dy * dy) as f32, 3.4, 2.8);
                    }
                }
            }
        }
        img
    }

    fn width_at_star(image: &Image) -> f32 {
        let center = 32 * image.width() + 32;
        let half = (image.plane(0)[center] + 0.06) * 0.5;
        let samples = &image.plane(0)[center..center + 8];
        let last = samples.iter().position(|v| *v <= half).unwrap();
        2.0 * (last as f32 - 1.0 + (samples[last - 1] - half) / (samples[last - 1] - samples[last]))
    }

    fn frame(image: &Image) -> Frame {
        Frame {
            x: 0,
            y: 0,
            width: image.width(),
            height: image.height(),
        }
    }

    fn known_psf(fwhm: f32) -> Psf {
        Psf {
            fwhm,
            beta: 2.8,
            count: 20,
        }
    }

    fn squared_error(a: &[f32], b: &[f32]) -> f64 {
        a.iter().zip(b).map(|(&x, &y)| f64::from(x - y).powi(2)).sum::<f64>() / a.len() as f64
    }

    fn add_noise(image: &mut Image, sigma: f32) {
        let mut state = 0x54a98c11_u32;
        let mut uniform = || {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            (state as f64 + 0.5) / (u32::MAX as f64 + 1.0)
        };
        for value in image.data_mut() {
            let noise = (-2.0 * uniform().ln()).sqrt() * (std::f64::consts::TAU * uniform()).cos();
            *value += sigma * noise as f32;
        }
    }

    #[test]
    fn strength_blends_one_restoration_even_near_the_sky_floor() {
        let mut image = star_field(96, 96);
        add_noise(&mut image, 0.001);
        let run = |strength| {
            apply(
                &image,
                frame(&image),
                Some(known_psf(3.4)),
                Settings {
                    strength,
                    protect_stars: false,
                },
                &Job::new(),
            )
            .unwrap()
        };
        let full = run(100);
        assert_ne!(image, full);
        for strength in [1, 25, 50, 81, 99] {
            let result = run(strength);
            for ((&old, &target), &actual) in image.data().iter().zip(full.data()).zip(result.data()) {
                let expected = old + (target - old) * f32::from(strength) / 100.0;
                assert!(
                    (actual - expected).abs() <= 1.0e-7,
                    "{strength} % : {actual} vs {expected}"
                );
            }
        }
    }

    #[test]
    fn multiscale_recovers_a_diffuse_ridge_missed_by_the_fine_mask() {
        // Crête large, contraste local faible devant le bruit du capteur.
        let mut image = Image::from_planes(
            128,
            128,
            1,
            (0..128 * 128)
                .map(|i| {
                    let x = (i % 128) as f32 - 64.0;
                    0.06 + 0.011 * (-0.5 * (x / 6.0).powi(2)).exp()
                })
                .collect(),
        )
        .unwrap();
        add_noise(&mut image, 0.001);
        let ridge = |img: &Image| {
            (16..112)
                .map(|y| img.plane(0)[y * 128 + 62..y * 128 + 67].iter().sum::<f32>())
                .sum::<f32>()
                / 480.0
        };
        let gain = |revision| {
            let result = apply_revision(
                &image,
                frame(&image),
                Some(known_psf(5.5)),
                Settings {
                    strength: 100,
                    protect_stars: true,
                },
                &Job::new(),
                revision,
            )
            .unwrap();
            ridge(&result) - ridge(&image)
        };
        let legacy = gain(Revision::V1);
        let current = gain(Revision::Multiscale);
        assert!(current > 0.0005 && current > 2.0 * legacy, "V2 {current}, V1 {legacy}");
    }

    #[test]
    fn legacy_force_is_continuous_across_iteration_boundaries() {
        let image = star_field(96, 96);
        for boundary in [16, 33, 50, 66, 83] {
            let outputs: Vec<_> = (boundary - 1..=boundary + 2)
                .map(|strength| {
                    apply_revision(
                        &image,
                        frame(&image),
                        Some(known_psf(3.4)),
                        Settings {
                            strength,
                            protect_stars: false,
                        },
                        &Job::new(),
                        Revision::V1,
                    )
                    .unwrap()
                })
                .collect();
            let changes: Vec<_> = outputs
                .windows(2)
                .map(|pair| squared_error(pair[0].data(), pair[1].data()).sqrt())
                .collect();
            assert!(
                changes[1] < 2.0 * changes[0].max(changes[2]),
                "force {boundary} : {changes:?}"
            );
            assert!(changes.iter().all(|&v| v > 0.0));
        }
    }

    #[test]
    fn noisy_background_is_not_sharpened_into_structure() {
        let mut image = Image::from_planes(96, 96, 1, vec![0.06; 96 * 96]).unwrap();
        add_noise(&mut image, 0.003);
        let out = apply(
            &image,
            frame(&image),
            Some(known_psf(1.8)),
            Settings {
                strength: 100,
                protect_stars: true,
            },
            &Job::new(),
        )
        .unwrap();
        let background = vec![0.06; image.plane_len()];
        let ratio = squared_error(out.data(), &background) / squared_error(image.data(), &background);
        eprintln!("Ciel bruité · variance après/avant : {ratio:.6}");
        assert!(ratio < 1.01, "variance relative du ciel : {ratio}");
        let bias = out
            .data()
            .iter()
            .zip(image.data())
            .map(|(a, b)| f64::from(a - b))
            .sum::<f64>()
            / image.plane_len() as f64;
        assert!(bias.abs() < 0.00001, "biais du ciel : {bias}");
    }

    #[test]
    fn restores_a_noisy_filament_without_changing_rgb_ratios() {
        for fwhm in [1.8, 3.4] {
            let (w, h) = (128, 96);
            let truth: Vec<_> = (0..w * h)
                .map(|i| {
                    let x = i % w;
                    let y = i / w;
                    0.06 + 0.22
                        * (-0.5 * ((x as f32 - 64.0) / 2.5).powi(2) - 0.5 * ((y as f32 - 48.0) / 20.0).powi(2)).exp()
                })
                .collect();
            let kernel: Vec<_> = (-8_i32..=8)
                .flat_map(|dy| (-8_i32..=8).map(move |dx| (dx, dy, psf::moffat((dx * dx + dy * dy) as f32, fwhm, 2.8))))
                .collect();
            let sum: f32 = kernel.iter().map(|p| p.2).sum();
            let observed: Vec<_> = (0..w * h)
                .map(|i| {
                    kernel
                        .iter()
                        .map(|&(dx, dy, k)| {
                            let x = (i as i32 % w as i32 + dx).clamp(0, w as i32 - 1) as usize;
                            let y = (i as i32 / w as i32 + dy).clamp(0, h as i32 - 1) as usize;
                            truth[y * w + x] * k / sum
                        })
                        .sum()
                })
                .collect();
            let mut mono = Image::from_planes(w, h, 1, observed).unwrap();
            add_noise(&mut mono, 0.001);
            let data = [1.0, 0.8, 0.6]
                .into_iter()
                .flat_map(|factor| mono.data().iter().map(move |v| v * factor))
                .collect();
            let image = Image::from_planes(w, h, 3, data).unwrap();
            let out = apply(
                &image,
                frame(&image),
                Some(known_psf(fwhm)),
                Settings {
                    strength: 70,
                    protect_stars: true,
                },
                &Job::new(),
            )
            .unwrap();
            let before_error = squared_error(image.plane(0), &truth);
            let after_error = squared_error(out.plane(0), &truth);
            eprintln!(
                "Filament FWHM {fwhm} · erreur après/avant : {:.6}",
                after_error / before_error
            );
            assert!(
                after_error < before_error * 0.95,
                "erreur avant {before_error}, après {after_error}"
            );
            for i in 0..w * h {
                assert!((out.plane(1)[i] - 0.8 * out.plane(0)[i]).abs() < 1.0e-7);
                assert!((out.plane(2)[i] - 0.6 * out.plane(0)[i]).abs() < 1.0e-7);
            }
            let flux = |v: &[f32]| v.iter().map(|v| f64::from(v - 0.06)).sum::<f64>();
            assert!((flux(out.plane(0)) / flux(image.plane(0)) - 1.0).abs() < 0.03);
        }
    }

    #[test]
    fn protects_the_profile_of_a_bright_narrow_star() {
        let w = 128;
        let background = 0.01943;
        let mut image = Image::from_planes(
            w,
            w,
            1,
            (0..w * w)
                .map(|i| {
                    let r2 = (i as f32 % w as f32 - 64.0).powi(2) + ((i / w) as f32 - 64.0).powi(2);
                    background + 0.714 * psf::moffat(r2, 2.0, 2.8)
                })
                .collect(),
        )
        .unwrap();
        add_noise(&mut image, 0.000032);
        let result = apply(
            &image,
            frame(&image),
            Some(known_psf(1.8)),
            Settings {
                strength: 50,
                protect_stars: true,
            },
            &Job::new(),
        )
        .unwrap();
        let mut retention = 1.0_f32;
        for y in 59..70 {
            for x in 59..70 {
                let r2 = (x as f32 - 64.0).powi(2) + (y as f32 - 64.0).powi(2);
                let flux = image.plane(0)[y * w + x] - background;
                if (4.0..=25.0).contains(&r2) && flux > 0.000256 {
                    retention = retention.min((result.plane(0)[y * w + x] - background) / flux);
                }
            }
        }
        eprintln!("Étoile brillante étroite · rétention minimale des ailes : {retention:.4}");
        assert!(retention >= 0.95, "ailes creusées malgré la protection : {retention}");
    }

    #[test]
    fn protects_stellar_wings_even_when_nebulosity_sets_the_bright_percentile() {
        let w = 128;
        let sky = 0.0005;
        let image = Image::from_planes(
            w,
            w,
            1,
            (0..w * w)
                .map(|i| {
                    let x = i % w;
                    let y = i / w;
                    if y < 24 {
                        return 0.04;
                    }
                    let r2 = (x as f32 - 64.0).powi(2) + (y as f32 - 64.0).powi(2);
                    sky + 0.01 * psf::moffat(r2, 2.0, 2.8)
                })
                .collect(),
        )
        .unwrap();
        let result = apply(
            &image,
            frame(&image),
            Some(known_psf(1.8)),
            Settings {
                strength: 50,
                protect_stars: true,
            },
            &Job::new(),
        )
        .unwrap();
        for y in 59..70 {
            for x in 59..70 {
                let r2 = (x as f32 - 64.0).powi(2) + (y as f32 - 64.0).powi(2);
                if (4.0..=25.0).contains(&r2) {
                    let i = y * w + x;
                    let retention = (result.plane(0)[i] - sky) / (image.plane(0)[i] - sky);
                    assert!(retention >= 0.95, "ailes creusées à ({x},{y}) : {retention}");
                }
            }
        }
    }

    #[test]
    fn stellar_halos_do_not_develop_high_frequency_noise() {
        for fwhm in [1.8, 3.4] {
            let w = 128;
            let clean = Image::from_planes(
                w,
                w,
                1,
                (0..w * w)
                    .map(|i| {
                        let r2 = (i as f32 % w as f32 - 64.0).powi(2) + ((i / w) as f32 - 64.0).powi(2);
                        0.06 + 0.9 * psf::moffat(r2, fwhm, 2.8)
                    })
                    .collect(),
            )
            .unwrap();
            let mut noisy = clean.clone();
            add_noise(&mut noisy, 0.001);
            for strength in [50, 100] {
                let settings = Settings {
                    strength,
                    protect_stars: true,
                };
                let a = apply(&clean, frame(&clean), Some(known_psf(fwhm)), settings, &Job::new()).unwrap();
                let b = apply(&noisy, frame(&noisy), Some(known_psf(fwhm)), settings, &Job::new()).unwrap();
                let roughness = |a: &Image, b: &Image| {
                    let mut sum = 0.0_f64;
                    for y in 54..75 {
                        for x in 54..75 {
                            let r2 = (x as f32 - 64.0).powi(2) + (y as f32 - 64.0).powi(2);
                            if !(4.0..=100.0).contains(&r2) {
                                continue;
                            }
                            let i = y * w + x;
                            let residual = |i| a.plane(0)[i] - b.plane(0)[i];
                            let high =
                                residual(i) - [i - 1, i + 1, i - w, i + w].map(residual).iter().sum::<f32>() * 0.25;
                            sum += f64::from(high).powi(2);
                        }
                    }
                    sum
                };
                let ratio = roughness(&b, &a) / roughness(&noisy, &clean);
                eprintln!("Halo FWHM {fwhm}, force {strength} · énergie du bruit fin après/avant : {ratio:.4}");
                assert!(
                    ratio < 2.0,
                    "bruit fin dans le halo : {ratio}, FWHM {fwhm}, force {strength}"
                );
            }
        }
    }

    #[test]
    fn protects_saturated_cores_and_wings_on_a_noisy_sky() {
        let mut image = star_field(128, 128);
        for y in 48..81 {
            for x in 48..81 {
                let r2 = (x as f32 - 64.0).powi(2) + (y as f32 - 64.0).powi(2);
                image.plane_mut(0)[y * 128 + x] += 2.0 * psf::moffat(r2, 3.4, 2.8);
            }
        }
        add_noise(&mut image, 0.001);
        for v in image.data_mut() {
            *v = v.min(1.0);
        }
        let run = |protect_stars| {
            apply(
                &image,
                frame(&image),
                Some(known_psf(3.4)),
                Settings {
                    strength: 100,
                    protect_stars,
                },
                &Job::new(),
            )
            .unwrap()
        };
        let protected = run(true);
        let unprotected = run(false);
        assert_eq!(protected.plane(0)[64 * 128 + 64], image.plane(0)[64 * 128 + 64]);
        let wing_change = |out: &Image| {
            (54..75)
                .flat_map(|y| (54..75).map(move |x| (x, y)))
                .filter_map(|(x, y)| {
                    let r2 = (x as f32 - 64.0).powi(2) + (y as f32 - 64.0).powi(2);
                    (9.0..=64.0)
                        .contains(&r2)
                        .then(|| (out.plane(0)[y * 128 + x] - image.plane(0)[y * 128 + x]).abs())
                })
                .sum::<f32>()
        };
        assert!(wing_change(&protected) < 0.6 * wing_change(&unprotected));
        eprintln!(
            "Étoile saturée · modification des ailes protégées/libres : {:.6}",
            wing_change(&protected) / wing_change(&unprotected)
        );
        assert!(protected.data().iter().all(|v| v.is_finite()));
    }

    #[test]
    fn resolves_known_blur_and_the_loupe_matches_the_full_image() {
        let image = star_field(448, 246);
        let full = Frame {
            x: 0,
            y: 0,
            width: 448,
            height: 246,
        };
        let loupe = Frame {
            x: TILE - 6,
            y: 20,
            width: 110,
            height: 70,
        };
        let settings = Settings::default();
        let psf = psf::measure(&image, &Job::new()).unwrap().unwrap();
        assert!((psf.fwhm - 3.4).abs() <= 0.17, "FWHM mesurée = {}", psf.fwhm);
        let corrected = apply(&image, full, Some(psf), settings, &Job::new()).unwrap();
        assert!(width_at_star(&corrected) < width_at_star(&image));
        assert!(corrected.data().iter().all(|v| *v >= 0.06 - 1.0e-6));
        let preview = apply(&image, loupe, Some(psf), settings, &Job::new()).unwrap();
        assert_eq!(preview, extract(&corrected, loupe));
        let neutral = Settings {
            strength: 0,
            ..settings
        };
        assert_eq!(apply(&image, full, None, neutral, &Job::new()).unwrap(), image);
        let cancelled = Job::new();
        cancelled.cancel();
        assert!(matches!(
            apply(&image, full, Some(psf), settings, &cancelled),
            Err(ProcessError::Cancelled)
        ));
    }

    #[test]
    fn noisy_rgb_preview_matches_across_tiles_and_protected_wings() {
        let mut mono = star_field(448, 246);
        for y in 40..81 {
            for x in TILE - 20..=TILE + 20 {
                let r2 = (x as f32 - TILE as f32).powi(2) + (y as f32 - 60.0).powi(2);
                mono.plane_mut(0)[y * 448 + x] += 2.0 * psf::moffat(r2, 6.4, 2.8);
            }
        }
        add_noise(&mut mono, 0.002);
        let data = [1.0, 0.8, 0.6]
            .into_iter()
            .flat_map(|factor| mono.data().iter().map(move |v| v * factor))
            .collect();
        let image = Image::from_planes(448, 246, 3, data).unwrap();
        let settings = Settings {
            strength: 100,
            protect_stars: true,
        };
        let full = apply(&image, frame(&image), Some(known_psf(6.4)), settings, &Job::new()).unwrap();
        let area = Frame {
            x: TILE - 25,
            y: 30,
            width: 100,
            height: 100,
        };
        let preview = apply(&image, area, Some(known_psf(6.4)), settings, &Job::new()).unwrap();
        assert_eq!(preview, extract(&full, area));
    }

    #[test]
    #[ignore = "mesure de performance locale sur 26 mégapixels"]
    fn benchmark_sharp() {
        let image = star_field(6500, 4000);
        let started = std::time::Instant::now();
        let result = Deconvolution.run(&image, &Params::Null, &Job::new()).unwrap();
        assert_ne!(image, result);
        eprintln!("Déconvolution de 26 MP : {:?}", started.elapsed());
    }
}
