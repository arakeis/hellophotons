//! Préserve la photométrie lente de l'entrée après une restauration locale externe.
//!
//! Le médian du résidu rejette les corrections ponctuelles (étoiles, détails).
//! Seule sa composante spatiale large est soustraite : l'image n'est pas lissée.
use hp_core::{Image, Job, ProcessError, stats::median_in_place};
use rayon::prelude::*;

const CELL: usize = 32;

pub fn preserve(input: &Image, restored: &Image, job: &Job) -> Result<Image, ProcessError> {
    if (input.width(), input.height(), input.channels()) != (restored.width(), restored.height(), restored.channels()) {
        return Err(ProcessError::BadParams(hp_core::UiMessage::new(
            "error.optics.guardSizeMismatch",
            "Dimensions différentes pour la protection du fond.",
        )));
    }
    job.step(0.0)?;
    let (w, h) = (input.width(), input.height());
    let (gw, gh) = (w.div_ceil(CELL), h.div_ceil(CELL));
    let mut result = restored.clone();
    for c in 0..input.channels() {
        let before = input.plane(c);
        let after = restored.plane(c);
        let mut bias: Vec<f32> = (0..gw * gh)
            .into_par_iter()
            .map(|i| {
                job.step(0.7 * (c * gw * gh + i) as f32 / (input.channels() * gw * gh) as f32)?;
                let (x0, y0) = (i % gw * CELL, i / gw * CELL);
                let mut residual = Vec::with_capacity(CELL * CELL);
                for y in y0..(y0 + CELL).min(h) {
                    for x in x0..(x0 + CELL).min(w) {
                        let d = after[y * w + x] - before[y * w + x];
                        if d.is_finite() {
                            residual.push(d);
                        }
                    }
                }
                Ok(if residual.is_empty() {
                    0.0
                } else {
                    median_in_place(&mut residual)
                })
            })
            .collect::<Result<_, ProcessError>>()?;
        let mut scratch = vec![0.0; gw * gh];
        let mut smooth = vec![0.0; gw * gh];
        for _ in 0..2 {
            crate::local_contrast::blur(&bias, &mut scratch, &mut smooth, gw, gh, 1);
            std::mem::swap(&mut bias, &mut smooth);
        }
        result
            .plane_mut(c)
            .par_chunks_mut(w)
            .enumerate()
            .try_for_each(|(y, row)| {
                job.step(0.7 + 0.3 * (c * h + y) as f32 / (input.channels() * h) as f32)?;
                let fy = ((y as f32 + 0.5) / CELL as f32 - 0.5).clamp(0.0, (gh - 1) as f32);
                let y0 = fy as usize;
                let y1 = (y0 + 1).min(gh - 1);
                let ty = fy - y0 as f32;
                for (x, v) in row.iter_mut().enumerate() {
                    let fx = ((x as f32 + 0.5) / CELL as f32 - 0.5).clamp(0.0, (gw - 1) as f32);
                    let x0 = fx as usize;
                    let x1 = (x0 + 1).min(gw - 1);
                    let tx = fx - x0 as f32;
                    let top = bias[y0 * gw + x0] * (1.0 - tx) + bias[y0 * gw + x1] * tx;
                    let bottom = bias[y1 * gw + x0] * (1.0 - tx) + bias[y1 * gw + x1] * tx;
                    *v = (*v - top * (1.0 - ty) - bottom * ty).clamp(0.0, 1.0);
                }
                Ok::<_, ProcessError>(())
            })?;
    }
    job.step(1.0)?;
    Ok(result)
}

/// Signal informatif : variations spatiales du résidu qui dépassent le bruit
/// des mesures. Une vraie structure déjà présente dans l'entrée s'annule.
pub fn suspect(input: &Image, restored: &Image, job: &Job) -> Result<bool, ProcessError> {
    if (input.width(), input.height(), input.channels()) != (restored.width(), restored.height(), restored.channels()) {
        return Ok(false);
    }
    let (w, h) = (input.width(), input.height());
    let (gw, gh) = (w.div_ceil(CELL), h.div_ceil(CELL));
    if gw < 8 || gh < 8 {
        return Ok(false);
    }
    for c in 0..input.channels() {
        let cells: Vec<(f32, f32)> = (0..gw * gh)
            .into_par_iter()
            .map(|i| {
                job.step(0.0)?;
                let (x0, y0) = (i % gw * CELL, i / gw * CELL);
                let mut residual = Vec::new();
                let mut noise = Vec::new();
                for y in y0..(y0 + CELL).min(h) {
                    for x in x0..(x0 + CELL).min(w) {
                        let a = input.plane(c)[y * w + x];
                        let b = restored.plane(c)[y * w + x];
                        if a.is_finite() && b.is_finite() {
                            residual.push(b - a);
                        }
                        if x % 2 == 0 && x + 1 < (x0 + CELL).min(w) {
                            let d = (input.plane(c)[y * w + x + 1] - a).abs();
                            if d.is_finite() {
                                noise.push(d);
                            }
                        }
                    }
                }
                Ok((
                    if residual.is_empty() {
                        0.0
                    } else {
                        median_in_place(&mut residual)
                    },
                    if noise.is_empty() {
                        0.0
                    } else {
                        1.048 * median_in_place(&mut noise)
                    },
                ))
            })
            .collect::<Result<_, ProcessError>>()?;
        let mut noises: Vec<_> = cells.iter().map(|v| v.1).collect();
        let threshold = (0.2 * median_in_place(&mut noises)).max(1e-7);
        // Retirer une pente globale avant d'évaluer des variations par zones.
        let (cx, cy) = ((gw - 1) as f64 / 2.0, (gh - 1) as f64 / 2.0);
        let (mut sum, mut sx, mut sy, mut xx, mut yy, mut n) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        for y in 2..gh - 2 {
            for x in 2..gw - 2 {
                let v = cells[y * gw + x].0 as f64;
                let (dx, dy) = (x as f64 - cx, y as f64 - cy);
                sum += v;
                sx += dx * v;
                sy += dy * v;
                xx += dx * dx;
                yy += dy * dy;
                n += 1.0;
            }
        }
        let (mut deviations, mut significant) = (Vec::new(), 0usize);
        for y in 2..gh - 2 {
            for x in 2..gw - 2 {
                let plane = sum / n + sx / xx * (x as f64 - cx) + sy / yy * (y as f64 - cy);
                let d = (cells[y * gw + x].0 as f64 - plane).abs() as f32;
                deviations.push(d);
                if d > 2.0 * threshold {
                    significant += 1;
                }
            }
        }
        if 1.4826 * median_in_place(&mut deviations) > threshold && significant * 10 >= deviations.len() {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identity_keeps_every_pixel_and_odd_dimensions() {
        let img = Image::from_planes(
            137,
            101,
            3,
            (0..137 * 101 * 3).map(|i| (i % 101) as f32 / 100.0).collect(),
        )
        .unwrap();
        assert_eq!(preserve(&img, &img, &Job::new()).unwrap(), img);
    }
    #[test]
    fn removes_large_tile_offsets_without_blurring_stellar_detail() {
        let (w, h) = (1024, 768);
        let input = Image::from_planes(w, h, 1, vec![0.1; w * h]).unwrap();
        let mut output = input.clone();
        for y in 0..h {
            for x in 0..w {
                output.plane_mut(0)[y * w + x] += if ((x / 256) + (y / 256)) % 2 == 0 {
                    0.004
                } else {
                    -0.004
                };
            }
        }
        let baseline = preserve(&input, &output, &Job::new()).unwrap();
        output.plane_mut(0)[130 * w + 130] += 0.12;
        output.plane_mut(0)[130 * w + 129] -= 0.06;
        output.plane_mut(0)[130 * w + 131] -= 0.06;
        let fixed = preserve(&input, &output, &Job::new()).unwrap();
        let rms = (fixed
            .data()
            .iter()
            .zip(input.data())
            .map(|(a, b)| (a - b).powi(2) as f64)
            .sum::<f64>()
            / (w * h) as f64)
            .sqrt();
        assert!(rms < 0.002, "résidu {rms}");
        assert!((fixed.plane(0)[130 * w + 130] - baseline.plane(0)[130 * w + 130] - 0.12).abs() < 1e-6);
        assert!((fixed.plane(0)[130 * w + 129] - baseline.plane(0)[130 * w + 129] + 0.06).abs() < 1e-6);
        assert!((fixed.plane(0)[130 * w + 131] - baseline.plane(0)[130 * w + 131] + 0.06).abs() < 1e-6);
    }
    #[test]
    fn keeps_an_existing_sky_gradient_and_local_corrections() {
        let (w, h) = (160, 160);
        let input = Image::from_planes(w, h, 1, (0..w * h).map(|i| 0.1 + (i % w) as f32 * 0.0002).collect()).unwrap();
        let mut output = input.clone();
        output.plane_mut(0)[80 * w + 80] += 0.04;
        output.plane_mut(0)[80 * w + 79] -= 0.02;
        output.plane_mut(0)[80 * w + 81] -= 0.02;
        assert_eq!(preserve(&input, &output, &Job::new()).unwrap(), output);
    }
    #[test]
    fn cancellation_and_shape_mismatch_are_reported() {
        let input = Image::black(16, 16, 1).unwrap();
        let job = Job::new();
        job.cancel();
        assert!(preserve(&input, &input, &job).is_err());
        assert!(preserve(&input, &Image::black(17, 16, 1).unwrap(), &Job::new()).is_err());
    }
    #[test]
    fn flags_broad_colored_tiles_without_changing_the_result() {
        let (w, h) = (513, 515);
        let input = Image::from_planes(w, h, 3, vec![0.1; w * h * 3]).unwrap();
        let mut output = input.clone();
        for y in 0..h {
            for x in 0..w {
                let d = if (x / 128 + y / 128) % 2 == 0 { 0.003 } else { -0.003 };
                output.plane_mut(0)[y * w + x] += d;
                output.plane_mut(1)[y * w + x] -= d;
            }
        }
        let before = output.clone();
        assert!(suspect(&input, &output, &Job::new()).unwrap());
        assert_eq!(output, before);
    }
    #[test]
    fn warning_ignores_existing_structures_sparse_detail_and_global_tilt() {
        let (w, h) = (512, 512);
        let input = Image::from_planes(
            w,
            h,
            1,
            (0..w * h).map(|i| 0.1 + 0.1 * ((i % w) as f32 / w as f32)).collect(),
        )
        .unwrap();
        let mut output = input.clone();
        for y in 0..h {
            for x in 0..w {
                output.plane_mut(0)[y * w + x] += 0.003 + 0.002 * x as f32 / w as f32;
            }
        }
        output.plane_mut(0)[256 * w + 256] += 0.1;
        output.plane_mut(0)[256 * w + 255] -= 0.05;
        assert!(!suspect(&input, &output, &Job::new()).unwrap());
        assert!(!suspect(&input, &input, &Job::new()).unwrap());
    }
}
