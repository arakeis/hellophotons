//! Blanc solaire pour les magnitudes synthétiques Johnson–Kron–Cousins.
//! Les spectres XP intégrés avec un profil instrumental suivent une autre voie.
use super::{Fit, GaiaColor, Star, median_in_place};

// Ramírez et al. (2012), https://doi.org/10.1088/0004-637X/752/1/5
pub(super) const SOLAR_BR: f32 = 0.653 + 0.352;

struct Sample {
    star: Star,
    x: f32,
    // log10(R/V) et log10(B/V) dans la caméra.
    y: [f32; 2],
}

impl Sample {
    fn new(star: &Star, catalog: f32) -> Option<Self> {
        let [r, v, b] = *star.flux.as_slice() else { return None };
        if !catalog.is_finite() || ![r, v, b].iter().all(|f| f.is_finite() && *f > 0.) {
            return None;
        }
        let y = [r.log10() - v.log10(), b.log10() - v.log10()];
        Some(Self {
            star: star.clone(),
            x: catalog - SOLAR_BR,
            y,
        })
    }
}

struct Line {
    slope: f32,
    intercept: f32,
}

impl Line {
    // Pente de type Theil–Sen : Sen (1968), https://doi.org/10.1080/01621459.1968.10480934 .
    // Sélection des paires et rejet conjoint des canaux propres à HelloPhotons :
    // docs/REFERENCES-SCIENTIFIQUES.md. Les étoiles presque de même couleur contraignent peu la pente.
    fn estimate(samples: &[Sample], channel: usize) -> Option<Self> {
        let mut slopes = Vec::new();
        for (i, a) in samples.iter().enumerate() {
            for b in &samples[..i] {
                let dx = a.x - b.x;
                if dx.abs() >= 0.1 {
                    slopes.push((a.y[channel] - b.y[channel]) / dx);
                }
            }
        }
        if slopes.len() < samples.len() {
            return None;
        }
        let slope = median_in_place(&mut slopes);
        let mut offsets: Vec<_> = samples.iter().map(|s| s.y[channel] - slope * s.x).collect();
        Some(Self {
            slope,
            intercept: median_in_place(&mut offsets),
        })
    }

    fn residual(&self, sample: &Sample, channel: usize) -> f32 {
        (sample.y[channel] - (self.intercept + self.slope * sample.x)).abs()
    }
}

pub(super) fn fit<'a>(pairs: impl Iterator<Item = (&'a Star, f32)>) -> Option<Fit> {
    // Le détecteur fournit au plus 256 étoiles. Borner aussi les projets relus.
    let mut samples: Vec<_> = pairs.take(256).filter_map(|(s, x)| Sample::new(s, x)).collect();
    if samples.len() < 5 {
        return None;
    }
    let lines = [Line::estimate(&samples, 0)?, Line::estimate(&samples, 1)?];
    let limits = [0, 1].map(|c| {
        let mut residuals: Vec<_> = samples.iter().map(|s| lines[c].residual(s, c)).collect();
        (3.5 * 1.4826 * median_in_place(&mut residuals)).clamp(0.04, 0.16)
    });
    samples.retain(|s| (0..2).all(|c| lines[c].residual(s, c) <= limits[c]));
    // Éviter d'extrapoler le blanc à partir d'un champ entièrement rouge ou bleu.
    if samples.len() < 5
        || [-1., 1.]
            .iter()
            .any(|sign| samples.iter().filter(|s| sign * s.x <= 0.1).count() < 2)
    {
        return None;
    }
    let red = Line::estimate(&samples, 0)?;
    let blue = Line::estimate(&samples, 1)?;
    let slope = 2.5 * (red.slope - blue.slope);
    let gains = [10_f32.powf(-red.intercept), 1., 10_f32.powf(-blue.intercept)];
    if !slope.is_finite() || slope <= 0. || !gains.iter().all(|g| (0.25..=4.).contains(g)) {
        return None;
    }
    let (stars, colors) = samples
        .into_iter()
        .map(|s| {
            (
                s.star,
                GaiaColor {
                    catalog: s.x + SOLAR_BR,
                    measured: 2.5 * (s.y[0] - s.y[1]),
                },
            )
        })
        .unzip();
    Some(Fit {
        stars,
        colors,
        gains,
        solar_slope: Some(slope),
    })
}
