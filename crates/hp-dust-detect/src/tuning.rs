//! Réglages d'un point : intensité, douceur, bord intérieur et signe.
//!
//! Chaque réglage repart de la mesure de départ, jamais du dernier passage du curseur.
use crate::detect::{Candidate, overlap, reduced, zone};
use crate::geometry::normal_cdf;
use crate::grid::median;
use crate::sky::{BLOCK, level};
use crate::source::{STEP, Source};
use crate::zone::{Controls, MANUAL_RADII, Refusal, Sign, Zone, in_range};

/// Douceur de départ, celle du profil proposé.
pub const SOFT: u32 = 25;

/// Les limites de place restent valables même sans mesure fiable.
pub fn check(source: &Source, zones: &[Zone], item: &Zone) -> Result<(), Refusal> {
    let (w, h) = (source.width, source.height);
    let inside = (0.0..w as f64).contains(&item.x) && (0.0..h as f64).contains(&item.y);
    if !inside || !in_range(item.radius, MANUAL_RADII) {
        return Err(Refusal::Position);
    }
    if let Some(other) = item.overlapping(zones) {
        return Err(overlap(other));
    }
    if item.id > zones.len() && zones.len() >= w * h / (80 * 80) {
        return Err(Refusal::TooManyPoints);
    }
    Ok(())
}

/// Zone vide posée par l'utilisateur, sans contraste ni profil.
pub(crate) fn placed(id: usize, x: f64, y: f64, radius: f64) -> Zone {
    let c = Candidate {
        x: reduced(x),
        y: reduced(y),
        radius: radius / STEP as f64,
        contrast: -1.0,
    };
    // Reprendre les valeurs exactes, sans l'arrondi du passage par la grille.
    Zone {
        x,
        y,
        radius,
        ..zone(id, &c, 0.0, [0.0; 15])
    }
}

/// Couronne aux bords flous, de maximum 1. Sans bord intérieur, la tache est pleine.
fn ring(inner: f64, soft: u32) -> [f64; 15] {
    let blur = 0.04 + f64::from(soft) * 0.004;
    let band: [f64; 15] = std::array::from_fn(|i| {
        let u = i as f64 * 0.1 + 0.05;
        let hole = if inner > 0.0 {
            normal_cdf((u - inner) / blur)
        } else {
            1.0
        };
        normal_cdf((1.0 - u) / blur) * hole * ((1.45 - u) / 0.28).clamp(0.0, 1.0)
    });
    let top = peak(&band);
    band.map(|v| v / top)
}

fn peak(profile: &[f64]) -> f64 {
    profile.iter().fold(1e-12, |a, v| a.max(v.abs()))
}

/// Ciel réduit autour d'un point : un quantile bas par bloc, en logarithme.
/// Renvoie la distance au point et la valeur des seuls blocs exploitables.
fn sky(source: &Source, x: f64, y: f64, radius: f64) -> Vec<(f64, f64)> {
    let (w, h) = (source.width, source.height);
    let first = |v: f64| ((v - radius * 1.7) / BLOCK as f64).max(0.0) as usize;
    let last = |v: f64, n: usize| (((v + radius * 1.7) / BLOCK as f64) as usize).min(n.div_ceil(BLOCK));
    let mut out = vec![];
    for by in first(y)..last(y, h) {
        for bx in first(x)..last(x, w) {
            if let Some(level) = level(source, bx, by) {
                let center = |b: usize| (b as f64 + 0.5) * BLOCK as f64 - 0.5;
                out.push(((center(bx) - x).hypot(center(by) - y) / radius, level));
            }
        }
    }
    out
}

/// Proposition de départ quand la mesure automatique échoue. À vérifier à l'œil.
pub fn manual(source: &Source, zones: &[Zone], id: usize, (x, y, radius): (f64, f64, f64)) -> Result<Zone, Refusal> {
    let mut item = Zone {
        angle: Some(0.0),
        axis_ratio: Some(1.0),
        manual: true,
        guided: Some("user".into()),
        ..placed(id, x, y, radius)
    };
    check(source, zones, &item)?;
    let margins = [x, y, source.width as f64 - x, source.height as f64 - y];
    let margin = margins.iter().copied().fold(f64::INFINITY, f64::min);
    item.clipped = margin <= 1.45 * radius;
    if margin <= 0.5 * radius && margins.iter().filter(|&&m| m >= radius).count() < 3 {
        return Err(Refusal::TwoEdges);
    }
    // Les médianes de couronnes concentriques limitent l'effet des étoiles.
    let sky = sky(source, x, y, radius);
    let level = |low: f64, high: f64| {
        let mut values: Vec<f64> = sky
            .iter()
            .filter(|(d, _)| (low..high).contains(d))
            .map(|v| v.1)
            .collect();
        (values.len() >= 6).then(|| median(&mut values))
    };
    let (center, band, outer) = (level(0.0, 0.35), level(0.5, 0.95), level(1.25, 1.65));
    let band = band.ok_or(Refusal::TooFewPixels)?;
    let delta = outer.or(center).map_or(0.0, |v| band - v);
    item.sign = if delta > 0.001 { Sign::Bright } else { Sign::Dark };
    // Sans contraste fiable, proposer un réglage faible, jamais appliqué sans accord.
    let strength = delta.abs().clamp(0.015, 0.04) * item.sign.factor();
    let full = center.is_some_and(|c| delta.abs() > 0.003 && (c - band).abs() < delta.abs() * 0.4);
    let inner = if full { 0.0 } else { 0.35 };
    item.inner_radius = (!full).then_some(inner * radius);
    item.log_profile = ring(inner, SOFT).map(|v| v * strength);
    Ok(item)
}

/// Réglages qui redonnent exactement la mesure de départ.
pub fn settings(base: &Zone) -> Controls {
    Controls {
        power: 100,
        soft: SOFT,
        inner: base.inner_radius.unwrap_or(0.0),
        sign: base.sign,
    }
}

/// Intensité maximale du curseur, sans dépasser le gain accepté par le moteur.
pub fn max_power(base: &Zone) -> u32 {
    ((100.0 * hp_dust::profile_limit(base.clipped && base.manual) / peak(&base.log_profile)) as u32).clamp(100, 150)
}

/// Redoser une mesure. Avec les réglages de départ, le profil reste identique.
pub fn adjust(base: &Zone, controls: &Controls) -> Result<Zone, Refusal> {
    let &Controls {
        power,
        soft,
        inner,
        sign,
    } = controls;
    if !(1..=150).contains(&power) || soft > 75 || !(0.0..base.radius).contains(&inner) {
        return Err(Refusal::Controls);
    }
    let mut item = Zone {
        sign,
        proposal: None,
        controls: None,
        ..base.clone()
    };
    let mut level = base.log_profile.map(f64::abs);
    if inner != base.inner_radius.unwrap_or(0.0) || soft != SOFT {
        if base.halo_offset.is_some() {
            return Err(Refusal::PairTogether);
        }
        item.axis_ratio.get_or_insert(1.0);
        item.angle.get_or_insert(0.0);
        item.inner_radius = (inner > 0.0).then_some(inner);
        item.log_harmonics = None;
        let top = level.iter().copied().fold(0.0, f64::max);
        level = ring(inner / base.radius, soft).map(|v| v * top);
    }
    if base.halo_offset.is_some() && sign != Sign::Dark {
        return Err(Refusal::PairSign);
    }
    let limit = hp_dust::profile_limit(item.clipped && item.manual);
    let factor = (f64::from(power) / 100.0).min(limit / peak(&level));
    item.log_profile = level.map(|v| sign.factor() * (v * factor).min(limit));
    if let Some(modes) = &mut item.log_harmonics {
        modes
            .iter_mut()
            .flatten()
            .for_each(|v| *v = (*v * factor).clamp(-2.0, 2.0));
    }
    Ok(item)
}
