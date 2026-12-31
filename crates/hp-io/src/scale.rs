//! Conversion vers les unités de [`hp_core::scale`].
use rayon::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScaleSource {
    /// Acquisition ou master, sans conversion des unités physiques.
    Sensor,
    /// Unités connues de l'échange avec un logiciel externe.
    Linear,
    /// HPWHITE, ancien HPSTACK ou bornes XISF.
    Header,
    /// Conversion d'un format entier.
    Integer,
    /// Flottants sans indication d'échelle.
    Estimated,
}

/// Conversion après décodage (et application de BZERO/BSCALE pour FITS).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScaleReport {
    pub source: ScaleSource,
    /// Valeur retranchée avant la division.
    pub offset: f32,
    /// Diviseur commun à tous les canaux.
    pub divisor: f32,
    pub replaced_non_finite: usize,
}

impl ScaleReport {
    pub fn identity(source: ScaleSource) -> Self {
        Self {
            source,
            offset: 0.,
            divisor: 1.,
            replaced_non_finite: 0,
        }
    }

    pub(crate) fn estimated(data: &mut [f32]) -> Self {
        let divisor = hp_core::scale::estimate_white(data);
        Self::apply(data, ScaleSource::Estimated, 0., divisor, false)
    }

    pub(crate) fn apply(data: &mut [f32], source: ScaleSource, offset: f32, divisor: f32, clip: bool) -> Self {
        let k = 1. / divisor;
        let replaced_non_finite = data
            .par_iter_mut()
            .map(|v| {
                let x = (*v - offset) * k;
                if !x.is_finite() {
                    *v = 0.;
                    1usize
                } else {
                    *v = if clip { x.clamp(0., 1.) } else { x };
                    0
                }
            })
            .sum();
        Self {
            source,
            offset,
            divisor,
            replaced_non_finite,
        }
    }
}
