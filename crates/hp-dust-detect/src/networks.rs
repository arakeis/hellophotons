//! Les deux petits réseaux du détecteur. L'un lit le profil radial moyen, l'autre le
//! voisinage déroulé en 20 rayons × 24 directions. Poids flottants, sans code embarqué.
use crate::grid::{mean, median_of, percentile, sign, single};
use crate::polar::{ANGLES, HALF, Patch, RINGS, direction, radius};

/// Tableaux f32 petit-boutistes, dans l'ordre de lecture des constructeurs ci-dessous.
/// Exportés depuis `dust-v0.npz` et `context-v2.npz` de `tools/dust-lab`.
struct Reader(&'static [u8]);

impl Reader {
    fn take(&mut self, n: usize) -> Vec<f64> {
        let (head, tail) = self.0.split_at(4 * n);
        self.0 = tail;
        head.as_chunks::<4>()
            .0
            .iter()
            .map(|b| f64::from(f32::from_le_bytes(*b)))
            .collect()
    }
}

const FEATURES: usize = 84;

pub struct Networks {
    mean: Vec<f64>,
    std: Vec<f64>,
    dense: Vec<(Vec<f64>, Vec<f64>)>,
    spatial: Vec<(Vec<f64>, Vec<f64>)>,
    last: (Vec<f64>, Vec<f64>),
}

/// Profil moyen, dispersion et mesures d'entrée du réseau radial.
pub struct Radial {
    pub profile: [f64; RINGS],
    pub scatter: [f64; RINGS],
    features: Vec<f64>,
}

pub fn radial(v: &Patch) -> Radial {
    // Une pente linéaire s'annule entre deux secteurs opposés.
    let mut p = [[0.0; HALF]; RINGS];
    for (row, ring) in p.iter_mut().zip(v) {
        for (k, o) in row.iter_mut().enumerate() {
            *o = (ring[k] + ring[k + HALF]) * 0.5;
        }
    }
    let sky = median_of(p[14..].iter().flatten().copied());
    p.iter_mut().flatten().for_each(|v| *v -= sky);
    let profile: [f64; RINGS] = std::array::from_fn(|i| median_of(p[i]));
    let scatter: [f64; RINGS] = std::array::from_fn(|i| median_of(p[i].map(|v| (v - profile[i]).abs())));
    let level = mean(profile[..10].iter().map(|v| v * v)).sqrt() + 0.0007;
    let mut features: Vec<f64> = profile.iter().chain(&scatter).map(|v| v / level).collect();
    features.extend((0..HALF).map(|k| median_of((3..9).map(|i| (p[i][k] - profile[i]).abs())) / level));
    features.extend(profile.windows(2).map(|w| (w[1] - w[0]) / level));
    features.push((level / 0.01).ln());
    debug_assert_eq!(features.len(), FEATURES);
    features.iter_mut().for_each(|v| *v = v.clamp(-5.0, 5.0));
    Radial {
        profile,
        scatter,
        features,
    }
}

impl Networks {
    pub fn load() -> Self {
        let mut r = Reader(include_bytes!("../data/radial-v0.bin"));
        let (mean, std) = (r.take(FEATURES), r.take(FEATURES));
        let dense = [(FEATURES, 32), (32, 12), (12, 3)].map(|(i, o)| (r.take(i * o), r.take(o)));
        assert!(r.0.is_empty());
        let mut r = Reader(include_bytes!("../data/context-v2.bin"));
        let spatial = [(2, 8), (8, 12), (12, 16)].map(|(i, o)| (r.take(o * i * 9), r.take(o)));
        let last = (r.take(80), r.take(1));
        assert!(r.0.is_empty());
        Self {
            mean,
            std,
            dense: dense.into(),
            spatial: spatial.into(),
            last,
        }
    }

    /// Probabilités fond, ombre et halo.
    pub fn classify(&self, radial: &Radial) -> [f64; 3] {
        let mut x: Vec<f64> = (radial.features.iter().zip(&self.mean).zip(&self.std))
            .map(|((v, m), s)| (v - m) / s)
            .collect();
        for (k, (weights, bias)) in self.dense.iter().enumerate() {
            let mut out = bias.clone();
            for (row, v) in weights.chunks_exact(bias.len()).zip(&x) {
                out.iter_mut().zip(row).for_each(|(o, w)| *o += v * w);
            }
            if k < 2 {
                out.iter_mut().for_each(|v| *v = v.max(0.0));
            }
            x = out;
        }
        let top = x.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let e: Vec<f64> = x.iter().map(|v| (v - top).exp()).collect();
        let sum: f64 = e.iter().sum();
        [e[0] / sum, e[1] / sum, e[2] / sum]
    }

    /// Confiance du second réseau, après retrait du fond et de sa pente.
    pub fn context(&self, patch: &Patch, sign: f64) -> f64 {
        let v = patch.map(|ring| ring.map(|v| v * sign));
        let opposite: Patch =
            std::array::from_fn(|i| std::array::from_fn(|k| (v[i][k] + v[i][(k + HALF) % ANGLES]) * 0.5));
        let sky = median_of(opposite[14..].iter().flatten().copied());
        let s: [f64; ANGLES] =
            std::array::from_fn(|k| median_of((14..RINGS).map(|i| (v[i][k] - opposite[i][k]) / radius(i))));
        // Chaque paire à angle droit fournit une estimation du vecteur pente.
        let slope = |swap: bool| {
            median_of((0..ANGLES).map(|k| {
                let (c, si) = direction(k);
                let orth = s[(k + ANGLES / 4) % ANGLES];
                if swap {
                    s[k] * si + orth * c
                } else {
                    s[k] * c - orth * si
                }
            }))
        };
        let (gx, gy) = (slope(false), slope(true));
        let level = mean((0..10).map(|i| median_of(opposite[i].map(|v| v - sky)).powi(2))).sqrt() + 0.0007;
        let mut x = vec![0.0; 2 * RINGS * HALF];
        for i in 0..RINGS {
            for k in 0..ANGLES {
                let (c, si) = direction(k);
                let a = (v[i][k] - sky - radius(i) * (gx * c + gy * si)) / level;
                let b = (opposite[i][k] - sky) / level;
                // Lisser deux directions voisines après limitation de l'influence des étoiles.
                x[i * HALF + k / 2] += 0.5 * a.clamp(-3.0, 3.0);
                x[(RINGS + i) * HALF + k / 2] += 0.5 * b.clamp(-3.0, 3.0);
            }
        }
        x.iter_mut().for_each(|v| *v = single(*v));
        self.predict(x)
    }

    /// Trois convolutions 3 × 3, périodiques sur l'angle, bord prolongé sur le rayon.
    fn predict(&self, mut x: Vec<f64>) -> f64 {
        let (mut h, mut w) = (RINGS, HALF);
        for ((kernel, bias), stride) in self.spatial.iter().zip([1, 2, 2]) {
            let (next_h, next_w) = (h.div_ceil(stride), w.div_ceil(stride));
            let mut out = vec![0.0; bias.len() * next_h * next_w];
            let per_filter = kernel.len() / bias.len();
            for (f, weights) in kernel.chunks_exact(per_filter).enumerate() {
                for y in 0..next_h {
                    for a in 0..next_w {
                        let mut sum = bias[f];
                        for (n, weight) in weights.iter().enumerate() {
                            let (c, dy, dx) = (n / 9, n / 3 % 3, n % 3);
                            let row = (y * stride + dy).saturating_sub(1).min(h - 1);
                            let col = (a * stride + dx + w - 1) % w;
                            sum += weight * x[(c * h + row) * w + col];
                        }
                        out[(f * next_h + y) * next_w + a] = sum.max(0.0);
                    }
                }
            }
            (x, h, w) = (out, next_h, next_w);
        }
        let sum: f64 = (x.chunks_exact(w).zip(&self.last.0))
            .map(|(row, weight)| mean(row.iter().copied()) * weight)
            .sum::<f64>()
            + self.last.1[0];
        1.0 / (1.0 + (-sum).exp())
    }
}

/// Mesures lisibles d'un candidat : amplitude, couleur, irrégularité, relief, accord.
#[derive(Clone, Copy)]
pub struct Shape {
    pub amp: f64,
    pub color: f64,
    pub err: f64,
    pub ring: f64,
    pub agree: f64,
}

pub fn shape(luminance: &Patch, channels: &[Patch], contrast: f64) -> Shape {
    let Radial {
        profile: m, scatter, ..
    } = radial(luminance);
    let amp = mean(m[2..10].iter().map(|v| v * v)).sqrt().max(0.0005);
    let color = channels
        .iter()
        .map(|c| {
            let other = radial(c).profile;
            mean((2..10).map(|i| (other[i] - m[i]).powi(2))).sqrt()
        })
        .fold(0.0, f64::max)
        / amp;
    let err = mean(scatter[2..12].iter().copied()) / amp;
    let s = sign(contrast);
    let ring = (mean(m[4..8].iter().copied()) - mean(m[..2].iter().copied())) * s / amp;
    // Mesure indépendante de la symétrie sur chaque secteur après retrait du plan.
    let sky = mean(luminance[14..].iter().flatten().copied());
    let u: [f64; ANGLES] = std::array::from_fn(|k| median_of((14..RINGS).map(|i| (luminance[i][k] - sky) / radius(i))));
    let cx = median_of((0..ANGLES).map(|k| u[k] * direction(k).0));
    let cy = median_of((0..ANGLES).map(|k| u[k] * direction(k).1));
    let level = |i: usize, k: usize| {
        let (c, si) = direction(k);
        luminance[i][k] - sky - 2.0 * radius(i) * (cx * c + cy * si)
    };
    let agreeing = (0..ANGLES).filter(|&k| {
        let inside = median_of((2..10).map(|i| level(i, k)));
        let outside = median_of((14..RINGS).map(|i| level(i, k)));
        (inside - outside) * s > 0.25 * amp
    });
    Shape {
        amp,
        color,
        err,
        ring,
        agree: agreeing.count() as f64 / ANGLES as f64,
    }
}

/// Relief des anneaux faibles sur douze secteurs de 30 degrés.
pub fn continuous(q: &Patch, contrast: f64) -> bool {
    let s = sign(contrast);
    let band = |k: usize, from: usize, to: usize| mean((from..to).map(|i| q[i][k]));
    let fraction = (0.65 - 0.10) / (1.45 - 0.10);
    let (mut relief, mut edge) = ([0.0; ANGLES], [0.0; ANGLES]);
    for k in 0..ANGLES {
        let (inside, ring, outer) = (band(k, 0, 2), band(k, 4, 9), band(k, 12, 17));
        relief[k] = (ring - inside - fraction * (outer - inside)) * s;
        edge[k] = (ring - outer) * s;
    }
    let sectors: Vec<f64> = relief
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| median_of(c.iter().copied()))
        .collect();
    let pairs: Vec<f64> = (0..HALF).map(|k| (edge[k] + edge[k + HALF]) * 0.5).collect();
    let level = median_of(pairs.iter().copied());
    level >= 0.00125
        && pairs.iter().filter(|&&v| v > 0.0).count() >= 22
        && sectors.iter().filter(|&&v| v > 0.0).count() >= 11
        && percentile(sectors.iter().copied(), 25.0) > 0.30 * level
        && median_of(sectors) > 0.55 * level
}

/// Refuser une variation de couleur cohérente au passage de la couronne.
pub fn consistent_color(channels: &[Patch], contrast: f64) -> bool {
    if channels.len() == 1 {
        return true;
    }
    // En logarithme, la différence de deux canaux annule un gain commun.
    let pairs: Vec<[f64; HALF]> = channels
        .iter()
        .map(|c| {
            let at = |i: usize, k: usize| c[i][k] - mean(channels.iter().map(|o| o[i][k]));
            let side = |k: usize| mean((4..9).map(|i| at(i, k))) - mean((12..17).map(|i| at(i, k)));
            std::array::from_fn(|k| (side(k) + side(k + HALF)) * 0.5)
        })
        .collect();
    let levels: Vec<f64> = pairs.iter().map(|p| median_of(*p)).collect();
    let (mut high, mut low) = (0, 0);
    for (i, v) in levels.iter().enumerate() {
        if *v > levels[high] {
            high = i;
        }
        if *v < levels[low] {
            low = i;
        }
    }
    let delta: [f64; HALF] = std::array::from_fn(|k| pairs[high][k] - pairs[low][k]);
    let shift = median_of(delta);
    let mad = median_of(delta.map(|v| (v - shift).abs()));
    !(shift > 0.25 * contrast.abs() && shift > 3.0 * mad && shift > 0.0007)
}
