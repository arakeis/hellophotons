//! PSF empirique locale : références distinctes de l'étoile à corriger,
//! validation de prédiction et filtre de transfert régularisé à gain borné.
use hp_core::{Image, Job, ProcessError, stats::median_in_place};
use rustfft::{FftPlanner, num_complex::Complex32};

const R: isize = 20;
const SIDE: usize = 41;
const N: usize = SIDE * SIDE;
const FFT: usize = 64;

#[derive(Default, Clone, Copy, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Stats {
    pub references: usize,
    pub corrected_stars: usize,
    pub declined_stars: usize,
}
struct Star {
    x: f32,
    y: f32,
    planes: Vec<Vec<f32>>,
    noise: Vec<f32>,
    flux: Vec<f32>,
}
struct Patch {
    x: usize,
    y: usize,
    delta: Vec<Vec<f32>>,
}
pub(super) struct Correction {
    patches: Vec<Patch>,
    pub stats: Stats,
}
fn xy(i: usize) -> (f32, f32) {
    ((i % SIDE) as f32 - R as f32, (i / SIDE) as f32 - R as f32)
}
fn radius(i: usize) -> f32 {
    let (x, y) = xy(i);
    x.hypot(y)
}
fn med(v: &mut [f32]) -> f32 {
    median_in_place(v)
}
fn valid(v: f32) -> bool {
    v.is_finite() && v > 0. && v < 0.995
}

// Petit système normal pour les ajustements de fond et de centroïde.
fn solve<const K: usize>(mut a: [[f64; K]; K], mut b: [f64; K]) -> Option<[f64; K]> {
    for i in 0..K {
        let pivot = (i..K).max_by(|&j, &k| a[j][i].abs().total_cmp(&a[k][i].abs()))?;
        if a[pivot][i].abs() < 1e-16 {
            return None;
        }
        a.swap(i, pivot);
        b.swap(i, pivot);
        let d = a[i][i];
        for value in &mut a[i][i..] {
            *value /= d;
        }
        b[i] /= d;
        for j in 0..K {
            if i != j {
                let t = a[j][i];
                for k in i..K {
                    a[j][k] -= t * a[i][k];
                }
                b[j] -= t * b[i];
            }
        }
    }
    Some(b)
}
fn background(p: &[f32]) -> Option<([f32; 3], f32)> {
    let mut keep: Vec<_> = (0..N)
        .filter(|&i| (16. ..=20.).contains(&radius(i)) && valid(p[i]))
        .collect();
    let mut result = [0.; 3];
    let mut noise = 0.;
    for _ in 0..4 {
        if keep.len() < 150 {
            return None;
        }
        let mut a = [[0.; 3]; 3];
        let mut b = [0.; 3];
        for &i in &keep {
            let (x, y) = xy(i);
            let d = [1., x as f64, y as f64];
            for j in 0..3 {
                b[j] += d[j] * p[i] as f64;
                for k in 0..3 {
                    a[j][k] += d[j] * d[k];
                }
            }
        }
        result = solve(a, b)?.map(|v| v as f32);
        let residual = |i: usize| {
            let (x, y) = xy(i);
            p[i] - result[0] - result[1] * x - result[2] * y
        };
        let mut e: Vec<_> = keep.iter().map(|&i| residual(i)).collect();
        let m = med(&mut e);
        for v in &mut e {
            *v = (*v - m).abs();
        }
        noise = (1.4826 * med(&mut e)).max(1e-7);
        keep.retain(|&i| (residual(i) - m).abs() < 3.5 * noise);
    }
    Some((result, noise))
}
fn gaussian(p: &[f32; 7], x: f32, y: f32) -> f32 {
    let a = (x - p[1]) / p[3];
    let b = (y - p[2]) / p[4];
    p[6] + p[0] * (-0.5 * (a * a + b * b - 2. * p[5] * a * b) / (1. - p[5] * p[5])).exp()
}
fn center(stamp: &[f32]) -> Option<(f32, f32, f32, f32)> {
    let (bg, noise) = background(stamp)?;
    let signal: Vec<_> = (0..N)
        .map(|i| {
            let (x, y) = xy(i);
            stamp[i] - bg[0] - bg[1] * x - bg[2] * y
        })
        .collect();
    let peak = (0..N)
        .filter(|&i| radius(i) <= 5.)
        .map(|i| signal[i])
        .fold(0., f32::max);
    if peak < 8. * noise {
        return None;
    }
    let mut p = [peak, 0., 0., 3., 3., 0., 0.];
    let indices: Vec<_> = (0..N).filter(|&i| radius(i) <= 12. && valid(stamp[i])).collect();
    if indices.len() < 400 {
        return None;
    }
    let cost = |p: &[f32; 7]| {
        indices
            .iter()
            .map(|&i| {
                let (x, y) = xy(i);
                let e = (gaussian(p, x, y) - signal[i]) / noise;
                (1. + e * e).sqrt() - 1.
            })
            .sum::<f32>()
    };
    let mut damping = 1e-3;
    for _ in 0..35 {
        let mut a = [[0.; 7]; 7];
        let mut b = [0.; 7];
        for &i in &indices {
            let (x, y) = xy(i);
            let v = gaussian(&p, x, y);
            let e = (signal[i] - v) / noise;
            let weight = 1. / (1. + e * e).sqrt();
            let mut d = [0.; 7];
            for j in 0..7 {
                let step = if j == 0 || j == 6 { noise * 0.02 } else { 0.002 };
                let mut q = p;
                q[j] += step;
                d[j] = ((gaussian(&q, x, y) - v) / (step * noise)) as f64;
            }
            for j in 0..7 {
                b[j] += d[j] * e as f64 * weight as f64;
                for k in 0..7 {
                    a[j][k] += d[j] * d[k] * weight as f64;
                }
            }
        }
        for (j, row) in a.iter_mut().enumerate() {
            row[j] += damping * (1. + row[j]);
        }
        let delta = solve(a, b)?;
        let mut q = p;
        for j in 0..7 {
            q[j] += delta[j] as f32;
        }
        q[0] = q[0].clamp(noise, 1.);
        q[1] = q[1].clamp(-5., 5.);
        q[2] = q[2].clamp(-5., 5.);
        q[3] = q[3].clamp(0.6, 8.);
        q[4] = q[4].clamp(0.6, 8.);
        q[5] = q[5].clamp(-0.75, 0.75);
        q[6] = q[6].clamp(-0.03, 0.03);
        if cost(&q) < cost(&p) {
            p = q;
            damping = (damping * 0.3).max(1e-7);
        } else {
            damping *= 8.;
        }
        if damping > 1e8 {
            break;
        }
    }
    let rms = (indices
        .iter()
        .map(|&i| {
            let (x, y) = xy(i);
            ((gaussian(&p, x, y) - signal[i]) / noise).powi(2)
        })
        .sum::<f32>()
        / indices.len() as f32)
        .sqrt();
    let a = p[3] * p[3];
    let b = p[4] * p[4];
    let d = p[5] * p[3] * p[4];
    let e = (a - b).hypot(2. * d);
    let minor = ((a + b - e) * 0.5).sqrt();
    let major = ((a + b + e) * 0.5).sqrt();
    (rms <= 1.6 && minor * 2.355 >= 2. && major * 2.355 <= 14. && minor / major >= 0.55)
        .then_some((p[1], p[2], minor, major))
}
fn cubic(t: f32) -> [f32; 4] {
    [
        -0.5 * t + t * t - 0.5 * t * t * t,
        1. - 2.5 * t * t + 1.5 * t * t * t,
        0.5 * t + 2. * t * t - 1.5 * t * t * t,
        -0.5 * t * t + 0.5 * t * t * t,
    ]
}
fn interpolate(p: &[f32], w: usize, x: f32, y: f32) -> Option<f32> {
    let ix = x.floor() as usize;
    let iy = y.floor() as usize;
    let wx = cubic(x - ix as f32);
    let wy = cubic(y - iy as f32);
    let mut out = 0.;
    for j in 0..4 {
        for k in 0..4 {
            let v = p[(iy + j - 1) * w + ix + k - 1];
            if !valid(v) {
                return None;
            }
            out += v * wx[k] * wy[j];
        }
    }
    Some(out)
}
fn measure(img: &Image, x: usize, y: usize) -> Option<Star> {
    let w = img.width();
    let r = img.plane(img.channels() / 2);
    let cut: Vec<_> = (0..N)
        .map(|i| r[(y + i / SIDE - R as usize) * w + x + i % SIDE - R as usize])
        .collect();
    let (dx, dy, _, _) = center(&cut)?;
    let (cx, cy) = (x as f32 + dx, y as f32 + dy);
    let mut star = Star {
        x: cx,
        y: cy,
        planes: Vec::new(),
        noise: Vec::new(),
        flux: Vec::new(),
    };
    for c in 0..img.channels() {
        let p = img.plane(c);
        let mut aligned = vec![f32::NAN; N];
        for (i, v) in aligned.iter_mut().enumerate() {
            let (u, vv) = xy(i);
            *v = interpolate(p, w, cx + u, cy + vv).unwrap_or(f32::NAN);
        }
        let (bg, noise) = background(&aligned)?;
        let mut flux = 0.;
        let mut count = 0;
        let mut missing = 0;
        for (i, value) in aligned.iter_mut().enumerate() {
            let (u, v) = xy(i);
            if radius(i) <= 16. && !valid(*value) {
                missing += 1;
                if radius(i) <= 6. {
                    return None;
                }
            }
            if valid(*value) {
                *value -= bg[0] + bg[1] * u + bg[2] * v;
                if radius(i) <= 12. {
                    flux += *value;
                    count += 1;
                }
            }
        }
        if missing > 60 || flux < 20. * noise * (count as f32).sqrt() {
            return None;
        }
        for v in &mut aligned {
            *v /= flux;
        }
        star.planes.push(aligned);
        star.noise.push(noise / flux);
        star.flux.push(flux);
    }
    Some(star)
}
fn detect(img: &Image, job: &Job) -> Result<Vec<Star>, ProcessError> {
    let (w, h) = (img.width(), img.height());
    if w < 64 || h < 64 {
        return Ok(Vec::new());
    }
    let p = img.plane(img.channels() / 2);
    let mut temp = vec![0.; p.len()];
    let mut smoothed = vec![0.; p.len()];
    let k = [1., 4., 6., 4., 1.];
    for y in 2..h - 2 {
        if y % 128 == 0 {
            job.step(0.1 * y as f32 / h as f32)?;
        }
        for x in 2..w - 2 {
            temp[y * w + x] = (0..5).map(|j| p[y * w + x + j - 2] * k[j] / 16.).sum();
        }
    }
    for y in 2..h - 2 {
        for x in 2..w - 2 {
            smoothed[y * w + x] = (0..5).map(|j| temp[(y + j - 2) * w + x] * k[j] / 16.).sum();
        }
    }
    let mut candidates = Vec::new();
    for y in 27..h - 27 {
        for x in 27..w - 27 {
            let i = y * w + x;
            let v = smoothed[i];
            if !valid(v) {
                continue;
            }
            if [-1isize, 0, 1].into_iter().all(|dy| {
                [-1isize, 0, 1]
                    .into_iter()
                    .all(|dx| dx == 0 && dy == 0 || smoothed[i.wrapping_add_signed(dy * w as isize + dx)] < v)
            }) {
                let bg = [
                    smoothed[i - 16 * w],
                    smoothed[i + 16 * w],
                    smoothed[i - 16],
                    smoothed[i + 16],
                ]
                .iter()
                .sum::<f32>()
                    * 0.25;
                if v > bg {
                    candidates.push((v - bg, x, y));
                }
            }
        }
    }
    candidates.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
    let mut positions: Vec<(usize, usize)> = Vec::new();
    for (_, x, y) in candidates {
        if positions
            .iter()
            .all(|&(a, b)| x.abs_diff(a).pow(2) + y.abs_diff(b).pow(2) >= 38 * 38)
        {
            positions.push((x, y));
            if positions.len() == 300 {
                break;
            }
        }
    }
    let mut stars = Vec::new();
    for (i, (x, y)) in positions.into_iter().enumerate() {
        if i % 16 == 0 {
            job.step(0.15 + 0.3 * i as f32 / 300.)?;
        }
        if let Some(s) = measure(img, x, y) {
            stars.push(s);
        }
    }
    Ok(stars)
}
// PSF empirique locale : cible exclue des références, voisinage entourant la cible.
// Choix après les limites des profils globaux/elliptiques observées sur M51 :
// docs/CORRECTION-OPTIQUE-NATIVE-V4.md et docs/CORRECTION-OPTIQUE-PSF-V5.md.
fn local(stars: &[Star], index: usize) -> Option<(Vec<Vec<f32>>, f32)> {
    let target = &stars[index];
    let mut distances: Vec<_> = stars
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != index)
        .map(|(i, s)| ((s.x - target.x).hypot(s.y - target.y), i))
        .collect();
    distances.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    distances.truncate(16);
    if distances.len() < 12 || distances.last()?.0 > 768. {
        return None;
    }
    // Refuser une extrapolation : les références doivent entourer la cible.
    let mut angles: Vec<_> = distances
        .iter()
        .map(|&(_, i)| (stars[i].y - target.y).atan2(stars[i].x - target.x))
        .collect();
    angles.sort_by(f32::total_cmp);
    let gap = (0..angles.len())
        .map(|i| {
            if i + 1 < angles.len() {
                angles[i + 1] - angles[i]
            } else {
                angles[0] + std::f32::consts::TAU - angles[i]
            }
        })
        .fold(0., f32::max);
    if gap > std::f32::consts::PI {
        return None;
    }
    let bandwidth = distances.last()?.0.max(256.);
    let mut kernels = Vec::new();
    let mut worst = 0f32;
    for c in 0..target.planes.len() {
        let mut raw: Vec<_> = distances.iter().map(|&(_, i)| 1. / stars[i].noise[c].powi(2)).collect();
        raw.sort_by(f32::total_cmp);
        let cap = raw[raw.len() * 3 / 4];
        let weights: Vec<_> = distances
            .iter()
            .map(|&(d, i)| cap.min(1. / stars[i].noise[c].powi(2)) * (-0.5 * (d / bandwidth).powi(2)).exp())
            .collect();
        if weights.iter().sum::<f32>().powi(2) / weights.iter().map(|v| v * v).sum::<f32>() < 8. {
            return None;
        }
        let mut kernel = vec![0.; N];
        for n in 0..N {
            if radius(n) > 16. {
                continue;
            }
            let mut values: Vec<_> = distances
                .iter()
                .map(|&(_, i)| stars[i].planes[c][n])
                .filter(|v| v.is_finite())
                .collect();
            if values.is_empty() {
                return None;
            }
            let m = med(&mut values);
            let (mut sum, mut weight) = (0., 0.);
            for (j, &(_, i)) in distances.iter().enumerate() {
                let v = stars[i].planes[c][n];
                if v.is_finite() && (v - m).abs() < 4. * stars[i].noise[c] {
                    sum += weights[j] * v;
                    weight += weights[j];
                }
            }
            kernel[n] = if weight > 0. { sum / weight } else { 0. };
        }
        // Lissage léger commun aux profils, suivi d'un support fini.
        let original = kernel.clone();
        let a = (-0.5f32 / 0.45f32.powi(2)).exp();
        for (n, value) in kernel.iter_mut().enumerate() {
            if radius(n) > 16. {
                *value = 0.;
                continue;
            }
            let mut sum = 0.;
            let mut norm = 0.;
            for dy in -1isize..=1 {
                for dx in -1isize..=1 {
                    let j = n.wrapping_add_signed(dy * SIDE as isize + dx);
                    let w = if dx == 0 { 1. } else { a } * if dy == 0 { 1. } else { a };
                    sum += original[j] * w;
                    norm += w;
                }
            }
            *value = (sum / norm).max(0.) * ((16. - radius(n)) / 2.).clamp(0., 1.);
        }
        let norm = kernel.iter().sum::<f32>();
        if norm <= 0. {
            return None;
        }
        for v in &mut kernel {
            *v /= norm;
        }
        // Prédiction sans contribution de la cible. Ajustement amplitude/fond seulement.
        let (mut aa, mut ab, mut bb, mut av, mut bv) = (0f64, 0., 0., 0., 0.);
        for n in 0..N {
            if radius(n) <= 8. && target.planes[c][n].is_finite() {
                let a = kernel[n] as f64;
                let v = target.planes[c][n] as f64;
                aa += a * a;
                ab += a;
                bb += 1.;
                av += a * v;
                bv += v;
            }
        }
        let fit = solve([[aa, ab], [ab, bb]], [av, bv])?;
        if !(0.5..=1.5).contains(&fit[0]) {
            return None;
        }
        let mut e = 0.;
        let mut count = 0;
        for n in 0..N {
            if radius(n) <= 14. && target.planes[c][n].is_finite() {
                e += ((fit[0] as f32 * kernel[n] + fit[1] as f32 - target.planes[c][n]) / target.noise[c]).powi(2);
                count += 1;
            }
        }
        let score = (e / count as f32).sqrt();
        if !score.is_finite() || score > 2.0 {
            return None;
        }
        worst = worst.max(score);
        kernels.push(kernel);
    }
    Some((kernels, worst))
}
fn fft2(data: &mut [Complex32], inverse: bool, planner: &mut FftPlanner<f32>) {
    let fft = if inverse {
        planner.plan_fft_inverse(FFT)
    } else {
        planner.plan_fft_forward(FFT)
    };
    for row in data.as_chunks_mut::<FFT>().0 {
        fft.process(row);
    }
    let mut column = vec![Complex32::default(); FFT];
    for x in 0..FFT {
        for y in 0..FFT {
            column[y] = data[y * FFT + x];
        }
        fft.process(&mut column);
        for y in 0..FFT {
            data[y * FFT + x] = column[y];
        }
    }
    if inverse {
        for v in data {
            *v /= (FFT * FFT) as f32;
        }
    }
}
fn spectrum(p: &[f32], planner: &mut FftPlanner<f32>) -> Vec<Complex32> {
    let mut a = vec![Complex32::default(); FFT * FFT];
    for (i, &value) in p.iter().enumerate().take(N) {
        let (x, y) = xy(i);
        let j = (y as isize).rem_euclid(FFT as isize) as usize * FFT + (x as isize).rem_euclid(FFT as isize) as usize;
        a[j].re = value;
    }
    fft2(&mut a, false, planner);
    a
}
fn transfer(star: &Star, kernels: &[Vec<f32>], planner: &mut FftPlanner<f32>) -> Option<Patch> {
    let mut sigma = f32::INFINITY;
    for k in kernels {
        let (mut f, mut x, mut y, mut xx, mut yy, mut xyv) = (0., 0., 0., 0., 0., 0.);
        // Largeur du cœur, sans laisser le bruit positif des ailes élargir
        // artificiellement la cible. Dépondération analytique d'une gaussienne.
        for (i, &v) in k.iter().enumerate() {
            let (a, b) = xy(i);
            let v = v * (-0.5 * (a * a + b * b) / 16.).exp();
            f += v;
            x += v * a;
            y += v * b;
            xx += v * a * a;
            yy += v * b * b;
            xyv += v * a * b;
        }
        x /= f;
        y /= f;
        xx = xx / f - x * x;
        yy = yy / f - y * y;
        xyv = xyv / f - x * y;
        let variance = (xx + yy - (xx - yy).hypot(2. * xyv)) * 0.5;
        if variance <= 0. || variance >= 16. {
            return None;
        }
        let minor = (variance * 16. / (16. - variance)).sqrt();
        sigma = sigma.min(minor);
    }
    if !(1.5..=6.).contains(&sigma) {
        return None;
    }
    let sigma = (sigma * 0.5).max(0.9);
    let mut target: Vec<_> = (0..N).map(|i| (-0.5 * (radius(i) / sigma).powi(2)).exp()).collect();
    let norm = target.iter().sum::<f32>();
    for v in &mut target {
        *v /= norm;
    }
    let t = spectrum(&target, planner);
    let mut delta = Vec::new();
    for (c, k) in kernels.iter().enumerate() {
        let p = spectrum(k, planner);
        let mut observed: Vec<_> = star.planes[c]
            .iter()
            .map(|v| if v.is_finite() { *v } else { 0. })
            .collect();
        for (i, v) in observed.iter_mut().enumerate() {
            *v *= ((19. - radius(i)) / 3.).clamp(0., 1.);
        }
        let mut observation = vec![0.; FFT * FFT];
        let mut mask = vec![false; FFT * FFT];
        for (i, &v) in observed.iter().enumerate() {
            let (x, y) = xy(i);
            let j =
                (y as isize).rem_euclid(FFT as isize) as usize * FFT + (x as isize).rem_euclid(FFT as isize) as usize;
            observation[j] = v;
            mask[j] = radius(i) <= 18. && star.planes[c][i].is_finite();
        }
        let mut latent: Vec<_> = observation.iter().map(|&v| Complex32::new(v.max(0.), 0.)).collect();
        let blur = |input: &[Complex32], kernel: &[Complex32], adjoint: bool, planner: &mut FftPlanner<f32>| {
            let mut out = input.to_vec();
            fft2(&mut out, false, planner);
            for (i, v) in out.iter_mut().enumerate() {
                *v *= if adjoint { kernel[i].conj() } else { kernel[i] };
            }
            fft2(&mut out, true, planner);
            out
        };
        // Richardson–Lucy amorti : le résidu compatible avec le bruit n'est
        // pas inversé. Le signal reconstruit sert seulement à calculer une
        // différence de convolutions ; le bruit de la source est conservé.
        for _ in 0..32 {
            let prediction = blur(&latent, &p, false, planner);
            let mut ratio = vec![Complex32::new(1., 0.); FFT * FFT];
            for i in 0..ratio.len() {
                if mask[i] {
                    let residual = observation[i] - prediction[i].re;
                    let significant = residual.signum() * (residual.abs() - star.noise[c]).max(0.);
                    ratio[i].re = (1. + significant / (prediction[i].re.max(0.) + 3. * star.noise[c])).clamp(0.2, 3.);
                }
            }
            let correction = blur(&ratio, &p, true, planner);
            for (i, v) in latent.iter_mut().enumerate() {
                v.re = (v.re * correction[i].re.clamp(0.5, 2.)).max(0.);
                v.im = 0.;
            }
        }
        let prediction = blur(&latent, &p, false, planner);
        let corrected = blur(&latent, &t, false, planner);
        let mut d = vec![0.; N];
        for (i, v) in d.iter_mut().enumerate() {
            let (x, y) = xy(i);
            let j =
                (y as isize).rem_euclid(FFT as isize) as usize * FFT + (x as isize).rem_euclid(FFT as isize) as usize;
            *v = (corrected[j].re - prediction[j].re) * star.flux[c] * ((16. - radius(i)) / 4.).clamp(0., 1.);
        }
        let mut shifted = vec![0.; N];
        let dx = star.x - star.x.round();
        let dy = star.y - star.y.round();
        for (i, v) in shifted.iter_mut().enumerate() {
            let x = (i % SIDE) as f32 - dx;
            let y = (i / SIDE) as f32 - dy;
            let ix = x.floor() as isize;
            let iy = y.floor() as isize;
            if ix < 1 || iy < 1 || ix + 2 >= SIDE as isize || iy + 2 >= SIDE as isize {
                continue;
            }
            let wx = cubic(x - ix as f32);
            let wy = cubic(y - iy as f32);
            for j in 0..4 {
                for k in 0..4 {
                    *v += d[(iy + j as isize - 1) as usize * SIDE + (ix + k as isize - 1) as usize] * wx[k] * wy[j];
                }
            }
        }
        delta.push(shifted);
    }
    Some(Patch {
        x: star.x.round() as usize,
        y: star.y.round() as usize,
        delta,
    })
}
pub(super) fn analyze(img: &Image, job: &Job) -> Result<Correction, ProcessError> {
    let stars = detect(img, job)?;
    let mut stats = Stats {
        references: stars.len(),
        ..Stats::default()
    };
    let mut patches = Vec::new();
    let mut planner = FftPlanner::new();
    if stars.len() >= 17 {
        for (i, s) in stars.iter().enumerate() {
            job.step(0.45 + 0.55 * i as f32 / stars.len() as f32)?;
            if let Some((kernels, _)) = local(&stars, i)
                && let Some(patch) = transfer(s, &kernels, &mut planner)
            {
                patches.push(patch);
            }
        }
    }
    stats.corrected_stars = patches.len();
    stats.declined_stars = stars.len() - patches.len();
    Ok(Correction { patches, stats })
}
fn improves_shape(before: &[f32], after: &[f32]) -> bool {
    let (Some(a), Some(b)) = (center(before), center(after)) else {
        return false;
    };
    let ea = 1. - a.2 / a.3;
    let eb = 1. - b.2 / b.3;
    let size_a = (a.2 * a.3).sqrt();
    let size_b = (b.2 * b.3).sqrt();
    let shift = (a.0 - b.0).hypot(a.1 - b.1);
    eb <= ea + 0.01 && size_b <= size_a * 1.03 && shift <= 0.3 && (eb < ea * 0.95 || size_b < size_a * 0.98)
}

impl Correction {
    pub fn apply(self, source: &Image, output: &mut Image, job: &Job) -> Result<Stats, ProcessError> {
        let w = source.width();
        let mut actual = 0;
        for patch in self.patches {
            job.step(0.99)?;
            let mut changes = vec![vec![0.; N]; source.channels()];
            let mut gain = 1f32;
            for (c, d) in changes.iter_mut().enumerate() {
                let p = source.plane(c);
                let old = output.plane(c);
                let mut ring = Vec::new();
                for n in 0..N {
                    if (17. ..=20.).contains(&radius(n)) {
                        let j = (patch.y + n / SIDE - R as usize) * w + patch.x + n % SIDE - R as usize;
                        if valid(p[j]) {
                            ring.push(p[j]);
                        }
                    }
                }
                if ring.is_empty() {
                    continue;
                }
                let bg = med(&mut ring);
                for n in 0..N {
                    if radius(n) > 20. {
                        continue;
                    }
                    let j = (patch.y + n / SIDE - R as usize) * w + patch.x + n % SIDE - R as usize;
                    if !valid(p[j])
                        || !valid(old[j])
                        || (0..source.channels()).any(|channel| {
                            [-1isize, 0, 1].into_iter().any(|dy| {
                                [-1isize, 0, 1].into_iter().any(|dx| {
                                    !valid(source.plane(channel)[j.wrapping_add_signed(dy * w as isize + dx)])
                                })
                            })
                        })
                    {
                        continue;
                    }
                    let taper = ((20. - radius(n)) / 4.).clamp(0., 1.);
                    let mut v = (p[j] + patch.delta[c][n] - old[j]) * taper;
                    // Ne jamais creuser sous le fond ni retirer plus que le signal disponible.
                    v = v.max(-0.95 * (old[j] - bg).max(0.)).min(3. * (p[j] - bg).max(0.));
                    d[n] = v;
                }
                let plus = d.iter().filter(|&&v| v > 0.).sum::<f32>();
                let minus = -d.iter().filter(|&&v| v < 0.).sum::<f32>();
                if plus <= 1e-8 || minus <= 1e-8 {
                    d.fill(0.);
                    continue;
                }
                for (n, value) in d.iter_mut().enumerate() {
                    *value *= if *value > 0. {
                        (minus / plus).min(1.)
                    } else {
                        (plus / minus).min(1.)
                    };
                    let j = (patch.y + n / SIDE - R as usize) * w + patch.x + n % SIDE - R as usize;
                    if *value > 0. {
                        gain = gain.min((0.98 - old[j]) / *value);
                    }
                }
            }
            gain = gain.clamp(0., 1.);
            if gain < 0.05 {
                continue;
            }
            // Vérifier le résultat effectif, après les bornes et le bilan de flux.
            // La confiance du noyau ne garantit pas à elle seule une bonne inversion.
            let mut before = vec![0.; N];
            let mut after = vec![0.; N];
            for n in 0..N {
                let j = (patch.y + n / SIDE - R as usize) * w + patch.x + n % SIDE - R as usize;
                before[n] = (0..source.channels()).map(|c| output.plane(c)[j]).sum::<f32>() / source.channels() as f32;
                after[n] = before[n] + gain * changes.iter().map(|d| d[n]).sum::<f32>() / source.channels() as f32;
            }
            if !improves_shape(&before, &after) {
                continue;
            }
            let mut changed = false;
            for (c, d) in changes.iter().enumerate() {
                let p = output.plane_mut(c);
                for (n, &value) in d.iter().enumerate() {
                    if value != 0. {
                        let j = (patch.y + n / SIDE - R as usize) * w + patch.x + n % SIDE - R as usize;
                        p[j] += gain * value;
                        changed = true;
                    }
                }
            }
            if changed {
                actual += 1;
            }
        }
        Ok(Stats {
            corrected_stars: actual,
            declined_stars: self.stats.references - actual,
            ..self.stats
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn field() -> Image {
        let mut img = Image::black(640, 640, 3).unwrap();
        for c in 0..3 {
            for (i, v) in img.plane_mut(c).iter_mut().enumerate() {
                *v = 0.03 + 0.0025 * ((i as f32 * 1.173 + c as f32 * 0.71).sin());
            }
            for y in (80..600).step_by(80) {
                for x in (80..600).step_by(80) {
                    let a = 0.5f32;
                    let (sn, cs) = a.sin_cos();
                    for dy in -20isize..=20 {
                        for dx in -20isize..=20 {
                            let u = dx as f32 - (c as f32 - 1.) * 0.25 - 0.27;
                            let v = dy as f32 + 0.18;
                            let g = |u: f32, v: f32| {
                                (-0.5 * ((cs * u + sn * v).powi(2) / 9. + (cs * v - sn * u).powi(2) / 4.)).exp()
                            };
                            let i = (y as isize + dy) as usize * 640 + (x as isize + dx) as usize;
                            img.plane_mut(c)[i] += 0.4 * (0.93 * g(u, v) + 0.07 * g(u - 2., v - 1.));
                        }
                    }
                }
            }
        }
        img
    }
    fn moments(img: &Image, c: usize) -> [f32; 4] {
        let mut m = [0.; 8];
        for dy in -16isize..=16 {
            for dx in -16isize..=16 {
                if dx * dx + dy * dy > 256 {
                    continue;
                }
                let i = (320 + dy) as usize * 640 + (320 + dx) as usize;
                let v = img.plane(c)[i] - 0.03 - 0.0025 * (i as f32 * 1.173 + c as f32 * 0.71).sin();
                let (x, y) = (dx as f32, dy as f32);
                for (a, b) in
                    m.iter_mut()
                        .zip([1., x, y, x * x, y * y, x * y, x * (x * x + y * y), y * (x * x + y * y)])
                {
                    *a += b * v;
                }
            }
        }
        let [f, x, y, xx, yy, xy, rx, ry] = m;
        let (u, v) = (x / f, y / f);
        let (a, b, d) = (xx / f - u * u, yy / f - v * v, xy / f - u * v);
        let sx = rx / f - u * (3. * a + b + u * u + v * v) - 2. * v * d;
        let sy = ry / f - v * (3. * b + a + u * u + v * v) - 2. * u * d;
        [
            f,
            (a - b).hypot(2. * d) / (a + b),
            (a + b).sqrt(),
            sx.hypot(sy) / (a + b).powf(1.5),
        ]
    }
    #[test]
    fn predicts_then_corrects_resolved_profiles_without_including_the_target() {
        let source = field();
        let correction = analyze(&source, &Job::new()).unwrap();
        eprintln!("PSF {:?}", correction.stats);
        assert!(correction.stats.corrected_stars >= 9);
        let mut output = source.clone();
        let stats = correction.apply(&source, &mut output, &Job::new()).unwrap();
        assert!(stats.corrected_stars >= 9);
        for c in 0..3 {
            let a = moments(&source, c);
            let b = moments(&output, c);
            eprintln!("canal {c} {a:?} -> {b:?}");
            assert!((b[0] / a[0] - 1.).abs() < 0.001);
            assert!(b[1] < a[1] * 0.8);
            assert!(b[2] < a[2] * 0.95);
            // Comparer la queue en pixels, avec une échelle commune : la
            // normaliser par un cœur devenu plus petit peut inverser le verdict.
            assert!(b[3] * b[2].powi(3) < a[3] * a[2].powi(3));
        }
        for c in 0..3 {
            for y in 0..640 {
                for x in 0..640 {
                    if (30..50).contains(&(x % 80)) && (30..50).contains(&(y % 80)) {
                        assert_eq!(source.plane(c)[y * 640 + x], output.plane(c)[y * 640 + x]);
                    }
                }
            }
        }
    }
    #[test]
    fn excludes_self_and_declines_extrapolated_or_inconsistent_profiles() {
        let source = field();
        let stars = detect(&source, &Job::new()).unwrap();
        let index = stars
            .iter()
            .position(|s| (s.x - 320.).abs() < 2. && (s.y - 320.).abs() < 2.)
            .unwrap();
        let (before, _) = local(&stars, index).unwrap();
        let mut changed = stars;
        for p in &mut changed[index].planes {
            p.fill(0.);
        }
        assert!(local(&changed, index).is_none());
        // Le noyau brut ne dépend pas de la cible : son exclusion est aussi vérifiée
        // par un autre flux cible, auquel le seul ajustement d'amplitude s'adapte.
        for (c, p) in changed[index].planes.iter_mut().enumerate() {
            *p = before[c].iter().map(|v| v * 1.1).collect();
        }
        let (after, _) = local(&changed, index).unwrap();
        assert_eq!(before, after);
        let edge = changed.iter().position(|s| s.x < 82. && s.y < 82.).unwrap();
        assert!(local(&changed, edge).is_none());
    }
    #[test]
    fn resolved_profiles_preserve_invalid_pixels_and_their_neighborhood() {
        let mut source = field();
        let bad = [320 * 640 + 330, 400 * 640 + 410, 240 * 640 + 250];
        for (&i, value) in bad.iter().zip([f32::NAN, 0., 1.]) {
            source.plane_mut(0)[i] = value;
        }
        let correction = analyze(&source, &Job::new()).unwrap();
        let mut output = source.clone();
        correction.apply(&source, &mut output, &Job::new()).unwrap();
        for i in bad {
            for dy in -1isize..=1 {
                for dx in -1isize..=1 {
                    let j = i.wrapping_add_signed(dy * 640 + dx);
                    for c in 0..3 {
                        assert_eq!(source.plane(c)[j].to_bits(), output.plane(c)[j].to_bits());
                    }
                }
            }
        }
    }

    #[test]
    fn analysis_obeys_cancellation() {
        let job = Job::new();
        job.cancel();
        assert!(matches!(analyze(&field(), &job), Err(ProcessError::Cancelled)));
    }
}
