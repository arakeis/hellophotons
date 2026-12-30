//! Carte de la lumière perdue : un petit réseau en U dessine l'ombre des poussières.
//!
//! Il lit le champ entier en blocs de six pixels, dans deux vues : l'image grise, et un
//! mélange des couleurs qui efface la nébuleuse. Une poussière retire la même part de
//! lumière à toutes les couleurs, une nébuleuse non. Entraîné et comparé à Python dans
//! `tools/dust-bench`.
use crate::detect::{full, reduced};
use crate::grid::{Edge, Map, known_median, median, median_of, percentile};
use crate::source::{Maps, STEP, Source};
use crate::zone::{Refusal, Sign, Zone};
use rayon::prelude::*;
use std::f64::consts::PI;

/// Largeur des cinq étages du réseau.
const WIDTHS: [usize; 5] = [12, 20, 32, 48, 64];
/// Perte à partir de laquelle l'échelle du réseau se comprime.
const UNIT: f32 = 0.0015;
/// Une tache s'étend tant que la certitude dépasse GROW. Elle compte au moins SMALL blocs,
/// dont CORE au-delà de SURE.
const GROW: f32 = 0.5;
const SURE: f32 = 0.95;
const SMALL: usize = 12;
const CORE: usize = 4;
/// Au-delà du rayon de la tache, en blocs : correction entière, puis en fondu jusqu'à rien.
const WIDEN: (f64, f64) = (3.0, 6.0);
/// Côté minimal du champ, en blocs, pour que le réseau ait du ciel à comparer.
const FIELD: usize = 30;

/// Cartes du réseau, dans le cadre où l'image existe.
pub struct Lost {
    left: usize,
    top: usize,
    /// Vues données au réseau, gardées pour comparer le portage à Python.
    views: [Map; 2],
    /// Logarithme de la lumière perdue, négatif sous une ombre.
    light: Map,
    dark: Map,
    bright: Map,
    /// 0 sur un bloc sans mesure.
    known: Map,
}

/// Empilement de cartes de même taille.
struct Layers {
    w: usize,
    h: usize,
    v: Vec<f32>,
}

struct Convolution {
    inputs: usize,
    kernel: Vec<f32>,
    bias: Vec<f32>,
}

pub struct Network {
    down: Vec<[Convolution; 2]>,
    up: Vec<[Convolution; 2]>,
    last: Convolution,
}

impl Convolution {
    /// Noyaux de 3 × 3, bords prolongés, valeurs négatives coupées.
    fn run(&self, x: &Layers) -> Layers {
        let (w, h) = (x.w, x.h);
        let stride = w + 2;
        // Copier chaque ligne avec ses bords évite un test par bloc.
        let mut wide = vec![0.0; self.inputs * h * stride];
        wide.par_chunks_mut(stride)
            .zip(x.v.par_chunks(w))
            .for_each(|(out, row)| {
                out[0] = row[0];
                out[1..=w].copy_from_slice(row);
                out[w + 1] = row[w - 1];
            });
        let mut v = vec![0.0; self.bias.len() * h * w];
        v.par_chunks_mut(w).enumerate().for_each(|(n, out)| {
            let (filter, y) = (n / h, n % h);
            out.fill(self.bias[filter]);
            let kernels = &self.kernel[filter * self.inputs * 9..][..self.inputs * 9];
            for (channel, kernel) in kernels.as_chunks::<9>().0.iter().enumerate() {
                for (dy, k) in kernel.as_chunks::<3>().0.iter().enumerate() {
                    let row = (y + dy).saturating_sub(1).min(h - 1);
                    let line = &wide[(channel * h + row) * stride..][..stride];
                    for (o, near) in out.iter_mut().zip(line.windows(3)) {
                        *o += k[0] * near[0] + k[1] * near[1] + k[2] * near[2];
                    }
                }
            }
            out.iter_mut().for_each(|v| *v = v.max(0.0));
        });
        Layers { w, h, v }
    }
}

impl Layers {
    /// Moyenne de quatre blocs voisins.
    fn halved(&self) -> Self {
        let (w, h) = (self.w / 2, self.h / 2);
        let mut v = vec![0.0; self.v.len() / (self.w * self.h) * w * h];
        v.par_chunks_mut(w).enumerate().for_each(|(n, out)| {
            let start = (n / h * self.h + n % h * 2) * self.w;
            let (a, b) = (&self.v[start..][..self.w], &self.v[start + self.w..][..self.w]);
            for (x, o) in out.iter_mut().enumerate() {
                *o = 0.25 * (a[2 * x] + a[2 * x + 1] + b[2 * x] + b[2 * x + 1]);
            }
        });
        Self { w, h, v }
    }

    /// Agrandir à la taille de `finer` et placer le résultat après ses cartes.
    fn joined(&self, finer: &Self) -> Self {
        let (w, h) = (finer.w, finer.h);
        let place = |n: usize, small: usize, large: usize| {
            let at = ((n as f32 + 0.5) * (small as f32 / large as f32) - 0.5).clamp(0.0, (small - 1) as f32);
            let i = at as usize;
            (i, (i + 1).min(small - 1), at - i as f32)
        };
        let columns: Vec<_> = (0..w).map(|x| place(x, self.w, w)).collect();
        let mut wide = vec![0.0; self.v.len() / (self.w * self.h) * w * h];
        wide.par_chunks_mut(w).enumerate().for_each(|(n, out)| {
            let (j, below, fy) = place(n % h, self.h, h);
            let line = |row: usize| &self.v[(n / h * self.h + row) * self.w..][..self.w];
            let (a, b) = (line(j), line(below));
            for (o, &(i, right, fx)) in out.iter_mut().zip(&columns) {
                let across = |row: &[f32]| row[i] * (1.0 - fx) + row[right] * fx;
                *o = across(a) * (1.0 - fy) + across(b) * fy;
            }
        });
        let mut v = finer.v.clone();
        v.extend(wide);
        Self { w, h, v }
    }
}

impl Network {
    /// Poids f32 petit-boutistes écrits par `tools/dust-bench/export.py`.
    pub fn load() -> Self {
        let mut rest = include_bytes!("../data/lost-v5.bin").as_chunks::<4>().0.iter();
        let mut take = |n: usize| -> Vec<f32> { rest.by_ref().take(n).map(|b| f32::from_le_bytes(*b)).collect() };
        let mut pair = |inputs: usize, outputs: usize| {
            [inputs, outputs].map(|i| Convolution {
                inputs: i,
                kernel: take(outputs * i * 9),
                bias: take(outputs),
            })
        };
        let down = (0..5)
            .map(|i| pair(if i == 0 { 2 } else { WIDTHS[i - 1] }, WIDTHS[i]))
            .collect();
        let up = (0..4).map(|i| pair(WIDTHS[i] + WIDTHS[i + 1], WIDTHS[i])).collect();
        let last = Convolution {
            inputs: WIDTHS[0],
            kernel: take(3 * WIDTHS[0]),
            bias: take(3),
        };
        assert!(last.bias.len() == 3 && rest.len() == 0);
        Self { down, up, last }
    }

    /// Lumière perdue, certitude d'une ombre et certitude d'un halo.
    fn run(&self, views: &[Map; 2]) -> [Map; 3] {
        let (w, h) = (views[0].w, views[0].h);
        let squash = |v: &f64| (*v as f32 / UNIT).asinh();
        let mut x = Layers {
            w,
            h,
            v: views.iter().flat_map(|view| view.v.iter().map(squash)).collect(),
        };
        let mut kept: Vec<Layers> = vec![];
        for [a, b] in &self.down {
            if let Some(finer) = kept.last() {
                x = finer.halved();
            }
            kept.push(b.run(&a.run(&x)));
        }
        x = kept.pop().expect("cinq étages");
        for ([a, b], finer) in self.up.iter().zip(&kept).rev() {
            x = b.run(&a.run(&x.joined(finer)));
        }
        let sigmoid = |v: f32| 1.0 / (1.0 + (-v).exp());
        std::array::from_fn(|output| {
            let weights = &self.last.kernel[output * self.last.inputs..][..self.last.inputs];
            let value = |i: usize| {
                let layers = x.v[i..].iter().step_by(w * h);
                let sum: f32 = self.last.bias[output] + layers.zip(weights).map(|(v, k)| v * k).sum::<f32>();
                f64::from(if output == 0 {
                    sum.clamp(-7.0, 7.0).sinh() * UNIT
                } else {
                    sigmoid(sum)
                })
            };
            Map::new(w, h, (0..w * h).into_par_iter().map(value).collect())
        })
    }
}

/// Niveau de chaque bloc : médiane de ses pixels, sans mesure si l'un d'eux manque.
fn blocks(source: &Source, channel: usize) -> Map {
    let (w, h) = (source.width / STEP, source.height / STEP);
    let area = [0, 0, source.width, source.height];
    let mut v = vec![0.0; w * h];
    v.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        let mut cells = [0.0; STEP * STEP];
        for (x, out) in row.iter_mut().enumerate() {
            for (n, cell) in cells.iter_mut().enumerate() {
                *cell = f64::from(source.value(channel, x * STEP + n % STEP, y * STEP + n / STEP, area));
            }
            *out = median(&mut cells);
        }
    });
    Map::new(w, h, v)
}

/// Première et dernière lignes où l'image existe presque partout.
fn span(shares: impl Iterator<Item = f64>) -> Option<(usize, usize)> {
    let full: Vec<usize> = shares.enumerate().filter(|(_, s)| *s > 0.98).map(|(i, _)| i).collect();
    Some((*full.first()?, full.last()? + 1))
}

/// Entourer une carte de `margin` blocs. `from` donne la place lue pour un indice hors du champ.
fn padded(map: &Map, margin: usize, from: impl Fn(isize, usize) -> usize) -> Map {
    let (w, h) = (map.w + 2 * margin, map.h + 2 * margin);
    let at = |i: usize, n: usize| from(i as isize - margin as isize, n);
    let v = (0..w * h).map(|i| map.at(at(i % w, map.w), at(i / w, map.h)));
    Map::new(w, h, v.collect())
}

/// Surface lisse du champ entier. Les poussières, minoritaires, pèsent peu.
fn vignette(z: &Map) -> Map {
    const DEGREE: usize = 6;
    const TERMS: usize = (DEGREE + 1) * (DEGREE + 2) / 2;
    let legendre = |i: usize, n: usize| {
        let x = -1.0 + 2.0 * i as f64 / (n - 1) as f64;
        let mut p = [1.0; DEGREE + 1];
        p[1] = x;
        for k in 1..DEGREE {
            p[k + 1] = ((2 * k + 1) as f64 * x * p[k] - k as f64 * p[k - 1]) / (k + 1) as f64;
        }
        p
    };
    let columns: Vec<_> = (0..z.w).map(|x| legendre(x, z.w)).collect();
    let rows: Vec<_> = (0..z.h).map(|y| legendre(y, z.h)).collect();
    let terms = |x: usize, y: usize| {
        let mut out = [0.0; TERMS];
        let pairs = (0..=DEGREE).flat_map(|i| (0..=DEGREE - i).map(move |j| (i, j)));
        for (o, (i, j)) in out.iter_mut().zip(pairs) {
            *o = rows[y][i] * columns[x][j];
        }
        out
    };
    let seen: Vec<([f64; TERMS], f64)> = (0..z.h)
        .step_by(4)
        .flat_map(|y| (0..z.w).step_by(4).map(move |x| (x, y)))
        .map(|(x, y)| (terms(x, y), z.at(x, y)))
        .collect();
    let value = |fit: &[f64; TERMS], t: &[f64; TERMS]| fit.iter().zip(t).map(|(a, b)| a * b).sum::<f64>();
    let mut weights = vec![1.0; seen.len()];
    let mut fit = [0.0; TERMS];
    for _ in 0..8 {
        let mut normal = [[0.0; TERMS + 1]; TERMS];
        for ((t, v), weight) in seen.iter().zip(&weights) {
            for (i, row) in normal.iter_mut().enumerate() {
                let scaled = weight * t[i];
                row.iter_mut().zip(t).skip(i).for_each(|(o, b)| *o += scaled * b);
                row[TERMS] += scaled * v;
            }
        }
        fit = solve(normal);
        let gaps: Vec<f64> = seen.iter().map(|(t, v)| v - value(&fit, t)).collect();
        let scale = 2.0 * 1.4826 * median_of(gaps.iter().map(|g| g.abs())) + 1e-9;
        for (weight, gap) in weights.iter_mut().zip(&gaps) {
            *weight = 1.0 / (1.0 + (gap / scale).powi(2));
        }
    }
    let v = (0..z.w * z.h)
        .into_par_iter()
        .map(|i| value(&fit, &terms(i % z.w, i / z.w)));
    Map::new(z.w, z.h, v.collect())
}

/// Système symétrique donné par son triangle supérieur, second membre en dernière colonne.
fn solve<const N: usize, const M: usize>(mut a: [[f64; M]; N]) -> [f64; N] {
    for i in 0..N {
        let pivot = a[i];
        for (j, row) in a.iter_mut().enumerate().skip(i + 1) {
            let factor = pivot[j] / pivot[i];
            row.iter_mut().zip(&pivot).skip(j).for_each(|(v, p)| *v -= factor * p);
        }
    }
    let mut out = [0.0; N];
    for i in (0..N).rev() {
        let known: f64 = (i + 1..N).map(|j| a[i][j] * out[j]).sum();
        out[i] = (a[i][M - 1] - known) / a[i][i];
    }
    out
}

/// Retirer le vignetage, puis ce qui reste de plus large que la plus grande poussière.
fn flatten(z: &Map) -> Map {
    const COARSE: usize = 4;
    const REACH: usize = 15;
    let z = z.zip(&vignette(z), |a, b| a - b);
    let calm = z.rank(5, 12);
    let (w, h) = (z.w.div_ceil(COARSE), z.h.div_ceil(COARSE));
    let small = Map::new(
        w,
        h,
        (0..w * h).map(|i| calm.at(i % w * COARSE, i / w * COARSE)).collect(),
    );
    // Réfléchir le champ sans répéter son dernier bloc.
    let mirror = |i: isize, n: usize| {
        let last = (n - 1) as isize;
        (last - (i.rem_euclid(2 * last) - last).abs()) as usize
    };
    let side = 2 * REACH + 1;
    let wide = padded(&small, 2 * REACH, mirror)
        .rank(side, side * side / 2)
        .gaussian(4.0, (0, 0), Edge::Reflect, false)
        .crop(2 * REACH, 2 * REACH, 2 * REACH + w, 2 * REACH + h);
    let level = |i: usize| {
        let at = |v: usize| v as f64 / COARSE as f64;
        z.v[i] - wide.sample(at(i % z.w), at(i / z.w), None)
    };
    Map::new(z.w, z.h, (0..z.v.len()).into_par_iter().map(level).collect())
}

/// Remplacer les étoiles, plus claires que leur voisinage, par ce voisinage.
fn without_stars(z: Map) -> Map {
    [5, 9].into_iter().fold(z, |z, size| {
        let half = size / 2;
        let nearest = |i: isize, n: usize| i.clamp(0, n as isize - 1) as usize;
        let near = padded(&z, half, nearest)
            .rank(size, size * size / 2)
            .crop(half, half, half + z.w, half + z.h);
        let gap = z.zip(&near, |a, b| a - b);
        let limit = 4.0 * 1.4826 * median_of(gap.v.iter().map(|v| v.abs()));
        let hot = |x: usize, y: usize| gap.at(x, y) > limit;
        let value = |i: usize| {
            let (x, y) = (i % z.w, i / z.w);
            let star = hot(x, y)
                || x > 0 && hot(x - 1, y)
                || y > 0 && hot(x, y - 1)
                || x + 1 < z.w && hot(x + 1, y)
                || y + 1 < z.h && hot(x, y + 1);
            if star { near.v[i] } else { z.v[i] }
        };
        Map::new(z.w, z.h, (0..z.v.len()).map(value).collect())
    })
}

/// Trois poids de somme 1 : l'ombre, commune aux couleurs, reste entière et le reste varie
/// le moins possible.
fn balance(z: &[Map; 3]) -> [f64; 3] {
    let limits = [0, 1, 2].map(|c| percentile(z[c].v.iter().map(|v| v.abs()), 97.0));
    let calm: Vec<[f64; 3]> = (0..z[0].v.len())
        .map(|i| [z[0].v[i], z[1].v[i], z[2].v[i]])
        .filter(|v| v.iter().zip(&limits).all(|(v, limit)| v.abs() < *limit))
        .collect();
    let n = calm.len() as f64;
    let middle: [f64; 3] = std::array::from_fn(|c| calm.iter().map(|v| v[c]).sum::<f64>() / n);
    let spread = |a: usize, b: usize| {
        let sum: f64 = calm.iter().map(|v| (v[a] - middle[a]) * (v[b] - middle[b])).sum();
        sum / (n - 1.0) + if a == b { 1e-10 } else { 0.0 }
    };
    let raw = solve(std::array::from_fn::<_, 3, _>(|a| {
        std::array::from_fn::<_, 4, _>(|b| if b == 3 { 1.0 } else { spread(a, b) })
    }));
    let sum: f64 = raw.iter().sum();
    raw.map(|v| v / sum)
}

/// Mélange qui efface la nébuleuse, réglé à part pour le grain, les petites et les grandes
/// structures. Un seul réglage effacerait les nuages en multipliant le grain.
fn mixed(z: [Map; 3]) -> Map {
    let mut out = Map::new(z[0].w, z[0].h, vec![0.0; z[0].v.len()]);
    let mut last = z;
    for width in [Some(1.5), Some(5.0), None] {
        let wide = last.each_ref().map(|map| match width {
            Some(width) => map.gaussian(width, (0, 0), Edge::Reflect, false),
            None => map.map(|_| 0.0),
        });
        let band: [Map; 3] = std::array::from_fn(|c| last[c].zip(&wide[c], |a, b| a - b));
        for (map, weight) in band.iter().zip(balance(&band)) {
            out = out.zip(map, |a, b| a + weight * b);
        }
        last = wide;
    }
    out
}

/// Tache d'un seul tenant, en blocs du cadre.
struct Spot {
    x: f64,
    y: f64,
    radius: f64,
    sure: f64,
    cells: Vec<usize>,
}

impl Lost {
    /// Lire l'image entière. Rien si le champ est trop petit ou presque vide.
    pub fn read(network: &Network, source: &Source) -> Option<Self> {
        let light: Vec<Map> = (0..source.planes()).map(|c| blocks(source, c)).collect();
        let (w, h) = (light[0].w, light[0].h);
        let good = |i: usize| light.iter().all(|c| c.v[i].is_finite() && c.v[i] > 0.0);
        let known = Map::new(w, h, (0..w * h).map(|i| f64::from(u8::from(good(i)))).collect());
        let (top, bottom) = span(known.v.chunks_exact(w).map(|row| row.iter().sum::<f64>() / w as f64))?;
        let (left, right) = span((0..w).map(|x| (0..h).map(|y| known.at(x, y)).sum::<f64>() / h as f64))?;
        if (right - left).min(bottom - top) < FIELD {
            return None;
        }
        let known = known.crop(left, top, right, bottom);
        let prepared: Vec<Map> = light
            .iter()
            .map(|c| {
                let log = c
                    .crop(left, top, right, bottom)
                    .zip(&known, |v, ok| if ok > 0.0 { v.ln() } else { f64::NAN });
                // Un trou isolé prend le niveau médian. Aucune tache n'y sera retenue.
                let middle = known_median(log.v.iter().copied());
                flatten(&without_stars(flatten(
                    &log.map(|v| if v.is_nan() { middle } else { v }),
                )))
            })
            .collect();
        let views = match <[Map; 3]>::try_from(prepared) {
            Ok(z) => {
                let sum = z[0].zip(&z[1], |a, b| a + b).zip(&z[2], |a, b| (a + b) / 3.0);
                [sum, mixed(z)]
            }
            // Sans couleur, la même vue sert deux fois.
            Err(mono) => [mono[0].clone(), mono[0].clone()],
        };
        let [light, dark, bright] = network.run(&views);
        Some(Self {
            left,
            top,
            views,
            light,
            dark,
            bright,
            known,
        })
    }

    /// Deux vues, perte, ombre et halo.
    fn maps(&self) -> [&Map; 5] {
        let [grey, mix] = &self.views;
        [grey, mix, &self.light, &self.dark, &self.bright]
    }

    fn spots(&self) -> Vec<Spot> {
        let (w, h) = (self.dark.w, self.dark.h);
        let above = |i: usize, limit: f32| self.dark.v[i] as f32 > limit;
        let mut free: Vec<bool> = (0..w * h).map(|i| above(i, GROW)).collect();
        let mut out = vec![];
        for start in 0..w * h {
            if !std::mem::take(&mut free[start]) {
                continue;
            }
            let mut cells = vec![start];
            let mut next = 0;
            while let Some(&i) = cells.get(next) {
                next += 1;
                let (x, y) = (i % w, i / w);
                let near = [
                    (x > 0).then(|| i - 1),
                    (x + 1 < w).then_some(i + 1),
                    (y > 0).then(|| i.wrapping_sub(w)),
                    (y + 1 < h).then_some(i + w),
                ];
                cells.extend(near.into_iter().flatten().filter(|&j| std::mem::take(&mut free[j])));
            }
            let core = cells.iter().filter(|&&i| above(i, SURE)).count();
            if cells.len() < SMALL || core < CORE || cells.iter().any(|&i| self.known.v[i] == 0.0) {
                continue;
            }
            let count = cells.len() as f64;
            let mean = |place: &dyn Fn(usize) -> usize| cells.iter().map(|&i| place(i) as f64).sum::<f64>() / count;
            out.push(Spot {
                x: mean(&|i| i % w),
                y: mean(&|i| i / w),
                radius: (count / PI).sqrt(),
                sure: cells.iter().map(|&i| self.dark.v[i]).fold(0.0, f64::max),
                cells,
            });
        }
        // Les plus visibles d'abord : profondeur et étendue réunies.
        let weight = |s: &Spot| s.cells.iter().map(|&i| self.light.v[i]).sum::<f64>();
        out.sort_by(|a, b| weight(a).total_cmp(&weight(b)));
        out
    }

    /// Ombres trouvées, prêtes à corriger, dans le repère de l'image.
    pub fn shadows(&self, source: &Source) -> Vec<Zone> {
        let spots = self.spots();
        let zones = spots.iter().filter_map(|spot| {
            let (x, y) = (full(spot.x + self.left as f64), full(spot.y + self.top as f64));
            let mut zone = self.zone(source, x, y, spot.radius * STEP as f64, false).ok()?;
            zone.score = spot.sure;
            Some(zone)
        });
        zones.collect()
    }

    /// Lire la perte autour d'un centre : moyenne et deux harmoniques par couronne.
    /// `exact` garde le rayon choisi par l'utilisateur.
    pub fn zone(&self, source: &Source, x: f64, y: f64, radius: f64, exact: bool) -> Result<Zone, Refusal> {
        let step = STEP as f64;
        let margins = [x, y, source.width as f64 - x, source.height as f64 - y];
        let margin = margins.into_iter().fold(f64::INFINITY, f64::min);
        // La trace enregistrée s'arrête à 1,95 rayon avec les harmoniques, à 1,45 sinon.
        let sized = |reach: f64| {
            if exact {
                radius
            } else {
                radius.max((radius + WIDEN.1 * step) / reach)
            }
        };
        let whole = 1.95 * sized(1.95) < margin;
        let mut size = sized(if whole { 1.95 } else { 1.45 });
        if !whole && !exact {
            // Près du bord, le moteur exige un demi-rayon d'image autour du centre.
            size = size.min(1.99 * margin);
        }
        let clipped = 1.45 * size >= margin;
        if !crate::zone::in_range(size, crate::zone::MANUAL_RADII) || clipped && 0.5 * size > margin {
            return Err(Refusal::TwoEdges);
        }
        let fade = |r: f64| ((radius + WIDEN.1 * step - r) / ((WIDEN.1 - WIDEN.0) * step)).clamp(0.0, 1.0);
        const TURN: usize = 72;
        let mut modes = [[0.0; 20]; 5];
        for i in 0..20 {
            let r = size * (i as f64 * 0.1 + 0.05);
            let ring: Vec<(f64, f64)> = (0..TURN)
                .map(|k| k as f64 * 2.0 * PI / TURN as f64)
                .map(|angle| {
                    let (s, c) = angle.sin_cos();
                    let (u, v) = (
                        reduced(x + r * c) - self.left as f64,
                        reduced(y + r * s) - self.top as f64,
                    );
                    (angle, self.light.sample(u, v, Some(f64::NAN)))
                })
                .filter(|(_, v)| v.is_finite())
                .collect();
            if ring.is_empty() {
                continue;
            }
            let share = -fade(r) / ring.len() as f64;
            for (angle, v) in &ring {
                let shapes = [1.0, angle.cos(), angle.sin(), (2.0 * angle).cos(), (2.0 * angle).sin()];
                for (mode, (row, shape)) in modes.iter_mut().zip(shapes).enumerate() {
                    row[i] += share * v * shape * if mode == 0 { 1.0 } else { 2.0 };
                }
            }
        }
        // Coupée par le bord, une ombre suit les règles d'un point posé à la main : elle peut
        // être plus profonde, et proche d'un seul bord.
        let limit = hp_dust::profile_limit(clipped);
        let profile: [f64; 15] = std::array::from_fn(|i| modes[0][i].clamp(0.0, limit));
        let (at, top) = profile
            .iter()
            .enumerate()
            .fold((0, 0.0), |best, (i, &v)| if v > best.1 { (i, v) } else { best });
        if top < 0.001 {
            return Err(Refusal::LowContrast);
        }
        // Creux central d'un anneau, pour les réglages fins.
        let hole = profile[..at].iter().rposition(|&v| v < 0.5 * top);
        Ok(Zone {
            id: 0,
            x,
            y,
            radius: size,
            sign: Sign::Dark,
            score: 0.0,
            log_profile: profile.map(|v| -v),
            axis_ratio: Some(1.0),
            angle: Some(0.0),
            inner_radius: hole.map(|i| size * (i as f64 * 0.1 + 0.1)),
            log_harmonics: whole.then_some(modes.map(|row| row.map(|v| v.clamp(-1.0, 1.0)))),
            halo_offset: None,
            seed_profile: None,
            seed_radius: None,
            guided: Some(crate::zone::LOST.into()),
            label: None,
            manual: clipped,
            edge_gain: false,
            clipped,
            proposal: None,
            controls: None,
        })
    }
}

/// Réunir les ombres du réseau et la recherche par anneaux. Un couple ombre et halo prime,
/// car il corrige les deux. Le reste demande l'œil de l'utilisateur : sur des images sans
/// flat, la plupart de ces anneaux sont des nébuleuses ou des reflets.
pub fn merge(shadows: Vec<Zone>, rings: Vec<Zone>) -> Vec<Zone> {
    let (pairs, others): (Vec<_>, Vec<_>) = rings.into_iter().partition(|z| z.halo_offset.is_some());
    // Des numéros nuls : `overlapping` ignore une zone de même numéro.
    let meets = |zone: &Zone, list: &[Zone]| {
        Zone {
            id: usize::MAX,
            ..zone.clone()
        }
        .overlapping(list)
        .is_some()
    };
    let mut out: Vec<Zone> = shadows.into_iter().filter(|z| !meets(z, &pairs)).collect();
    out.extend(pairs);
    let known = out.len();
    for mut zone in others {
        if !meets(&zone, &out[..known]) {
            zone.guided.get_or_insert(crate::zone::UNCONFIRMED.into());
            out.push(zone);
        }
    }
    for (i, zone) in out.iter_mut().enumerate() {
        zone.id = i + 1;
    }
    out
}

/// Vues et cartes du réseau pour une image, à comparer à celles de Python.
pub fn maps(source: &Source) -> Option<[Vec<f32>; 5]> {
    let lost = Lost::read(&Network::load(), source)?;
    Some(lost.maps().map(|map| map.v.iter().map(|&v| v as f32).collect()))
}

impl Maps {
    /// Cartes du réseau, calculées à la première demande.
    pub(crate) fn lost(&self, network: &Network, source: &Source) -> Option<&Lost> {
        self.lost.get_or_init(|| Lost::read(network, source)).as_ref()
    }
}
