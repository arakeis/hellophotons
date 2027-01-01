//! Estimation d'un profil de Moffat circulaire sur des étoiles isolées.
use crate::stars;
use hp_core::{Image, Job, ProcessError, stats::median_in_place};
use serde::Serialize;

#[derive(Clone, Copy, Serialize)]
pub struct Psf {
    pub fwhm: f32,
    pub beta: f32,
    pub count: usize,
}

/// Profil circulaire de Moffat (1969), paramétré ici par FWHM et bêta.
/// https://ui.adsabs.harvard.edu/abs/1969A%26A.....3..455M/abstract
pub fn moffat(distance2: f32, fwhm: f32, beta: f32) -> f32 {
    let alpha2 = (fwhm * 0.5).powi(2) / (2_f32.powf(1.0 / beta) - 1.0);
    (1.0 + distance2 / alpha2).powf(-beta)
}

/// Estimateur HelloPhotons : grille finie, score normalisé, rejet et médianes.
/// Ces critères ne viennent pas de l'article de Moffat ; voir docs/lots/LOT-11.md.
pub fn measure(img: &Image, job: &Job) -> Result<Option<Psf>, ProcessError> {
    let stars = stars::detect(img, job)?;
    let mut fits = Vec::new();
    for star in stars.iter().take(64) {
        job.step(0.75)?;
        let cx = star.x.floor() as isize;
        let cy = star.y.floor() as isize;
        let mut sky = Vec::new();
        let mut samples = Vec::new();
        for dy in -9_isize..=9 {
            for dx in -9_isize..=9 {
                let r2 = dx * dx + dy * dy;
                let x = (cx + dx) as usize;
                let y = (cy + dy) as usize;
                let i = y * img.width() + x;
                let value = (0..img.channels()).map(|c| img.plane(c)[i]).sum::<f32>() / img.channels() as f32;
                if (64..=81).contains(&r2) {
                    sky.push(value);
                } else if r2 <= 36 {
                    samples.push((
                        (x as f32 + 0.5 - star.x).powi(2) + (y as f32 + 0.5 - star.y).powi(2),
                        value,
                    ));
                }
            }
        }
        let sky = median_in_place(&mut sky);
        for (_, value) in &mut samples {
            *value -= sky;
        }
        let energy: f32 = samples.iter().map(|(_, v)| v * v).sum();
        let mut best = (0.0, 0.0, 0.0);
        for beta in [1.8, 2.2, 2.8, 3.5, 5.0, 8.0] {
            for width in 12..=65 {
                let fwhm = width as f32 / 10.0;
                let (dot, norm) = samples.iter().fold((0.0, 0.0), |(dot, norm), &(r2, value)| {
                    let profile = moffat(r2, fwhm, beta);
                    (dot + value * profile, norm + profile * profile)
                });
                let score = dot.max(0.0).powi(2) / (norm * energy).max(f32::MIN_POSITIVE);
                if score > best.0 {
                    best = (score, fwhm, beta);
                }
            }
        }
        if best.0 >= 0.95 && (1.3..=6.4).contains(&best.1) {
            fits.push((best.1, best.2));
        }
    }
    let median_width = median_in_place(&mut fits.iter().map(|fit| fit.0).collect::<Vec<_>>());
    fits.retain(|fit| (fit.0 - median_width).abs() <= 0.23 * median_width);
    job.step(0.75)?;
    Ok((fits.len() >= 5).then(|| Psf {
        fwhm: median_in_place(&mut fits.iter().map(|fit| fit.0).collect::<Vec<_>>()),
        beta: median_in_place(&mut fits.iter().map(|fit| fit.1).collect::<Vec<_>>()),
        count: fits.len(),
    }))
}
