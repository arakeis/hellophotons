//! Détection de sources ponctuelles et photométrie d’ouverture sur image linéaire.

use hp_core::{Image, Job, ProcessError, stats::median_in_place};
use serde::{Deserialize, Serialize};

const TILE: usize = 48;
const APERTURE: isize = 6;
const ANNULUS: isize = 10;
const MAX_STARS: usize = 256;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Star {
    pub x: f32,
    pub y: f32,
    pub fwhm: f32,
    /// Flux au-dessus du fond local, dans l’ordre R, V, B pour une image couleur.
    pub flux: Vec<f32>,
}

fn peak(pixels: &[f32], w: usize, i: usize) -> bool {
    let v = pixels[i];
    [i - w - 1, i - w, i - w + 1, i - 1].into_iter().all(|j| v > pixels[j])
        && [i + 1, i + w - 1, i + w, i + w + 1].into_iter().all(|j| v >= pixels[j])
}

pub fn detect(img: &Image, job: &Job) -> Result<Vec<Star>, ProcessError> {
    let (w, h) = (img.width(), img.height());
    let margin = ANNULUS as usize + 1;
    if w <= 2 * margin || h <= 2 * margin {
        return Ok(Vec::new());
    }
    let planes: Vec<_> = (0..img.channels()).map(|c| img.plane(c)).collect();
    let mut luminance = Vec::with_capacity(w * h);
    for y in 0..h {
        if y % 64 == 0 {
            job.step(0.20 + 0.12 * y as f32 / h as f32)?;
        }
        luminance.extend((y * w..(y + 1) * w).map(|i| {
            let v = planes.iter().map(|p| p[i]).sum::<f32>() / planes.len() as f32;
            if v.is_finite() { v } else { 0.0 }
        }));
    }
    let flux = |star: &Star| star.flux.iter().sum::<f32>();
    let mut stars = Vec::new();
    for top in (margin..h - margin).step_by(TILE) {
        job.step(0.32 + 0.38 * top as f32 / h as f32)?;
        for left in (margin..w - margin).step_by(TILE) {
            let right = (left + TILE).min(w - margin);
            let bottom = (top + TILE).min(h - margin);
            let mut field = Vec::new();
            for y in (top..bottom).step_by(4) {
                field.extend((left..right).step_by(4).map(|x| luminance[y * w + x]));
            }
            let sky = median_in_place(&mut field);
            field.iter_mut().for_each(|v| *v = (*v - sky).abs());
            let threshold = sky + (5.0 * 1.4826 * median_in_place(&mut field)).max(1e-6);
            let mut candidates = Vec::new();
            for y in top..bottom {
                for x in left..right {
                    let i = y * w + x;
                    if luminance[i] > threshold && peak(&luminance, w, i) {
                        candidates.push(i);
                    }
                }
            }
            candidates.sort_unstable_by(|&a, &b| luminance[b].total_cmp(&luminance[a]));
            stars.extend(
                candidates
                    .into_iter()
                    .take(24)
                    .filter_map(|i| measure(&planes, &luminance, w, i)),
            );
        }
    }
    stars.sort_unstable_by(|a, b| flux(b).total_cmp(&flux(a)));
    stars.truncate(MAX_STARS);
    Ok(stars)
}

fn disk(radius: isize) -> impl Iterator<Item = (isize, isize, isize)> {
    (-radius..=radius).flat_map(move |dy| {
        (-radius..=radius).filter_map(move |dx| {
            let r2 = dx * dx + dy * dy;
            (r2 <= radius * radius).then_some((dx, dy, r2))
        })
    })
}

fn measure(planes: &[&[f32]], luma: &[f32], w: usize, center: usize) -> Option<Star> {
    let index = |dx, dy| center.wrapping_add_signed(dy * w as isize + dx);
    let ring = || disk(ANNULUS).filter(|&(_, _, r2)| r2 >= (APERTURE + 2).pow(2));
    let mut background = Vec::with_capacity(planes.len());
    for plane in planes {
        let mut values: Vec<_> = ring().map(|(dx, dy, _)| plane[index(dx, dy)]).collect();
        if values.iter().any(|v| !v.is_finite()) {
            return None;
        }
        background.push(median_in_place(&mut values));
    }
    let sky = background.iter().sum::<f32>() / planes.len() as f32;
    let mut deviations: Vec<_> = ring().map(|(dx, dy, _)| (luma[index(dx, dy)] - sky).abs()).collect();
    let noise = (1.4826 * median_in_place(&mut deviations)).max(1e-7);
    let height = luma[center] - sky;
    if height < 5.0 * noise
        || disk(ANNULUS).any(|(dx, dy, r2)| {
            let i = index(dx, dy);
            r2 > 0 && luma[i] - sky > (5.0 * noise).max(0.08 * height) && peak(luma, w, i)
        })
    {
        return None;
    }

    let mut flux = vec![0.0; planes.len()];
    let (mut weight, mut x, mut y, mut xx, mut yy, mut xy) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for (dx, dy, _) in disk(APERTURE) {
        let i = index(dx, dy);
        for (c, plane) in planes.iter().enumerate() {
            let v = plane[i];
            if !v.is_finite() || v >= 0.999 {
                return None;
            }
            flux[c] += v - background[c];
        }
        let v = (luma[i] - sky - noise).max(0.0);
        let (dx, dy) = (dx as f32, dy as f32);
        weight += v;
        x += v * dx;
        y += v * dy;
        xx += v * dx * dx;
        yy += v * dy * dy;
        xy += v * dx * dy;
    }
    x /= weight;
    y /= weight;
    let (xx, yy, xy) = (xx / weight - x * x, yy / weight - y * y, xy / weight - x * y);
    let mean = (xx + yy) / 2.0;
    let anisotropy = ((xx - yy).powi(2) / 4.0 + xy.powi(2)).sqrt();
    let fwhm = 2.355 * mean.sqrt();
    if !(1.2..=6.0).contains(&fwhm)
        || mean - anisotropy < 0.4 * (mean + anisotropy)
        || x.hypot(y) > 1.5
        || flux.iter().any(|&v| v <= 5.0 * noise)
    {
        return None;
    }
    Some(Star {
        x: (center % w) as f32 + 0.5 + x,
        y: (center / w) as f32 + 0.5 + y,
        fwhm,
        flux,
    })
}
