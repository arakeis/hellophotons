//! Équilibrage des couleurs sur une image linéaire.

use crate::color_profile::ResponseProfile;
use hp_analyze::filter::{FilterKind, classify};
use hp_analyze::{
    sky,
    stars::{self, Star},
};
use hp_core::UiMessage;
use hp_core::{Advice, Context, Image, Job, Level, Params, Process, ProcessError, stats::median_in_place};
use serde::{Deserialize, Serialize};

const MIN_STARS: usize = 6;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Filter {
    #[default]
    Broadband,
    Unknown,
    Multiband,
    UvIr,
    LightPollution,
    DualBand,
    Sho,
    Hoo,
}

impl Filter {
    pub fn from_header(filter: Option<&str>, narrowband: bool) -> Self {
        let key = hp_analyze::filter::normalize(filter.unwrap_or_default());
        if key == "sho" {
            Self::Sho
        } else if key == "hoo" {
            Self::Hoo
        } else if narrowband {
            Self::DualBand
        } else {
            Self::from_kind(classify(filter))
        }
    }

    pub fn from_kind(kind: FilterKind) -> Self {
        match kind {
            FilterKind::Unknown => Self::Unknown,
            FilterKind::Multiband => Self::Multiband,
            FilterKind::Broadband | FilterKind::None => Self::Broadband,
            FilterKind::UvIr => Self::UvIr,
            FilterKind::LightPollution => Self::LightPollution,
            FilterKind::DualBand => Self::DualBand,
        }
    }

    pub fn unresolved(self) -> bool {
        matches!(self, Self::Unknown | Self::Multiband)
    }

    fn narrowband(self) -> bool {
        matches!(self, Self::DualBand | Self::Sho | Self::Hoo)
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ColorParams {
    pub neutralize: bool,
    pub filter: Filter,
    pub camera: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub response_profile: Option<ResponseProfile>,
}

impl Default for ColorParams {
    fn default() -> Self {
        Self {
            neutralize: true,
            filter: Filter::Broadband,
            camera: None,
            response_profile: None,
        }
    }
}

impl ColorParams {
    pub fn parse(params: &Params) -> Result<Self, ProcessError> {
        if params.is_null() {
            return Ok(Self::default());
        }
        serde_json::from_value(params.clone()).map_err(|e| ProcessError::BadParams(e.to_string().into()))
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GaiaColor {
    pub catalog: f32,
    pub measured: f32,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SolarFit {
    pub white_br: f32,
    pub slope: f32,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ColorAnalysis {
    pub stars: Vec<Star>,
    /// Indices B − R dans le même ordre que les étoiles retenues.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gaia_colors: Vec<GaiaColor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gaia_profile: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gaia_solar: Option<SolarFit>,
    pub fwhm: Option<f32>,
    pub sky: Option<[f32; 3]>,
    pub gains: [f32; 3],
    pub narrowband: bool,
    pub advice: Advice,
    pub can_apply: bool,
}

impl ColorAnalysis {
    pub fn label(&self) -> String {
        if self.gains == [1.0; 3] && self.stars.len() < MIN_STARS && !self.narrowband {
            return "Fond du ciel neutralisé".into();
        }
        let title = if self.narrowband {
            "Canaux équilibrés"
        } else {
            "Couleurs équilibrées"
        };
        format!("{title} (R × {:.2} · B × {:.2})", self.gains[0], self.gains[2]).replace('.', ",")
    }
}

fn sky_levels(img: &Image, job: &Job) -> Result<Option<[f32; 3]>, ProcessError> {
    let mut samples = sky::sample(img, None, &[], &[], job)?;
    samples.retain(|sample| sample.accepted);
    if samples.len() < 4 {
        return Ok(None);
    }
    // Mesurer les trois canaux dans les mêmes cases calmes et peu lumineuses.
    let brightness = |s: &sky::SkySample| s.levels.iter().sum::<f32>();
    samples.sort_unstable_by(|a, b| brightness(a).total_cmp(&brightness(b)));
    samples.truncate(samples.len().div_ceil(3).max(4));
    Ok(Some(std::array::from_fn(|c| {
        let mut values: Vec<_> = samples.iter().map(|sample| sample.levels[c]).collect();
        median_in_place(&mut values)
    })))
}

fn star_gains(stars: &[Star]) -> [f32; 3] {
    if stars.len() < MIN_STARS {
        return [1.0; 3];
    }
    std::array::from_fn(|c| {
        let mut ratios: Vec<_> = stars.iter().map(|s| s.flux[c] / s.flux[1]).collect();
        median_in_place(&mut ratios).recip().clamp(0.25, 4.0)
    })
}

fn channel_gains(img: &Image, sky: [f32; 3]) -> [f32; 3] {
    let signal: [f32; 3] = std::array::from_fn(|c| {
        let stride = img.plane_len().div_ceil(100_000).max(1);
        let mut values: Vec<_> = img
            .plane(c)
            .iter()
            .step_by(stride)
            .copied()
            .filter(|&v| v.is_finite() && v < 0.999)
            .collect();
        if values.is_empty() {
            return 0.0;
        }
        // Un percentile haut résiste aux étoiles brillantes et aux pixels chauds.
        let percentile = values.len() * 98 / 100;
        let high = *values.select_nth_unstable_by(percentile, f32::total_cmp).1;
        let median = median_in_place(&mut values);
        values.iter_mut().for_each(|v| *v = (*v - median).abs());
        let noise = 1.4826 * median_in_place(&mut values);
        let contrast = high - sky[c];
        if contrast > (3.0 * noise).max(1e-6) {
            contrast
        } else {
            0.0
        }
    });
    if signal[1] <= 0.0 {
        return [1.0; 3];
    }
    signal.map(|v| if v > 0.0 { (signal[1] / v).clamp(0.5, 2.0) } else { 1.0 })
}

pub fn analyze(img: &Image, params: &ColorParams, job: &Job) -> Result<ColorAnalysis, ProcessError> {
    if img.channels() != 3 {
        return Err(ProcessError::Failed(hp_core::UiMessage::new(
            "error.colour.monochrome",
            "L’image est monochrome. Elle n’a pas de couleurs à équilibrer.",
        )));
    }
    if params.filter.unresolved() {
        // Sans bandes identifiées, seul le fond mesuré peut être neutralisé.
        // Ne pas supposer un blanc stellaire ni une composition à bande étroite.
        let sky = sky_levels(img, job)?;
        return Ok(ColorAnalysis {
            stars: Vec::new(),
            gaia_colors: Vec::new(),
            gaia_profile: None,
            gaia_solar: None,
            fwhm: None,
            sky,
            gains: [1.0; 3],
            narrowband: false,
            can_apply: params.neutralize && sky.is_some(),
            advice: Advice::localized(
                Level::Recommended,
                UiMessage::new("advice.colour.filter.title", "Neutraliser le fond du ciel"),
                UiMessage::new(
                    "advice.colour.filter.sentence",
                    "Tu peux neutraliser le fond du ciel sans renseigner le filtre. Les gains de couleur restent inchangés.",
                ),
            ),
        });
    }
    let sky = sky_levels(img, job)?;
    let narrowband = params.filter.narrowband();
    let stars = if narrowband {
        Vec::new()
    } else {
        stars::detect(img, job)?
    };
    // Le panneau montre uniquement les références réellement utilisées pour établir les gains.
    let stars = if stars.len() >= MIN_STARS { stars } else { Vec::new() };
    let fwhm =
        (!stars.is_empty()).then(|| median_in_place(&mut stars.iter().map(|star| star.fwhm).collect::<Vec<_>>()));
    let gains = if narrowband {
        sky.map_or([1.0; 3], |sky| channel_gains(img, sky))
    } else {
        star_gains(&stars)
    };
    job.step(0.72)?;

    let sky_applied = sky.filter(|_| params.neutralize);
    let dominant = sky_applied.and_then(|levels| {
        let (c, &max) = levels.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1))?;
        let min = levels.into_iter().fold(f32::INFINITY, f32::min);
        (max > 1e-6 && (max - min) / max > 0.05).then_some(c)
    });
    let unequal_gains = gains.into_iter().any(|v| (v - 1.0).abs() > 0.05);
    let title = if narrowband {
        UiMessage::new("advice.colour.channels.title", "Équilibrage des canaux")
    } else if let Some(channel) = dominant {
        match channel {
            0 => UiMessage::new("advice.colour.cast.red", "Dominante rouge détectée"),
            1 => UiMessage::new("advice.colour.cast.green", "Dominante verte détectée"),
            _ => UiMessage::new("advice.colour.cast.blue", "Dominante bleue détectée"),
        }
    } else if unequal_gains {
        UiMessage::new("advice.colour.starsUnequal.title", "Écart de couleur sur les étoiles")
    } else if stars.is_empty() {
        UiMessage::new("advice.colour.fewStars.title", "Peu d’étoiles de référence")
    } else {
        UiMessage::new("advice.colour.balanced.title", "Couleurs proches de l’équilibre")
    };
    let sentence = if narrowband {
        if gains == [1.0; 3] {
            UiMessage::new(
                "advice.colour.channels.equal",
                "Aucun écart de signal mesurable à corriger. Les étoiles ne servent pas à fixer le blanc.",
            )
        } else {
            UiMessage::new(
                "advice.colour.channels.adjusted",
                "Les niveaux du signal sont équilibrés par canal. Les étoiles ne servent pas à fixer le blanc.",
            )
        }
    } else if let Some(width) = fwhm {
        UiMessage::new(
            "advice.colour.referenceStats",
            format!(
                "{} étoiles retenues · largeur médiane {} px.",
                stars.len(),
                format!("{width:.1}").replace('.', ",")
            ),
        )
        .arg("count", stars.len())
        .arg("width", (f64::from(width) * 10.0).round() / 10.0)
    } else {
        UiMessage::new(
            "advice.colour.referencesInsufficient",
            "Il faut au moins six étoiles isolées et non saturées pour mesurer les gains.",
        )
    };
    let sentence = if params.neutralize && sky.is_none() {
        UiMessage::new(
            "advice.colour.noSky",
            format!("{sentence} Le fond du ciel n’a pas pu être mesuré."),
        )
        .arg("sentence", serde_json::json!(sentence))
    } else {
        sentence
    };
    let can_apply = sky_applied.is_some() || !stars.is_empty() || (narrowband && gains != [1.0; 3]);
    let advice = Advice::localized(
        if dominant.is_some() || unequal_gains {
            Level::Recommended
        } else {
            Level::Available
        },
        title,
        sentence,
    );
    Ok(ColorAnalysis {
        stars,
        gaia_colors: Vec::new(),
        gaia_profile: None,
        gaia_solar: None,
        fwhm,
        sky,
        gains,
        narrowband,
        advice,
        can_apply,
    })
}

pub fn apply(img: &Image, settings: &ColorParams, report: &ColorAnalysis, job: &Job) -> Result<Image, ProcessError> {
    if !report.can_apply {
        return Err(ProcessError::Failed(hp_core::UiMessage::new(
            "error.colour.referencesInsufficient",
            "Aucune référence fiable pour équilibrer cette image.",
        )));
    }
    let sky = report.sky.unwrap_or([0.0; 3]);
    let mut data = Vec::with_capacity(img.plane_len() * 3);
    for c in 0..3 {
        let gain = report.gains[c];
        let reference = if settings.neutralize { sky[1] } else { sky[c] };
        for (i, row) in img.plane(c).chunks(8192).enumerate() {
            job.step(0.72 + 0.27 * (c as f32 + (i * 8192) as f32 / img.plane_len() as f32) / 3.0)?;
            data.extend(row.iter().map(|&v| (v - sky[c]).mul_add(gain, reference)));
        }
    }
    job.step(1.0)?;
    Image::from_planes(img.width(), img.height(), 3, data).map_err(|e| ProcessError::Failed(e.to_string().into()))
}

pub fn run(img: &Image, settings: &ColorParams, job: &Job) -> Result<(Image, ColorAnalysis), ProcessError> {
    let report = analyze(img, settings, job)?;
    Ok((apply(img, settings, &report, job)?, report))
}

pub struct Color;

impl Process for Color {
    fn id(&self) -> &'static str {
        "color.balance"
    }
    fn done_label(&self) -> &'static str {
        "Couleurs équilibrées"
    }

    fn advise(&self, img: &Image, ctx: &Context) -> Advice {
        if img.channels() != 3 {
            Advice::localized(
                Level::Unavailable,
                hp_core::UiMessage::new("advice.colour.monochrome.title", "Image monochrome"),
                hp_core::UiMessage::new(
                    "advice.colour.monochrome.sentence",
                    "Elle n’a pas de couleurs à équilibrer.",
                ),
            )
        } else if ctx.stretched {
            Advice::localized(
                Level::Unavailable,
                hp_core::UiMessage::new("advice.colour.linear.title", "Image déjà étirée"),
                hp_core::UiMessage::new(
                    "advice.colour.linear.sentence",
                    "L’équilibrage se fait pendant la préparation de l’image linéaire.",
                ),
            )
        } else {
            Advice::localized(
                Level::Available,
                hp_core::UiMessage::new("advice.colour.measure.title", "Équilibrage des couleurs"),
                hp_core::UiMessage::new(
                    "advice.colour.measure.sentence",
                    "Le fond du ciel et les couleurs sont mesurés à l’ouverture de cette étape.",
                ),
            )
        }
    }

    fn default_params(&self, _img: &Image, ctx: &Context) -> Params {
        serde_json::to_value(ColorParams {
            filter: Filter::from_header(None, ctx.narrowband),
            ..ColorParams::default()
        })
        .expect("réglages des couleurs sérialisables")
    }

    fn run(&self, img: &Image, params: &Params, job: &Job) -> Result<Image, ProcessError> {
        Ok(run(img, &ColorParams::parse(params)?, job)?.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unresolved_filters_allow_only_measured_sky_neutralization() {
        for name in [
            None,
            Some("Unknown"),
            Some("Antlia Tri-Band"),
            Some("SV220"),
            Some("SVBONY SV220 7nm SII OIII"),
        ] {
            let settings = ColorParams {
                filter: Filter::from_header(name, false),
                ..ColorParams::default()
            };
            assert!(settings.filter.unresolved());
            let img = field();
            let (balanced, report) = run(&img, &settings, &Job::new()).unwrap();
            assert!(report.can_apply);
            assert!(report.stars.is_empty());
            assert_eq!(report.gains, [1.0; 3]);
            assert!(!report.narrowband);
            assert_eq!(report.label(), "Fond du ciel neutralisé");
            let sky = report.sky.unwrap();
            for c in 0..3 {
                for (&before, &after) in img.plane(c).iter().zip(balanced.plane(c)) {
                    assert!((after - (before - sky[c] + sky[1])).abs() < 1e-6);
                }
            }
            let disabled = ColorParams {
                neutralize: false,
                ..settings.clone()
            };
            assert!(run(&img, &disabled, &Job::new()).is_err());
            let empty = Image::black(32, 32, 3).unwrap();
            assert!(run(&empty, &settings, &Job::new()).is_err());
        }
        assert_eq!(Filter::from_header(Some("Sans filtre"), false), Filter::Broadband);
        assert_eq!(Filter::from_header(Some("ZWO Duo-Band"), false), Filter::DualBand);
    }

    const W: usize = 240;
    const H: usize = 192;
    const SKY: [f32; 3] = [0.038, 0.050, 0.042];
    const RESPONSE: [f32; 3] = [1.32, 1.0, 0.72];

    fn field() -> Image {
        let points: Vec<_> = (0..5)
            .flat_map(|x| (0..4).map(move |y| (28 + 43 * x, 28 + 43 * y)))
            .collect();
        let data = (0..3)
            .flat_map(|c| {
                let points = &points;
                (0..W * H).map(move |i| {
                    let x = i % W;
                    let y = i / W;
                    let gaussian = |sx: usize, sy: usize, width: f32, flux: f32| {
                        let distance = (x.abs_diff(sx).pow(2) + y.abs_diff(sy).pow(2)) as f32;
                        flux * (-distance / (2.0 * width.powi(2))).exp()
                    };
                    let stars: f32 = points
                        .iter()
                        .enumerate()
                        .map(|(n, &(sx, sy))| {
                            let spectrum = if n == 7 && c == 0 { 1.8 } else { 1.0 };
                            gaussian(sx, sy, 1.45, 0.12 * RESPONSE[c] * spectrum)
                        })
                        .sum();
                    let saturated = gaussian(50, 50, 1.5, 1.8).min(1.0 - SKY[c]);
                    let extended = gaussian(94, 94, 7.0, 0.09);
                    let double = gaussian(177, 52, 1.5, 0.13) + gaussian(184, 52, 1.5, 0.10);
                    let noise = ((13 * i + 17 * y + 23 * c) % 119) as f32 * 0.000002 - 0.00012;
                    (SKY[c] + stars + saturated + extended + double + noise).min(1.0)
                })
            })
            .collect();
        Image::from_planes(W, H, 3, data).unwrap()
    }

    #[test]
    fn balances_known_stellar_flux_and_preserves_intrinsic_color() {
        let img = field();
        let params = ColorParams::default();
        let (balanced, report) = run(&img, &params, &Job::new()).unwrap();
        assert_eq!(report.advice.level, Level::Recommended);
        assert!(report.stars.len() >= 16, "{}", report.stars.len());
        assert!((2.8..3.7).contains(&report.fwhm.unwrap()));
        for star in &report.stars {
            for (x, y) in [(50.5, 50.5), (94.5, 94.5), (177.5, 52.5), (184.5, 52.5)] {
                assert!((star.x - x).hypot(star.y - y) > 3.0);
            }
        }
        let sky = report.sky.unwrap();
        for c in 0..3 {
            assert!((report.gains[c] * RESPONSE[c] - 1.0).abs() < 0.01);
            assert!((sky[c] - SKY[c]).abs() < 0.00015);
            assert!((balanced.plane(c)[0] - SKY[1]).abs() < 0.00025);
        }
        let red_star = 157 * W + 71;
        assert!(balanced.plane(0)[red_star] - SKY[1] > 1.65 * (balanced.plane(1)[red_star] - SKY[1]));
        let params = ColorParams {
            neutralize: false,
            ..params
        };
        let (kept, _) = run(&img, &params, &Job::new()).unwrap();
        assert!((kept.plane(0)[0] - SKY[0]).abs() < 0.00025);
    }

    #[test]
    fn narrowband_measures_signal_without_stellar_references() {
        let img = field();
        let params = ColorParams {
            filter: Filter::Sho,
            ..Default::default()
        };
        let (_, report) = run(&img, &params, &Job::new()).unwrap();
        assert!(report.narrowband);
        assert!(report.stars.is_empty());
        assert!(report.fwhm.is_none());
        assert_eq!(report.gains[1], 1.0);
        assert_ne!(report.gains, [1.0; 3]);
    }

    #[test]
    fn unmeasurable_sky_and_mono_have_no_automatic_correction() {
        let mono = Image::black(32, 32, 1).unwrap();
        let rgb = Image::black(32, 32, 3).unwrap();
        assert!(run(&mono, &ColorParams::default(), &Job::new()).is_err());
        assert!(run(&rgb, &ColorParams::default(), &Job::new()).is_err());
        assert_eq!(Color.advise(&mono, &Context::default()).level, Level::Unavailable);
    }
}
