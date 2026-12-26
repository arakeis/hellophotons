//! Moindres carrés non linéaires avec bornes, par région de confiance réfléchie.
//!
//! Méthode de Branch, Coleman et Li (SIAM J. Sci. Comput. 21, 1999). Les réglages et
//! l'ordre des essais suivent `scipy.optimize.least_squares` (SciPy, licence BSD à
//! trois clauses, voir CREDITS.md), pour accepter ou refuser les mêmes mesures.

const EPS: f64 = f64::EPSILON;
const TOL: f64 = 1e-8;

pub struct Fit<const N: usize> {
    pub x: [f64; N],
    /// Faux si le nombre maximal d'évaluations est atteint avant la convergence.
    pub success: bool,
}

/// Bornes et essais du calcul. `soft_l1` limite l'influence des écarts au-delà de l'échelle.
pub struct Problem<const N: usize> {
    pub start: [f64; N],
    pub low: [f64; N],
    pub high: [f64; N],
    pub max_evaluations: usize,
    pub soft_l1: Option<f64>,
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

fn norm(a: &[f64]) -> f64 {
    dot(a, a).sqrt()
}

/// Jacobien rangé par colonne.
type Columns<const N: usize> = [Vec<f64>; N];

fn times<const N: usize>(j: &Columns<N>, s: &[f64; N]) -> Vec<f64> {
    let mut out = vec![0.0; j[0].len()];
    for (col, k) in j.iter().zip(s) {
        out.iter_mut().zip(col).for_each(|(o, v)| *o += v * k);
    }
    out
}

impl<const N: usize> Problem<N> {
    fn cost(&self, f: &[f64]) -> f64 {
        0.5 * match self.soft_l1 {
            None => dot(f, f),
            Some(c) => {
                c * c
                    * f.iter()
                        .map(|v| 2.0 * ((1.0 + (v / c).powi(2)).sqrt() - 1.0))
                        .sum::<f64>()
            }
        }
    }

    /// Ramener la perte robuste à un problème quadratique local.
    fn robust(&self, j: &mut Columns<N>, f: &mut [f64]) {
        let Some(c) = self.soft_l1 else { return };
        for (i, v) in f.iter_mut().enumerate() {
            let t = 1.0 + (*v / c).powi(2);
            let first = t.powf(-0.5);
            let second = -0.5 * t.powf(-1.5) / (c * c);
            let scale = (first + 2.0 * second * *v * *v).max(EPS).sqrt();
            *v *= first / scale;
            j.iter_mut().for_each(|col| col[i] *= scale);
        }
    }

    fn jacobian(&self, f: &impl Fn(&[f64; N]) -> Vec<f64>, x: &[f64; N], f0: &[f64]) -> Columns<N> {
        std::array::from_fn(|k| {
            let mut h = EPS.sqrt() * x[k].abs().max(1.0) * if x[k] >= 0.0 { 1.0 } else { -1.0 };
            let (below, above) = (x[k] - self.low[k], self.high[k] - x[k]);
            if h.abs() > below.max(above) {
                h = if above >= below { above } else { -below };
            } else if !(self.low[k]..=self.high[k]).contains(&(x[k] + h)) {
                h = -h;
            }
            let mut moved = *x;
            moved[k] += h;
            let step = moved[k] - x[k];
            let mut col = f(&moved);
            col.iter_mut().zip(f0).for_each(|(v, base)| *v = (*v - base) / step);
            col
        })
    }

    fn inside(&self, x: &[f64; N]) -> bool {
        (0..N).all(|k| x[k] >= self.low[k] && x[k] <= self.high[k])
    }

    /// Pas maximal jusqu'à la première borne, et bornes touchées.
    fn to_bound(&self, x: &[f64; N], s: &[f64; N]) -> (f64, [bool; N]) {
        let steps: [f64; N] = std::array::from_fn(|k| {
            if s[k] == 0.0 {
                f64::INFINITY
            } else {
                ((self.low[k] - x[k]) / s[k]).max((self.high[k] - x[k]) / s[k])
            }
        });
        let min = steps.iter().copied().fold(f64::INFINITY, f64::min);
        (min, std::array::from_fn(|k| steps[k] == min && s[k] != 0.0))
    }

    pub fn solve(&self, f: impl Fn(&[f64; N]) -> Vec<f64>) -> Fit<N> {
        let mut x = self.start;
        let mut residual = f(&x);
        let mut evaluations = 1;
        let mut cost = self.cost(&residual);
        let mut j = self.jacobian(&f, &x, &residual);
        self.robust(&mut j, &mut residual);
        let mut g: [f64; N] = std::array::from_fn(|k| dot(&j[k], &residual));
        let scaling = |x: &[f64; N], g: &[f64; N]| -> ([f64; N], [f64; N]) {
            let pair: [(f64, f64); N] = std::array::from_fn(|k| {
                if g[k] < 0.0 {
                    (self.high[k] - x[k], -1.0)
                } else if g[k] > 0.0 {
                    (x[k] - self.low[k], 1.0)
                } else {
                    (1.0, 0.0)
                }
            });
            (pair.map(|p| p.0), pair.map(|p| p.1))
        };
        let (v, _) = scaling(&x, &g);
        let mut delta = norm(&std::array::from_fn::<f64, N, _>(|k| x[k] / v[k].sqrt()));
        if delta == 0.0 {
            delta = 1.0;
        }
        let mut alpha = 0.0;
        let mut done = false;
        loop {
            let (v, dv) = scaling(&x, &g);
            let g_norm = (0..N).map(|k| (g[k] * v[k]).abs()).fold(0.0, f64::max);
            if g_norm < TOL {
                done = true;
            }
            if done || evaluations == self.max_evaluations {
                return Fit { x, success: done };
            }
            // Variables mises à l'échelle de leur distance aux bornes.
            let d: [f64; N] = v.map(f64::sqrt);
            let diag: [f64; N] = std::array::from_fn(|k| g[k] * dv[k]);
            let g_h: [f64; N] = std::array::from_fn(|k| d[k] * g[k]);
            let j_h: Columns<N> = std::array::from_fn(|k| j[k].iter().map(|v| v * d[k]).collect());
            let region = Region::new(&j_h, &diag, &residual);
            let theta = (1.0 - g_norm).max(0.995);
            let mut gained = -1.0;
            while gained <= 0.0 && evaluations < self.max_evaluations {
                let p_h = region.step(delta, &mut alpha);
                let (step, step_h, predicted) = self.select(&x, &j_h, &diag, &g_h, p_h, &d, delta, theta);
                let next: [f64; N] = std::array::from_fn(|k| {
                    let v = x[k] + step[k];
                    if v <= self.low[k] {
                        self.low[k].next_up()
                    } else if v >= self.high[k] {
                        self.high[k].next_down()
                    } else {
                        v
                    }
                });
                let f_new = f(&next);
                evaluations += 1;
                let length = norm(&step_h);
                if !f_new.iter().all(|v| v.is_finite()) {
                    delta = 0.25 * length;
                    continue;
                }
                let cost_new = self.cost(&f_new);
                gained = cost - cost_new;
                let ratio = if predicted > 0.0 {
                    gained / predicted
                } else if predicted == 0.0 && gained == 0.0 {
                    1.0
                } else {
                    0.0
                };
                let resized = if ratio < 0.25 {
                    0.25 * length
                } else if ratio > 0.75 && length > 0.95 * delta {
                    2.0 * delta
                } else {
                    delta
                };
                done = (gained < TOL * cost && ratio > 0.25) || norm(&step) < TOL * (TOL + norm(&x));
                if gained > 0.0 {
                    x = next;
                    residual = f_new;
                    cost = cost_new;
                }
                if done {
                    break;
                }
                alpha *= delta / resized;
                delta = resized;
            }
            if gained > 0.0 {
                j = self.jacobian(&f, &x, &residual);
                self.robust(&mut j, &mut residual);
                g = std::array::from_fn(|k| dot(&j[k], &residual));
            }
        }
    }

    /// Choisir entre le pas direct, sa réflexion sur une borne et la plus forte pente.
    #[allow(clippy::too_many_arguments)]
    fn select(
        &self,
        x: &[f64; N],
        j: &Columns<N>,
        diag: &[f64; N],
        g: &[f64; N],
        mut p_h: [f64; N],
        d: &[f64; N],
        delta: f64,
        theta: f64,
    ) -> ([f64; N], [f64; N], f64) {
        let real = |s: &[f64; N]| -> [f64; N] { std::array::from_fn(|k| d[k] * s[k]) };
        let weighted = |a: &[f64; N], b: &[f64; N]| (0..N).map(|k| a[k] * diag[k] * b[k]).sum::<f64>();
        let value = |s: &[f64; N]| {
            let v = times(j, s);
            0.5 * (dot(&v, &v) + weighted(s, s)) + dot(s, g)
        };
        // Minimum de t ↦ q(origine + t s) sur un intervalle.
        let along = |s: &[f64; N], origin: Option<&[f64; N]>, low: f64, high: f64| {
            let v = times(j, s);
            let a = 0.5 * (dot(&v, &v) + weighted(s, s));
            let mut b = dot(g, s);
            let mut c = 0.0;
            if let Some(o) = origin {
                let u = times(j, o);
                b += dot(&u, &v) + weighted(o, s);
                c = 0.5 * dot(&u, &u) + dot(g, o) + 0.5 * weighted(o, o);
            }
            let at = |t: f64| t * (a * t + b) + c;
            let mut best = (low, at(low));
            for t in [high, -0.5 * b / a] {
                if (t == high || (a != 0.0 && t > low && t < high)) && at(t) < best.1 {
                    best = (t, at(t));
                }
            }
            best
        };
        let p = real(&p_h);
        let moved: [f64; N] = std::array::from_fn(|k| x[k] + p[k]);
        if self.inside(&moved) {
            let predicted = -value(&p_h);
            return (p, p_h, predicted);
        }
        let (stride, hits) = self.to_bound(x, &p);
        let mut r_h: [f64; N] = std::array::from_fn(|k| if hits[k] { -p_h[k] } else { p_h[k] });
        let mut r = real(&r_h);
        p_h = p_h.map(|v| v * stride);
        let edge: [f64; N] = std::array::from_fn(|k| x[k] + p[k] * stride);
        let to_region = {
            let (a, b, c) = (dot(&r_h, &r_h), dot(&p_h, &r_h), dot(&p_h, &p_h) - delta * delta);
            let q = -(b + (b * b - a * c).max(0.0).sqrt().copysign(b));
            (q / a).max(c / q)
        };
        let (to_edge, _) = self.to_bound(&edge, &r);
        let reach = to_edge.min(to_region);
        let (from, to) = if reach > 0.0 {
            let end = if reach == to_edge { theta * to_edge } else { to_region };
            ((1.0 - theta) * stride / reach, end)
        } else {
            (0.0, -1.0)
        };
        let mut r_value = f64::INFINITY;
        if from <= to {
            let (t, value) = along(&r_h, Some(&p_h), from, to);
            r_value = value;
            r_h = std::array::from_fn(|k| r_h[k] * t + p_h[k]);
            r = real(&r_h);
        }
        p_h = p_h.map(|v| v * theta);
        let p_value = value(&p_h);
        let down = g.map(|v| -v);
        let to_region = delta / norm(&down);
        let (to_edge, _) = self.to_bound(x, &real(&down));
        let end = if to_edge < to_region {
            theta * to_edge
        } else {
            to_region
        };
        let (t, down_value) = along(&down, None, 0.0, end);
        if p_value < r_value && p_value < down_value {
            (real(&p_h), p_h, -p_value)
        } else if r_value < p_value && r_value < down_value {
            (r, r_h, -r_value)
        } else {
            let s = down.map(|v| v * t);
            (real(&s), s, -down_value)
        }
    }
}

/// Décomposition du jacobien, réutilisée quand seul le rayon de confiance change.
struct Region<const N: usize> {
    values: [f64; N],
    vectors: [[f64; N]; N],
    projected: [f64; N],
    rows: usize,
}

impl<const N: usize> Region<N> {
    fn new(j: &Columns<N>, diag: &[f64; N], f: &[f64]) -> Self {
        let rows = f.len();
        let mut a: Vec<Vec<f64>> = (0..N)
            .map(|k| {
                let mut col = j[k].clone();
                col.resize(rows + N, 0.0);
                col[rows + k] = diag[k].sqrt();
                col
            })
            .collect();
        let mut b = f.to_vec();
        b.resize(rows + N, 0.0);
        // Réduction de Householder, puis rotations de Jacobi sur le petit triangle.
        for k in 0..N {
            let length = norm(&a[k][k..]);
            if length == 0.0 {
                continue;
            }
            let pivot = -length.copysign(a[k][k]);
            let mut u = a[k][k..].to_vec();
            u[0] -= pivot;
            let scale = 2.0 / dot(&u, &u);
            for col in a[k..].iter_mut().chain([&mut b]) {
                let t = scale * dot(&u, &col[k..]);
                col[k..].iter_mut().zip(&u).for_each(|(v, w)| *v -= t * w);
            }
        }
        let mut r: Vec<Vec<f64>> = a.iter().map(|col| col[..N].to_vec()).collect();
        for (k, col) in r.iter_mut().enumerate() {
            col[k + 1..].fill(0.0);
        }
        let mut v: [[f64; N]; N] = std::array::from_fn(|i| std::array::from_fn(|k| if i == k { 1.0 } else { 0.0 }));
        for _ in 0..60 {
            let mut turned = false;
            for p in 0..N {
                for q in p + 1..N {
                    let (pp, qq, pq) = (dot(&r[p], &r[p]), dot(&r[q], &r[q]), dot(&r[p], &r[q]));
                    if pq.abs() <= 1e-15 * (pp * qq).sqrt() || pq == 0.0 {
                        continue;
                    }
                    turned = true;
                    let zeta = (qq - pp) / (2.0 * pq);
                    let t = zeta.signum() / (zeta.abs() + (1.0 + zeta * zeta).sqrt());
                    let c = 1.0 / (1.0 + t * t).sqrt();
                    let s = c * t;
                    for i in 0..N {
                        let (a, b) = (r[p][i], r[q][i]);
                        (r[p][i], r[q][i]) = (c * a - s * b, s * a + c * b);
                        let (a, b) = (v[p][i], v[q][i]);
                        (v[p][i], v[q][i]) = (c * a - s * b, s * a + c * b);
                    }
                }
            }
            if !turned {
                break;
            }
        }
        let lengths: Vec<f64> = r.iter().map(|col| norm(col)).collect();
        let mut order: Vec<usize> = (0..N).collect();
        order.sort_by(|&a, &b| lengths[b].total_cmp(&lengths[a]));
        Self {
            values: std::array::from_fn(|k| lengths[order[k]]),
            vectors: std::array::from_fn(|k| v[order[k]]),
            projected: std::array::from_fn(|k| {
                let i = order[k];
                if lengths[i] > 0.0 {
                    dot(&r[i], &b[..N]) / lengths[i]
                } else {
                    0.0
                }
            }),
            rows,
        }
    }

    fn combine(&self, weights: [f64; N]) -> [f64; N] {
        std::array::from_fn(|i| -(0..N).map(|k| self.vectors[k][i] * weights[k]).sum::<f64>())
    }

    fn step(&self, delta: f64, alpha: &mut f64) -> [f64; N] {
        let s = &self.values;
        let suf: [f64; N] = std::array::from_fn(|k| s[k] * self.projected[k]);
        let full = s[N - 1] > EPS * self.rows as f64 * s[0];
        if full {
            let p = self.combine(std::array::from_fn(|k| self.projected[k] / s[k]));
            if norm(&p) <= delta {
                *alpha = 0.0;
                return p;
            }
        }
        let phi = |alpha: f64| {
            let denom: [f64; N] = s.map(|v| v * v + alpha);
            let length = norm(&std::array::from_fn::<f64, N, _>(|k| suf[k] / denom[k]));
            let slope = -(0..N).map(|k| suf[k] * suf[k] / denom[k].powi(3)).sum::<f64>() / length;
            (length - delta, slope)
        };
        let mut upper = norm(&suf) / delta;
        let mut lower = 0.0;
        if full {
            let (value, slope) = phi(0.0);
            lower = -value / slope;
        }
        let guess = |lower: f64, upper: f64| (0.001 * upper).max((lower * upper).sqrt());
        if !full && *alpha == 0.0 {
            *alpha = guess(lower, upper);
        }
        for _ in 0..10 {
            if *alpha < lower || *alpha > upper {
                *alpha = guess(lower, upper);
            }
            let (value, slope) = phi(*alpha);
            if value < 0.0 {
                upper = *alpha;
            }
            let ratio = value / slope;
            lower = lower.max(*alpha - ratio);
            *alpha -= (value + delta) * ratio / delta;
            if value.abs() < 0.01 * delta {
                break;
            }
        }
        let p = self.combine(std::array::from_fn(|k| suf[k] / (s[k] * s[k] + *alpha)));
        let length = norm(&p);
        p.map(|v| v * delta / length)
    }
}

#[cfg(test)]
mod tests {
    use super::Problem;

    /// Valeurs obtenues avec SciPy 1.14.1 sur la même courbe, première borne active.
    #[test]
    fn matches_the_reference_with_an_active_bound() {
        let points: Vec<(f64, f64)> = (0..12)
            .map(|i| {
                let x = f64::from(i) / 4.0;
                (x, 2.5 * (-1.3 * x).exp() + 0.2 + if i == 5 { 0.6 } else { 0.0 })
            })
            .collect();
        for (soft_l1, expected) in [
            (None, [2.2, 1.183165575, 0.290218102]),
            (Some(0.05), [2.2, 1.170831789, 0.215497271]),
        ] {
            let problem = Problem {
                start: [1.0, 1.0, 0.0],
                low: [0.0, 0.0, -1.0],
                high: [2.2, 5.0, 1.0],
                max_evaluations: 40,
                soft_l1,
            };
            let fit = problem.solve(|t| {
                points
                    .iter()
                    .map(|(x, y)| t[0] * (-t[1] * x).exp() + t[2] - y)
                    .collect()
            });
            assert!(fit.success);
            for (a, b) in fit.x.iter().zip(expected) {
                assert!((a - b).abs() < 1e-6, "{:?}", fit.x);
            }
        }
        let short = Problem {
            start: [1.0],
            low: [0.0],
            high: [9.0],
            max_evaluations: 2,
            soft_l1: None,
        };
        assert!(!short.solve(|t| vec![t[0].powi(3) - 200.0]).success);
    }
}
