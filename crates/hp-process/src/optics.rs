//! Correction optique linéaire sans modèle appris. Les étoiles servent à mesurer
//! une déformation commune au voisinage. Aucune étoile n'est remplacée ou dessinée.
//! Sources et essais : docs/CORRECTION-OPTIQUE-NATIVE.md,
//! docs/CORRECTION-OPTIQUE-NATIVE-V4.md et docs/CORRECTION-OPTIQUE-PSF-V5.md.
//! Les publications y donnent le contexte ; les choix locaux et les limites sont
//! propres à HelloPhotons. Voir aussi docs/REFERENCES-SCIENTIFIQUES.md.
use hp_core::{Image, Job, ProcessError, stats::median_in_place};
use rayon::prelude::*;
use std::sync::atomic::{AtomicUsize, Ordering};

mod psf;
mod residual;

pub const ID: &str = "optics.integrated.v7";
pub const VERSION: u32 = 7;

const TILE: usize = 48;
const CANDIDATES: usize = 8;
const REFERENCES: usize = 4;
const GRID: usize = 256;
const MIN_STARS: usize = 8;
const MARGIN: usize = 8;
type Kernel = [f32; 4]; // xx-yy, xy, translation x, translation y
type Node = [Kernel; 3];

struct Sample {
    x: usize,
    y: usize,
    value: Node,
    profile: Shape,
    reference: bool,
}

struct ProfilePatch {
    x: usize,
    y: usize,
    delta: [[f32; 81]; 3],
    sky: [f32; 3],
}

#[derive(Default, Clone, Copy)]
struct Cell {
    kernels: Node,
    tail: [f32; 2],
}

#[derive(Clone, Copy, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub analysis_scale: usize,
    pub references: usize,
    pub active_nodes: usize,
    pub total_nodes: usize,
    pub refined_stars: usize,
    pub asymmetric_nodes: usize,
    pub psf_references: usize,
    pub psf_corrected_stars: usize,
    pub psf_declined_stars: usize,
    pub shape_corrected_stars: usize,
}

#[derive(Clone, Copy)]
struct Shape {
    x: f32,
    y: f32,
    xx: f32,
    yy: f32,
    xy: f32,
    skew: [f32; 2],
}

// Moment radial centré d'ordre trois. Une ellipse symétrique, même
// inclinée, ne donne pas de direction privilégiée à sa queue.
fn radial_skew([x, y]: [f32; 2], [a, b, d]: [f32; 3], [tx, ty]: [f32; 2]) -> Option<[f32; 2]> {
    let norm = (a + b) * (a + b).sqrt();
    if !norm.is_finite() || norm <= 0. {
        return None;
    }
    let skew = [
        (tx - x * (3. * a + b + x * x + y * y) - 2. * y * d) / norm,
        (ty - y * (3. * b + a + x * x + y * y) - 2. * x * d) / norm,
    ];
    skew.iter().all(|v| v.is_finite()).then_some(skew)
}

// Pondération gaussienne, centrée progressivement sur le photocentre. La
// précision (inverse de la covariance) de la fenêtre est soustraite à la fin.
fn shape(p: &[f32], w: usize, i: usize) -> Option<Shape> {
    let mut sky = [0.; 56];
    for k in 0..14 {
        let j = i - 7 * w - 7 + k;
        sky[k] = p[j];
        sky[k + 14] = p[j + 14 * w];
        let j = i - 7 * w - 7 + k * w;
        sky[k + 28] = p[j + 14];
        sky[k + 42] = p[j + w];
    }
    if sky.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let bg = median_in_place(&mut sky);
    for v in &mut sky {
        *v = (*v - bg).abs();
    }
    let noise = (1.4826 * median_in_place(&mut sky)).max(1e-8);
    let peak = p[i] - bg;
    if peak < 8. * noise || p[i] >= 0.995 {
        return None;
    }
    let (mut cx, mut cy) = (0., 0.);
    for pass in 0..2 {
        let weights =
            |center: f32| -> [f32; 11] { std::array::from_fn(|k| (-0.125 * (k as f32 - 5. - center).powi(2)).exp()) };
        let (wx, wy) = (weights(cx), weights(cy));
        let (mut f, mut sx, mut sy, mut xx, mut yy, mut xy) = (0., 0., 0., 0., 0., 0.);
        let (mut tx, mut ty) = (0., 0.);
        for (row, &y_weight) in wy.iter().enumerate() {
            let j = i - 5 * w - 5 + row * w;
            let y = row as f32 - 5.;
            for (col, &x_weight) in wx.iter().enumerate() {
                let x = col as f32 - 5.;
                let v = p[j + col];
                if pass == 0 && (!v.is_finite() || v >= 0.995 || (x * x + y * y >= 16. && v - bg > 0.42 * peak)) {
                    return None;
                }
                let a = (v - bg) * x_weight * y_weight;
                f += a;
                sx += a * x;
                sy += a * y;
                xx += a * x * x;
                yy += a * y * y;
                xy += a * x * y;
                if pass == 1 {
                    let radial = a * (x * x + y * y);
                    tx += radial * x;
                    ty += radial * y;
                }
            }
        }
        let (x, y) = (sx / f, sy / f);
        if pass == 0 {
            cx = x;
            cy = y;
            continue;
        }
        let (a, b, d) = (xx / f - x * x, yy / f - y * y, xy / f - x * y);
        let skew = radial_skew([x, y], [a, b, d], [tx / f, ty / f])?;
        let det = a * b - d * d;
        let inv = 1. / (1. - 0.25 * (a + b) + 0.0625 * det);
        let (xx, yy, xy) = ((a - 0.25 * det) * inv, (b - 0.25 * det) * inv, d * inv);
        let r = (xx - yy).hypot(2. * xy);
        let (dx, dy) = (x - cx, y - cy);
        let x = x + 0.25 * (xx * dx + xy * dy);
        let y = y + 0.25 * (xy * dx + yy * dy);
        if xx + yy - r >= 0.52 && xx + yy + r <= 13. && r < 0.6 * (xx + yy) && x * x + y * y < 2.25 {
            return Some(Shape { x, y, xx, yy, xy, skew });
        }
    }
    None
}

// Limiter le nombre de candidats par petite zone évite qu'un amas fixe seul
// la correction de tout le champ. Aucun plan de luminance à allouer.
fn samples(img: &Image, job: &Job) -> Result<Vec<Sample>, ProcessError> {
    let (w, h) = (img.width(), img.height());
    if w <= 2 * MARGIN || h <= 2 * MARGIN {
        return Ok(Vec::new());
    }
    let reference = img.plane(img.channels() / 2);
    let rows = (h - 2 * MARGIN).div_ceil(TILE);
    let done = AtomicUsize::new(0);
    let lines = (0..rows)
        .into_par_iter()
        .map(|row| {
            let mut stars = Vec::new();
            let top = MARGIN + row * TILE;
            for left in (MARGIN..w - MARGIN).step_by(TILE) {
                let mut candidates = [(f32::NEG_INFINITY, 0); CANDIDATES];
                for y in top..(top + TILE).min(h - MARGIN) {
                    for x in left..(left + TILE).min(w - MARGIN) {
                        let i = y * w + x;
                        let v = reference[i];
                        if !v.is_finite()
                            || v <= candidates[CANDIDATES - 1].0
                            || v >= 0.995
                            || v <= reference[i - 1]
                            || v < reference[i + 1]
                        {
                            continue;
                        }
                        if [i - w - 1, i - w, i - w + 1, i + w - 1, i + w, i + w + 1]
                            .iter()
                            .any(|&j| reference[j] >= v)
                        {
                            continue;
                        }
                        let mut n = CANDIDATES - 1;
                        while n > 0 && v > candidates[n - 1].0 {
                            candidates[n] = candidates[n - 1];
                            n -= 1;
                        }
                        candidates[n] = (v, i);
                    }
                }
                let mut accepted = 0;
                for (_, i) in candidates {
                    if i == 0 {
                        break;
                    }
                    let Some(g) = shape(reference, w, i) else { continue };
                    let mut value = Node::default();
                    if accepted < REFERENCES {
                        for (c, k) in value.iter_mut().enumerate().take(img.channels()) {
                            let s = if c == img.channels() / 2 {
                                Some(g)
                            } else {
                                shape(img.plane(c), w, i)
                            };
                            *k = if let Some(s) = s {
                                [(s.yy - s.xx) * 0.25, -s.xy * 0.25, (s.x - g.x) * 0.5, (s.y - g.y) * 0.5]
                            } else {
                                [f32::NAN; 4]
                            };
                        }
                    }
                    stars.push(Sample {
                        profile: g,
                        reference: accepted < REFERENCES,
                        x: i % w,
                        y: i / w,
                        value,
                    });
                    accepted += 1;
                }
            }
            job.step(0.25 * (done.fetch_add(1, Ordering::Relaxed) + 1) as f32 / rows as f32)?;
            Ok(stars)
        })
        .collect::<Result<Vec<_>, ProcessError>>()?;
    Ok(lines.into_iter().flatten().collect())
}

fn robust(values: &mut [f32], floor: f32) -> f32 {
    let m = median_in_place(values);
    for v in values.iter_mut() {
        *v = (*v - m).abs();
    }
    let threshold = floor.max(3.5 * median_in_place(values) / (values.len() as f32).sqrt());
    if m.abs() <= threshold {
        0.
    } else {
        m.signum() * (m.abs() - threshold)
    }
}

fn model(img: &Image, stars: &[Sample], job: &Job) -> Result<(Vec<Cell>, Report), ProcessError> {
    let (nx, ny) = (
        (img.width() - 1).div_ceil(GRID) + 1,
        (img.height() - 1).div_ceil(GRID) + 1,
    );
    // Une étoile contribue seulement aux nœuds proches. Indexer par case
    // évite de relire toute la liste pour chaque point de la grille.
    let mut bins = vec![Vec::new(); nx * ny];
    for s in stars.iter().filter(|s| s.reference) {
        bins[s.y / GRID * nx + s.x / GRID].push(s);
    }
    let mut grid = vec![Cell::default(); nx * ny];
    for (i, cell) in grid.iter_mut().enumerate() {
        let node = &mut cell.kernels;
        let (x, y) = (
            (i % nx * GRID).min(img.width() - 1),
            (i / nx * GRID).min(img.height() - 1),
        );
        let mut local = Vec::new();
        // Dans un champ peu étoilé, élargir une seule fois le voisinage
        // plutôt que d'abaisser le nombre de mesures nécessaires. Les champs
        // denses gardent leur résolution spatiale et les zones sans soutien
        // suffisant ne reçoivent toujours aucune correction.
        for radius in [GRID, 2 * GRID] {
            local.clear();
            for row in y.saturating_sub(radius) / GRID..=(y / GRID + radius / GRID).min(ny - 1) {
                for col in x.saturating_sub(radius) / GRID..=(x / GRID + radius / GRID).min(nx - 1) {
                    local.extend(
                        bins[row * nx + col]
                            .iter()
                            .copied()
                            .filter(|s| s.x.abs_diff(x) <= radius && s.y.abs_diff(y) <= radius),
                    );
                }
            }
            if local.len() >= MIN_STARS {
                break;
            }
        }
        if local.len() >= MIN_STARS {
            for j in 0..2 {
                let mut values: Vec<_> = local.iter().map(|s| s.profile.skew[j]).collect();
                cell.tail[j] = robust(&mut values, 0.008);
            }
        }
        let mut reliable = [false; 3];
        for (c, k) in node.iter_mut().enumerate().take(img.channels()) {
            let mut v = Vec::with_capacity(local.len());
            for (j, a) in k.iter_mut().enumerate() {
                v.clear();
                v.extend(local.iter().map(|s| s.value[c][j]).filter(|a| a.is_finite()));
                if v.len() < MIN_STARS {
                    break;
                }
                reliable[c] = true;
                *a = robust(&mut v, if j < 2 { 0.004 } else { 0.008 });
            }
            // Même borne pour toutes les orientations, y compris à 45°.
            let scale = 1.07 * (0.16 / k[0].hypot(2. * k[1])).min(1.);
            k[0] *= scale;
            k[1] *= scale;
            let scale = (0.19 / k[2].hypot(k[3])).min(1.);
            k[2] *= scale;
            k[3] *= scale;
        }
        // Les trois canaux rejoignent leur centre moyen. Une translation
        // commune déplacerait les positions astrométriques sans réduire les franges.
        if reliable.iter().all(|&ok| ok) {
            for j in [2, 3] {
                let mean = (node[0][j] + node[1][j] + node[2][j]) / 3.;
                for k in &mut *node {
                    k[j] -= mean;
                }
            }
        }
        if i % nx == 0 {
            job.step(0.25 + 0.1 * i as f32 / (nx * ny) as f32)?;
        }
    }
    let active_nodes = grid
        .iter()
        .filter(|n| n.kernels.iter().flatten().chain(&n.tail).any(|&v| v != 0.))
        .count();
    let asymmetric_nodes = grid.iter().filter(|n| n.tail != [0.; 2]).count();
    Ok((
        grid,
        Report {
            analysis_scale: 1,
            references: stars.iter().filter(|s| s.reference).count(),
            refined_stars: 0,
            asymmetric_nodes,
            psf_references: 0,
            psf_corrected_stars: 0,
            psf_declined_stars: 0,
            shape_corrected_stars: 0,
            active_nodes,
            total_nodes: nx * ny,
        },
    ))
}

fn noise(p: &[f32], w: usize) -> f32 {
    let mut diffs = Vec::new();
    for row in p.chunks_exact(w).step_by(13) {
        for v in row.windows(2).step_by(17) {
            let d = (v[0] - v[1]).abs();
            if d.is_finite() {
                diffs.push(d);
            }
        }
    }
    (median_in_place(&mut diffs) * 1.0484).max(1e-8)
}

#[inline]
fn lerp(a: Kernel, b: Kernel, t: f32) -> Kernel {
    std::array::from_fn(|j| a[j] + (b[j] - a[j]) * t)
}

// La partie optique du noyau a une somme et une trace nulles. Elle compense la différence
// entre les deux axes sans accentuation isotrope. On limite l'excursion aux
// valeurs du voisinage pour ne pas creuser d'anneau sombre.
#[inline]
fn correct(p: &[f32], i: usize, w: usize, left: Kernel, right: Kernel, tx: f32, inv_noise: f32) -> f32 {
    let v = p[i];
    let (l, r, u, d) = (p[i - 1], p[i + 1], p[i - w], p[i + w]);
    let low = l.min(r).min(u.min(d)).min(v);
    let high = l.max(r).max(u.max(d)).max(v);
    let gain = ((high - low) * inv_noise - 0.5).clamp(0., 1.);
    if gain == 0. || low <= 0. || high >= 0.995 {
        return v;
    }
    let [a, b, dx, dy] = lerp(left, right, tx);
    let (ul, ur, dl, dr) = (p[i - w - 1], p[i - w + 1], p[i + w - 1], p[i + w + 1]);
    if ul.min(ur).min(dl.min(dr)) <= 0. || ul.max(ur).max(dl.max(dr)) >= 0.995 {
        return v;
    }
    let diagonal = (ul - ur) + (dr - dl);
    // Translation au second ordre, pour ne pas rétrécir le profil du
    // canal décalé. Les mêmes dérivées servent à corriger la forme.
    let xx = (l - v) + (r - v);
    let yy = (u - v) + (d - v);
    let delta =
        (a + 2. * dx * dx) * xx + (2. * dy * dy - a) * yy + (b + dx * dy) * diagonal + dx * (r - l) + dy * (d - u);
    if !delta.is_finite() {
        return v;
    }
    (v + gain * delta).clamp(low, high)
}

// Seconde passe strictement stellaire. Les fenêtres d'écriture (9 × 9)
// ne se chevauchent pas. Les voisins trop proches sont tous deux exclus.
fn isolated(stars: &[Sample], w: usize) -> Vec<&Sample> {
    let mut order: Vec<_> = stars.iter().collect();
    order.sort_unstable_by_key(|s| (s.y, s.x));
    let mut close = vec![false; order.len()];
    let mut last = vec![None::<usize>; w];
    for (i, s) in order.iter().enumerate() {
        for &j in last[s.x - 8..=s.x + 8].iter().flatten() {
            if s.y - order[j].y < 9 {
                close[i] = true;
                close[j] = true;
            }
        }
        last[s.x] = Some(i);
    }
    order
        .into_iter()
        .zip(close)
        .filter_map(|(s, c)| (!c).then_some(s))
        .collect()
}

fn profile_patch(
    source: &Image,
    img: &Image,
    s: &Sample,
    grid: &[Cell],
    nx: usize,
    concentrate: bool,
) -> Option<ProfilePatch> {
    let (w, h) = (img.width(), img.height());
    let i = s.y * w + s.x;
    let base = s.y / GRID * nx + s.x / GRID;
    let phase = |x: usize, n: usize| (x % GRID) as f32 / GRID.min(n - 1 - x / GRID * GRID) as f32;
    let (tx, ty) = (phase(s.x, w), phase(s.y, h));
    let mut k = [0.; 4];
    let mut tail = [0.; 2];
    for (j, a) in [
        (0, (1. - tx) * (1. - ty)),
        (1, tx * (1. - ty)),
        (nx, (1. - tx) * ty),
        (nx + 1, tx * ty),
    ] {
        let cell = &grid[base + j];
        for (u, v) in k.iter_mut().zip(cell.kernels[img.channels() / 2]) {
            *u += v * a;
        }
        for (u, v) in tail.iter_mut().zip(cell.tail) {
            *u += v * a;
        }
    }
    let legacy = !concentrate || tail[0].hypot(tail[1]) > 0.05;
    let g = s.profile;
    let variance = (g.xx + g.yy) * 0.5;
    // Limiter la concentration au défaut de forme mesuré. Une simple
    // translation entre couleurs ne justifie pas de resserrer un profil rond.
    let strength = (k[0].hypot(2. * k[1]) / variance * 45. + tail[0].hypot(tail[1]) * 20.).min(1.);
    if strength == 0. || !(0.55..=3.5).contains(&variance) {
        return None;
    }
    let (cx, cy) = (g.x - 2. * k[2], g.y - 2. * k[3]);

    let mut light = [0.; 81];
    let inv_sigma = variance.sqrt().recip();
    let target_variance = (0.25 * variance).max(0.65f32.powi(2));
    let radial = 0.5 * (variance / target_variance - 1.).max(0.);
    let mut odd = [[0.; 2]; 81];
    let mut weight = [0.; 81];
    let mut taper = [0.; 81];
    for n in 0..81 {
        let x = (n % 9) as f32 - 4. - cx;
        let y = (n / 9) as f32 - 4. - cy;
        let r2 = x * x + y * y;
        let t = r2 / variance;
        // La composante impaire change de signe entre le cœur et les ailes.
        let k = (t - 3.) * inv_sigma / (2. + t);
        odd[n] = [k * x, k * y];
        weight[n] = if legacy {
            2.05 / (2. + t)
        } else {
            2. * (-radial * t).exp()
        };
        taper[n] = ((20.25 - r2) / 8.).clamp(0., 1.);
    }
    let mut background = [0.; 3];
    let mut patch = [[0.; 81]; 3];
    let mut snr = f32::INFINITY;
    for (c, delta) in patch.iter_mut().enumerate().take(img.channels()) {
        let p = img.plane(c);
        // Lire le fond sur la source immuable, y compris si une autre
        // fenêtre a déjà été corrigée en bordure de cette couronne.
        let original = source.plane(c);
        let mut sky = [0.; 48];
        for j in 0..12 {
            let a = i - 6 * w - 6;
            sky[j] = original[a + j];
            sky[j + 12] = original[a + 12 * w + j];
            sky[j + 24] = original[a + (j + 1) * w];
            sky[j + 36] = original[a + j * w + 12];
        }
        let mut valid = 0;
        for n in 0..sky.len() {
            let v = sky[n];
            if v.is_finite() && v > 0. && v < 0.995 {
                sky[valid] = v;
                valid += 1;
            }
        }
        if valid < if concentrate { 36 } else { 48 } {
            return None;
        }
        let bg = median_in_place(&mut sky[..valid]);
        background[c] = bg;
        for v in &mut sky[..valid] {
            *v = (*v - bg).abs();
        }
        let noise = (1.4826 * median_in_place(&mut sky[..valid])).max(1e-8);
        let peak = p[i] - bg;
        snr = snr.min(peak / noise);
        if peak
            < (if !concentrate || c == img.channels() / 2 {
                10.
            } else {
                6.
            }) * noise
            || p[i] > 0.68
        {
            return None;
        }
        for n in 0..81 {
            let j = i - 4 * w - 4 + n / 9 * w + n % 9;
            let v = p[j];
            if !(v > 0. && v < 0.995) {
                return None;
            }
            let r2 = (n % 9).abs_diff(4).pow(2) + (n / 9).abs_diff(4).pow(2);
            if r2 >= 4
                && v - bg
                    > if concentrate {
                        (0.1 * peak).max(5. * noise)
                    } else {
                        0.1 * peak
                    }
                && [j - 1, j + 1, j - w, j + w, j - w - 1, j - w + 1, j + w - 1, j + w + 1]
                    .iter()
                    .all(|&b| p[b] <= v)
            {
                return None;
            }
            let a = (v - bg - 2. * noise).max(0.) * taper[n];
            delta[n] = a;
            light[n] += (v - bg) * ((25. - r2 as f32) / 5.).clamp(0., 1.);
        }
    }
    // Mesurer les ailes sur les couleurs déjà recalées. La couronne
    // externe est progressivement exclue pour limiter l'effet des voisins.
    let mut m = [0.; 8];
    for (n, &v) in light.iter().enumerate() {
        let x = (n % 9) as f32 - 4.;
        let y = (n / 9) as f32 - 4.;
        let r2 = x * x + y * y;
        for (u, p) in m.iter_mut().zip([1., x, y, x * x, y * y, x * y, x * r2, y * r2]) {
            *u += v * p;
        }
    }
    let [f, x, y, xx, yy, xy, rx, ry] = m;
    if f <= 0. {
        return None;
    }
    let (u, v) = (x / f, y / f);
    let (a, b, d) = (xx / f - u * u, yy / f - v * v, xy / f - u * v);
    let direction = radial_skew([u, v], [a, b, d], [rx / f, ry / f]);
    let mut direction = if concentrate {
        direction.unwrap_or(g.skew)
    } else {
        direction?
    };
    // Avec peu de signal, privilégier la direction commune du champ.
    let trust = ((snr - 10.) / 30.).clamp(0., 1.);
    for j in 0..2 {
        direction[j] = trust * direction[j] + (1.55 - trust) * tail[j];
    }
    let scale = 2.5_f32.min(0.32 / direction[0].hypot(direction[1]));
    for n in 0..81 {
        let adjusted = weight[n] - (scale * (direction[0] * odd[n][0] + direction[1] * odd[n][1])).clamp(-0.4, 0.4);
        weight[n] = if legacy { adjusted } else { adjusted.max(0.02) };
    }
    redistribute(img, i, patch, weight, strength, legacy).map(|delta| ProfilePatch {
        x: s.x,
        y: s.y,
        delta,
        sky: background,
    })
}

#[cfg(test)]
fn profile(source: &Image, img: &Image, s: &Sample, grid: &[Cell], nx: usize) -> Option<[[f32; 81]; 3]> {
    profile_patch(source, img, s, grid, nx, false).map(|p| p.delta)
}

fn redistribute(
    img: &Image,
    i: usize,
    mut patch: [[f32; 81]; 3],
    weight: [f32; 81],
    strength: f32,
    legacy: bool,
) -> Option<[[f32; 81]; 3]> {
    let w = img.width();
    // Limites communes aux couleurs. Chaque pixel conserve au moins
    // 5 % de son excès au-dessus du seuil. La borne positive est commune aux couleurs.
    let mut gain = strength;
    let mut means = [0.; 3];
    for (c, delta) in patch.iter().enumerate().take(img.channels()) {
        let sum = delta.iter().sum::<f32>();
        if sum <= 0. {
            return None;
        }
        let weighted = delta.iter().zip(weight).map(|(a, b)| a * b).sum::<f32>();
        let mean = weighted / sum;
        means[c] = mean;
        for n in 0..81 {
            let change = if legacy {
                weight[n] - mean
            } else {
                weight[n] / mean - 1.
            };
            let excursion = delta[n] * change;
            if !legacy && excursion > 0. {
                let j = i - 4 * w - 4 + n / 9 * w + n % 9;
                gain = gain.min(((0.98 - img.plane(c)[j]) / excursion).max(0.));
            }

            let loss = if legacy { 0.68 } else { 0.95 };
            let boost = if legacy { 0.45 } else { 4. };
            if change * gain < -loss && delta[n] > 0. {
                gain = -loss / change;
            }
            if change * gain > boost && delta[n] > 0. {
                gain = boost / change;
            }
        }
    }
    // Soustraire la moyenne pondérée impose Σ delta = 0 par canal.
    for (c, delta) in patch.iter_mut().enumerate().take(img.channels()) {
        let p = img.plane(c);
        for n in 0..81 {
            delta[n] *= gain
                * (if legacy {
                    weight[n] - means[c]
                } else {
                    weight[n] / means[c] - 1.
                });
            if p[i - 4 * w - 4 + n / 9 * w + n % 9] + delta[n] >= 0.995 {
                return None;
            }
        }
    }
    Some(patch)
}

fn refine_capture(
    source: &Image,
    img: &mut Image,
    stars: &[Sample],
    grid: &[Cell],
    nx: usize,
    job: &Job,
    mut captured: Option<&mut Vec<ProfilePatch>>,
) -> Result<usize, ProcessError> {
    let w = img.width();
    let selected = isolated(stars, w);
    let concentrate = captured.is_some();
    let mut count = 0;
    for (batch, chunk) in selected.chunks(2048).enumerate() {
        job.step(0.8 + 0.2 * (batch * 2048) as f32 / selected.len() as f32)?;
        let patches: Vec<_> = chunk
            .par_iter()
            .filter_map(|s| profile_patch(source, img, s, grid, nx, concentrate))
            .collect();
        count += patches.len();
        for patch in patches {
            if let Some(store) = captured.as_mut() {
                store.push(patch);
                continue;
            }
            let i = patch.y * w + patch.x;
            for (c, delta) in patch.delta.iter().enumerate().take(img.channels()) {
                let plane = img.plane_mut(c);
                for (y, row) in delta.as_chunks::<9>().0.iter().enumerate() {
                    let a = i - 4 * w - 4 + y * w;
                    for (v, d) in plane[a..a + 9].iter_mut().zip(row) {
                        *v += d;
                    }
                }
            }
        }
    }
    job.step(1.)?;
    Ok(count)
}

#[cfg(test)]
fn refine(
    source: &Image,
    img: &mut Image,
    stars: &[Sample],
    grid: &[Cell],
    nx: usize,
    job: &Job,
) -> Result<usize, ProcessError> {
    refine_capture(source, img, stars, grid, nx, job, None)
}

// Le champ optique est mesuré à une échelle principale. Les profils stellaires
// complémentaires viennent des autres échelles, sans traiter deux fois la même
// fenêtre. La source et son grain restent à leur résolution initiale.
fn apply_moments(img: &Image, job: &Job) -> Result<(Image, Report), ProcessError> {
    job.step(0.)?;
    let stars = samples(img, job)?;
    let sparse = stars.iter().filter(|s| s.reference).count() <= (img.plane_len() / 65536).max(MIN_STARS);
    let initial = apply_measured(img, &stars, job, sparse);
    if !sparse {
        return initial.map(|(image, report, _)| (image, report));
    }
    struct Candidate {
        input: Option<Image>,
        base: Image,
        report: Report,
        profiles: Vec<ProfilePatch>,
        scale: usize,
    }
    let mut candidates = Vec::new();
    let mut failure = None;
    match initial {
        Ok((base, report, profiles)) => candidates.push(Candidate {
            input: None,
            base,
            report,
            profiles,
            scale: 1,
        }),
        Err(ProcessError::Cancelled) => return Err(ProcessError::Cancelled),
        Err(e) => failure = Some(e),
    }
    for scale in [2, 3] {
        let input = reduce(img, scale, job)?;
        let measured = samples(&input, job)?;
        match apply_measured(&input, &measured, job, true) {
            Ok((base, report, profiles)) => candidates.push(Candidate {
                input: Some(input),
                base,
                report,
                profiles,
                scale,
            }),
            Err(ProcessError::Cancelled) => return Err(ProcessError::Cancelled),
            Err(_) => {}
        }
    }
    let Some(best) = candidates
        .iter()
        .enumerate()
        .max_by_key(|(_, c)| (c.report.refined_stars, c.report.references))
        .map(|(i, _)| i)
    else {
        return Err(failure.unwrap_or_else(|| {
            ProcessError::Failed(hp_core::UiMessage::new(
                "error.optics.noProfile",
                "Aucun profil optique mesurable.",
            ))
        }));
    };
    let primary = candidates.remove(best);
    let mut report = primary.report;
    report.analysis_scale = primary.scale;
    report.refined_stars = 0;
    let mut output = if primary.scale == 1 {
        primary.base
    } else {
        restore_residual(img, primary.input.as_ref().unwrap(), &primary.base, primary.scale, job)?
    };
    let mut occupied: Vec<(f32, f32, usize)> = Vec::new();
    let mut groups = vec![(primary.scale, primary.profiles)];
    candidates.sort_by_key(|c| std::cmp::Reverse(c.scale));
    groups.extend(candidates.into_iter().map(|c| (c.scale, c.profiles)));
    groups.sort_by_key(|(scale, _)| std::cmp::Reverse(*scale));
    for (scale, profiles) in groups {
        for (index, patch) in profiles.into_iter().enumerate() {
            if index % 128 == 0 {
                job.step(0.99)?;
            }
            let x = (patch.x as f32 + 0.5) * scale as f32 - 0.5;
            let y = (patch.y as f32 + 0.5) * scale as f32 - 0.5;
            if occupied
                .iter()
                .any(|&(a, b, k)| (x - a).abs() < 5. * (scale + k) as f32 && (y - b).abs() < 5. * (scale + k) as f32)
            {
                continue;
            }
            if place_profile(img, &mut output, &patch, scale) {
                occupied.push((x, y, scale));
                report.refined_stars += 1;
            }
        }
    }
    job.step(1.)?;
    Ok((output, report))
}

/// Le modèle local est mesuré sur la source immuable. Les régions validées
/// remplacent la correction de moments, sans accumuler deux déconvolutions.
pub fn apply_v5(img: &Image, job: &Job) -> Result<(Image, Report), ProcessError> {
    let (mut output, mut report) = apply_moments(img, &job.segment(0., 0.6))?;
    let correction = psf::analyze(img, &job.segment(0.6, 0.98))?;
    let stats = correction.apply(img, &mut output, &job.segment(0.98, 1.))?;
    report.psf_references = stats.references;
    report.psf_corrected_stars = stats.corrected_stars;
    report.psf_declined_stars = stats.declined_stars;
    job.step(1.)?;
    Ok((output, report))
}

pub fn apply(img: &Image, job: &Job) -> Result<(Image, Report), ProcessError> {
    apply_shapes(img, job, true)
}

/// Rejeu des recettes à voisinage fixe de 192 pixels.
pub fn apply_v6(img: &Image, job: &Job) -> Result<(Image, Report), ProcessError> {
    apply_shapes(img, job, false)
}

fn apply_shapes(img: &Image, job: &Job, expand: bool) -> Result<(Image, Report), ProcessError> {
    let (mut output, mut report) = apply_v5(img, &job.segment(0., 0.88))?;
    report.shape_corrected_stars = residual::correct(img, &mut output, &job.segment(0.88, 1.), expand)?;
    job.step(1.)?;
    Ok((output, report))
}

// Limite de gain commune aux couleurs à la résolution finale. Éviter qu'une
// moyenne réduite cache un pic brillant et permette sa saturation à la remontée.
fn place_profile(source: &Image, output: &mut Image, patch: &ProfilePatch, scale: usize) -> bool {
    let (w, h) = (source.width(), source.height());
    let cx = (patch.x as f32 + 0.5) * scale as f32 - 0.5;
    let cy = (patch.y as f32 + 0.5) * scale as f32 - 0.5;
    let x0 = (cx - 5. * scale as f32).floor().max(1.) as usize;
    let y0 = (cy - 5. * scale as f32).floor().max(1.) as usize;
    let x1 = ((cx + 5. * scale as f32).ceil() as usize).min(w - 1);
    let y1 = ((cy + 5. * scale as f32).ceil() as usize).min(h - 1);
    let safe = |i: usize| {
        (0..source.channels()).all(|c| {
            let p = source.plane(c);
            [
                i - w - 1,
                i - w,
                i - w + 1,
                i - 1,
                i,
                i + 1,
                i + w - 1,
                i + w,
                i + w + 1,
            ]
            .iter()
            .all(|&j| p[j].is_finite() && p[j] > 0. && p[j] < 0.995)
        })
    };
    let delta = |c: usize, x: usize, y: usize| {
        let fx = (x as f32 + 0.5) / scale as f32 - 0.5 - patch.x as f32;
        let fy = (y as f32 + 0.5) / scale as f32 - 0.5 - patch.y as f32;
        let ix = fx.floor() as isize;
        let iy = fy.floor() as isize;
        let tx = fx - fx.floor();
        let ty = fy - fy.floor();
        let mut v = 0.;
        for (yy, a) in [(iy, 1. - ty), (iy + 1, ty)] {
            for (xx, b) in [(ix, 1. - tx), (ix + 1, tx)] {
                if (-4..=4).contains(&xx) && (-4..=4).contains(&yy) {
                    v += a * b * patch.delta[c][((yy + 4) * 9 + xx + 4) as usize];
                }
            }
        }
        v
    };
    let mut gain = 1f32;
    for y in y0..y1 {
        for x in x0..x1 {
            let i = y * w + x;
            if !safe(i) {
                continue;
            }
            for c in 0..source.channels() {
                let d = delta(c, x, y);
                if d > 0. {
                    gain = gain.min(((0.98 - output.plane(c)[i]) / d).max(0.));
                }
            }
        }
    }
    if gain <= 1e-6 {
        return false;
    }
    let limited = |c: usize, x: usize, y: usize| {
        let i = y * w + x;
        let d = gain * delta(c, x, y);
        if d < 0. {
            d.max((source.plane(c)[i].min(patch.sky[c]) - output.plane(c)[i]).min(0.))
        } else {
            d
        }
    };
    let mut positive = [0f64; 3];
    let mut negative = [0f64; 3];
    for y in y0..y1 {
        for x in x0..x1 {
            if !safe(y * w + x) {
                continue;
            }
            for c in 0..source.channels() {
                let d = limited(c, x, y) as f64;
                if d > 0. {
                    positive[c] += d;
                } else {
                    negative[c] -= d;
                }
            }
        }
    }
    let factors: [[f32; 2]; 3] = std::array::from_fn(|c| {
        let amount = positive[c].min(negative[c]);
        [
            if positive[c] > 0. {
                (amount / positive[c]) as f32
            } else {
                0.
            },
            if negative[c] > 0. {
                (amount / negative[c]) as f32
            } else {
                0.
            },
        ]
    });
    // La première passe ne modifie pas output pendant le bilan. Réévaluer les
    // mêmes bornes avant chaque écriture reste indépendant des autres pixels.
    let mut changes = Vec::new();
    for y in y0..y1 {
        for x in x0..x1 {
            let i = y * w + x;
            if !safe(i) {
                continue;
            }
            for (c, factor) in factors.iter().enumerate().take(source.channels()) {
                let d = limited(c, x, y);
                let d = d * factor[usize::from(d < 0.)];
                if d != 0. {
                    changes.push((c, i, d));
                }
            }
        }
    }
    let mut changed = false;
    for (c, i, d) in changes {
        let v = &mut output.plane_mut(c)[i];
        let next = *v + d;
        if next.is_finite() && next > 0. && next < 0.995 {
            changed |= next.to_bits() != v.to_bits();
            *v = next;
        }
    }

    changed
}

fn reduce(img: &Image, scale: usize, job: &Job) -> Result<Image, ProcessError> {
    let (w, h) = (img.width().div_ceil(scale), img.height().div_ceil(scale));
    let mut out = Image::black(w, h, img.channels()).map_err(|e| ProcessError::Failed(e.to_string().into()))?;
    for c in 0..img.channels() {
        out.plane_mut(c)
            .par_chunks_mut(w)
            .enumerate()
            .try_for_each(|(y, row)| {
                job.step(0.25)?;
                for (x, v) in row.iter_mut().enumerate() {
                    let mut sum = 0.;
                    let mut count = 0;
                    for yy in y * scale..((y + 1) * scale).min(img.height()) {
                        for xx in x * scale..((x + 1) * scale).min(img.width()) {
                            let a = img.plane(c)[yy * img.width() + xx];
                            // Une case touchant un masque ou un cœur saturé reste
                            // impropre à la mesure à toutes les échelles.
                            if !a.is_finite() || a <= 0. || a >= 0.995 {
                                sum = f32::NAN;
                            } else {
                                sum += a;
                            }
                            count += 1;
                        }
                    }
                    *v = sum / count as f32;
                }
                Ok::<_, ProcessError>(())
            })?;
    }
    Ok(out)
}

fn restore_residual(
    img: &Image,
    small: &Image,
    corrected: &Image,
    scale: usize,
    job: &Job,
) -> Result<Image, ProcessError> {
    let mut out = img.clone();
    let (w, h) = (img.width(), img.height());
    let (sw, sh) = (small.width(), small.height());
    for c in 0..img.channels() {
        let p = img.plane(c);
        out.plane_mut(c)
            .par_chunks_mut(w)
            .enumerate()
            .try_for_each(|(y, row)| {
                job.step(0.99)?;
                if y == 0 || y + 1 == h {
                    return Ok(());
                }
                let fy = ((y as f32 + 0.5) / scale as f32 - 0.5).clamp(0., (sh - 1) as f32);
                let y0 = fy as usize;
                let ty = fy - y0 as f32;
                for (x, v) in row.iter_mut().enumerate().take(w - 1).skip(1) {
                    let i = y * w + x;
                    if [
                        i - w - 1,
                        i - w,
                        i - w + 1,
                        i - 1,
                        i,
                        i + 1,
                        i + w - 1,
                        i + w,
                        i + w + 1,
                    ]
                    .iter()
                    .any(|&j| !p[j].is_finite() || p[j] <= 0. || p[j] >= 0.995)
                    {
                        continue;
                    }
                    let fx = ((x as f32 + 0.5) / scale as f32 - 0.5).clamp(0., (sw - 1) as f32);
                    let x0 = fx as usize;
                    let tx = fx - x0 as f32;
                    let mut delta = 0.;
                    for (yy, a) in [(y0, 1. - ty), ((y0 + 1).min(sh - 1), ty)] {
                        for (xx, b) in [(x0, 1. - tx), ((x0 + 1).min(sw - 1), tx)] {
                            let j = yy * sw + xx;
                            delta += a * b * (corrected.plane(c)[j] - small.plane(c)[j]);
                        }
                    }
                    let value = *v + delta;
                    if value.is_finite() && value > 0. && value < 0.995 {
                        // L'interpolation d'un résidu négatif peut dépasser les
                        // ailes de la source. Ne pas créer de nouveau minimum.
                        let floor = [
                            i - w - 1,
                            i - w,
                            i - w + 1,
                            i - 1,
                            i,
                            i + 1,
                            i + w - 1,
                            i + w,
                            i + w + 1,
                        ]
                        .iter()
                        .map(|&j| p[j])
                        .fold(f32::INFINITY, f32::min);
                        *v = value.max(floor);
                    }
                }
                Ok::<_, ProcessError>(())
            })?;
    }
    job.step(1.)?;
    Ok(out)
}

fn apply_measured(
    img: &Image,
    stars: &[Sample],
    job: &Job,
    capture: bool,
) -> Result<(Image, Report, Vec<ProfilePatch>), ProcessError> {
    if stars.iter().filter(|s| s.reference).count() < MIN_STARS {
        return Err(ProcessError::Failed(hp_core::UiMessage::new(
            "error.optics.tooFewStars",
            "Pas assez d’étoiles isolées et mesurables. Passe cette étape.",
        )));
    }
    let (grid, mut report) = model(img, stars, job)?;
    if report.active_nodes == 0 {
        return Err(ProcessError::Failed(hp_core::UiMessage::new(
            "error.optics.noCoherentDefect",
            "Aucun défaut optique cohérent mesuré. Tu peux passer cette étape.",
        )));
    }
    let (w, h) = (img.width(), img.height());
    let nx = (w - 1).div_ceil(GRID) + 1;
    let mut result = Image::black(w, h, img.channels()).map_err(|e| ProcessError::Failed(e.to_string().into()))?;
    let done = AtomicUsize::new(0);
    for c in 0..img.channels() {
        let p = img.plane(c);
        let inv_noise = 0.125 / noise(p, w);
        result
            .plane_mut(c)
            .par_chunks_mut(w)
            .enumerate()
            .try_for_each(|(y, row)| {
                if y == 0 || y + 1 == h {
                    row.copy_from_slice(&p[y * w..(y + 1) * w]);
                } else {
                    row[0] = p[y * w];
                    row[w - 1] = p[y * w + w - 1];
                    // Interpolation verticale une fois par extrémité de segment.
                    // La dernière maille peut être plus courte au bord du capteur.
                    let ty = (y % GRID) as f32 / GRID.min(h - 1 - y / GRID * GRID) as f32;
                    let base = y / GRID * nx;
                    let edge = |j: usize| lerp(grid[base + j].kernels[c], grid[base + j + nx].kernels[c], ty);
                    let mut left = edge(0);
                    for x0 in (0..w - 1).step_by(GRID) {
                        let right = edge(x0 / GRID + 1);
                        let end = (x0 + GRID).min(w - 1);
                        let span = x0.max(1)..end;
                        if left == [0.; 4] && right == left {
                            row[span.clone()].copy_from_slice(&p[y * w + span.start..y * w + end]);
                        } else {
                            let scale = 1. / (end - x0) as f32;
                            for x in span {
                                row[x] = correct(p, y * w + x, w, left, right, (x - x0) as f32 * scale, inv_noise);
                            }
                        }
                        left = right;
                    }
                }
                job.step(0.35 + 0.45 * (done.fetch_add(1, Ordering::Relaxed) + 1) as f32 / (h * img.channels()) as f32)
            })?;
    }
    let mut profiles = Vec::new();
    report.refined_stars = refine_capture(
        img,
        &mut result,
        stars,
        &grid,
        nx,
        job,
        if capture { Some(&mut profiles) } else { None },
    )?;
    if report.refined_stars == 0 && !grid.iter().any(|cell| cell.kernels.iter().flatten().any(|&v| v != 0.)) {
        return Err(ProcessError::Failed(hp_core::UiMessage::new(
            "error.optics.noIsolatedStars",
            "Aucune étoile isolée à corriger. Tu peux passer cette étape.",
        )));
    }
    Ok((result, report, profiles))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn field(channels: usize, angle: f32, elongation: f32, shift: f32) -> Image {
        let mut img = Image::black(512, 512, channels).unwrap();
        img.data_mut().fill(0.01);
        for c in 0..channels {
            let p = img.plane_mut(c);
            for cy in (16..512).step_by(32) {
                for cx in (16..512).step_by(32) {
                    let a = if angle.is_nan() {
                        if cx < 256 { 0. } else { std::f32::consts::FRAC_PI_2 }
                    } else {
                        angle
                    };
                    let (sn, cs) = a.sin_cos();
                    for y in cy - 9..=cy + 9 {
                        for x in cx - 9..=cx + 9 {
                            let dx = x as f32 - cx as f32 - (c as f32 - (channels / 2) as f32) * shift;
                            let dy = y as f32 - cy as f32;
                            let r2 = (cs * dx + sn * dy).powi(2) / (1. + elongation)
                                + (cs * dy - sn * dx).powi(2) / (1. - elongation);
                            p[y * 512 + x] += 0.4 * (-0.5 * r2).exp();
                        }
                    }
                }
            }
        }
        img
    }

    fn moments(img: &Image, c: usize, cx: usize) -> [f32; 4] {
        let mut m = [0.; 6];
        for y in -7..=7 {
            for x in -7..=7 {
                let v = img.plane(c)[(240 + y) as usize * 512 + (cx as isize + x) as usize] - 0.01;
                assert!(v >= -1e-8, "anneau sous le ciel");
                let (x, y) = (x as f32, y as f32);
                for (a, b) in m.iter_mut().zip([1., x, y, x * x, y * y, x * y]) {
                    *a += b * v;
                }
            }
        }
        let [f, x, y, xx, yy, xy] = m;
        let (xx, yy, xy) = (
            xx / f - (x / f).powi(2),
            yy / f - (y / f).powi(2),
            xy / f - x * y / (f * f),
        );
        [f, x / f, (xx - yy).hypot(2. * xy) / (xx + yy), xx + yy]
    }
    #[test]
    fn corrects_axes_and_diagonals_with_bounded_stellar_concentration() {
        for angle in [0., 0.4, std::f32::consts::FRAC_PI_4, 1.57, -0.75] {
            let img = field(1, angle, 0.22, 0.);
            let (out, _) = apply(&img, &Job::new()).unwrap();
            let a = moments(&img, 0, 240);
            let b = moments(&out, 0, 240);
            eprintln!("angle {angle} {a:?} → {b:?}");
            assert!(b[2] < 0.55 * a[2]);
            assert!((b[0] / a[0] - 1.).abs() < 0.01);
            assert!((0.85..0.97).contains(&(b[3] / a[3]).sqrt()));
            assert!(b[1].abs() < 0.005);
        }
    }
    #[test]
    fn spatially_opposed_shapes_do_not_cancel() {
        let img = field(1, f32::NAN, 0.2, 0.);
        let (out, _) = apply(&img, &Job::new()).unwrap();
        for x in [16, 496] {
            assert!(moments(&out, 0, x)[2] < 0.1);
        }
    }
    #[test]
    fn corrects_channel_offsets_and_leaves_green_round() {
        let img = field(3, 0., 0., 0.23);
        let (out, _) = apply(&img, &Job::new()).unwrap();
        assert_eq!(img.plane(1), out.plane(1));
        for c in [0, 2] {
            let a = moments(&img, c, 240);
            let b = moments(&out, c, 240);
            eprintln!("canal {c} {a:?} → {b:?}");
            assert!(b[1].abs() < 0.08 && (b[0] / a[0] - 1.).abs() < 0.01);
        }
    }
    #[test]
    fn keeps_masks_saturation_and_borders_and_stops_mid_pass() {
        let mut img = field(3, 0.2, 0.22, 0.12);
        let i = 240 * 512 + 240;
        let p = img.plane_mut(0);
        p[i] = 1.;
        p[i + 32] = 0.;
        p[i + 64] = f32::NAN;
        let (out, _) = apply(&img, &Job::new()).unwrap();
        for j in [i, i + 32, i + 64] {
            for y in [j - 512, j, j + 512] {
                for k in y - 1..=y + 1 {
                    assert_eq!(out.plane(0)[k].to_bits(), img.plane(0)[k].to_bits());
                }
            }
        }
        assert_eq!(&out.plane(0)[..512], &img.plane(0)[..512]);
        let parent = std::sync::Arc::new_cyclic(|weak: &std::sync::Weak<Job>| {
            let weak = weak.clone();
            Job::with_progress(move |t| {
                if t >= 0.5 {
                    weak.upgrade().unwrap().cancel();
                }
            })
        });
        let child = parent.segment(0., 1.);
        assert!(matches!(apply(&img, &child), Err(ProcessError::Cancelled)));
    }

    #[test]
    fn declines_round_or_empty_fields_and_honours_cancel() {
        for img in [
            field(1, 0., 0., 0.),
            Image::black(7, 8, 1).unwrap(),
            Image::black(300, 300, 3).unwrap(),
        ] {
            assert!(matches!(apply(&img, &Job::new()), Err(ProcessError::Failed(_))));
        }
        let job = Job::new();
        job.cancel();
        assert!(matches!(
            apply(&field(1, 0., 0.2, 0.), &job),
            Err(ProcessError::Cancelled)
        ));
    }

    #[test]
    fn rejected_bright_peaks_do_not_consume_reference_slots() {
        let mut img = Image::black(64, 64, 1).unwrap();
        img.data_mut().fill(0.01);
        let p = img.plane_mut(0);
        for (x, y) in [(12, 12), (24, 12), (36, 12), (48, 12)] {
            p[y * 64 + x] = 0.9;
        }
        for y in 25..=39 {
            for x in 25..=39 {
                p[y * 64 + x] += 0.4 * (-0.5 * ((x as f32 - 32.).powi(2) + (y as f32 - 32.).powi(2))).exp();
            }
        }
        let stars = samples(&img, &Job::new()).unwrap();
        assert_eq!(stars.len(), 1);
        assert!(stars[0].reference);
    }

    #[test]
    fn sparse_fields_expand_support_without_reducing_required_references() {
        let mut img = Image::black(1024, 1024, 1).unwrap();
        img.data_mut().fill(0.01);
        for cy in (128..1024).step_by(256) {
            for cx in (128..1024).step_by(256) {
                for dy in -7isize..=7 {
                    for dx in -7isize..=7 {
                        let r2 = (dx as f32).powi(2) / 1.22 + (dy as f32).powi(2) / 0.78;
                        img.plane_mut(0)[(cy + dy) as usize * 1024 + (cx + dx) as usize] += 0.4 * (-0.5 * r2).exp();
                    }
                }
            }
        }
        let stars = samples(&img, &Job::new()).unwrap();
        assert_eq!(stars.len(), 16);
        for y in (0usize..=1024).step_by(GRID) {
            for x in (0usize..=1024).step_by(GRID) {
                assert!(
                    stars
                        .iter()
                        .filter(|s| s.x.abs_diff(x) <= GRID && s.y.abs_diff(y) <= GRID)
                        .count()
                        < MIN_STARS
                );
            }
        }
        let (out, report) = apply(&img, &Job::new()).unwrap();
        assert!(report.active_nodes > 0);
        assert_ne!(out, img);
    }

    #[test]
    fn noise_alone_does_not_supply_stellar_references() {
        let mut img = Image::black(512, 512, 1).unwrap();
        let mut seed = 42u32;
        for value in img.data_mut() {
            let mut noise = -6.;
            for _ in 0..12 {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                noise += (seed >> 8) as f32 / 16777216.;
            }
            *value = 0.05 + 0.005 * noise;
        }
        assert!(samples(&img, &Job::new()).unwrap().len() < MIN_STARS);
        assert!(matches!(apply(&img, &Job::new()), Err(ProcessError::Failed(_))));
    }

    #[test]
    fn a_few_invalid_sky_samples_do_not_discard_an_intact_star() {
        let mut img = field(1, 0.3, 0.2, 0.);
        let bad = 234 * 512 + 234;
        img.plane_mut(0)[bad] = f32::NAN;
        let stars = samples(&img, &Job::new()).unwrap();
        let sample = stars.iter().find(|s| s.x == 240 && s.y == 240).unwrap();
        let (grid, _) = model(&img, &stars, &Job::new()).unwrap();
        assert!(profile_patch(&img, &img, sample, &grid, 3, true).is_some());
        let (out, _) = apply(&img, &Job::new()).unwrap();
        for dy in [-512isize, 0, 512] {
            for dx in [-1, 0, 1] {
                let i = bad.wrapping_add_signed(dy + dx);
                assert_eq!(out.plane(0)[i].to_bits(), img.plane(0)[i].to_bits());
            }
        }
    }

    #[test]
    fn secondary_peak_requires_evidence_above_the_local_noise() {
        let clean = field(1, 0.3, 0.2, 0.);
        let stars = samples(&clean, &Job::new()).unwrap();
        let sample = stars.iter().find(|s| s.x == 240 && s.y == 240).unwrap();
        let (grid, _) = model(&clean, &stars, &Job::new()).unwrap();
        let mut noisy = clean.clone();
        for (i, p) in noisy.plane_mut(0).iter_mut().enumerate() {
            *p = 0.01
                + (*p - 0.01) * 0.1
                + match (i / 512 + i % 512) % 3 {
                    0 => -0.0015,
                    1 => 0.,
                    _ => 0.0015,
                };
        }
        let neighbor = 240 * 512 + 244;
        noisy.plane_mut(0)[neighbor] += 0.006;
        assert!(profile_patch(&noisy, &noisy, sample, &grid, 3, true).is_some());
        noisy.plane_mut(0)[neighbor] = 0.2;
        assert!(profile_patch(&noisy, &noisy, sample, &grid, 3, true).is_none());
    }

    #[test]
    fn broad_stars_receive_a_flux_bounded_correction_without_resampling_the_source() {
        let mut img = Image::black(1024, 1024, 1).unwrap();
        img.data_mut().fill(0.01);
        for cy in (128isize..1024).step_by(256) {
            for cx in (128isize..1024).step_by(256) {
                for dy in -24isize..=24 {
                    for dx in -24isize..=24 {
                        let r2 = ((dx as f32).powi(2) / 1.22 + (dy as f32).powi(2) / 0.78) / 14.44;
                        img.plane_mut(0)[(cy + dy) as usize * 1024 + (cx + dx) as usize] += 0.4 * (-0.5 * r2).exp();
                    }
                }
            }
        }
        let (out, report) = apply(&img, &Job::new()).unwrap();
        assert!(report.analysis_scale > 1 && report.refined_stars > 0);
        let measure = |im: &Image| {
            let (mut f, mut xx, mut yy) = (0., 0., 0.);
            for dy in -24isize..=24 {
                for dx in -24isize..=24 {
                    let v = im.plane(0)[(128 + dy) as usize * 1024 + (128 + dx) as usize] - 0.01;
                    assert!(v >= -1e-6, "anneau sous le ciel : {v}");
                    f += v;
                    xx += v * (dx * dx) as f32;
                    yy += v * (dy * dy) as f32;
                }
            }
            (f, (xx - yy).abs() / (xx + yy))
        };
        let (before, e0) = measure(&img);
        let (after, e1) = measure(&out);
        assert!((after / before - 1.).abs() < 0.01);
        assert!(e1 < e0 * 0.9, "ellipticité {e0} → {e1}");
        assert!(out.plane(0)[128 * 1024 + 128] > img.plane(0)[128 * 1024 + 128] * 1.05);
        assert_eq!(&out.plane(0)[..1024], &img.plane(0)[..1024]);
        let mut masked = img.clone();
        for (i, value) in [
            (384 * 1024 + 384, 1.),
            (512 * 1024 + 512, 0.),
            (600 * 1024 + 600, f32::NAN),
        ] {
            masked.plane_mut(0)[i] = value;
        }
        let (protected, _) = apply(&masked, &Job::new()).unwrap();
        for i in [384usize * 1024 + 384, 512 * 1024 + 512, 600 * 1024 + 600] {
            for dy in [-1024, 0, 1024] {
                for dx in [-1, 0, 1] {
                    let j = i.wrapping_add_signed(dy + dx);
                    assert_eq!(protected.plane(0)[j].to_bits(), masked.plane(0)[j].to_bits());
                }
            }
        }
    }
    #[test]
    fn short_coma_wings_shrink_in_both_directions() {
        for sign in [-1_f32, 1.] {
            let mut img = field(1, 0., 0., 0.);
            let p = img.plane_mut(0);
            for cy in (16..512).step_by(32) {
                for cx in (16..512).step_by(32) {
                    for dy in -7i32..=7 {
                        for dx in -7i32..=7 {
                            let r = (dx as f32 - 2.2 * sign).powi(2) + (dy * dy) as f32;
                            p[((cy + dy) * 512 + cx + dx) as usize] += 0.036 * (-0.5 * r).exp();
                        }
                    }
                }
            }
            // Projection non pondérée sur l'axe de la traîne, indépendante
            // du moment radial utilisé par le modèle.
            let skew = |im: &Image| {
                let [flux, x, _, _] = moments(im, 0, 240);
                let mut m2 = 0.;
                let mut m3 = 0.;
                for j in 233..=247 {
                    for i in 233..=247 {
                        let dx = i as f32 - 240. - x;
                        let v = im.plane(0)[j * 512 + i] - 0.01;
                        m2 += v * dx * dx;
                        m3 += v * dx * dx * dx;
                    }
                }
                (m3 / flux) / (m2 / flux).powf(1.5)
            };
            let (out, stats) = apply(&img, &Job::new()).unwrap();
            assert!(stats.asymmetric_nodes > 0 && stats.refined_stars > 0);
            let (before, after) = (sign * skew(&img), sign * skew(&out));
            eprintln!("coma {before} → {after}");
            assert!(before > 0.2 && after.abs() < 0.85 * before);
        }
    }

    #[test]
    fn redistribution_conserves_each_channel_and_protects_sky_and_companions() {
        let mut img = field(3, 0.3, 0.18, 0.12);
        let i = 240 * 512 + 240;
        let job = Job::new();
        let stars = samples(&img, &job).unwrap();
        let (grid, _) = model(&img, &stars, &job).unwrap();
        let sample = stars.iter().find(|s| s.x == 240 && s.y == 240).unwrap();
        let patch = profile(&img, &img, sample, &grid, 3).unwrap();
        for (c, d) in patch.iter().enumerate() {
            assert!(d[40] > 0.05);
            assert!(d.iter().map(|&v| v as f64).sum::<f64>().abs() < 1e-6);
            for (n, &v) in d.iter().enumerate() {
                let signal = img.plane(c)[i - 4 * 512 - 4 + n / 9 * 512 + n % 9] - 0.01;
                assert!(signal + v >= 0.32 * signal - 1e-7 && v <= 0.45 * signal + 1e-7);
            }
        }
        let mut out = img.clone();
        let n = refine(&img, &mut out, &stars, &grid, 3, &job).unwrap();
        assert!(n > 0);
        for c in 0..3 {
            for dy in -12i32..=12 {
                for dx in -12i32..=12 {
                    if dx.abs() > 4 || dy.abs() > 4 {
                        let j = i.wrapping_add_signed((dy * 512 + dx) as isize);
                        assert_eq!(out.plane(c)[j], img.plane(c)[j]);
                    }
                }
            }
        }
        for bad in [0.2, 0., 1., f32::NAN] {
            img.plane_mut(0)[i + 3] = bad;
            assert!(profile(&img, &img, sample, &grid, 3).is_none());
        }
    }

    #[test]
    fn close_pairs_are_excluded_and_refinement_is_cancellable() {
        let img = field(1, 0., 0.2, 0.);
        let mut stars = samples(&img, &Job::new()).unwrap();
        let first = stars[0].x;
        let y = stars[0].y;
        stars[1].x = first + 5;
        stars[1].y = y;
        assert_eq!(isolated(&stars, 512).len(), stars.len() - 2);
        let job = std::sync::Arc::new_cyclic(|weak: &std::sync::Weak<Job>| {
            let weak = weak.clone();
            Job::with_progress(move |t| {
                if t >= 0.8 {
                    weak.upgrade().unwrap().cancel();
                }
            })
        });
        assert!(matches!(apply(&img, &job), Err(ProcessError::Cancelled)));
    }
}
