//! Finition planétaire en coordonnées de la pile, sans transformation d'affichage.
mod psf;
mod registration;
use hp_core::{Image, Job};
pub use psf::Kernel;
pub use registration::suggest;
use serde::{Deserialize, Serialize};

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum Error {
    #[error("badPsf")]
    Psf,
    #[error("psfSampling")]
    Sampling,
    #[error("psfCenter")]
    Center,
    #[error("psfSaturated")]
    Saturated,
    #[error("invalidFinish")]
    Invalid,
    #[error("cancelled")]
    Cancelled,
}

/// Décalage observé, comme en P2. Le pixel de sortie (x,y) lit (x+dx,y+dy).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Offset {
    pub dx: f32,
    pub dy: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Alignment {
    pub red: Offset,
    pub blue: Offset,
}

/// Version enregistrée avec les coefficients pour reproduire les anciennes finitions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Version {
    #[default]
    #[serde(rename = "1")]
    V1,
    #[serde(rename = "2")]
    V2,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recipe {
    pub version: Version,
    pub alignment: Alignment,
    pub gains: [f32; 3],
    pub details: [f32; 4],
    pub denoise: f32,
    pub contrast: f32,
    pub saturation: f32,
}

impl Default for Recipe {
    fn default() -> Self {
        Self {
            version: Version::V1,
            alignment: Alignment::default(),
            gains: [1.; 3],
            details: [0.; 4],
            denoise: 0.,
            contrast: 0.,
            saturation: 1.,
        }
    }
}

impl Recipe {
    pub fn validate(&self, channels: usize) -> Result<(), Error> {
        let Self {
            version,
            alignment,
            gains,
            details,
            denoise,
            contrast,
            saturation,
        } = *self;
        let maxima = match version {
            Version::V1 => [8.; 4],
            Version::V2 => [8., 32., 16., 8.],
        };
        if [alignment.red, alignment.blue]
            .iter()
            .any(|a| !(-8.0..=8.).contains(&a.dx) || !(-8.0..=8.).contains(&a.dy))
            || gains.iter().any(|g| !(0.25..=3.).contains(g))
            || details.iter().zip(maxima).any(|(g, max)| !(0.0..=max).contains(g))
            || !(0.0..=1.).contains(&denoise)
            || !(-0.5..=1.).contains(&contrast)
            || !(0.0..=2.).contains(&saturation)
            || (channels == 1 && (alignment != Alignment::default() || gains != [gains[0]; 3] || saturation != 1.))
        {
            return Err(Error::Invalid);
        }
        Ok(())
    }
}

fn progress(job: &Job, fraction: f32) -> Result<(), Error> {
    job.step(fraction).map_err(|_| Error::Cancelled)
}

// B3 à trous, sans introduire de noir dans le voisinage des pixels hors couverture.
fn blur(src: &[f32], dst: &mut [f32], width: usize, step: usize, vertical: bool) {
    let len = if vertical { src.len() / width } else { width };
    let stride = if vertical { width } else { 1 };
    for (i, v) in dst.iter_mut().enumerate() {
        if !src[i].is_finite() {
            *v = f32::NAN;
            continue;
        }
        let x = if vertical { i / width } else { i % width };
        let mut sum = 0.;
        let mut weight = 0.;
        for (k, w) in [1., 4., 6., 4., 1.].into_iter().enumerate() {
            if let Some(q) = (x + k * step).checked_sub(2 * step).filter(|&q| q < len) {
                let t = src[i - x * stride + q * stride];
                if t.is_finite() {
                    sum += w * (t - src[i]);
                    weight += w;
                }
            }
        }
        *v = src[i] + sum / weight;
    }
}

fn sample(img: &Image, c: usize, x: usize, y: usize, a: Offset) -> f32 {
    let (u, v) = (x as f32 + a.dx, y as f32 + a.dy);
    if u < 0. || v < 0. || u > (img.width() - 1) as f32 || v > (img.height() - 1) as f32 {
        return f32::NAN;
    }
    let at = |xx: f32, yy: f32| img.plane(c)[yy as usize * img.width() + xx as usize];
    let row = |yy| at(u, yy) * (1. - u.fract()) + at(u.ceil(), yy) * u.fract();
    row(v) * (1. - v.fract()) + row(v.ceil()) * v.fract()
}

/// Limite progressivement le déplacement d'une valeur vers une borne.
fn limit(change: f32, room: f32) -> f32 {
    if room <= 0. {
        return 0.;
    }
    let knee = room * 0.65;
    let excess = change.abs() - knee;
    if excess <= 0. {
        change
    } else {
        change.signum() * (knee + excess / (1. + excess / (0.95 * (room - knee))))
    }
}

pub fn render(raw: &Image, recipe: &Recipe, job: &Job) -> Result<Image, Error> {
    render_with_psf(raw, recipe, None, job)
}

pub fn render_with_psf(raw: &Image, recipe: &Recipe, psf: Option<(&Kernel, u8)>, job: &Job) -> Result<Image, Error> {
    progress(job, 0.)?;
    let (w, h, n, c) = (raw.width(), raw.height(), raw.plane_len(), raw.channels());
    recipe.validate(c)?;
    if raw
        .data()
        .iter()
        .any(|&v| !v.is_nan() && !(0.0..=1.000001).contains(&v))
    {
        return Err(Error::Invalid);
    }
    if psf.is_none() && *recipe == Recipe::default() {
        progress(job, 1.)?;
        return Ok(raw.clone());
    }
    let Recipe {
        version,
        alignment,
        gains,
        details,
        denoise,
        contrast,
        saturation,
    } = *recipe;
    let shifts = [alignment.red, Offset::default(), alignment.blue];
    let mut out = raw.clone();
    let mut luma = vec![0.; n];
    for y in 0..h {
        if y % 32 == 0 {
            progress(job, 0.2 * y as f32 / h as f32)?
        }
        for x in 0..w {
            let i = y * w + x;
            let mut rgb = [0.; 3];
            for k in 0..c {
                let value = if shifts[k] == Offset::default() {
                    raw.plane(k)[i]
                } else {
                    sample(raw, k, x, y, shifts[k])
                };
                rgb[k] = value * gains[k];
            }
            if raw.plane(0)[i].is_nan() || rgb.iter().any(|v| !v.is_finite()) {
                rgb.fill(f32::NAN)
            }
            // Une seule compression des hautes lumières pour garder les rapports RVB.
            let peak = rgb.into_iter().fold(0., f32::max);
            if peak > 0.9 && gains.iter().any(|&g| g > 1.) {
                let scale = (0.9 + (peak - 0.9) / (1. + 10. * (peak - 0.9))) / peak;
                for v in &mut rgb {
                    *v *= scale;
                }
            }
            for (k, &v) in rgb.iter().enumerate().take(c) {
                out.plane_mut(k)[i] = v
            }
            luma[i] = if c == 1 {
                rgb[0]
            } else {
                (rgb[0] + 2. * rgb[1] + rgb[2]) * 0.25
            };
        }
    }
    let mut low = if let Some((kernel, passes)) = psf {
        let mut restored = kernel.restore(&luma, w, passes, &job.segment(0.20, 0.70))?;
        for (v, &y) in restored.iter_mut().zip(&luma) {
            if !y.is_finite() {
                *v = f32::NAN
            }
        }
        restored
    } else {
        luma.clone()
    };
    let tail = job.segment(if psf.is_some() { 0.70 } else { 0.20 }, 1.);
    let job = &tail;
    let mut tmp = vec![0.; n];
    let mut next = vec![0.; n];
    let mut delta: Vec<_> = low.iter().zip(&luma).map(|(r, y)| r - y).collect();
    for (level, boost) in details.into_iter().enumerate() {
        if boost == 0. && (level != 0 || denoise == 0.) && details[level..].iter().all(|&b| b == 0.) {
            break;
        }
        blur(&low, &mut tmp, w, 1 << level, false);
        progress(job, 0.26 + level as f32 * 0.14)?;
        blur(&tmp, &mut next, w, 1 << level, true);
        for i in 0..n {
            let band = low[i] - next[i];
            let noise = denoise * 0.004;
            let confidence = band.abs() / (band.abs() + noise + f32::EPSILON);
            let shrink = if level == 0 { denoise * (1. - confidence) } else { 0. };
            delta[i] += band * (boost * confidence - shrink);
        }
        std::mem::swap(&mut low, &mut next);
        progress(job, 0.34 + level as f32 * 0.14)?;
    }
    for i in 0..n {
        if i % 16384 == 0 {
            progress(job, 0.76 + 0.24 * i as f32 / n as f32)?
        }
        let y = luma[i];
        if !y.is_finite() || y <= 0. {
            continue;
        }
        // Protéger le ciel et les transitions fortes du limbe. Un même gain
        // pour les trois canaux évite de colorer les contours renforcés.
        let detail = delta[i] * y / (y + 0.025);
        let edge = delta[i].abs();
        let enhanced = match version {
            Version::V1 => detail / (1. + (edge / 0.15).powi(2)),
            // Le renfort tend vers un plafond au lieu de diminuer sur les forts contrastes.
            Version::V2 => detail / (1. + (edge / 0.21).powi(2)).sqrt(),
        };
        let change = enhanced + contrast * y * (1. - y) * (2. * y - 1.);
        let peak = (0..c).map(|k| out.plane(k)[i]).fold(0., f32::max);
        let room = if change > 0. { (1. - peak) * y / peak } else { y };
        let scale = 1. + limit(change, room) / y;
        let mut sat = saturation - 1.;
        if sat > 0. {
            for k in 0..c {
                let v = out.plane(k)[i];
                let d = v - y;
                if d != 0. {
                    sat = sat.min(limit(sat * d, if d > 0. { 1. / scale - v } else { v }) / d);
                }
            }
        }
        for k in 0..c {
            let v = &mut out.plane_mut(k)[i];
            *v = ((*v + sat * (*v - y)) * scale).clamp(0., 1.);
        }
    }
    progress(job, 1.)?;
    Ok(out)
}

/// Approximation visuelle sur les zones lumineuses non saturées. Lorsque le
/// vert ne domine pas, garder l'essentiel de la coloration propre à l'objet.
pub fn suggest_gains(image: &Image) -> Option<[f32; 3]> {
    if image.channels() != 3 {
        return None;
    }
    let [red, green, blue] = [image.plane(0), image.plane(1), image.plane(2)];
    let brightness = |i: usize| (red[i] + 2. * green[i] + blue[i]) * 0.25;
    let peak = (0..image.plane_len()).map(brightness).fold(0., f32::max);
    let mut sums = [0f64; 3];
    let mut count = 0;
    for i in 0..image.plane_len() {
        let rgb = [red[i], green[i], blue[i]];
        if brightness(i) >= peak * 0.75 && rgb.iter().all(|v| (0.005..0.99).contains(v)) {
            for c in 0..3 {
                sums[c] += rgb[c] as f64;
            }
            count += 1;
        }
    }
    if count < 32 {
        return None;
    }
    let [r, g, b] = sums;
    let mix = if g > r && g > b { 1. } else { 0.25 };
    let gain = |v: f64| (1. + mix * (g / v - 1.)).clamp(0.5, 2.5) as f32;
    Some([gain(r), 1., gain(b)])
}
