//! Fond de ciel renforcé, où les anneaux les plus pâles deviennent visibles.
//!
//! L'écran seul s'en sert. La détection et la correction gardent leurs propres mesures.
use crate::grid::{Edge, Map, percentile, single};
use crate::source::Source;
use rayon::prelude::*;

/// Côté des blocs qui résument le ciel.
pub(crate) const BLOCK: usize = 4;
/// Portée, en blocs, du filtre d'étoiles puis du lissage.
const REACH: usize = 8;
/// Niveau affiché quand le ciel suit exactement sa tendance générale.
const MIDDLE: f64 = 132.0;

/// Quantile bas d'un bloc de ciel, en logarithme. `None` s'il n'est pas exploitable.
pub(crate) fn level(source: &Source, bx: usize, by: usize) -> Option<f64> {
    let (w, h) = (source.width, source.height);
    let channel = usize::from(source.planes() == 3);
    // Seule la toute dernière cellule peut être incomplète. Prolonger le bord.
    let mut cells: [f32; BLOCK * BLOCK] = std::array::from_fn(|n| {
        let (px, py) = (bx * BLOCK + n % BLOCK, by * BLOCK + n / BLOCK);
        source.value(channel, px.min(w - 1), py.min(h - 1), [0, 0, w, h])
    });
    let order = |a: &f32, b: &f32| a.is_nan().cmp(&b.is_nan()).then(a.total_cmp(b));
    let value = f64::from(*cells.select_nth_unstable_by(BLOCK, order).1);
    (value.is_finite() && value > 0.0).then(|| single(value.ln()))
}

fn reduce(source: &Source, map: &mut Map, [x0, y0, x1, y1]: [usize; 4]) {
    let w = map.w;
    map.v[y0 * w..y1 * w]
        .par_chunks_mut(w)
        .enumerate()
        .for_each(|(row, line)| {
            for (x, out) in line[x0..x1].iter_mut().enumerate() {
                *out = level(source, x0 + x, y0 + row).unwrap_or(f64::NAN);
            }
        });
}

/// Une version de l'image : son ciel réduit, et les tons à montrer.
struct Side {
    field: Map,
    tones: Vec<u8>,
}

/// Ciel avant et après, montrés avec exactement le même contraste.
pub struct Sky {
    /// Tendance générale du ciel d'origine, retirée des deux côtés.
    trend: Map,
    scale: f64,
    before: Side,
    after: Side,
}

impl Sky {
    pub fn new(source: &Source) -> Self {
        let (w, h) = (source.width.div_ceil(BLOCK), source.height.div_ceil(BLOCK));
        let mut field = Map::new(w, h, vec![0.0; w * h]);
        reduce(source, &mut field, [0, 0, w, h]);
        let smooth = |map: Map, sigma| map.gaussian(sigma, (0, 0), Edge::Reflect, false);
        let total = smooth(field.map(|v| if v.is_nan() { 0.0 } else { v }), 32.0);
        let weight = smooth(field.map(|v| f64::from(u8::from(!v.is_nan()))), 32.0);
        let trend = total.zip(&weight, |v, w| v / w.max(0.001));
        // Sur une pile bruitée, un contraste fixe brûlerait presque tout le fond de ciel.
        let known = field.zip(&trend, |v, t| if v.is_nan() { t } else { v });
        let gap = smooth(known, 1.4).zip(&trend, |v, t| (v - t).abs());
        let mut spread = gap
            .v
            .iter()
            .zip(&field.v)
            .filter(|(_, v)| !v.is_nan())
            .map(|(gap, _)| *gap)
            .peekable();
        let spread = if spread.peek().is_some() {
            percentile(spread, 90.0)
        } else {
            0.0
        };
        let scale = (75.0 / spread.max(0.001)).min(8500.0);
        let tones = vec![0; w * h];
        let mut sky = Self {
            trend,
            scale,
            after: Side {
                field: field.clone(),
                tones: tones.clone(),
            },
            before: Side { field, tones },
        };
        sky.before.tones = sky.tones(&sky.before.field, [0, 0, w, h]);
        sky.after.tones.clone_from(&sky.before.tones);
        sky
    }

    /// Tons d'une zone, calculés avec assez de voisins pour ne laisser aucun raccord.
    fn tones(&self, field: &Map, [x0, y0, x1, y1]: [usize; 4]) -> Vec<u8> {
        let (left, top) = (x0.saturating_sub(REACH), y0.saturating_sub(REACH));
        let (right, bottom) = ((x1 + REACH).min(field.w), (y1 + REACH).min(field.h));
        let field = field.crop(left, top, right, bottom);
        let trend = self.trend.crop(left, top, right, bottom);
        let known = field.zip(&trend, |v, t| if v.is_nan() { t } else { v });
        // Les étoiles faibles sont ramenées au niveau de leurs voisins.
        let limit = 17.0 / self.scale;
        let calm = known.zip(&known.rank(5, 7), |v, low| v.min(low + limit));
        let tone = calm
            .gaussian(1.4, (0, 0), Edge::Reflect, false)
            .zip(&trend, |v, t| ((v - t) * self.scale + MIDDLE).clamp(0.0, 255.0));
        let mut out = Vec::with_capacity((x1 - x0) * (y1 - y0));
        for y in y0 - top..y1 - top {
            for x in x0 - left..x1 - left {
                out.push(if field.at(x, y).is_nan() {
                    0
                } else {
                    tone.at(x, y) as u8
                });
            }
        }
        out
    }

    /// Refaire le côté corrigé autour des rectangles de pixels modifiés.
    pub fn refresh(&mut self, corrected: &Source, areas: &[[usize; 4]]) {
        let (w, h) = (self.trend.w, self.trend.h);
        // Sur une mosaïque, la couleur interpolée dépend aussi du voisin immédiat.
        let margin = usize::from(corrected.pattern.is_some());
        for &[x0, y0, x1, y1] in areas {
            let changed = [
                x0.saturating_sub(margin) / BLOCK,
                y0.saturating_sub(margin) / BLOCK,
                (x1 + margin).div_ceil(BLOCK).min(w),
                (y1 + margin).div_ceil(BLOCK).min(h),
            ];
            reduce(corrected, &mut self.after.field, changed);
            let [x0, y0, x1, y1] = changed;
            let seen = [
                x0.saturating_sub(REACH),
                y0.saturating_sub(REACH),
                (x1 + REACH).min(w),
                (y1 + REACH).min(h),
            ];
            let tones = self.tones(&self.after.field, seen);
            let [x0, y0, x1, _] = seen;
            for (row, line) in tones.chunks_exact(x1 - x0).enumerate() {
                let start = (y0 + row) * w + x0;
                self.after.tones[start..start + line.len()].copy_from_slice(line);
            }
        }
    }

    /// Ton affiché en un point, en pixels d'image comptés depuis le coin haut gauche.
    pub fn tone(&self, after: bool, x: f64, y: f64) -> u8 {
        let side = if after { &self.after } else { &self.before };
        let (w, h) = (self.trend.w, self.trend.h);
        let place = |v: f64, n: usize| (v / BLOCK as f64 - 0.5).clamp(0.0, (n - 1) as f64);
        let (x, y) = (place(x, w), place(y, h));
        let (i, j) = (x as usize, y as usize);
        let (i1, j1) = ((i + 1).min(w - 1), (j + 1).min(h - 1));
        let at = |i: usize, j: usize| f64::from(side.tones[j * w + i]);
        let (fx, fy) = (x - i as f64, y - j as f64);
        let line = |j| at(i, j) * (1.0 - fx) + at(i1, j) * fx;
        (line(j) * (1.0 - fy) + line(j1) * fy).round() as u8
    }
}
