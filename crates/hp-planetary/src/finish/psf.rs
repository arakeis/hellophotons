//! PSF mesurée en pixels de l'empilement. Aucune PSF implicite.
use super::{Error, progress};
use hp_core::Job;

pub struct Kernel {
    taps: Vec<(isize, isize, f32)>,
}
impl Kernel {
    /// Fond soustrait par l'outil de mesure. Le format carré impair évite
    /// toute convention ambiguë sur la position de l'origine.
    pub fn measured(samples: &[f32], image_scale: f32, psf_scale: f32) -> Result<Self, Error> {
        if ![image_scale, psf_scale].iter().all(|v| (0.0001..=100.).contains(v))
            || (psf_scale / image_scale - 1.).abs() > 0.02
        {
            return Err(Error::Sampling);
        }
        let side = samples.len().isqrt();
        if !(5..=31).contains(&side)
            || side.is_multiple_of(2)
            || side * side != samples.len()
            || samples.iter().any(|v| !(0.0..=1.).contains(v))
        {
            return Err(Error::Psf);
        }
        let peak = samples[samples.len() / 2];
        if peak == 0. || samples.iter().any(|&v| v > peak) {
            return Err(Error::Center);
        }
        if peak >= 1. || samples.iter().filter(|&&v| v >= peak * 0.99999).count() > 1 {
            return Err(Error::Saturated);
        }
        let radius = (side / 2) as isize;
        let sum = samples.iter().map(|&v| v as f64).sum::<f64>();
        let (mut mx, mut my, mut xx, mut yy) = (0., 0., 0., 0.);
        let mut taps = Vec::new();
        for (i, &sample) in samples.iter().enumerate() {
            let x = (i % side) as isize - radius;
            let y = (i / side) as isize - radius;
            if x.abs().max(y.abs()) == radius && sample > peak * 0.05 {
                return Err(Error::Psf);
            }
            let weight = sample as f64 / sum;
            mx += weight * x as f64;
            my += weight * y as f64;
            xx += weight * (x * x) as f64;
            yy += weight * (y * y) as f64;
            if sample > 0. {
                taps.push((x, y, weight as f32));
            }
        }
        if mx.hypot(my) > 0.25 {
            return Err(Error::Center);
        }
        if xx.min(yy) < 0.36 || xx.max(yy) > (radius as f64 / 1.6).powi(2) {
            return Err(Error::Sampling);
        }
        Ok(Self { taps })
    }

    // Convolution à support valide. La transposée inverse les deux axes,
    // y compris pour un noyau asymétrique. Les trous ne sont jamais remplis.
    fn apply(&self, src: &[f32], dst: &mut [f32], w: usize, transpose: bool, job: &Job) -> Result<(), Error> {
        dst.fill(0.);
        let h = src.len() / w;
        let sign = if transpose { 1 } else { -1 };
        for &(x, y, k) in &self.taps {
            if job.is_cancelled() {
                return Err(Error::Cancelled);
            }
            let (dx, dy) = (sign * x, sign * y);
            let len = w.saturating_sub(dx.unsigned_abs());
            if len == 0 {
                continue;
            }
            for row in (-dy).max(0) as usize..h.saturating_sub(dy.max(0) as usize) {
                let a = row * w + (-dx).max(0) as usize;
                let b = (row as isize + dy) as usize * w + dx.max(0) as usize;
                for (d, s) in dst[a..a + len].iter_mut().zip(&src[b..b + len]) {
                    *d += k * s;
                }
            }
        }
        Ok(())
    }

    /// Richardson–Lucy amorti. H est normalisé ligne par ligne sur les
    /// données valides. La correction est divisée par Hᵀ1 au bord du champ.
    pub(super) fn restore(&self, observed: &[f32], w: usize, passes: u8, job: &Job) -> Result<Vec<f32>, Error> {
        if !(1..=8).contains(&passes) {
            return Err(Error::Psf);
        }
        let n = observed.len();
        let mut estimate: Vec<_> = observed.iter().map(|v| v.max(0.)).collect();
        let mut work = vec![0.; n];
        let mut back = vec![0.; n];
        let mut norm = vec![0.; n];
        let mut mask: Vec<_> = observed.iter().map(|v| if v.is_finite() { 1. } else { 0. }).collect();
        self.apply(&mask, &mut work, w, false, job)?;
        for i in 0..n {
            mask[i] /= work[i].max(1e-6)
        }
        self.apply(&mask, &mut norm, w, true, job)?;
        for k in 0..passes {
            self.apply(&estimate, &mut work, w, false, job)?;
            for i in 0..n {
                let predicted = work[i] * mask[i];
                let ratio = (observed[i].max(0.) + 0.002) / (predicted + 0.002);
                work[i] = ratio.clamp(0.5, 2.) * mask[i];
            }
            self.apply(&work, &mut back, w, true, job)?;
            for i in 0..n {
                if mask[i] > 0. {
                    estimate[i] *= 1. + 0.7 * (back[i] / norm[i].max(1e-6) - 1.);
                }
            }
            progress(job, (k + 1) as f32 / passes as f32)?;
        }
        Ok(estimate)
    }
}
