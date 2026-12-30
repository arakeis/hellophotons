//! Données documentaires du filtre. Elles n'activent aucune méthode de calibration.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Spectrum {
    pub bands: Vec<Band>,
    pub provenance: Provenance,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub curve: Option<Curve>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Band {
    pub label: String,
    pub center_nm: Option<f64>,
    pub fwhm_nm: Option<f64>,
    pub range_nm: Option<[f64; 2]>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Provenance {
    pub quality: Quality,
    pub source: String,
    pub conditions: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Quality {
    Nominal,
    Measured,
    Estimated,
    Unverified,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Curve {
    pub file: String,
    pub unit: Unit,
    /// Couples (nm, transmission dans l'unité d'import). Aucun rééchantillonnage.
    pub points: Vec<[f64; 2]>,
    pub provenance: Provenance,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Unit {
    Fraction,
    Percent,
}

fn text(s: &str, max: usize) -> bool {
    s.encode_utf16().count() <= max && !s.chars().any(char::is_control)
}
fn nm(value: f64) -> bool {
    value.is_finite() && value > 0. && value <= 1_000_000.
}
impl Provenance {
    fn valid(&self) -> bool {
        text(&self.source, 256) && text(&self.conditions, 256)
    }
}
impl Band {
    fn valid(&self) -> bool {
        text(&self.label, 80)
            && (!self.label.trim().is_empty()
                || self.center_nm.is_some()
                || self.fwhm_nm.is_some()
                || self.range_nm.is_some())
            && self.center_nm.is_none_or(nm)
            && self.fwhm_nm.is_none_or(nm)
            && self.center_nm.zip(self.fwhm_nm).is_none_or(|(c, w)| w < 2. * c)
            && self.range_nm.is_none_or(|[lo, hi]| {
                nm(lo) && nm(hi) && lo < hi && self.center_nm.is_none_or(|c| (lo..=hi).contains(&c))
            })
    }
}
impl Curve {
    fn valid(&self) -> bool {
        let max = match self.unit {
            Unit::Fraction => 1.,
            Unit::Percent => 100.,
        };
        self.provenance.valid()
            && text(&self.file, 256)
            && (2..=20_000).contains(&self.points.len())
            && self.points.iter().all(|&[x, y]| nm(x) && (0.0..=max).contains(&y))
            && self.points.windows(2).all(|p| p[0][0] < p[1][0])
    }
}
impl Spectrum {
    pub fn valid(&self) -> bool {
        self.bands.len() <= 32
            && self.bands.iter().all(Band::valid)
            && self.provenance.valid()
            && self.curve.as_ref().is_none_or(Curve::valid)
    }
}
