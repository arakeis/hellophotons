//! Soustraction d'une surface additive sur l'image linéaire.
//! Ajustement polynomial, rejet MAD et validation croisée ; sélection du ciel et
//! garde-fous HelloPhotons décrits dans docs/lots/LOT-06.md.
//! Pas d'attribution à un algorithme publié particulier : voir docs/REFERENCES-SCIENTIFIQUES.md.

use hp_analyze::{
    Frame,
    sky::{SkyPolygon, SkySample, sample},
};
use hp_core::UiMessage;
use hp_core::{Advice, Context, Image, Job, Level, Params, Process, ProcessError, stats::median_in_place};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

const TERMS: usize = 10;
const MIN_SAMPLES: usize = 16;

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Fineness {
    Simple,
    #[default]
    Normal,
    Fine,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SkyMode {
    #[default]
    Automatic,
    Manual,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct GradientParams {
    pub intensity: u8,
    pub fineness: Fineness,
    pub mode: SkyMode,
    pub points: Vec<Frame>,
    pub boxes: Vec<Frame>,
    pub protected: Vec<Frame>,
    #[serde(rename = "protectedPolygons")]
    pub protected_polygons: Vec<SkyPolygon>,
}

impl Default for GradientParams {
    fn default() -> Self {
        Self {
            intensity: 100,
            fineness: Fineness::Normal,
            mode: SkyMode::Automatic,
            points: Vec::new(),
            boxes: Vec::new(),
            protected: Vec::new(),
            protected_polygons: Vec::new(),
        }
    }
}

impl GradientParams {
    pub fn parse(params: &Params, image: &Image) -> Result<Self, ProcessError> {
        let p: Self = if params.is_null() {
            Self::default()
        } else {
            serde_json::from_value(params.clone()).map_err(|e| ProcessError::BadParams(e.to_string().into()))?
        };
        if p.intensity > 100
            || p.points.len() + p.boxes.len() + p.protected.len() + p.protected_polygons.len() > 200
            || p.points.iter().chain(&p.boxes).chain(&p.protected).any(|r| {
                r.width == 0
                    || r.height == 0
                    || r.x.saturating_add(r.width) > image.width()
                    || r.y.saturating_add(r.height) > image.height()
            })
        {
            return Err(ProcessError::BadParams(hp_core::UiMessage::new(
                "error.gradient.invalidMeasurement",
                "intensité ou zone de ciel invalide",
            )));
        }
        if p.protected_polygons.iter().any(|polygon| !polygon.is_valid(image)) {
            return Err(ProcessError::BadParams(hp_core::UiMessage::new(
                "error.gradient.invalidProtection",
                "contour de protection invalide",
            )));
        }
        Ok(p)
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GradientAnalysis {
    pub samples: Vec<SkySample>,
    pub degree: Option<usize>,
    pub spread: f32,
    pub direction: &'static str,
    pub possible_vignetting: bool,
    pub mode: SkyMode,
    #[serde(skip)]
    missing_sky_corner: Option<(&'static str, &'static str)>,
    #[serde(skip)]
    direction_code: &'static str,
    #[serde(skip)]
    coefficients: Vec<[f64; TERMS]>,
    #[serde(skip)]
    reference: Vec<f64>,
    #[serde(skip)]
    strength: f64,
    #[serde(skip)]
    amplitude: f64,
}

impl GradientAnalysis {
    pub fn advice(&self) -> Advice {
        if self.mode == SkyMode::Manual {
            return if self.degree.is_some() {
                Advice::localized(
                    Level::Available,
                    hp_core::UiMessage::new("advice.gradient.manualReady.title", "Modèle manuel prêt"),
                    hp_core::UiMessage::new(
                        "advice.gradient.manualReady.sentence",
                        "Le modèle utilise tes mesures. Consulte l’onglet « Image » pour voir la correction avant de l’appliquer.",
                    ),
                )
            } else {
                Advice::localized(
                    Level::Available,
                    hp_core::UiMessage::new(
                        "advice.gradient.manualInsufficient.title",
                        "Mesures manuelles insuffisantes",
                    ),
                    hp_core::UiMessage::new(
                        "advice.gradient.manualInsufficient.sentence",
                        "Ajoute au moins trois points ou boîtes de ciel répartis sur l’image. Les mesures doivent former une surface.",
                    ),
                )
            };
        }
        if self.possible_vignetting {
            return if self.degree.is_some() {
                Advice::localized(
                    Level::Available,
                    hp_core::UiMessage::new(
                        "advice.gradient.slopeAndVignetting.title",
                        "Pente détectée · vignettage possible",
                    ),
                    hp_core::UiMessage::new(
                        "advice.gradient.slopeAndVignetting.sentence",
                        "L’application peut corriger la pente du fond. Les coins sombres restent à vérifier avec les flats.",
                    ),
                )
            } else {
                Advice::localized(
                    Level::Available,
                    hp_core::UiMessage::new("advice.gradient.vignetting.title", "Vignettage possible"),
                    hp_core::UiMessage::new(
                        "advice.gradient.vignetting.sentence",
                        "Les coins sont plus sombres. L’application n’a pas trouvé de pente à corriger. Vérifie la correction par flats.",
                    ),
                )
            };
        }
        if self.degree.is_none() {
            let sentence = match self.missing_sky_corner {
                Some((code, corner)) => UiMessage::new(
                    "advice.gradient.uncertain.corner",
                    format!(
                        "Il manque des références fiables {corner}. Tu peux les indiquer avec « Choisir où mesurer »."
                    ),
                )
                .arg("corner", serde_json::json!(UiMessage::new(code, corner))),
                None => UiMessage::new(
                    "advice.gradient.uncertain.manual",
                    "L’image est conservée. Protège la nébulosité ou choisis tes références en mode manuel.",
                ),
            };
            return Advice::localized(
                Level::Available,
                UiMessage::new("advice.gradient.uncertain.title", "Fond du ciel incertain"),
                sentence,
            );
        }
        let recommended = self.spread > 3.0;
        let (level, title) = if recommended {
            (
                Level::Recommended,
                UiMessage::new("advice.gradient.detected.title", "Gradient détecté"),
            )
        } else {
            (
                Level::Available,
                UiMessage::new("advice.gradient.weak.title", "Gradient faible"),
            )
        };
        Advice::localized(
            level,
            title,
            UiMessage::new(
                "advice.gradient.measured",
                format!("Écart estimé de {:.1} % · {}.", self.spread, self.direction),
            )
            .arg("spread", (f64::from(self.spread) * 10.0).round() / 10.0)
            .arg(
                "direction",
                serde_json::json!(UiMessage::new(self.direction_code, self.direction)),
            ),
        )
    }

    fn delta(&self, channel: usize, x: f64, y: f64) -> f64 {
        (evaluate(&self.coefficients[channel], x, y) - self.reference[channel]) * self.strength
    }

    /// Correction du pixel à sa position dans l’image linéaire de pleine taille.
    pub fn correction_at(&self, channel: usize, x: f64, y: f64, width: usize, height: usize) -> f32 {
        self.delta(channel, coord(x, width), coord(y, height)) as f32
    }

    /// Modèle signé, centré sur un gris neutre. L'échelle est commune aux canaux.
    pub fn preview(&self, width: usize, height: usize) -> Option<Image> {
        self.degree?;
        let scale = self.amplitude.max(1e-7);
        let mut data = Vec::with_capacity(width * height * self.coefficients.len());
        for c in 0..self.coefficients.len() {
            for y in 0..height {
                for x in 0..width {
                    let v = self.delta(c, coord(x as f64 + 0.5, width), coord(y as f64 + 0.5, height));
                    data.push((0.5 + 0.44 * v / scale).clamp(0.0, 1.0) as f32);
                }
            }
        }
        Image::from_planes(width, height, self.coefficients.len(), data).ok()
    }
}

pub struct Gradient;

impl Process for Gradient {
    fn id(&self) -> &'static str {
        "gradient.integre"
    }
    fn done_label(&self) -> &'static str {
        "Gradient retiré"
    }
    fn history_label(&self, _img: &Image, params: &Params) -> String {
        let intensity = params["intensity"].as_u64().unwrap_or(100);
        let mode = match params["fineness"].as_str() {
            Some("simple") => "simple",
            Some("fine") => "fin",
            _ => "normal",
        };
        format!("Gradient retiré (intégré, réglage {mode}, {intensity} %)")
    }

    fn advise(&self, _img: &Image, ctx: &Context) -> Advice {
        if ctx.stretched {
            return Advice::localized(
                Level::Unavailable,
                hp_core::UiMessage::new("advice.gradient.linear.title", "Image déjà étirée"),
                hp_core::UiMessage::new(
                    "advice.gradient.linear.sentence",
                    "Le gradient se retire sur l’image linéaire, avant l’étirement.",
                ),
            );
        }
        Advice::localized(
            Level::Available,
            hp_core::UiMessage::new("advice.gradient.measure.title", "Mesure du ciel"),
            hp_core::UiMessage::new(
                "advice.gradient.measure.sentence",
                "Ouvre cette étape pour examiner le fond du ciel.",
            ),
        )
    }

    fn default_params(&self, _img: &Image, _ctx: &Context) -> Params {
        serde_json::to_value(GradientParams::default()).expect("réglages sérialisables")
    }

    fn run(&self, img: &Image, params: &Params, job: &Job) -> Result<Image, ProcessError> {
        run(img, params, job).map(|(result, _)| result)
    }
}

/// Garde le modèle qui a servi au calcul pour que la visionneuse puisse l’afficher ensuite.
pub fn run(img: &Image, params: &Params, job: &Job) -> Result<(Image, GradientAnalysis), ProcessError> {
    let params = GradientParams::parse(params, img)?;
    let analysis = analyze(img, &params, job)?;
    let result = correct(img, &analysis, job)?;
    Ok((result, analysis))
}

pub fn correct(img: &Image, analysis: &GradientAnalysis, job: &Job) -> Result<Image, ProcessError> {
    if analysis.degree.is_none() {
        let advice = analysis.advice();
        return Err(ProcessError::Failed(
            advice.sentence_message.unwrap_or_else(|| advice.sentence.into()),
        ));
    }
    job.step(0.35)?;
    let w = img.width();
    let h = img.height();
    let mut result = img.clone();
    if analysis.strength != 0.0 {
        for c in 0..img.channels() {
            result
                .plane_mut(c)
                .par_chunks_mut(w * 16)
                .enumerate()
                .try_for_each(|(band, rows)| {
                    let progress = (c * h + band * 16) as f32 / (h * img.channels()) as f32;
                    job.step(0.35 + progress * 0.64)?;
                    for (row, pixels) in rows.chunks_mut(w).enumerate() {
                        let y = coord((band * 16 + row) as f64 + 0.5, h);
                        let a = &analysis.coefficients[c];
                        // Pour cette ligne, le polynôme se réduit à quatre coefficients en x.
                        let d = a[0] + y * (a[2] + y * (a[5] + y * a[9])) - analysis.reference[c];
                        let b = a[1] + y * (a[4] + y * a[8]);
                        let q = a[3] + y * a[7];
                        for (x, pixel) in pixels.iter_mut().enumerate() {
                            let x = coord(x as f64 + 0.5, w);
                            *pixel -= ((d + x * (b + x * (q + x * a[6]))) * analysis.strength) as f32;
                        }
                    }
                    Ok::<_, ProcessError>(())
                })?;
        }
    }
    job.step(1.0)?;
    Ok(result)
}

struct Observation {
    index: usize,
    x: f64,
    y: f64,
    values: Vec<f32>,
}

pub fn analyze(img: &Image, params: &GradientParams, job: &Job) -> Result<GradientAnalysis, ProcessError> {
    let manual = (params.mode == SkyMode::Manual)
        .then(|| params.points.iter().chain(&params.boxes).copied().collect::<Vec<_>>());
    let mut samples = sample(
        img,
        manual.as_deref(),
        &params.protected,
        &params.protected_polygons,
        job,
    )?;
    let mut obs = Vec::new();
    for (index, s) in samples.iter().enumerate().filter(|(_, s)| s.accepted) {
        let r = s.frame;
        obs.push(Observation {
            index,
            x: coord(r.x as f64 + r.width as f64 / 2.0, img.width()),
            y: coord(r.y as f64 + r.height as f64 / 2.0, img.height()),
            values: s.levels.clone(),
        });
    }
    job.step(0.24)?;
    let mut analysis = GradientAnalysis {
        samples: Vec::new(),
        degree: None,
        spread: 0.0,
        direction: "fond presque uniforme",
        direction_code: "advice.gradient.direction.uniform",
        possible_vignetting: false,
        mode: params.mode,
        missing_sky_corner: None,
        coefficients: Vec::new(),
        reference: Vec::new(),
        strength: f64::from(params.intensity) / 100.0,
        amplitude: 0.0,
    };
    let channels = img.channels();
    if params.mode == SkyMode::Automatic {
        // Le premier ajustement donne une tendance pour comparer les fonds à des
        // positions différentes. Il ne valide aucune référence en lui-même.
        let candidates: Vec<_> = (0..obs.len()).collect();
        if let Some((_, trend, _)) = covered(&obs, &candidates, false)
            .then(|| fit_sky(&obs, channels, params.fineness))
            .flatten()
        {
            retain_quiet_sky(&mut obs, &mut samples, &trend);
        }
    }
    let ids: Vec<_> = (0..obs.len()).collect();
    let model = if params.mode == SkyMode::Manual {
        // La sélection manuelle contrôle les références. Un modèle simple est
        // possible dès que les points ne sont pas alignés.
        let degree = choose_degree(&obs, channels, params.fineness, false).map_or(1, |(d, _)| d);
        fit_all(&obs, &ids, channels, degree).map(|coef| (degree, coef, ids))
    } else {
        let corners = [
            ("advice.gradient.corner.topLeft", "en haut à gauche"),
            ("advice.gradient.corner.topRight", "en haut à droite"),
            ("advice.gradient.corner.bottomLeft", "en bas à gauche"),
            ("advice.gradient.corner.bottomRight", "en bas à droite"),
        ];
        let mut missing = sky_quadrants(&obs, &ids)
            .into_iter()
            .zip(corners)
            .filter_map(|(count, direction)| (count < 2).then_some(direction));
        analysis.missing_sky_corner = missing.next().filter(|_| missing.next().is_none());
        let validated = covered(&obs, &ids, false)
            .then(|| fit_sky(&obs, channels, params.fineness))
            .flatten();
        analysis.possible_vignetting = validated.as_ref().is_some_and(|(degree, coefficients, retained)| {
            *degree >= 2
                && coefficients
                    .iter()
                    .any(|coef| vignette(coef, sky_reference(coef, &obs, retained)))
        });
        if analysis.possible_vignetting {
            validated.and_then(|model| slope_with_vignetting(model, &obs))
        } else {
            validated
        }
    };
    if let Some((degree, coefficients, retained)) = model {
        for o in &obs {
            samples[o.index].accepted = false;
        }
        for &i in &retained {
            samples[obs[i].index].accepted = true;
        }
        // Le niveau de référence est évalué sur la surface, aux positions de ciel fiables.
        for coeff in &coefficients {
            let reference = sky_reference(coeff, &obs, &retained);
            let (min, max, x, y) = extrema(coeff);
            let spread = ((max - min) / reference.abs().max(1e-6) * 100.0) as f32;
            analysis.amplitude = analysis
                .amplitude
                .max((max - reference).abs().max((min - reference).abs()));
            if spread > analysis.spread {
                analysis.spread = spread;
                if spread > 3.0 {
                    (analysis.direction_code, analysis.direction) = direction(x, y);
                }
            }
            analysis.reference.push(reference);
        }
        analysis.degree = Some(degree);
        analysis.coefficients = coefficients;
    }
    analysis.samples = samples;
    job.step(0.34)?;
    Ok(analysis)
}

/// Écarte les zones qui restent brillantes dans une bande après retrait de la
/// tendance. L'enveloppe basse est une référence de comparaison, pas le modèle
/// de correction. Elle évite qu'un fond lisse de nébulosité soit validé par le fit.
fn retain_quiet_sky(obs: &mut Vec<Observation>, samples: &mut [SkySample], trend: &[[f64; TERMS]]) {
    let mut noise: Vec<_> = obs.iter().map(|o| samples[o.index].noise).collect();
    let typical = median_in_place(&mut noise);
    let margin = (0.25 * typical).max(1e-6);
    let limits: Vec<_> = trend
        .iter()
        .enumerate()
        .map(|(channel, coef)| {
            let mut values: Vec<_> = obs.iter().map(|o| residual(o, channel, coef)).collect();
            values.sort_unstable_by(f32::total_cmp);
            let last = values.len() - 1;
            (values[last / 8] - 2.0 * margin, values[last / 3] + margin)
        })
        .collect();
    obs.retain(|o| {
        let keep = trend
            .iter()
            .zip(&limits)
            .enumerate()
            .all(|(channel, (coef, &(low, high)))| (low..=high).contains(&residual(o, channel, coef)));
        samples[o.index].accepted = keep;
        keep
    });
}

fn sky_reference(coef: &[f64; TERMS], obs: &[Observation], retained: &[usize]) -> f64 {
    let mut background: Vec<_> = retained
        .iter()
        .map(|&i| evaluate(coef, obs[i].x, obs[i].y) as f32)
        .collect();
    f64::from(median_in_place(&mut background))
}

fn coord(px: f64, size: usize) -> f64 {
    2.0 * px / size as f64 - 1.0
}

fn basis(x: f64, y: f64) -> [f64; TERMS] {
    [
        1.0,
        x,
        y,
        x * x,
        x * y,
        y * y,
        x * x * x,
        x * x * y,
        x * y * y,
        y * y * y,
    ]
}

fn evaluate(coef: &[f64; TERMS], x: f64, y: f64) -> f64 {
    coef.iter().zip(basis(x, y)).map(|(a, b)| a * b).sum()
}

fn width(degree: usize) -> usize {
    [0, 3, 6, 10][degree]
}

/// Petites équations normales sur des coordonnées centrées. Un pivot presque nul refuse
/// une géométrie dégénérée, par exemple des marques alignées.
fn fit(obs: &[Observation], ids: &[usize], c: usize, degree: usize) -> Option<[f64; TERMS]> {
    let n = width(degree);
    let mut matrix = [[0.0; TERMS + 1]; TERMS];
    for &id in ids {
        let o = &obs[id];
        let b = basis(o.x, o.y);
        for i in 0..n {
            for j in 0..n {
                matrix[i][j] += b[i] * b[j];
            }
            matrix[i][n] += b[i] * f64::from(o.values[c]);
        }
    }
    for i in 0..n {
        let pivot = (i..n).max_by(|&a, &b| matrix[a][i].abs().total_cmp(&matrix[b][i].abs()))?;
        if matrix[pivot][i].abs() < 1e-8 {
            return None;
        }
        matrix.swap(i, pivot);
        let div = matrix[i][i];
        for value in &mut matrix[i][i..=n] {
            *value /= div;
        }
        let row = matrix[i];
        for (j, other) in matrix.iter_mut().enumerate().take(n) {
            if i == j {
                continue;
            }
            let factor = other[i];
            for k in i..=n {
                other[k] -= factor * row[k];
            }
        }
    }
    let mut coef = [0.0; TERMS];
    for i in 0..n {
        coef[i] = matrix[i][n];
    }
    Some(coef)
}

fn sky_quadrants(obs: &[Observation], ids: &[usize]) -> [usize; 4] {
    let mut quadrants = [0; 4];
    for &i in ids {
        let o = &obs[i];
        // Un point près des axes ne garantit pas la couverture des bords.
        if o.x.abs() > 0.4 && o.y.abs() > 0.4 {
            quadrants[(o.x > 0.0) as usize + 2 * (o.y > 0.0) as usize] += 1;
        }
    }
    quadrants
}

fn covered(obs: &[Observation], ids: &[usize], half: bool) -> bool {
    let minimum = if half { 1 } else { 2 };
    ids.len() >= MIN_SAMPLES * minimum / 2 && sky_quadrants(obs, ids).into_iter().all(|count| count >= minimum)
}

fn fit_all(obs: &[Observation], ids: &[usize], channels: usize, degree: usize) -> Option<Vec<[f64; TERMS]>> {
    (0..channels).map(|c| fit(obs, ids, c, degree)).collect()
}

fn residual(o: &Observation, c: usize, co: &[f64; TERMS]) -> f32 {
    o.values[c] - evaluate(co, o.x, o.y) as f32
}

fn robust(
    obs: &[Observation],
    ids: &[usize],
    channels: usize,
    degree: usize,
    half: bool,
) -> Option<(Vec<[f64; TERMS]>, Vec<usize>)> {
    let mut retained = ids.to_vec();
    for _ in 0..3 {
        let coefficients = fit_all(obs, &retained, channels, degree)?;
        let mut next = retained.clone();
        for (c, coef) in coefficients.iter().enumerate() {
            let mut values: Vec<_> = retained.iter().map(|&i| residual(&obs[i], c, coef)).collect();
            let center = median_in_place(&mut values);
            values.iter_mut().for_each(|v| *v = (*v - center).abs());
            let sigma = (1.4826 * median_in_place(&mut values)).max(1e-6);
            next.retain(|&i| (residual(&obs[i], c, coef) - center).abs() < 2.8 * sigma);
        }
        if next == retained {
            return Some((coefficients, retained));
        }
        if !covered(obs, &next, half) {
            return None;
        }
        retained = next;
    }
    Some((fit_all(obs, &retained, channels, degree)?, retained))
}

/// Vérification croisée sur deux ensembles dispersés dans tout le champ.
fn validation(obs: &[Observation], channels: usize, degree: usize, reject: bool) -> Option<f32> {
    let mut errors = Vec::new();
    for fold in 0..2 {
        let (training, check): (Vec<_>, Vec<_>) = (0..obs.len()).partition(|&i| i % 2 == fold);
        if !covered(obs, &training, true) || !covered(obs, &check, true) {
            return None;
        }
        let coefficients = if reject {
            robust(obs, &training, channels, degree, true)?.0
        } else {
            fit_all(obs, &training, channels, degree)?
        };
        for i in check {
            let o = &obs[i];
            let error = coefficients
                .iter()
                .enumerate()
                .map(|(c, coef)| residual(o, c, coef).abs() / o.values[c].abs().max(1e-6))
                .fold(0.0, f32::max);
            errors.push(error);
        }
    }
    errors.sort_unstable_by(f32::total_cmp);
    Some(errors[errors.len() * 2 / 3])
}

type Model = (usize, Vec<[f64; TERMS]>, Vec<usize>);

fn slope_with_vignetting((degree, mut coefficients, retained): Model, obs: &[Observation]) -> Option<Model> {
    // Dans le modèle quadratique validé, la courbure est symétrique par
    // rapport au centre. On soustrait seulement la pente qui s’y superpose.
    if degree != 2 {
        return None;
    }
    let mut has_slope = false;
    for coef in &mut coefficients {
        let reference = sky_reference(coef, obs, &retained).abs().max(1e-6);
        let slope_span = 2.0 * (coef[1].abs() + coef[2].abs());
        has_slope |= slope_span > 0.03 * reference;
        coef[3..].fill(0.0);
    }
    has_slope.then_some((1, coefficients, retained))
}

fn choose_degree(obs: &[Observation], channels: usize, fineness: Fineness, reject: bool) -> Option<(usize, f32)> {
    let max = match fineness {
        Fineness::Simple => 1,
        Fineness::Normal => 2,
        Fineness::Fine => 3,
    };
    let mut degree = 1;
    let mut error = validation(obs, channels, 1, reject)?;
    for candidate in 2..=max {
        if let Some(next) = validation(obs, channels, candidate, reject)
            && next + 0.0002 < error * 0.80
        {
            degree = candidate;
            error = next;
        }
    }
    Some((degree, error))
}

fn fit_sky(obs: &[Observation], channels: usize, fineness: Fineness) -> Option<Model> {
    let ids: Vec<_> = (0..obs.len()).collect();
    let (degree, error) = choose_degree(obs, channels, fineness, true)?;
    // Une surface lisse prédit mal un fond mêlé de structures diffuses.
    if error > 0.035 {
        return None;
    }
    let (coefficients, retained) = robust(obs, &ids, channels, degree, false)?;
    if retained.len() * 2 < obs.len() {
        return None;
    }
    Some((degree, coefficients, retained))
}

fn extrema(coef: &[f64; TERMS]) -> (f64, f64, f64, f64) {
    let (mut min, mut max, mut mx, mut my) = (f64::INFINITY, f64::NEG_INFINITY, 0.0, 0.0);
    for y in -12..=12 {
        for x in -12..=12 {
            let (x, y) = (f64::from(x) / 12.0, f64::from(y) / 12.0);
            let v = evaluate(coef, x, y);
            min = min.min(v);
            if v > max {
                (max, mx, my) = (v, x, y);
            }
        }
    }
    let threshold = ((max - min) * 0.0001).max(1e-10);
    let mut count = 0;
    for y in -12..=12 {
        for x in -12..=12 {
            let (x, y) = (f64::from(x) / 12.0, f64::from(y) / 12.0);
            if max - evaluate(coef, x, y) <= threshold {
                if count == 0 {
                    (mx, my) = (0.0, 0.0);
                }
                mx += x;
                my += y;
                count += 1;
            }
        }
    }
    (min, max, mx / f64::from(count), my / f64::from(count))
}

fn direction(x: f64, y: f64) -> (&'static str, &'static str) {
    match (
        (x * 1.5).clamp(-1.0, 1.0).round() as i32,
        (y * 1.5).clamp(-1.0, 1.0).round() as i32,
    ) {
        (-1, -1) => ("advice.gradient.direction.topLeft", "plus clair en haut à gauche"),
        (0, -1) => ("advice.gradient.direction.top", "plus clair en haut"),
        (1, -1) => ("advice.gradient.direction.topRight", "plus clair en haut à droite"),
        (-1, 0) => ("advice.gradient.direction.left", "plus clair à gauche"),
        (1, 0) => ("advice.gradient.direction.right", "plus clair à droite"),
        (-1, 1) => ("advice.gradient.direction.bottomLeft", "plus clair en bas à gauche"),
        (0, 1) => ("advice.gradient.direction.bottom", "plus clair en bas"),
        (1, 1) => ("advice.gradient.direction.bottomRight", "plus clair en bas à droite"),
        _ => ("advice.gradient.direction.centre", "plus clair au centre"),
    }
}

fn vignette(coef: &[f64; TERMS], reference: f64) -> bool {
    let center = evaluate(coef, 0.0, 0.0);
    [-1.0, 1.0].into_iter().all(|x| {
        [-1.0, 1.0]
            .into_iter()
            .all(|y| center - evaluate(coef, x, y) > 0.025 * reference.abs())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: usize = 480;
    const H: usize = 320;

    fn scene(channels: usize, value: impl Fn(usize, usize, usize, f64, f64) -> f64) -> Image {
        let mut pixels = Vec::new();
        for c in 0..channels {
            for y in 0..H {
                for x in 0..W {
                    pixels.push(value(c, x, y, coord(x as f64 + 0.5, W), coord(y as f64 + 0.5, H)) as f32);
                }
            }
        }
        Image::from_planes(W, H, channels, pixels).unwrap()
    }

    fn noise(x: usize, y: usize) -> f64 {
        let seed = (x as u64 + y as u64 * W as u64).wrapping_mul(2_654_435_761);
        (((seed ^ (seed >> 17)) % 1009) as f64 / 1009.0 - 0.5) * 0.001
    }

    fn nebula(x: f64, y: f64) -> f64 {
        let halo = 0.010 * (-x * x / 0.10 - y * y / 0.05).exp();
        let filament = 0.0025 * (-x * x / 0.15 - (y - 0.15 * x).powi(2) / 0.00015).exp();
        halo + filament
    }

    #[test]
    fn removes_colored_plane_and_preserves_faint_extended_signal() {
        let clean = scene(3, |c, px, py, x, y| {
            0.06 + c as f64 * 0.015 + noise(px, py) + nebula(x, y)
        });
        let gradient = |c: usize, x: f64, y: f64| (0.008 + c as f64 * 0.002) * x + 0.006 * y;
        let img = scene(3, |c, px, py, x, y| {
            f64::from(clean.plane(c)[py * W + px]) + gradient(c, x, y)
        });
        let params = GradientParams {
            protected: vec![Frame {
                x: 148,
                y: 112,
                width: 184,
                height: 96,
            }],
            ..Default::default()
        };
        let report = analyze(&img, &params, &Job::new()).unwrap();
        assert_eq!(report.degree, Some(1));
        assert_eq!(report.advice().level, Level::Recommended);
        let result = correct(&img, &report, &Job::new()).unwrap();
        for c in 0..3 {
            let at = |x, y: usize| y * W + x;
            let reference_error = result.plane(c)[at(W / 2, 20)] - clean.plane(c)[at(W / 2, 20)];
            for (x, y) in [(20, 20), (450, 280), (30, 290), (400, 50)] {
                let residual = result.plane(c)[at(x, y)] - clean.plane(c)[at(x, y)] - reference_error;
                assert!(residual.abs() < 0.0006, "résidu {residual}");
            }
            // Le contraste local du filament et l'excès de flux du halo sont mesurés séparément.
            let feature = |im: &Image| im.plane(c)[at(241, 161)] - im.plane(c)[at(241, 167)];
            assert!((feature(&result) - feature(&clean)).abs() < 0.00008);
            let mut halo_error = 0.0;
            let mut halo_flux = 0.0;
            for y in 130..190 {
                for x in 190..290 {
                    halo_error += result.plane(c)[at(x, y)] - clean.plane(c)[at(x, y)] - reference_error;
                    halo_flux += nebula(coord(x as f64 + 0.5, W), coord(y as f64 + 0.5, H)) as f32;
                }
            }
            assert!(halo_error.abs() / halo_flux < 0.03);
        }
        assert!(
            report
                .samples
                .iter()
                .filter(|s| s.accepted)
                .all(|s| s.frame.x + s.frame.width <= 148
                    || s.frame.x >= 332
                    || s.frame.y + s.frame.height <= 112
                    || s.frame.y >= 208)
        );
    }

    #[test]
    fn rejects_smooth_colored_nebulosity_without_a_manual_mask() {
        let rise = |x: f64, y: f64| 0.007 * x + 0.004 * y;
        let emission = |x: f64, y: f64| 0.0026 * (-(x - 0.18).powi(2) / 0.20 - y * y / 0.37).exp();
        let image = scene(3, |c, px, py, x, y| {
            0.060 + 0.01 * c as f64 + rise(x, y) + noise(px, py) + emission(x, y) * [1.0, 0.17, 0.28][c]
        });
        let report = analyze(&image, &GradientParams::default(), &Job::new()).unwrap();
        assert!(report.samples.iter().filter(|s| s.accepted).all(|s| {
            let frame = s.frame;
            let x = coord(frame.x as f64 + frame.width as f64 / 2.0, W);
            let y = coord(frame.y as f64 + frame.height as f64 / 2.0, H);
            emission(x, y) < 0.0014
        }));
        if report.degree.is_some() {
            let corrected = correct(&image, &report, &Job::new()).unwrap();
            let plane = corrected.plane(0);
            let x = 20;
            let y = 25;
            let a = plane[y * W + x];
            let b = plane[y * W + W - 1 - x];
            assert!((a - b).abs() < 0.0007);
        }
    }

    #[test]
    fn promotes_curvature_only_when_it_predicts_held_out_sky() {
        let img = scene(1, |_, px, py, x, y| {
            0.07 + 0.012 * x * x + 0.008 * x * y + 0.010 * y + noise(px, py)
        });
        let report = analyze(&img, &GradientParams::default(), &Job::new()).unwrap();
        assert_eq!(report.degree, Some(2));
        let corrected = correct(&img, &report, &Job::new()).unwrap();
        let p = corrected.plane(0);
        let (min, max) = p
            .iter()
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), &v| (a.min(v), b.max(v)));
        assert!(max - min < 0.0013, "{} {}", min, max);
        assert!(report.preview(12, 8).is_some());
        let fine = GradientParams {
            fineness: Fineness::Fine,
            ..Default::default()
        };
        assert_eq!(analyze(&img, &fine, &Job::new()).unwrap().degree, Some(2));
    }

    #[test]
    fn keeps_uniform_image_and_honors_zero_strength() {
        let img = scene(1, |_, _, _, _, _| 0.07);
        let report = analyze(&img, &GradientParams::default(), &Job::new()).unwrap();
        assert_eq!(report.advice().level, Level::Available);
        assert_eq!(correct(&img, &report, &Job::new()).unwrap(), img);
        let slope = scene(1, |_, _, _, x, y| 0.07 + 0.008 * x + 0.004 * y);
        let zero = GradientParams {
            intensity: 0,
            ..Default::default()
        };
        let report = analyze(&slope, &zero, &Job::new()).unwrap();
        assert_eq!(correct(&slope, &report, &Job::new()).unwrap(), slope);
    }

    #[test]
    fn refuses_nebulosity_or_sky_samples_confined_to_one_side() {
        let img = scene(1, |_, px, py, x, y| {
            0.05 + 0.02 * (12.0 * y + (7.0 * x).sin()).cos() + noise(px, py)
        });
        let report = analyze(&img, &GradientParams::default(), &Job::new()).unwrap();
        assert_eq!(report.degree, None);
        assert!(correct(&img, &report, &Job::new()).is_err());
        let slope = scene(1, |_, _, _, x, y| 0.07 + 0.008 * x + 0.004 * y);
        let mask = GradientParams {
            protected: vec![Frame {
                x: W / 3,
                y: 0,
                width: W - W / 3,
                height: H,
            }],
            ..Default::default()
        };
        assert!(analyze(&slope, &mask, &Job::new()).unwrap().degree.is_none());
    }

    #[test]
    fn manual_mode_uses_only_user_samples_and_requires_a_surface() {
        let img = scene(1, |_, _, _, x, y| 0.06 + 0.012 * x + 0.005 * y + nebula(x, y));
        let point = |x, y| Frame {
            x,
            y,
            width: 9,
            height: 9,
        };
        let mut params = GradientParams {
            mode: SkyMode::Manual,
            points: vec![point(10, 10), point(130, 10), point(460, 10)],
            ..Default::default()
        };
        let settings = serde_json::to_value(&params).unwrap();
        assert!(run(&img, &settings, &Job::new()).is_err());
        params.points.push(point(10, 300));
        params.protected.push(point(130, 10));
        let settings = serde_json::to_value(&params).unwrap();
        let (corrected, report) = run(&img, &settings, &Job::new()).unwrap();
        assert_eq!(report.mode, SkyMode::Manual);
        assert_eq!(report.degree, Some(1));
        assert_eq!(report.samples.len(), 4);
        assert!(report.samples.iter().all(|s| s.manual));
        assert!(!report.samples[1].accepted);
        let level = |image: &Image, x, y| image.plane(0)[y * W + x];
        assert!((level(&corrected, 25, 30) - level(&corrected, 410, 290)).abs() < 0.00005);
    }

    #[test]
    fn removes_additive_slope_and_preserves_symmetric_falloff() {
        let falloff = |x: f64, y: f64| 0.20 - 0.03 * (x * x + y * y);
        let img = scene(3, |c, _, _, x, y| {
            falloff(x, y) + 0.008 * (c as f64 + 1.0) * x + 0.004 * y
        });
        let report = analyze(&img, &GradientParams::default(), &Job::new()).unwrap();
        assert!(report.possible_vignetting);
        assert_eq!(report.degree, Some(1));
        let corrected = correct(&img, &report, &Job::new()).unwrap();
        for c in 0..img.channels() {
            let plane = corrected.plane(c);
            let center = plane[H / 2 * W + W / 2];
            for y in [0, H - 1] {
                for x in [0, W - 1] {
                    let expected = falloff(0.0, 0.0) - falloff(coord(x as f64 + 0.5, W), coord(y as f64 + 0.5, H));
                    assert!((f64::from(center - plane[y * W + x]) - expected).abs() < 0.0002);
                }
            }
        }
    }

    #[test]
    fn identifies_dark_corners_and_checks_cancellation_and_marks() {
        let img = scene(1, |_, _, _, x, y| 0.09 - 0.018 * (x * x + y * y));
        let report = analyze(&img, &GradientParams::default(), &Job::new()).unwrap();
        assert!(report.possible_vignetting);
        assert_eq!(report.degree, None);
        assert!(correct(&img, &report, &Job::new()).is_err());
        let cancelled = Job::new();
        cancelled.cancel();
        assert!(matches!(
            analyze(&img, &GradientParams::default(), &cancelled),
            Err(ProcessError::Cancelled)
        ));
        assert!(
            GradientParams::parse(
                &serde_json::json!({
                    "boxes": [{"x": W, "y": 2, "width": 4, "height": 4}]
                }),
                &img
            )
            .is_err()
        );
    }
}
