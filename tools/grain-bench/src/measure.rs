//! Mesures communes à toutes les images et à tous les essais.
use crate::limit::{mean, median_above};
use hp_analyze::stars::Star;
use hp_core::{Image, stats::median_in_place};
use rayon::prelude::*;
use serde_json::{Value, json};

/// Un point noir : nettement sous ses voisins, à l'œil comme en proportion.
fn dark(plane: &[f32], w: usize, h: usize, window: usize) -> Vec<bool> {
    let mut out = vec![false; plane.len()];
    out.par_chunks_exact_mut(w).enumerate().for_each(|(y, row)| {
        for (x, o) in row.iter_mut().enumerate() {
            let v = plane[y * w + x];
            *o = median_above(plane, w, h, x, y, window / 2, (v + 0.04).max(v / 0.6));
        }
    });
    out
}

fn count(mask: &[bool]) -> usize {
    mask.iter().filter(|v| **v).count()
}

/// Nombre de pixels noirs appartenant à un amas d'au moins trois pixels.
fn clustered(mask: &[bool], w: usize, h: usize) -> usize {
    let mut seen = vec![false; mask.len()];
    let (mut total, mut stack) = (0, Vec::new());
    for start in 0..mask.len() {
        if !mask[start] || seen[start] {
            continue;
        }
        seen[start] = true;
        stack.push(start);
        let mut size = 0;
        while let Some(i) = stack.pop() {
            size += 1;
            let (x, y) = (i % w, i / w);
            for yy in y.saturating_sub(1)..=(y + 1).min(h - 1) {
                for xx in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                    let j = yy * w + xx;
                    if mask[j] && !seen[j] {
                        seen[j] = true;
                        stack.push(j);
                    }
                }
            }
        }
        if size >= 3 {
            total += size;
        }
    }
    total
}

/// Moyennes par carré de 16 pixels.
fn blocks(plane: &[f32], w: usize, h: usize) -> Vec<f32> {
    (0..h / 16 * (w / 16))
        .map(|i| {
            let (x, y) = (i % (w / 16) * 16, i / (w / 16) * 16);
            (y..y + 16).flat_map(|r| &plane[r * w + x..r * w + x + 16]).sum::<f32>() / 256.0
        })
        .collect()
}

pub fn stretched(img: &Image) -> Value {
    let (w, h) = (img.width(), img.height());
    let l = mean(img);
    let (a, b) = (dark(&l, w, h, 5), dark(&l, w, h, 9));
    let color: Vec<usize> = (0..img.channels())
        .map(|c| count(&dark(img.plane(c), w, h, 9)))
        .collect();
    let mut level = blocks(&l, w, h);
    let filled: Vec<bool> = level.iter().map(|v| *v > 0.0).collect();
    let means: Vec<f32> = (0..img.channels())
        .map(|c| {
            let v = blocks(img.plane(c), w, h);
            let kept: Vec<f32> = v
                .into_iter()
                .zip(&filled)
                .filter(|(_, k)| **k)
                .map(|(v, _)| v)
                .collect();
            kept.iter().sum::<f32>() / kept.len() as f32
        })
        .collect();
    level.retain(|v| *v > 0.0);
    level.sort_unstable_by(f32::total_cmp);
    let p = |q: f32| level[((level.len() - 1) as f32 * q) as usize];
    json!({"a": count(&a), "b": count(&b), "amas": clustered(&b, w, h), "couleur": color,
        "contraste": p(0.95) - p(0.05), "moyennes": means})
}

/// Étoiles assez isolées pour être mesurées, toujours les mêmes d'un essai à l'autre.
pub fn isolated(stars: Vec<Star>, img: &Image) -> Vec<(usize, usize)> {
    let p: Vec<(usize, usize)> = stars
        .iter()
        .map(|s| (s.x.round() as usize, s.y.round() as usize))
        .collect();
    p.iter()
        .filter(|(x, y)| {
            *x > 30
                && *y > 30
                && x + 30 < img.width()
                && y + 30 < img.height()
                && p.iter()
                    .filter(|(a, b)| a.abs_diff(*x).max(b.abs_diff(*y)) < 24)
                    .count()
                    == 1
        })
        .take(600)
        .copied()
        .collect()
}

/// Flux et largeur de chaque étoile, puis grain dans l'anneau de 10 à 24 pixels.
pub fn stars(l: &[f32], w: usize, at: &[(usize, usize)]) -> Vec<[f32; 3]> {
    at.par_iter()
        .map(|&(x, y)| {
            let ring = |lo: usize, hi: usize| {
                let mut v = Vec::new();
                for yy in y - hi..=y + hi {
                    for xx in x - hi..=x + hi {
                        let r2 = xx.abs_diff(x).pow(2) + yy.abs_diff(y).pow(2);
                        if r2 >= lo * lo && r2 <= hi * hi {
                            v.push((r2 as f32, l[yy * w + xx]));
                        }
                    }
                }
                v
            };
            let sky = median_in_place(&mut ring(10, 16).iter().map(|v| v.1).collect::<Vec<_>>());
            let core = ring(0, 7);
            let flux: f32 = core.iter().map(|v| v.1 - sky).sum();
            let moment: f32 = core.iter().map(|v| v.0 * (v.1 - sky)).sum();
            [
                flux,
                (moment / flux).max(0.0).sqrt(),
                grain(l, w, x - 24, y - 24, 48, Some((x, y))),
            ]
        })
        .collect()
}

/// Bruit entre pixels voisins. Autour d'une étoile, le cœur est exclu.
fn grain(l: &[f32], w: usize, x0: usize, y0: usize, size: usize, star: Option<(usize, usize)>) -> f32 {
    let mut d = Vec::new();
    for y in y0..y0 + size {
        for x in x0..x0 + size {
            if star.is_some_and(|(a, b)| a.abs_diff(x).pow(2) + b.abs_diff(y).pow(2) < 100) {
                continue;
            }
            let i = y * w + x;
            d.push((l[i] - l[i + 1]).abs());
        }
    }
    median_in_place(&mut d) / (0.6745 * std::f32::consts::SQRT_2)
}

pub fn median_of(v: impl Iterator<Item = f32>) -> f32 {
    let mut v: Vec<f32> = v.filter(|v| v.is_finite()).collect();
    median_in_place(&mut v)
}

/// Faux détails sombres, de profondeur proportionnelle au bruit de leur zone.
pub struct Details {
    pub depth: Vec<f32>,
    pub kinds: Vec<(&'static str, Vec<usize>)>,
}

impl Details {
    pub fn draw(w: usize, h: usize, noise: &crate::limit::Noise, sigmas: f32) -> Self {
        let mut depth = vec![0.0f32; w * h];
        let names = ["trait fin", "trait courbe", "petit nuage", "nuage"];
        let mut kinds: Vec<(&'static str, Vec<usize>)> = names.iter().map(|n| (*n, Vec::new())).collect();
        let (nx, ny) = ((w - 120) / 140, (h - 120) / 140);
        for i in 0..nx * ny {
            let (cx, cy, k) = (i % nx * 140 + 120, i / nx * 140 + 120, i % 4);
            let (s, c) = (i as f32 * 2.399).sin_cos();
            let amp = sigmas * noise.at(cx, cy);
            for y in cy - 32..cy + 32 {
                for x in cx - 32..cx + 32 {
                    let (dx, dy) = (x as f32 - cx as f32, y as f32 - cy as f32);
                    let (u, v) = (c * dx + s * dy, c * dy - s * dx);
                    let (p, core) = match k {
                        0 => (
                            (-0.5 * (v / 1.2).powi(2)).exp() * f32::from(u.abs() < 20.0),
                            v.abs() < 0.7 && u.abs() < 18.0,
                        ),
                        1 => {
                            let r = (dx * dx + dy * dy).sqrt() - 16.0;
                            (
                                (-0.5 * (r / 1.2).powi(2)).exp() * f32::from(u > 0.0),
                                r.abs() < 0.7 && u > 2.0,
                            )
                        }
                        _ => {
                            let (r2, s) = (dx * dx + dy * dy, if k == 2 { 2.5 } else { 5.0f32 });
                            ((-0.5 * r2 / (s * s)).exp(), r2 < s * s / 3.0)
                        }
                    };
                    let j = y * w + x;
                    depth[j] = amp * p;
                    if core {
                        kinds[k].1.push(j);
                    }
                }
            }
        }
        Self { depth, kinds }
    }

    pub fn carve(&self, img: &Image) -> Image {
        let mut out = img.clone();
        for c in 0..img.channels() {
            out.plane_mut(c).iter_mut().zip(&self.depth).for_each(|(v, d)| *v -= d);
        }
        out
    }

    /// Part de la profondeur encore visible.
    pub fn kept(&self, plain: &[f32], carved: &[f32]) -> Value {
        let map = self.kinds.iter().map(|(name, at)| {
            let (got, put) = at.iter().fold((0.0f64, 0.0f64), |(g, p), &i| {
                (g + (plain[i] - carved[i]) as f64, p + self.depth[i] as f64)
            });
            (name.to_string(), json!((got / put * 1000.0).round() / 1000.0))
        });
        Value::Object(map.collect())
    }
}
