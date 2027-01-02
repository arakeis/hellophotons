//! Prototype : remonter les creux qui descendent plus bas que le grain normal de leur zone.
//! Une seule règle, sans réglage propre à une image ni à un objet.
use hp_core::{Image, stats::median_in_place};
use rayon::prelude::*;

#[derive(Clone, Copy, Debug)]
pub struct Rule {
    /// Profondeur tolérée sous le niveau attendu, en multiples du bruit local.
    pub depth: f32,
    /// Fenêtre du niveau attendu (pixels, impaire).
    pub window: usize,
    /// Un creux aligné avec ses voisins abaisse le niveau attendu : c'est un trait sombre.
    pub lines: bool,
    /// Part de cet abaissement attribuée au hasard, en multiples du bruit.
    pub chance: f32,
    /// Traiter chaque canal, sinon la moyenne des canaux.
    pub channels: bool,
}

pub const ZONE: usize = 64;

/// Bruit par zone de 64 pixels, lissé entre zones voisines puis interpolé.
pub struct Noise {
    nx: usize,
    ny: usize,
    pub cells: Vec<f32>,
}

impl Noise {
    pub fn measure(residual: &[f32], w: usize, h: usize) -> Self {
        let (nx, ny) = (w.div_ceil(ZONE), h.div_ceil(ZONE));
        let raw: Vec<f32> = (0..nx * ny)
            .into_par_iter()
            .map(|i| {
                let (x0, y0) = (i % nx * ZONE, i / nx * ZONE);
                let mut v: Vec<f32> = (y0..(y0 + ZONE).min(h))
                    .flat_map(|y| residual[y * w + x0..y * w + (x0 + ZONE).min(w)].iter().map(|v| v.abs()))
                    .filter(|v| v.is_finite())
                    .collect();
                if v.is_empty() {
                    0.0
                } else {
                    1.4826 * median_in_place(&mut v)
                }
            })
            .collect();
        let cells = (0..nx * ny)
            .map(|i| {
                let (x, y) = (i % nx, i / nx);
                let mut v: Vec<f32> = (y.saturating_sub(1)..=(y + 1).min(ny - 1))
                    .flat_map(|yy| {
                        raw[yy * nx + x.saturating_sub(1)..=yy * nx + (x + 1).min(nx - 1)]
                            .iter()
                            .copied()
                    })
                    .filter(|v| *v > 0.0)
                    .collect();
                if v.is_empty() { 0.0 } else { median_in_place(&mut v) }
            })
            .collect();
        Self { nx, ny, cells }
    }

    pub fn at(&self, x: usize, y: usize) -> f32 {
        let place = |p: usize, n: usize| {
            let f = ((p as f32 + 0.5) / ZONE as f32 - 0.5).clamp(0.0, (n - 1) as f32);
            let i = (f as usize).min(n.saturating_sub(2));
            (i, (i + 1).min(n - 1), f - i as f32)
        };
        let ((x0, x1, fx), (y0, y1, fy)) = (place(x, self.nx), place(y, self.ny));
        let c = |x: usize, y: usize| self.cells[y * self.nx + x];
        (c(x0, y0) * (1.0 - fx) + c(x1, y0) * fx) * (1.0 - fy) + (c(x0, y1) * (1.0 - fx) + c(x1, y1) * fx) * fy
    }
}

/// Huit directions, dix voisins chacune (cinq de chaque côté), pixel central exclu.
fn directions() -> Vec<Vec<(isize, isize)>> {
    (0..8)
        .map(|k| {
            let (s, c) = (k as f32 * std::f32::consts::PI / 8.0).sin_cos();
            let d = c.abs().max(s.abs());
            (-5..=5)
                .filter(|t| *t != 0)
                .map(|t| ((t as f32 * c / d).round() as isize, (t as f32 * s / d).round() as isize))
                .collect()
        })
        .collect()
}

/// Voisinage carré de `window` pixels, coupé aux bords.
fn around(w: usize, h: usize, x: usize, y: usize, r: usize) -> impl Iterator<Item = std::ops::RangeInclusive<usize>> {
    let (x0, x1) = (x.saturating_sub(r), (x + r).min(w - 1));
    (y.saturating_sub(r)..=(y + r).min(h - 1)).map(move |yy| yy * w + x0..=yy * w + x1)
}

/// Vrai si plus de la moitié des voisins dépassent `limit`, donc si la médiane la dépasse.
pub fn median_above(src: &[f32], w: usize, h: usize, x: usize, y: usize, r: usize, limit: f32) -> bool {
    let (mut over, mut total) = (0u32, 0u32);
    for range in around(w, h, x, y, r) {
        let row = &src[range];
        total += row.len() as u32;
        over += row.iter().map(|v| u32::from(*v > limit)).sum::<u32>();
    }
    2 * over > total
}

fn local_median(src: &[f32], w: usize, h: usize, x: usize, y: usize, r: usize, v: &mut Vec<f32>) -> f32 {
    v.clear();
    around(w, h, x, y, r).for_each(|range| v.extend_from_slice(&src[range]));
    let mid = v.len() / 2;
    *v.select_nth_unstable_by(mid, f32::total_cmp).1
}

/// Écarts à la médiane locale, un pixel sur neuf : assez pour mesurer le bruit d'une zone.
pub fn noise_of(plane: &[f32], w: usize, h: usize, window: usize) -> Noise {
    let mut residual = vec![f32::NAN; plane.len()];
    residual
        .par_chunks_exact_mut(w)
        .enumerate()
        .step_by(3)
        .for_each(|(y, row)| {
            let mut v = Vec::with_capacity(window * window);
            for x in (0..w).step_by(3) {
                row[x] = plane[y * w + x] - local_median(plane, w, h, x, y, window / 2, &mut v);
            }
        });
    Noise::measure(&residual, w, h)
}

/// Ce qu'il faut ajouter à chaque pixel (jamais négatif).
/// Le niveau attendu se lit dans `source` : l'image elle-même, ou celle d'avant le débruitage.
pub fn lift(plane: &[f32], source: &[f32], w: usize, h: usize, rule: Rule) -> Vec<f32> {
    let noise = noise_of(plane, w, h, rule.window);
    let directions = directions();
    let r = rule.window / 2;
    let mut out = vec![0.0; plane.len()];
    out.par_chunks_exact_mut(w).enumerate().for_each(|(y, row)| {
        let (mut v, mut buffer) = ([0.0f32; 10], Vec::with_capacity(rule.window * rule.window));
        for (x, o) in row.iter_mut().enumerate() {
            let value = plane[y * w + x];
            let sigma = noise.at(x, y);
            let limit = rule.depth * sigma;
            // Zéro exact : bord vide d'un empilement ou d'une mosaïque.
            if value == 0.0 || !value.is_finite() || !median_above(source, w, h, x, y, r, value + limit) {
                continue;
            }
            let level = local_median(source, w, h, x, y, r, &mut buffer);
            let mut line = 0.0f32;
            if rule.lines {
                for d in &directions {
                    for (slot, (dx, dy)) in v.iter_mut().zip(d) {
                        let xx = (x as isize + dx).clamp(0, w as isize - 1) as usize;
                        let yy = (y as isize + dy).clamp(0, h as isize - 1) as usize;
                        *slot = source[yy * w + xx] - level;
                    }
                    v.sort_unstable_by(f32::total_cmp);
                    line = line.min(0.5 * (v[4] + v[5]));
                }
                // La plus basse de huit directions descend d'environ un bruit par simple hasard.
                line = (line + rule.chance * sigma).min(0.0);
            }
            *o = (level - limit + line - value).max(0.0);
        }
    });
    out
}

pub fn apply(img: &Image, source: &Image, rule: Rule) -> Image {
    let (w, h, n) = (img.width(), img.height(), img.channels());
    let mut out = img.clone();
    if rule.channels || n == 1 {
        for c in 0..n {
            let d = lift(img.plane(c), source.plane(c), w, h, rule);
            out.plane_mut(c).iter_mut().zip(d).for_each(|(v, d)| *v += d);
        }
    } else {
        let d = lift(&mean(img), &mean(source), w, h, rule);
        for c in 0..n {
            out.plane_mut(c).iter_mut().zip(&d).for_each(|(v, d)| *v += d);
        }
    }
    out
}

pub fn mean(img: &Image) -> Vec<f32> {
    let n = img.channels();
    (0..img.plane_len())
        .into_par_iter()
        .map(|i| (0..n).map(|c| img.plane(c)[i]).sum::<f32>() / n as f32)
        .collect()
}
