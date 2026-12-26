//! Filtres d'images sur les cartes réduites et les petits extraits.
//!
//! Les conventions (bords réfléchis, rayon des gaussiennes, taille des fenêtres paires)
//! suivent celles du moteur Python de référence, pour comparer les deux résultats.
use rayon::prelude::*;
use rustfft::{FftPlanner, num_complex::Complex};

#[derive(Clone)]
pub struct Map {
    pub w: usize,
    pub h: usize,
    pub v: Vec<f64>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Edge {
    Reflect,
    Zero,
}

/// Bord réfléchi, le dernier pixel étant répété : d c b a | a b c d | d c b a.
fn reflect(i: isize, n: usize) -> usize {
    let period = 2 * n as isize;
    let m = i.rem_euclid(period);
    (if m < n as isize { m } else { period - 1 - m }) as usize
}

pub fn single(v: f64) -> f64 {
    f64::from(v as f32)
}

impl Map {
    pub fn new(w: usize, h: usize, v: Vec<f64>) -> Self {
        assert_eq!(v.len(), w * h);
        Self { w, h, v }
    }

    pub fn at(&self, x: usize, y: usize) -> f64 {
        self.v[y * self.w + x]
    }

    pub fn map(&self, f: impl Fn(f64) -> f64 + Sync) -> Self {
        Self::new(self.w, self.h, self.v.par_iter().map(|&v| f(v)).collect())
    }

    pub fn zip(&self, other: &Self, f: impl Fn(f64, f64) -> f64 + Sync) -> Self {
        let v = self.v.par_iter().zip(&other.v).map(|(&a, &b)| f(a, b)).collect();
        Self::new(self.w, self.h, v)
    }

    pub fn crop(&self, x0: usize, y0: usize, x1: usize, y1: usize) -> Self {
        let v = (y0..y1).flat_map(|y| self.v[y * self.w + x0..y * self.w + x1].iter().copied());
        Self::new(x1 - x0, y1 - y0, v.collect())
    }

    fn transposed(&self) -> Self {
        let mut v = vec![0.0; self.v.len()];
        v.par_chunks_mut(self.h).enumerate().for_each(|(x, col)| {
            for (y, out) in col.iter_mut().enumerate() {
                *out = self.v[y * self.w + x];
            }
        });
        Self::new(self.h, self.w, v)
    }

    /// Applique un filtre 1D à chaque ligne, puis à chaque colonne.
    fn separable(&self, line: impl Fn(&[f64], &mut [f64], usize) + Sync) -> Self {
        let pass = |map: &Self, axis: usize| {
            let mut v = vec![0.0; map.v.len()];
            v.par_chunks_mut(map.w)
                .zip(map.v.par_chunks(map.w))
                .for_each(|(out, row)| line(row, out, axis));
            Self::new(map.w, map.h, v)
        };
        // Les colonnes d'abord, comme dans la référence.
        pass(&pass(&self.transposed(), 0).transposed(), 1)
    }

    /// Lissage gaussien. `order` vaut (0, 0), ou 1 sur l'axe (y, x) à dériver.
    /// `round` garde les résultats intermédiaires en simple précision.
    pub fn gaussian(&self, sigma: f64, order: (u8, u8), edge: Edge, round: bool) -> Self {
        let kernels = [kernel(sigma, order.0), kernel(sigma, order.1)];
        self.separable(|row, out, axis| {
            correlate(row, out, &kernels[axis], edge);
            if round {
                out.iter_mut().for_each(|v| *v = single(*v));
            }
        })
    }

    /// Moyenne glissante sur un carré.
    pub fn uniform(&self, size: usize) -> Self {
        self.separable(|row, out, _| {
            let start = -((size / 2) as isize);
            let value = |i: isize| row[reflect(i, row.len())];
            let mut sum: f64 = (0..size as isize).map(|k| value(start + k)).sum();
            for (i, v) in out.iter_mut().enumerate() {
                *v = single(sum / size as f64);
                let left = i as isize + start;
                sum += value(left + size as isize) - value(left);
            }
        })
    }

    /// Maximum glissant sur un carré.
    pub fn maximum(&self, size: usize) -> Self {
        self.separable(|row, out, _| {
            let half = (size / 2) as isize;
            let after = size as isize - half - 1;
            // File décroissante des maximums encore dans la fenêtre.
            let mut queue = std::collections::VecDeque::<(isize, f64)>::new();
            let n = row.len() as isize;
            for i in -half..n + after {
                let v = row[reflect(i, row.len())];
                while queue.back().is_some_and(|&(_, last)| last <= v) {
                    queue.pop_back();
                }
                queue.push_back((i, v));
                let x = i - after;
                if x >= 0 {
                    while queue[0].0 < x - half {
                        queue.pop_front();
                    }
                    out[x as usize] = queue[0].1;
                }
            }
        })
    }

    /// Valeur de rang donné dans un carré impair. Les NaN sont ignorés.
    pub fn rank(&self, size: usize, rank: usize) -> Self {
        let half = (size / 2) as isize;
        let mut v = vec![0.0; self.v.len()];
        v.par_chunks_mut(self.w).enumerate().for_each(|(y, out)| {
            let rows: Vec<&[f64]> = (-half..=half)
                .map(|dy| {
                    let j = reflect(y as isize + dy, self.h);
                    &self.v[j * self.w..(j + 1) * self.w]
                })
                .collect();
            let mut cells = Vec::with_capacity(size * size);
            for (x, o) in out.iter_mut().enumerate() {
                cells.clear();
                for row in &rows {
                    for dx in -half..=half {
                        cells.push(row[reflect(x as isize + dx, self.w)]);
                    }
                }
                *o = *cells.select_nth_unstable_by(rank, |a, b| a.total_cmp(b)).1;
            }
        });
        Self::new(self.w, self.h, v)
    }

    /// Interpolation bilinéaire. Hors de l'image, `outside`, ou le bord le plus proche.
    pub fn sample(&self, x: f64, y: f64, outside: Option<f64>) -> f64 {
        let (mx, my) = ((self.w - 1) as f64, (self.h - 1) as f64);
        if let Some(value) = outside
            && !(x >= 0.0 && x <= mx && y >= 0.0 && y <= my)
        {
            return value;
        }
        let (x, y) = (x.clamp(0.0, mx), y.clamp(0.0, my));
        let (i, j) = (x as usize, y as usize);
        let (fx, fy) = (x - i as f64, y - j as f64);
        // Un voisin de poids nul ne doit pas propager son NaN hors de l'image.
        let (i1, j1) = ((i + 1).min(self.w - 1), (j + 1).min(self.h - 1));
        (self.at(i, j) * (1.0 - fx) + self.at(i1, j) * fx) * (1.0 - fy)
            + (self.at(i, j1) * (1.0 - fx) + self.at(i1, j1) * fx) * fy
    }

    /// Distance au pixel nul le plus proche, l'extérieur de l'image comptant comme nul.
    pub fn distance(&self) -> Self {
        let (w, h) = (self.w + 2, self.h + 2);
        let far = ((w + h) * (w + h)) as f64;
        // Distance au carré à l'intérieur de chaque colonne, puis enveloppe des paraboles.
        let columns: Vec<Vec<f64>> = (0..w)
            .into_par_iter()
            .map(|x| {
                let zero = |y: usize| x == 0 || y == 0 || x == w - 1 || y == h - 1 || self.at(x - 1, y - 1) == 0.0;
                let mut col = vec![far; h];
                let mut last = None;
                for (y, value) in col.iter_mut().enumerate() {
                    if zero(y) {
                        last = Some(y);
                    }
                    if let Some(l) = last {
                        *value = ((y - l) * (y - l)) as f64;
                    }
                }
                last = None;
                for (y, value) in col.iter_mut().enumerate().rev() {
                    if zero(y) {
                        last = Some(y);
                    }
                    if let Some(l) = last {
                        *value = value.min(((l - y) * (l - y)) as f64);
                    }
                }
                col
            })
            .collect();
        let mut v = vec![0.0; self.v.len()];
        v.par_chunks_mut(self.w).enumerate().for_each(|(j, out)| {
            let f = |x: usize| columns[x][j + 1];
            let (mut hull, mut from) = (vec![0usize], vec![f64::NEG_INFINITY]);
            for q in 1..w {
                loop {
                    let p = *hull.last().unwrap();
                    let s = ((f(q) + (q * q) as f64) - (f(p) + (p * p) as f64)) / (2 * (q - p)) as f64;
                    if s <= *from.last().unwrap() {
                        hull.pop();
                        from.pop();
                    } else {
                        hull.push(q);
                        from.push(s);
                        break;
                    }
                }
            }
            let mut k = 0;
            for (i, o) in out.iter_mut().enumerate() {
                let x = i + 1;
                while k + 1 < hull.len() && from[k + 1] < x as f64 {
                    k += 1;
                }
                let d = x as f64 - hull[k] as f64;
                *o = (d * d + f(hull[k])).sqrt();
            }
        });
        Self::new(self.w, self.h, v)
    }
}

/// Noyau gaussien tronqué à quatre écarts-types, ou sa dérivée première.
fn kernel(sigma: f64, order: u8) -> Vec<f64> {
    let radius = (4.0 * sigma + 0.5) as isize;
    let phi: Vec<f64> = (-radius..=radius)
        .map(|k| (-0.5 / (sigma * sigma) * (k * k) as f64).exp())
        .collect();
    let sum: f64 = phi.iter().sum();
    (-radius..=radius)
        .zip(phi)
        .map(|(k, p)| {
            if order == 0 {
                p / sum
            } else {
                k as f64 / (sigma * sigma) * p / sum
            }
        })
        .collect()
}

fn correlate(row: &[f64], out: &mut [f64], kernel: &[f64], edge: Edge) {
    let radius = kernel.len() / 2;
    let n = row.len();
    // Copier la ligne avec ses bords évite un test par pixel.
    let line: Vec<f64> = (-(radius as isize)..(n + radius) as isize)
        .map(|i| match edge {
            Edge::Zero if i < 0 || i >= n as isize => 0.0,
            _ => row[reflect(i, n)],
        })
        .collect();
    for (i, o) in out.iter_mut().enumerate() {
        *o = kernel.iter().zip(&line[i..]).map(|(k, v)| k * v).sum();
    }
}

pub fn gaussian_line(values: &[f64], sigma: f64) -> Vec<f64> {
    let mut out = vec![0.0; values.len()];
    correlate(values, &mut out, &kernel(sigma, 0), Edge::Reflect);
    out
}

/// Convolutions par un même groupe de noyaux carrés impairs, bords à zéro.
/// La transformée de la carte n'est calculée qu'une fois.
pub struct Convolver {
    w: usize,
    h: usize,
    fw: usize,
    fh: usize,
    spectrum: Vec<Complex<f64>>,
}

fn fast_size(n: usize) -> usize {
    (n..)
        .find(|&m| {
            let mut r = m;
            for p in [2, 3, 5] {
                while r % p == 0 {
                    r /= p;
                }
            }
            r == 1
        })
        .unwrap()
}

fn fft2(data: &mut Vec<Complex<f64>>, w: usize, h: usize, inverse: bool) {
    let mut planner = FftPlanner::new();
    for (a, b) in [(w, h), (h, w)] {
        let fft = if inverse {
            planner.plan_fft_inverse(a)
        } else {
            planner.plan_fft_forward(a)
        };
        data.par_chunks_mut(a).for_each(|line| fft.process(line));
        let mut turned = vec![Complex::default(); data.len()];
        turned.par_chunks_mut(b).enumerate().for_each(|(x, col)| {
            for (y, out) in col.iter_mut().enumerate() {
                *out = data[y * a + x];
            }
        });
        *data = turned;
    }
}

impl Convolver {
    pub fn new(map: &Map, largest: usize) -> Self {
        let (fw, fh) = (fast_size(map.w + largest - 1), fast_size(map.h + largest - 1));
        let mut spectrum = vec![Complex::default(); fw * fh];
        for y in 0..map.h {
            for x in 0..map.w {
                spectrum[y * fw + x].re = map.at(x, y);
            }
        }
        fft2(&mut spectrum, fw, fh, false);
        Self {
            w: map.w,
            h: map.h,
            fw,
            fh,
            spectrum,
        }
    }

    pub fn convolve(&self, kernel: &Map) -> Map {
        let half = kernel.w / 2;
        let mut data = vec![Complex::default(); self.fw * self.fh];
        for y in 0..kernel.h {
            for x in 0..kernel.w {
                data[y * self.fw + x].re = kernel.at(x, y);
            }
        }
        fft2(&mut data, self.fw, self.fh, false);
        data.par_iter_mut().zip(&self.spectrum).for_each(|(a, b)| *a *= b);
        fft2(&mut data, self.fw, self.fh, true);
        let scale = 1.0 / data.len() as f64;
        let v = (0..self.h)
            .flat_map(|y| (0..self.w).map(move |x| (x, y)))
            .map(|(x, y)| data[(y + half) * self.fw + x + half].re * scale)
            .collect();
        Map::new(self.w, self.h, v)
    }
}

/// Sommes sur des disques centrés sur chaque pixel, à partir de sommes cumulées par ligne.
pub struct Disks {
    w: usize,
    h: usize,
    prefix: Vec<f64>,
}

impl Disks {
    pub fn new(map: &Map) -> Self {
        let stride = map.w + 1;
        let mut prefix = vec![0.0; stride * map.h];
        prefix
            .par_chunks_mut(stride)
            .zip(map.v.par_chunks(map.w))
            .for_each(|(out, row)| {
                for (x, v) in row.iter().enumerate() {
                    out[x + 1] = out[x] + v;
                }
            });
        Self {
            w: map.w,
            h: map.h,
            prefix,
        }
    }

    /// `inside(d)` décide si un décalage à la distance `d` appartient au disque.
    /// Renvoie la somme en chaque pixel et le nombre de pixels du disque.
    pub fn sum(&self, reach: usize, inside: impl Fn(f64) -> bool) -> (Map, usize) {
        let spans: Vec<(isize, isize)> = (-(reach as isize)..=reach as isize)
            .filter_map(|dy| {
                let half = (0..=reach as isize)
                    .rev()
                    .find(|&x| inside((x as f64).hypot(dy as f64)))?;
                Some((dy, half))
            })
            .collect();
        let count = spans.iter().map(|&(_, half)| 2 * half as usize + 1).sum();
        let stride = self.w + 1;
        let mut v = vec![0.0; self.w * self.h];
        v.par_chunks_mut(self.w).enumerate().for_each(|(y, out)| {
            for &(dy, half) in &spans {
                let j = y as isize + dy;
                if j < 0 || j >= self.h as isize {
                    continue;
                }
                let row = &self.prefix[j as usize * stride..][..stride];
                for (x, o) in out.iter_mut().enumerate() {
                    let left = (x as isize - half).max(0) as usize;
                    let right = (x + half as usize + 1).min(self.w);
                    *o += row[right] - row[left];
                }
            }
        });
        (Map::new(self.w, self.h, v), count)
    }
}

/// Médiane, avec la moyenne des deux valeurs centrales. NaN si une valeur est NaN.
pub fn median(values: &mut [f64]) -> f64 {
    let n = values.len();
    if n == 0 || values.iter().any(|v| v.is_nan()) {
        return f64::NAN;
    }
    let (low, &mut mid, _) = values.select_nth_unstable_by(n / 2, |a, b| a.total_cmp(b));
    if n % 2 == 1 {
        mid
    } else {
        0.5 * (mid + low.iter().copied().fold(f64::NEG_INFINITY, f64::max))
    }
}

pub fn median_of(values: impl IntoIterator<Item = f64>) -> f64 {
    median(&mut values.into_iter().collect::<Vec<_>>())
}

/// Médiane des seules valeurs mesurées.
pub fn known_median(values: impl IntoIterator<Item = f64>) -> f64 {
    median_of(values.into_iter().filter(|v| !v.is_nan()))
}

/// Centile avec interpolation linéaire entre deux rangs.
pub fn percentile(values: impl IntoIterator<Item = f64>, p: f64) -> f64 {
    let mut v: Vec<f64> = values.into_iter().collect();
    v.sort_unstable_by(f64::total_cmp);
    let pos = p / 100.0 * (v.len() - 1) as f64;
    let i = pos as usize;
    v[i] + (v[(i + 1).min(v.len() - 1)] - v[i]) * pos.fract()
}

pub fn mean(values: impl IntoIterator<Item = f64>) -> f64 {
    let (sum, n) = values.into_iter().fold((0.0, 0usize), |(s, n), v| (s + v, n + 1));
    sum / n as f64
}

/// 1, -1 ou 0, contrairement à `f64::signum`.
pub fn sign(v: f64) -> f64 {
    if v > 0.0 {
        1.0
    } else if v < 0.0 {
        -1.0
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ramp() -> Map {
        Map::new(9, 7, (0..63).map(|i| f64::from((i * 37) % 61)).collect())
    }

    #[test]
    fn windows_follow_the_reference_alignment() {
        let map = ramp();
        for size in [3, 4, 5] {
            let max = map.maximum(size);
            let mean = map.uniform(size);
            for y in 0..7 {
                for x in 0..9 {
                    let near = |v: usize, n| {
                        let start = v as isize - (size / 2) as isize;
                        (start..start + size as isize).map(move |i| reflect(i, n))
                    };
                    let cells: Vec<f64> = near(y, 7)
                        .flat_map(|j| near(x, 9).map(move |i| (i, j)))
                        .map(|(i, j)| map.at(i, j))
                        .collect();
                    assert_eq!(max.at(x, y), cells.iter().copied().fold(0.0, f64::max));
                    assert!((mean.at(x, y) - cells.iter().sum::<f64>() / cells.len() as f64).abs() < 1e-4);
                }
            }
        }
    }

    #[test]
    fn disks_and_transforms_agree() {
        let map = ramp();
        let (sum, count) = Disks::new(&map).sum(2, |d| d < 2.0);
        assert_eq!(count, 9);
        let disk = Map::new(
            5,
            5,
            (0..25)
                .map(|i| f64::from(u8::from(((i % 5) as f64 - 2.0).hypot((i / 5) as f64 - 2.0) < 2.0)))
                .collect(),
        );
        let other = Convolver::new(&map, 5).convolve(&disk);
        assert!(sum.v.iter().zip(&other.v).all(|(a, b)| (a - b).abs() < 1e-9));
    }

    #[test]
    fn distance_counts_the_outside_as_unusable() {
        let mut map = Map::new(40, 30, vec![1.0; 1200]);
        map.v[12 * 40 + 20] = 0.0;
        let d = map.distance();
        assert_eq!(d.at(0, 0), 1.0);
        assert_eq!(d.at(20, 12), 0.0);
        assert_eq!(d.at(23, 16), 5.0);
        assert_eq!(d.at(39, 12), 1.0);
    }

    #[test]
    fn a_missing_neighbour_never_leaks_from_outside() {
        let map = Map::new(3, 1, vec![f64::NAN, 2.0, 4.0]);
        assert_eq!(map.sample(2.0, 0.0, Some(f64::NAN)), 4.0);
        assert_eq!(map.sample(1.5, 0.0, None), 3.0);
        assert!(map.sample(2.1, 0.0, Some(f64::NAN)).is_nan());
        assert_eq!(map.sample(9.0, 0.0, None), 4.0);
    }
}
