//! Étape 9, sur les pixels déjà étirés.

use hp_core::{Advice, Context, Image, Job, Level, ObjectKind, Params, Process, ProcessError};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::{
    color_boost,
    local_contrast::{self, Layers},
};

const STRAIGHT: [[f32; 2]; 2] = [[0.0, 0.0], [1.0, 1.0]];

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Bands {
    Mono,
    #[default]
    Broadband,
    Dual,
    Sho,
    Hoo,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Palette {
    #[default]
    Natural,
    Sho,
    Hoo,
}

// Intensité à 0, 25, 50, 75 et 100 % de clarté, interpolée linéairement.
type Profile = [f32; 5];

fn amount(profile: &Profile, light: f32) -> f32 {
    let pos = light.clamp(0.0, 1.0) * (profile.len() - 1) as f32;
    let index = (pos as usize).min(profile.len() - 2);
    let mix = pos - index as f32;
    profile[index] + mix * (profile[index + 1] - profile[index])
}

fn flat(level: u8) -> Profile {
    [f32::from(level) / 100.0; 5]
}

impl Palette {
    pub fn supports(self, bands: Bands) -> bool {
        match self {
            Self::Natural => true,
            Self::Sho => bands == Bands::Sho,
            Self::Hoo => matches!(bands, Bands::Sho | Bands::Hoo | Bands::Dual),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct BoostParams {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub finish_v2: Option<FinishV2>,
    pub contrast: u8,
    pub saturation: u8,
    pub hues: [u8; 6],
    pub contrast_profile: Option<Profile>,
    pub saturation_profile: Option<Profile>,
    pub hue_profiles: Option<[Profile; 6]>,
    pub curve: Vec<[f32; 2]>,
    pub palette: Palette,
    pub bands: Bands,
    pub wide: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FinishV2 {
    pub filaments: u8,
    pub broad: u8,
    pub color_protection: u8,
    pub diffuse: u8,
}
impl Default for FinishV2 {
    fn default() -> Self {
        Self {
            filaments: 100,
            broad: 90,
            color_protection: 90,
            diffuse: 10,
        }
    }
}

impl Default for BoostParams {
    fn default() -> Self {
        Self {
            finish_v2: None,
            contrast: 0,
            saturation: 0,
            hues: [0; 6],
            contrast_profile: None,
            saturation_profile: None,
            hue_profiles: None,
            curve: STRAIGHT.to_vec(),
            palette: Palette::Natural,
            bands: Bands::Broadband,
            wide: false,
        }
    }
}

impl BoostParams {
    pub fn suggested(kind: ObjectKind, bands: Bands) -> Self {
        let (contrast, saturation, wide) = match kind {
            ObjectKind::Galaxy => (48, 28, false),
            ObjectKind::Nebula => (52, 40, true),
            ObjectKind::Cluster => (22, 16, false),
            ObjectKind::Unknown => (38, 25, false),
        };
        Self {
            finish_v2: Some(FinishV2::default()),
            contrast,
            saturation: if bands == Bands::Mono { 0 } else { saturation },
            wide,
            bands,
            ..Self::default()
        }
    }

    /// Compare le grain à un pixel au relief à huit pixels, en écartant
    /// les étoiles ponctuelles par la médiane des écarts absolus.
    pub fn for_image(img: &Image, kind: ObjectKind, bands: Bands) -> Self {
        let mut settings = Self::suggested(kind, bands);
        let w = img.width();
        if w < 10 {
            return settings;
        }
        let plane = img.plane(img.channels() / 2);
        let difference = |offset: usize| {
            let mut values: Vec<_> = (0..plane.len())
                .step_by(plane.len().div_ceil(16384))
                .filter(|i| i % w + offset < w)
                .map(|i| (plane[i] - plane[i + offset]).abs())
                .collect();
            hp_core::stats::median_in_place(&mut values)
        };
        let grain = difference(1);
        let relief = difference(8);
        let confidence = ((relief - grain) / (relief + 0.0001)).clamp(0., 1.);
        if let Some(f) = &mut settings.finish_v2 {
            f.filaments = (70. + 40. * confidence).round() as u8;
            f.broad = (85. + 15. * confidence).round() as u8;
        }
        settings
    }

    pub fn parse(params: &Params) -> Result<Self, ProcessError> {
        serde_json::from_value(params.clone()).map_err(|e| ProcessError::BadParams(e.to_string().into()))
    }

    pub fn validate(&self) -> Result<(), ProcessError> {
        let curve = &self.curve;
        if !self.palette.supports(self.bands)
            || self
                .finish_v2
                .is_some_and(|f| f.filaments > 200 || f.broad > 200 || f.color_protection > 100 || f.diffuse > 100)
            || self.contrast > 100
            || self.saturation > 100
            || self.hues.iter().any(|&v| v > 100)
            || self
                .contrast_profile
                .iter()
                .chain(&self.saturation_profile)
                .chain(self.hue_profiles.iter().flatten())
                .flatten()
                .any(|v| !(0.0..=1.0).contains(v))
            || !(2..=12).contains(&curve.len())
            || curve.first() != Some(&STRAIGHT[0])
            || curve.last() != Some(&STRAIGHT[1])
            || curve.iter().flatten().any(|&v| !(0.0..=1.0).contains(&v))
            || curve.windows(2).any(|p| p[1][0] - p[0][0] < 0.009 || p[1][1] < p[0][1])
        {
            return Err(ProcessError::BadParams(hp_core::UiMessage::new(
                "error.finish.settingsMismatch",
                "curseur, courbe ou palette incompatible",
            )));
        }
        Ok(())
    }

    fn curved(&self) -> bool {
        self.curve.iter().any(|&[x, y]| (x - y).abs() > 0.000001)
    }

    fn contrast_levels(&self) -> Profile {
        self.contrast_profile.unwrap_or_else(|| flat(self.contrast))
    }

    fn saturation_levels(&self) -> Profile {
        self.saturation_profile.unwrap_or_else(|| flat(self.saturation))
    }

    fn hue_levels(&self) -> [Profile; 6] {
        self.hue_profiles.unwrap_or_else(|| self.hues.map(flat))
    }

    pub fn neutral(&self) -> bool {
        self.contrast_levels() == [0.0; 5]
            && !self.curved()
            && (self.bands == Bands::Mono
                || (self.saturation_levels() == [0.0; 5]
                    && self.hue_levels() == [[0.0; 5]; 6]
                    && self.palette == Palette::Natural))
    }
}

fn palette(rgb: [f32; 3], bands: Bands, palette: Palette) -> [f32; 3] {
    let [r, g, b] = rgb;
    match palette {
        Palette::Natural => rgb,
        // Palette dorée. L’hydrogène garde une composante verte.
        Palette::Sho => [r, 0.72 * g, b],
        Palette::Hoo => {
            let (ha, oxygen) = match bands {
                Bands::Sho => (g, b),
                _ => (r, (g + b) * 0.5),
            };
            [ha, oxygen, oxygen]
        }
    }
}

/// Masques et couches réutilisés pour plusieurs réglages d’aperçu.
pub struct BoostBasis {
    layers: Layers,
    width: usize,
    height: usize,
}

impl BoostBasis {
    pub fn prepare(img: &Image, full: &Image, wide: bool, reduction: usize, job: &Job) -> Result<Self, ProcessError> {
        Ok(Self {
            layers: local_contrast::measure(img, full, wide, reduction.max(1), false, None, job)?,
            width: img.width(),
            height: img.height(),
        })
    }

    pub fn adaptive(img: &Image, linear: Option<&Image>, wide: bool, job: &Job) -> Result<Self, ProcessError> {
        Ok(Self {
            layers: local_contrast::measure(img, img, wide, 1, true, linear, job)?,
            width: img.width(),
            height: img.height(),
        })
    }

    pub fn confidence(&self, i: usize) -> [f32; 3] {
        self.layers
            .adaptive
            .as_ref()
            .map_or([1.; 3], |m| m.masks[i].map(|v| v as f32 / 255.))
    }

    /// Distribution des pixels de l’aperçu selon la clarté d’entrée. Le poids
    /// de chaque pixel est le masque du traitement, partagé avec le rendu.
    pub fn histograms(&self, img: &Image) -> Vec<Vec<f32>> {
        const BINS: usize = 64;
        let mut histograms = vec![vec![0.0; BINS]; 7];
        let stride = img.plane_len().div_ceil(65_536).max(1);
        let planes: [_; 3] = std::array::from_fn(|c| img.plane(c.min(img.channels() - 1)));
        for i in (0..img.plane_len()).step_by(stride) {
            let rgb = planes.map(|plane| plane[i]);
            let weight = self.layers.weight[i] * local_contrast::highlight_weight(rgb) * self.confidence(i)[0];
            if weight <= 0.0 || rgb.iter().any(|&v| !(0.0..=1.0).contains(&v)) {
                continue;
            }
            let gray = rgb[0] == rgb[1] && rgb[1] == rgb[2];
            let [light, a, b] = if gray {
                [rgb[0], 0.0, 0.0]
            } else {
                color_boost::to_lab(rgb)
            };
            let bin = ((light * BINS as f32) as usize).min(BINS - 1);
            histograms[0][bin] += weight;
            if a.hypot(b) >= 0.004 {
                let (hue, next, mix) = color_boost::hue_neighbors(a, b);
                histograms[hue + 1][bin] += weight * (1.0 - mix);
                histograms[next + 1][bin] += weight * mix;
            }
        }
        histograms
    }

    pub fn at(&self, x: f64, y: f64, width: usize, height: usize) -> usize {
        let ix = ((x * self.width as f64 / width as f64) as usize).min(self.width - 1);
        let iy = ((y * self.height as f64 / height as f64) as usize).min(self.height - 1);
        iy * self.width + ix
    }
}

pub struct BoostEdit<'a> {
    settings: &'a BoostParams,
    curve: Option<Vec<f32>>,
    hues: Option<[Profile; 6]>,
    contrast: Profile,
    saturation: Profile,
    neutral: bool,
}

impl<'a> BoostEdit<'a> {
    pub fn new(settings: &'a BoostParams) -> Result<Self, ProcessError> {
        settings.validate()?;
        let hues = settings.hue_levels();
        let mono = settings.bands == Bands::Mono;
        Ok(Self {
            settings,
            curve: settings.curved().then(|| color_boost::curve(&settings.curve)),
            hues: (!mono && hues != [[0.0; 5]; 6]).then_some(hues),
            contrast: settings.contrast_levels().map(|value| 1.65 * value),
            saturation: if mono {
                [0.0; 5]
            } else {
                settings.saturation_levels().map(|value| 1.60 * value)
            },
            neutral: settings.neutral(),
        })
    }

    fn light(&self, input: f32, delta: f32, weight: f32) -> f32 {
        let curved = self
            .curve
            .as_ref()
            .map_or(input, |curve| color_boost::lookup(curve, input));
        (input + weight * (curved - input + delta)).clamp(0.0, 1.0)
    }

    pub fn pixel(&self, basis: &BoostBasis, i: usize, rgb: [f32; 3]) -> [f32; 3] {
        let mut weight = basis.layers.weight[i];
        let mut color = 1.;
        let mut detail = basis.layers.detail[i];
        if let (Some(f), Some(m)) = (self.settings.finish_v2, &basis.layers.adaptive) {
            let [sky, structure, chroma] = basis.confidence(i);
            let broad = m.broad[i];
            let extension = structure * f.diffuse as f32 / 100.;
            // Étendre surtout la zone de transition. Dans le ciel noir,
            // une structure seule ne suffit pas pour saturer le bruit.
            weight *= sky.max(extension * (0.1 + 0.9 * sky.sqrt()));
            color = 1. - f.color_protection as f32 / 100. * (1. - chroma * sky.sqrt());
            detail = structure * (detail * f.filaments as f32 + broad * f.broad as f32) / 100.;
            // Comprimer davantage les creux pour limiter les liserés sombres.
            let limit = if detail < 0. { 0.034 } else { 0.085 };
            detail /= 1. + detail.abs() / limit;
        }
        weight *= local_contrast::highlight_weight(rgb);
        if weight <= 0.0 || self.neutral || rgb.iter().any(|&v| !(0.0..=1.0).contains(&v)) {
            return rgb;
        }

        let adjusted = if rgb[0] == rgb[1] && rgb[1] == rgb[2] && self.settings.palette == Palette::Natural {
            [self.light(rgb[0], detail * amount(&self.contrast, rgb[0]), weight); 3]
        } else {
            let mapped = palette(rgb, self.settings.bands, self.settings.palette);
            let mixed = std::array::from_fn(|c| rgb[c] + weight * (mapped[c] - rgb[c]));
            let [light, a, b] = color_boost::to_lab(mixed);
            let delta = detail * amount(&self.contrast, light);
            let specific = self.hues.as_ref().map_or(0.0, |profiles| {
                color_boost::hue_boost(a, b, |hue| amount(&profiles[hue], light))
            });
            let boost = 1.0 + weight * color * (amount(&self.saturation, light) + specific);
            // Une teinte neutre et un réglage sans effet passent intactes.
            if delta == 0.0 && self.curve.is_none() && boost == 1.0 {
                mixed
            } else {
                color_boost::from_lab([self.light(light, delta, weight), boost * a, boost * b])
            }
        };
        protect_headroom(rgb, adjusted)
    }
}

fn protect_headroom(input: [f32; 3], adjusted: [f32; 3]) -> [f32; 3] {
    if adjusted.into_iter().all(|v| v < 0.90) {
        return adjusted;
    }
    // Freiner progressivement la correction quand un canal approche du blanc.
    // On réduit le déplacement RVB entier pour éviter un écrêtage par canal.
    let delta = std::array::from_fn::<_, 3, _>(|c| adjusted[c] - input[c]);
    let ratio = (0..3)
        .map(|c| delta[c] / (local_contrast::CLIPPED_HIGHLIGHT - input[c]))
        .fold(0.0, f32::max);
    if ratio <= 0.65 {
        return adjusted;
    }
    let excess = ratio - 0.65;
    let scale = (0.65 + 0.35 * excess / (excess + 0.35)) / ratio;
    std::array::from_fn(|c| input[c] + scale * delta[c])
}

pub struct Boost;

impl Process for Boost {
    fn id(&self) -> &'static str {
        "boost.objet"
    }
    fn done_label(&self) -> &'static str {
        "Objet sublimé"
    }

    fn history_label(&self, _img: &Image, params: &Params) -> String {
        let Ok(p) = BoostParams::parse(params) else {
            return self.done_label().into();
        };
        let percent = |profile: Profile| (profile.iter().sum::<f32>() * 100.0 / profile.len() as f32).round() as u8;
        let mut detail = format!(
            "contraste local {} % · saturation {} %",
            percent(p.contrast_levels()),
            percent(p.saturation_levels())
        );
        if [p.contrast_levels(), p.saturation_levels()]
            .iter()
            .any(|v| *v != [v[2]; 5])
        {
            detail.push_str(" · profils par clarté");
        }
        if p.curved() {
            detail.push_str(" · courbe ajustée");
        }
        if p.hue_levels() != [[0.0; 5]; 6] {
            detail.push_str(" · teintes ajustées");
        }
        match p.palette {
            Palette::Natural => (),
            Palette::Sho => detail.push_str(" · SHO"),
            Palette::Hoo => detail.push_str(" · HOO"),
        }
        format!("Objet sublimé ({detail})")
    }

    fn advise(&self, img: &Image, ctx: &Context) -> Advice {
        if !ctx.stretched {
            return Advice::localized(
                Level::Unavailable,
                hp_core::UiMessage::new("advice.finish.needsStretch.title", "Image à étirer"),
                hp_core::UiMessage::new(
                    "advice.finish.needsStretch.sentence",
                    "Étire l’image à l’étape 7 pour régler le contraste et les couleurs.",
                ),
            );
        }
        let n = img.plane_len();
        let stride = n.div_ceil(4_096).max(1);
        let planes: [_; 3] = std::array::from_fn(|c| img.plane(c.min(img.channels() - 1)));
        let mut levels: Vec<_> = (0..n)
            .step_by(stride)
            .map(|i| local_contrast::luminance(planes.map(|p| p[i])))
            .collect();
        let median = hp_core::stats::median_in_place(&mut levels);
        let pos = levels.len() * 9 / 10;
        let high = *levels.select_nth_unstable_by(pos, f32::total_cmp).1;
        if matches!(ctx.object, ObjectKind::Nebula | ObjectKind::Galaxy) && (0.015..0.25).contains(&(high - median)) {
            Advice::localized(
                Level::Recommended,
                hp_core::UiMessage::new("advice.finish.structure.title", "Relief à renforcer"),
                hp_core::UiMessage::new(
                    "advice.finish.structure.sentence",
                    "Les réglages proposés renforcent les structures de l’objet et protègent le ciel et les étoiles.",
                ),
            )
        } else {
            Advice::localized(
                Level::Available,
                hp_core::UiMessage::new("advice.finish.ready.title", "Finition de l’image"),
                hp_core::UiMessage::new(
                    "advice.finish.ready.sentence",
                    "Ajuste le contraste et les couleurs ou passe directement à l’export.",
                ),
            )
        }
    }

    fn default_params(&self, img: &Image, ctx: &Context) -> Params {
        let bands = if img.channels() == 1 {
            Bands::Mono
        } else if ctx.narrowband {
            Bands::Dual
        } else {
            Bands::Broadband
        };
        serde_json::to_value(BoostParams::for_image(img, ctx.object, bands)).expect("réglages sérialisables")
    }

    fn run(&self, img: &Image, params: &Params, job: &Job) -> Result<Image, ProcessError> {
        let settings = BoostParams::parse(params)?;
        let edit = BoostEdit::new(&settings)?;
        job.step(0.0)?;
        if edit.neutral {
            job.step(1.0)?;
            return Ok(img.clone());
        }
        let basis = if settings.finish_v2.is_some() {
            BoostBasis::adaptive(img, None, settings.wide, job)?
        } else {
            BoostBasis::prepare(img, img, settings.wide, 1, job)?
        };
        basis.apply(img, &settings, job)
    }
}

impl BoostBasis {
    pub fn apply(&self, img: &Image, settings: &BoostParams, job: &Job) -> Result<Image, ProcessError> {
        if self.width != img.width()
            || self.height != img.height()
            || self.layers.adaptive.is_some() != settings.finish_v2.is_some()
        {
            return Err(ProcessError::BadParams(hp_core::UiMessage::new(
                "error.finish.analysisMismatch",
                "Analyse de finition incompatible",
            )));
        }
        let edit = BoostEdit::new(settings)?;
        let basis = self;
        let n = img.plane_len();
        let planes: [_; 3] = std::array::from_fn(|c| img.plane(c.min(img.channels() - 1)));
        let mut data = vec![0.0; n * img.channels()];
        if img.channels() == 1 {
            data.par_chunks_mut(4096).enumerate().try_for_each(|(k, values)| {
                job.step(0.92 + 0.07 * (k * 4096) as f32 / n as f32)?;
                for (j, out) in values.iter_mut().enumerate() {
                    let i = k * 4096 + j;
                    *out = edit.pixel(basis, i, [planes[0][i]; 3])[0];
                }
                Ok::<_, ProcessError>(())
            })?;
        } else {
            let (r, rest) = data.split_at_mut(n);
            let (g, b) = rest.split_at_mut(n);
            r.par_chunks_mut(4096)
                .zip(g.par_chunks_mut(4096))
                .zip(b.par_chunks_mut(4096))
                .enumerate()
                .try_for_each(|(k, ((r, g), b))| {
                    job.step(0.92 + 0.07 * (k * 4096) as f32 / n as f32)?;
                    for j in 0..r.len() {
                        let i = k * 4096 + j;
                        let rgb = edit.pixel(basis, i, planes.map(|p| p[i]));
                        [r[j], g[j], b[j]] = rgb;
                    }
                    Ok::<_, ProcessError>(())
                })?;
        }
        job.step(1.0)?;
        Image::from_planes(img.width(), img.height(), img.channels(), data)
            .map_err(|err| ProcessError::Failed(err.to_string().into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: usize = 240;
    const H: usize = 164;

    fn image() -> Image {
        let data = (0..3)
            .flat_map(|c| {
                (0..W * H).map(move |i| {
                    let x = (i % W) as f32;
                    let y = (i / W) as f32;
                    let square = |x: f32| x * x;
                    let galaxy = (-(square((x - 118.0) / 55.0) + square((y - 77.0) / 34.0))).exp();
                    let arms = 0.035 * ((x - 118.0) / 4.5).cos();
                    let star = |cx, cy, height| height * (-(square(x - cx) + square(y - cy)) / 5.12).exp();
                    let noise = 0.001 * ((i * 13 % 97) as f32 / 96.0 - 0.5);
                    (0.12
                        + noise
                        + galaxy * (0.19 + arms) * [1.05, 0.80, 0.65][c]
                        + star(190.0, 130.0, 1.15)
                        + star(118.0, 49.0, 0.65))
                    .min(1.0)
                })
            })
            .collect();
        Image::from_planes(W, H, 3, data).unwrap()
    }

    fn detail_test(img: &Image, x: usize, y: usize) -> f32 {
        img.plane(0)[y * W + x]
    }

    #[test]
    fn strengthens_arm_detail_and_protects_sky_and_point_sources() {
        let input = image();
        let p = BoostParams {
            contrast: 75,
            ..Default::default()
        };
        let output = Boost
            .run(&input, &serde_json::to_value(p).unwrap(), &Job::new())
            .unwrap();
        for c in 0..3 {
            for y in 0..22 {
                for x in 0..22 {
                    let i = y * W + x;
                    assert!((output.plane(c)[i] - input.plane(c)[i]).abs() < 0.0012);
                }
            }
        }
        let arm = |img| detail_test(img, 118, 77) - detail_test(img, 132, 77);
        assert!(arm(&output) > 1.06 * arm(&input), "{} vs {}", arm(&output), arm(&input));
        for (x, y) in [(190_usize, 130), (118, 49)] {
            let flux = |img: &Image, dx: isize| detail_test(img, x.wrapping_add_signed(dx), y);
            let fwhm = |img: &Image| {
                let baseline = (flux(img, -6) + flux(img, 6)) / 2.0;
                let threshold = (baseline + flux(img, 0)) / 2.0;
                (-5..=5).filter(|&dx| flux(img, dx) > threshold).count()
            };
            assert_eq!(fwhm(&input), fwhm(&output));
            for dx in -4..=4 {
                assert!(
                    (flux(&input, dx) - flux(&output, dx)).abs() < 0.004,
                    "étoile ({x}, {y}), décalage {dx} : {} → {}",
                    flux(&input, dx),
                    flux(&output, dx)
                );
            }
        }
    }

    #[test]
    fn saturation_alone_increases_object_chroma_and_keeps_the_sky() {
        let input = image();
        let p = BoostParams {
            saturation: 60,
            ..Default::default()
        };
        let output = Boost
            .run(&input, &serde_json::to_value(p).unwrap(), &Job::new())
            .unwrap();
        let pos = 77 * W + 118;
        let lab = |img: &Image| color_boost::to_lab(std::array::from_fn(|c| img.plane(c)[pos]));
        let [light, a, b] = lab(&input);
        let [out_light, out_a, out_b] = lab(&output);
        assert!(out_a.hypot(out_b) > 1.30 * a.hypot(b));
        assert!((light - out_light).abs() < 0.0002);
        for c in 0..3 {
            assert_eq!(input.plane(c)[0], output.plane(c)[0]);
        }
    }

    #[test]
    fn flat_profiles_reproduce_existing_recipes() {
        let input = image();
        let process = |p| {
            Boost
                .run(&input, &serde_json::to_value(p).unwrap(), &Job::new())
                .unwrap()
        };
        let legacy = BoostParams {
            contrast: 52,
            saturation: 40,
            hues: [50, 25, 0, 0, 0, 0],
            ..Default::default()
        };
        let profiles = BoostParams {
            contrast_profile: Some(legacy.contrast_levels()),
            saturation_profile: Some(legacy.saturation_levels()),
            hue_profiles: Some(legacy.hue_levels()),
            ..Default::default()
        };
        assert_eq!(process(legacy), process(profiles));
    }

    #[test]
    fn shaped_profile_changes_midtones_even_when_legacy_slider_is_zero() {
        let input = image();
        let settings = BoostParams {
            saturation_profile: Some([0.0, 0.0, 1.0, 0.0, 0.0]),
            ..Default::default()
        };
        let output = Boost
            .run(&input, &serde_json::to_value(settings).unwrap(), &Job::new())
            .unwrap();
        assert_ne!(input, output);
        assert_eq!(input.plane(0)[0], output.plane(0)[0]);
        assert_eq!(amount(&[0.0, 0.0, 1.0, 0.0, 0.0], 0.375), 0.5);
    }

    #[test]
    fn histograms_select_signal_and_split_it_between_neighboring_hues() {
        let data = [0.65, 0.3, 0.24, 0.3, 0.22, 0.3].to_vec();
        let image = Image::from_planes(2, 1, 3, data).unwrap();
        let basis = BoostBasis {
            layers: Layers {
                adaptive: None,
                detail: vec![0.0; 2],
                weight: vec![0.25, 0.0],
            },
            width: 2,
            height: 1,
        };
        let histograms = basis.histograms(&image);
        let [light, _, _] = color_boost::to_lab([0.65, 0.24, 0.22]);
        let bin = (light * 64.0) as usize;
        assert_eq!(histograms[0][bin], 0.25);
        assert_eq!(histograms[0].iter().sum::<f32>(), 0.25);
        let colors: f32 = histograms[1..].iter().map(|bins| bins[bin]).sum();
        assert!((colors - 0.25).abs() < 0.000001);
        assert!(histograms[1][bin] > 0.22);
    }

    #[test]
    fn clipped_single_channel_and_its_shoulder_stay_protected_in_preview() {
        let w = 128;
        let h = 128;
        let full = Image::from_planes(
            w,
            h,
            3,
            (0..3 * w * h)
                .map(|pos| {
                    let channel = pos / (w * h);
                    let x = pos % w;
                    let y = pos / w % h;
                    if channel == 0 && x == 64 && y == 64 {
                        1.0
                    } else if (54..=75).contains(&x) && (54..=75).contains(&y) {
                        0.30
                    } else {
                        0.12
                    }
                })
                .collect(),
        )
        .unwrap();
        let reduced = Image::from_planes(
            32,
            32,
            3,
            (0..3 * 32 * 32)
                .map(|pos| {
                    if (13..=19).contains(&(pos % 32)) && (13..=19).contains(&(pos / 32 % 32)) {
                        0.30
                    } else {
                        0.12
                    }
                })
                .collect(),
        )
        .unwrap();
        // La moyenne du bloc a effacé toute valeur proche de l’écrêtage.
        assert!(!reduced.data().iter().any(|&v| v >= local_contrast::CLIPPED_HIGHLIGHT));
        let basis = BoostBasis::prepare(&reduced, &full, true, 4, &Job::new()).unwrap();
        assert_eq!(basis.layers.weight[16 * 32 + 16], 0.0);
        assert_eq!(basis.layers.weight[16 * 32 + 18], 0.0);
    }

    #[test]
    fn strong_lift_respects_highlight_headroom() {
        let basis = BoostBasis {
            layers: Layers {
                adaptive: None,
                detail: vec![0.40],
                weight: vec![1.0],
            },
            width: 1,
            height: 1,
        };
        let settings = BoostParams {
            contrast: 100,
            saturation: 100,
            ..Default::default()
        };
        let edit = BoostEdit::new(&settings).unwrap();
        let clipped = [1.0, 0.80, 0.55];
        assert_eq!(edit.pixel(&basis, 0, clipped), clipped);
        let near = [0.92, 0.85, 0.80];
        let adjusted = edit.pixel(&basis, 0, near);
        assert!(adjusted[0] > near[0]);
        assert!(adjusted.into_iter().all(|v| v < local_contrast::CLIPPED_HIGHLIGHT));
    }

    #[test]
    fn identity_settings_leave_all_pixels_exactly_intact() {
        let input = image();
        let p = BoostParams {
            curve: vec![[0.0, 0.0], [0.35, 0.35], [0.8, 0.8], [1.0, 1.0]],
            ..Default::default()
        };
        let output = Boost
            .run(&input, &serde_json::to_value(p).unwrap(), &Job::new())
            .unwrap();
        assert_eq!(input, output);
    }

    #[test]
    fn palettes_use_measured_bands_and_reject_missing_sulfur() {
        assert_eq!(palette([1.0, 0.0, 0.0], Bands::Sho, Palette::Sho), [1.0, 0.0, 0.0]);
        assert_eq!(palette([0.0, 1.0, 0.0], Bands::Sho, Palette::Sho), [0.0, 0.72, 0.0]);
        assert_eq!(palette([0.0, 0.0, 1.0], Bands::Sho, Palette::Sho), [0.0, 0.0, 1.0]);
        assert_eq!(palette([0.0, 1.0, 0.0], Bands::Sho, Palette::Hoo), [1.0, 0.0, 0.0]);
        assert_eq!(palette([0.0, 0.0, 1.0], Bands::Sho, Palette::Hoo), [0.0, 1.0, 1.0]);
        let parameters = BoostParams {
            palette: Palette::Sho,
            bands: Bands::Dual,
            ..Default::default()
        };
        assert!(parameters.validate().is_err());
    }

    #[test]
    fn curve_is_monotone_and_saturation_preserves_light_and_hue() {
        let curve = color_boost::curve(&[[0.0, 0.0], [0.20, 0.12], [0.60, 0.80], [0.85, 0.80], [1.0, 1.0]]);
        assert!(curve.windows(2).all(|p| p[0] <= p[1] + f32::EPSILON));
        let [light, a, b] = color_boost::to_lab([0.57, 0.42, 0.39]);
        let rgb = color_boost::from_lab([light, a * 1.5, b * 1.5]);
        let [new_light, new_a, new_b] = color_boost::to_lab(rgb);
        assert!((light - new_light).abs() < 0.0001);
        assert!((new_a * b - new_b * a).abs() < 0.00001);
        assert!(new_a.hypot(new_b) > 1.49 * a.hypot(b));
    }
    #[test]
    fn adaptive_maps_preserve_sky_and_resolve_faint_structure() {
        let mut data = Vec::new();
        let mut seed = 42u32;
        for c in 0..3 {
            for i in 0..W * H {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                let noise = (seed as f32 / u32::MAX as f32 - 0.5) * 0.008;
                let x = (i % W) as f32 - 120.;
                let filament = (-x * x / 60.).exp();
                data.push(0.14 + noise + filament * [0.042, 0.023, 0.018][c]);
            }
        }
        let rgb = Image::from_planes(W, H, 3, data).unwrap();
        let job = Job::new();
        let basis = BoostBasis::adaptive(&rgb, None, true, &job).unwrap();
        let settings = BoostParams::for_image(&rgb, ObjectKind::Nebula, Bands::Broadband);
        let output = basis.apply(&rgb, &settings, &job).unwrap();
        let mean = |x: usize, c: usize| (0..H).map(|y| basis.confidence(y * W + x)[c]).sum::<f32>() / H as f32;
        assert!(mean(120, 1) > mean(24, 1) + 0.4);
        assert!(mean(120, 2) > mean(24, 2) + 0.5);
        let delta = |x: usize| {
            (0..H)
                .map(|y| (output.plane(0)[y * W + x] - rgb.plane(0)[y * W + x]).abs())
                .sum::<f32>()
                / H as f32
        };
        assert!(delta(24) < 0.0002);
        assert!(delta(120) > 0.001);
        let mono = Image::from_planes(W, H, 1, rgb.plane(0).to_vec()).unwrap();
        let params = BoostParams::for_image(&mono, ObjectKind::Nebula, Bands::Mono);
        let enhanced = Boost.run(&mono, &serde_json::to_value(&params).unwrap(), &job).unwrap();
        assert_eq!(enhanced.channels(), 1);
        assert!(enhanced.plane(0)[W * 80 + 120] > mono.plane(0)[W * 80 + 120]);
        let neutral = BoostParams {
            finish_v2: Some(FinishV2::default()),
            ..Default::default()
        };
        assert_eq!(basis.apply(&rgb, &neutral, &job).unwrap(), rgb);
        let old = BoostParams::parse(&serde_json::json!({"contrast":45})).unwrap();
        assert!(old.finish_v2.is_none());
        assert!(serde_json::to_value(old).unwrap().get("finishV2").is_none());
        assert_eq!(
            BoostParams::parse(&serde_json::to_value(&settings).unwrap()).unwrap(),
            settings
        );
    }

    #[test]
    fn independent_scales_and_color_protection() {
        let img = image();
        let job = Job::new();
        let basis = BoostBasis::adaptive(&img, None, false, &job).unwrap();
        let mut params = BoostParams::suggested(ObjectKind::Galaxy, Bands::Broadband);
        params.saturation = 0;
        let f = params.finish_v2.as_mut().unwrap();
        f.broad = 0;
        f.filaments = 0;
        assert_eq!(basis.apply(&img, &params, &job).unwrap(), img);
        params.finish_v2.as_mut().unwrap().filaments = 100;
        let fine = basis.apply(&img, &params, &job).unwrap();
        params.finish_v2.as_mut().unwrap().filaments = 0;
        params.finish_v2.as_mut().unwrap().broad = 100;
        let broad = basis.apply(&img, &params, &job).unwrap();
        assert!(fine != broad && fine != img && broad != img);
        params.finish_v2.as_mut().unwrap().color_protection = 101;
        assert!(params.validate().is_err());
    }
}
