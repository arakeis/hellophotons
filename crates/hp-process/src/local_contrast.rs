//! Couches de détail à trous et protection du ciel et des sources ponctuelles.

use hp_analyze::stars;
use hp_core::{Image, Job, ProcessError, stats::median_in_place};
use rayon::prelude::*;

pub(crate) fn luminance([r, g, b]: [f32; 3]) -> f32 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// Lissage B3 séparable [1, 4, 6, 4, 1]/16, sans décimation, pas dilaté à chaque échelle.
/// Les différences de lissages forment la décomposition à trous ; bords répétés.
/// Contexte : Starck et al., https://arxiv.org/abs/0903.3383 ; variantes de traitement
/// décrites dans docs/REFERENCES-SCIENTIFIQUES.md et docs/lots/LOT-10.md.
pub(crate) fn blur(source: &[f32], scratch: &mut [f32], out: &mut [f32], w: usize, h: usize, step: usize) {
    fn kernel(center: usize, step: usize, last: usize) -> [usize; 5] {
        [
            center.saturating_sub(2 * step),
            center.saturating_sub(step),
            center,
            (center + step).min(last),
            (center + 2 * step).min(last),
        ]
    }
    let weighted = |a, b, c, d, e| (a + e + 4.0 * (b + d) + 6.0 * c) / 16.0;
    let cols: Vec<_> = (0..w).map(|x| kernel(x, step, w - 1)).collect();
    scratch
        .par_chunks_mut(w)
        .zip(source.par_chunks(w))
        .for_each(|(row, input)| {
            for (v, &[a, b, c, d, e]) in row.iter_mut().zip(&cols) {
                *v = weighted(input[a], input[b], input[c], input[d], input[e]);
            }
        });
    out.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        let [a, b, c, d, e] = kernel(y, step, h - 1).map(|i| i * w);
        for (x, v) in row.iter_mut().enumerate() {
            *v = weighted(
                scratch[a + x],
                scratch[b + x],
                scratch[c + x],
                scratch[d + x],
                scratch[e + x],
            );
        }
    });
}

pub(crate) const CLIPPED_HIGHLIGHT: f32 = 0.985;

fn ramp(x: f32, low: f32, high: f32) -> f32 {
    let t = ((x - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub(crate) fn highlight_weight(rgb: [f32; 3]) -> f32 {
    1.0 - ramp(rgb.into_iter().fold(0.0, f32::max), 0.78, CLIPPED_HIGHLIGHT)
}

fn dilate(source: &[f32], scratch: &mut [f32], out: &mut [f32], w: usize, radius: usize) {
    let h = source.len() / w;
    scratch
        .par_chunks_mut(w)
        .zip(source.par_chunks(w))
        .for_each(|(row, peak)| {
            for (x, v) in row.iter_mut().enumerate() {
                *v = peak[x.saturating_sub(radius)..(x + radius + 1).min(w)]
                    .iter()
                    .copied()
                    .fold(0.0, f32::max);
            }
        });
    out.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        let rows = y.saturating_sub(radius)..(y + radius + 1).min(h);
        for (x, v) in row.iter_mut().enumerate() {
            *v = rows.clone().map(|y| scratch[y * w + x]).fold(0.0, f32::max);
        }
    });
}

fn clipped_cores(full: &Image, width: usize, height: usize, reduction: usize) -> Vec<f32> {
    let planes: Vec<_> = (0..full.channels()).map(|channel| full.plane(channel)).collect();
    (0..width * height)
        .into_par_iter()
        .map(|i| {
            let (x, y) = (i % width * reduction, i / width * reduction);
            let clipped = planes.iter().any(|plane| {
                (y..(y + reduction).min(full.height())).any(|row| {
                    let start = row * full.width() + x;
                    let end = row * full.width() + (x + reduction).min(full.width());
                    plane[start..end]
                        .iter()
                        .any(|&v| v.is_finite() && v >= CLIPPED_HIGHLIGHT)
                })
            });
            if clipped { 1.0 } else { 0.0 }
        })
        .collect()
}

pub(crate) struct Layers {
    pub detail: Vec<f32>,
    pub adaptive: Option<Adaptive>,
    pub weight: Vec<f32>,
}

// Une seule analyse de l'image entière, sans statistiques locales par tuile.
// Les trois confiances sont quantifiées, les corrections restent flottantes.
pub(crate) struct Adaptive {
    pub broad: Vec<f32>,
    pub masks: Vec<[u8; 3]>,
}

fn chroma_confidence(
    img: &Image,
    scratch: &mut [f32],
    near: &mut [f32],
    far: &mut [f32],
    job: &Job,
) -> Result<Vec<[u8; 3]>, ProcessError> {
    let n = img.plane_len();
    let mut masks = vec![[0u8; 3]; n];
    if img.channels() == 1 {
        return Ok(masks);
    }
    let (w, h) = (img.width(), img.height());
    // Différences de couleurs centrées sur le fond. Une teinte cohérente
    // sur plusieurs pixels doit dépasser le bruit propre à cette différence.
    for c in [0, 2] {
        let diff: Vec<_> = img.plane(c).par_iter().zip(img.plane(1)).map(|(a, b)| a - b).collect();
        blur(&diff, scratch, near, w, h, 1);
        blur(near, scratch, far, w, h, 2);
        let stride = n.div_ceil(65536);
        let mut sample: Vec<_> = diff
            .iter()
            .zip(near.iter())
            .step_by(stride)
            .map(|(a, b)| (a - b).abs())
            .collect();
        let sigma = (1.4826 * median_in_place(&mut sample)).max(1e-8);
        sample.clear();
        sample.extend(far.iter().step_by(stride).copied());
        let background = median_in_place(&mut sample);
        masks.par_iter_mut().enumerate().for_each(|(i, m)| {
            let signal = (far[i] - background).abs();
            let coherent = 1. - ramp((diff[i] - far[i]).abs(), 2.5 * sigma, 6. * sigma);
            m[2] = m[2].max((255. * coherent * ramp(signal, 0.5 * sigma, 2. * sigma)).round() as u8);
        });
        job.step(0.76)?;
    }
    Ok(masks)
}

pub(crate) fn measure(
    img: &Image,
    full: &Image,
    wide: bool,
    reduction: usize,
    adaptive: bool,
    linear: Option<&Image>,
    job: &Job,
) -> Result<Layers, ProcessError> {
    let (w, h) = (img.width(), img.height());
    let len = img.plane_len();
    let mono = img.channels() == 1;
    let planes: [_; 3] = std::array::from_fn(|c| img.plane(if mono { 0 } else { c }));
    let detected = stars::detect(img, job)?;
    job.step(0.71)?;
    let lum: Vec<_> = (0..len)
        .into_par_iter()
        .map(|i| luminance(planes.map(|p| p[i].clamp(0.0, 1.0))))
        .collect();
    let mut near = vec![0.0; len];
    let mut far = vec![0.0; len];
    let mut scratch = vec![0.0; len];
    blur(&lum, &mut scratch, &mut near, w, h, 1);

    let stride = len.div_ceil(65_536).max(1);
    let mut residuals: Vec<_> = lum
        .iter()
        .zip(&near)
        .step_by(stride)
        .map(|(a, b)| (a - b).abs())
        .collect();
    let noise = 1.4826 * median_in_place(&mut residuals);

    // Les pointes complètent la photométrie pour les étoiles trop serrées.
    let peaks: Vec<_> = lum
        .par_iter()
        .zip(&near)
        .map(|(&l, &base)| {
            let edge = (l - base).max(0.0);
            let threshold = (0.015_f32).max(4.0 * noise).max(0.14 * base);
            ramp(edge, threshold, threshold * 2.2)
        })
        .collect();
    // Dilatation séparée, puis flou doux autour des structures protégées.
    let spread = 8_usize.div_ceil(reduction).max(1);
    dilate(&peaks, &mut scratch, &mut far, w, spread);
    let mut protection = vec![0.0; len];
    blur(&far, &mut scratch, &mut protection, w, h, spread.div_ceil(2));
    protection.par_iter_mut().for_each(|v| *v = (*v * 1.4).min(1.0));
    // Un plateau écrêté peut n’avoir aucun pic local au centre. Mesurer
    // les plateaux avant réduction pour conserver leur masque dans l’aperçu.
    let mut clipped = clipped_cores(full, w, h, reduction);
    if clipped.iter().any(|&value| value > 0.0) {
        dilate(&clipped, &mut scratch, &mut far, w, 24_usize.div_ceil(reduction));
        blur(&far, &mut scratch, &mut clipped, w, h, 12_usize.div_ceil(reduction));
        protection.par_iter_mut().zip(clipped).for_each(|(weight, halo)| {
            *weight = weight.max((1.4 * halo).min(1.0));
        });
    }
    for star in detected {
        let radius = (2.7 * star.fwhm).ceil();
        let x0 = (star.x - radius).max(0.0) as usize;
        let y0 = (star.y - radius).max(0.0) as usize;
        let x1 = ((star.x + radius).ceil() as usize).min(w);
        let y1 = ((star.y + radius).ceil() as usize).min(h);
        for y in y0..y1 {
            for x in x0..x1 {
                let distance = (x as f32 + 0.5 - star.x).hypot(y as f32 + 0.5 - star.y);
                let idx = y * w + x;
                protection[idx] = protection[idx].max(1.0 - ramp(distance, 1.8 * star.fwhm, radius));
            }
        }
    }
    let mut maps = if adaptive {
        let guide = linear
            .filter(|g| g.width() == w && g.height() == h && g.channels() == img.channels())
            .unwrap_or(img);
        let masks = chroma_confidence(guide, &mut scratch, &mut near, &mut far, job)?;
        blur(&lum, &mut scratch, &mut near, w, h, 1);
        Some(Adaptive {
            broad: vec![0.; len],
            masks,
        })
    } else {
        None
    };
    job.step(0.77)?;

    // Couches intermédiaires, le bruit le plus fin reste en dehors de la correction.
    let profile: &[(usize, f32)] = if wide {
        &[
            (2, 0.14),
            (4, 0.45),
            (8, 0.90),
            (16, 1.25),
            (32, 1.30),
            (64, 0.92),
            (128, 0.64),
        ]
    } else {
        &[(2, 0.26), (4, 0.72), (8, 1.05), (16, 0.82), (32, 0.45), (64, 0.20)]
    };
    let mut detail = peaks;
    detail.fill(0.0);
    for &(step, gain) in profile {
        if step < reduction || (adaptive && step * 6 > w.min(h)) {
            continue;
        }
        let spacing = step / reduction;
        blur(&near, &mut scratch, &mut far, w, h, spacing);
        // Le bruit résiduel diminue à mesure que le filtre moyenne une zone plus
        // large. Le seuil des échelles fines masquerait les structures diffuses.
        let threshold = noise * 0.7 / spacing as f32;
        if let Some(m) = &mut maps {
            // Le plancher évite d'amplifier les écarts d'arrondi sur ciel uniforme.
            let sigma = (noise / spacing as f32).max(0.00015);
            let band = if step <= 8 { &mut detail } else { &mut m.broad };
            band.par_iter_mut()
                .zip(&mut m.masks)
                .enumerate()
                .for_each(|(i, (out, mask))| {
                    let d = near[i] - far[i];
                    let support = ramp(d.abs(), 1.1 * sigma, 3.2 * sigma);
                    if d > 0. {
                        mask[1] = mask[1].max((255. * support).round() as u8);
                    }
                    *out += gain * support * d / (1. + 8. * d.abs());
                });
        } else {
            detail.par_iter_mut().zip(&near).zip(&far).for_each(|((out, &a), &b)| {
                let d = a - b;
                let residual = d.signum() * (d.abs() - threshold).max(0.0);
                *out += gain * residual / (1.0 + 8.0 * residual.abs());
            });
        }
        std::mem::swap(&mut near, &mut far);
        job.step(0.77 + 0.13 * (step as f32 / if wide { 128.0 } else { 64.0 }))?;
    }
    // Utiliser un lissage plus proche pour que le signal des petites galaxies reste local.
    blur(&lum, &mut scratch, &mut far, w, h, 6_usize.div_ceil(reduction).max(1));
    let mut samples: Vec<_> = far.iter().step_by(stride).copied().collect();
    let quantile = samples.len() / 4;
    let sky = *samples.select_nth_unstable_by(quantile, f32::total_cmp).1;
    let bright = samples.len() * 9 / 10;
    let bright = *samples.select_nth_unstable_by(bright, f32::total_cmp).1;
    // Un champ de nébulosité diffuse n’atteint pas toujours le contraste d’une
    // galaxie compacte. Adapter la transition garde une marge au-dessus du
    // bruit du fond tout en dosant l’effet selon le relief réellement présent.
    let zero = sky + (2.1 * noise).max(0.007);
    let full = zero + ((bright - sky) * 0.35).clamp(0.025, 0.075).max(3.0 * noise);
    if let Some(m) = &mut maps {
        // Lisser la confiance pour ne pas dessiner de contours de seuil.
        near.par_iter_mut()
            .zip(&m.masks)
            .for_each(|(v, m)| *v = m[1] as f32 / 255.);
        let mut support = lum;
        blur(&near, &mut scratch, &mut support, w, h, 1);
        m.masks.par_iter_mut().enumerate().for_each(|(i, mask)| {
            mask[0] = (255. * ramp(far[i], zero, full)).round() as u8;
            mask[1] = (255. * support[i]).round() as u8;
        });
        protection.par_iter_mut().for_each(|v| *v = 1. - *v);
    } else {
        protection.par_iter_mut().zip(far).for_each(|(weight, smooth)| {
            *weight = (1.0 - *weight) * ramp(smooth, zero, full);
        });
    }
    job.step(0.92)?;
    Ok(Layers {
        detail,
        weight: protection,
        adaptive: maps,
    })
}
