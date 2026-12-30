//! Image linéaire d'origine, mono, RVB ou mosaïque de Bayer, et ses cartes réduites.
use crate::grid::{Edge, Map, known_median, single};
use crate::lost::Lost;
use rayon::prelude::*;
use std::sync::OnceLock;

/// Côté des blocs qui résument l'image pour la détection.
pub const STEP: usize = 6;

/// Motif lu au premier pixel du tableau, dans l'ordre haut gauche, haut droite, bas gauche, bas droite.
pub type Pattern = [u8; 4];

/// Plans successifs de même taille. Les mesures n'écrivent jamais dans l'original.
#[derive(Clone, Copy)]
pub struct Source<'a> {
    pub data: &'a [f32],
    pub width: usize,
    pub height: usize,
    pub pattern: Option<Pattern>,
}

impl<'a> Source<'a> {
    pub fn new(data: &'a [f32], width: usize, height: usize, pattern: Option<Pattern>) -> Option<Self> {
        let plane = width.checked_mul(height)?;
        let known = pattern.is_none_or(|p| data.len() == plane && [b"RGGB", b"GRBG", b"GBRG", b"BGGR"].contains(&&p));
        // Sous 180 pixels, aucun anneau de la grille ne tient dans l'image.
        (known && width.min(height) >= 180 && [plane, 3 * plane].contains(&data.len())).then_some(Self {
            data,
            width,
            height,
            pattern,
        })
    }

    pub fn planes(&self) -> usize {
        if self.pattern.is_some() {
            3
        } else {
            self.data.len() / (self.width * self.height)
        }
    }

    /// Valeur d'un canal en un pixel, interpolée sur les photosites voisins si besoin.
    /// Les bords de la zone `[x0, x1) × [y0, y1)` sont réfléchis sans changer de phase.
    pub(crate) fn value(&self, channel: usize, x: usize, y: usize, area: [usize; 4]) -> f32 {
        let Some(pattern) = self.pattern else {
            return self.data[(channel * self.height + y) * self.width + x];
        };
        let [x0, y0, x1, y1] = area;
        let at = |dx: isize, dy: isize| {
            let mirror = |v: usize, d: isize, low: usize, high: usize| {
                let v = v as isize + d;
                if v < low as isize {
                    low + 1
                } else if v >= high as isize {
                    high - 2
                } else {
                    v as usize
                }
            };
            self.data[mirror(y, dy, y0, y1) * self.width + mirror(x, dx, x0, x1)]
        };
        let site = (y % 2) * 2 + x % 2;
        let (color, wanted) = (pattern[site], b"RGB"[channel]);
        let across = || at(-1, 0) + at(1, 0);
        let down = || at(0, -1) + at(0, 1);
        if color == wanted {
            at(0, 0)
        } else if color == b'G' {
            // Un vert a ses deux voisins horizontaux d'une couleur, les verticaux de l'autre.
            0.5 * if pattern[site ^ 1] == wanted { across() } else { down() }
        } else if wanted == b'G' {
            0.25 * (across() + down())
        } else {
            0.25 * (at(-1, -1) + at(1, -1) + at(-1, 1) + at(1, 1))
        }
    }

    /// Extrait d'un canal, en double précision. Le coin doit être pair sur une mosaïque.
    pub fn patch(&self, channel: usize, [x0, y0, x1, y1]: [usize; 4]) -> Map {
        let mut v = vec![0.0; (x1 - x0) * (y1 - y0)];
        for (y, row) in v.chunks_exact_mut(x1 - x0).enumerate() {
            for (x, out) in row.iter_mut().enumerate() {
                *out = f64::from(self.value(channel, x0 + x, y0 + y, [x0, y0, x1, y1]));
            }
        }
        Map::new(x1 - x0, y1 - y0, v)
    }
}

/// Cartes légères du ciel en logarithme, réutilisées à chaque nouvelle croix.
pub struct Maps {
    /// Luminance réduite.
    pub z: Map,
    pub channels: Vec<Map>,
    /// 1 si les pixels du bloc sont tous exploitables, 0 sinon.
    pub valid: Map,
    /// Distance au bord ou au premier bloc inexploitable.
    pub distance: Map,
    /// Lecture du réseau, faite à la première recherche.
    pub(crate) lost: OnceLock<Option<Lost>>,
}

/// Quantile bas de chaque bloc, moins sensible aux étoiles, rapporté à la médiane.
fn reduce(source: &Source, channel: usize) -> Map {
    let (w, h) = (source.width / STEP, source.height / STEP);
    let area = [0, 0, source.width, source.height];
    let mut v = vec![0.0; w * h];
    v.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        let mut cells = [0f32; STEP * STEP];
        for (x, out) in row.iter_mut().enumerate() {
            for (n, cell) in cells.iter_mut().enumerate() {
                *cell = source.value(channel, x * STEP + n % STEP, y * STEP + n / STEP, area);
            }
            *out = if cells.iter().all(|v| v.is_finite()) {
                f64::from(*cells.select_nth_unstable_by(9, f32::total_cmp).1)
            } else {
                f64::NAN
            };
        }
    });
    let middle = single(known_median(v.iter().copied()));
    Map::new(w, h, v.into_iter().map(|q| single(q / middle)).collect())
}

/// Logarithme du ciel, étoiles limitées, et blocs exploitables.
fn background(q: &Map) -> (Map, Map) {
    let usable = |v: f64| v.is_finite() && v > 0.0;
    let valid = q.map(|v| f64::from(u8::from(usable(v))));
    let log = q.map(|v| if usable(v) { single(v.ln()) } else { 0.0 });
    let low = log.rank(3, 2);
    let limited = log.zip(&low, |a, b| a.min(single(b + 0.002)));
    (limited.gaussian(0.65, (0, 0), Edge::Reflect, true), valid)
}

impl Maps {
    pub fn new(source: &Source) -> Self {
        let reduced: Vec<Map> = (0..source.planes()).map(|c| reduce(source, c)).collect();
        let luminance = if let [r, g, b] = &reduced[..] {
            let v = (r.v.par_iter().zip(&g.v).zip(&b.v))
                .map(|((r, g), b)| crate::grid::median(&mut [*r, *g, *b]))
                .collect();
            Map::new(r.w, r.h, v)
        } else {
            reduced[0].clone()
        };
        let (z, mut valid) = background(&luminance);
        let channels = reduced
            .iter()
            .map(|q| {
                let (map, usable) = background(q);
                valid = valid.zip(&usable, |a, b| a * b);
                map
            })
            .collect();
        let distance = valid.distance();
        Self {
            z,
            channels,
            valid,
            distance,
            lost: OnceLock::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mosaic_gives_the_maps_of_its_colours() {
        let (w, h) = (223, 197);
        for pattern in [*b"RGGB", *b"GRBG", *b"GBRG", *b"BGGR"] {
            let level = |c: u8| [75.0, 108.0, 157.0][b"RGB".iter().position(|&v| v == c).unwrap()];
            let plane: Vec<f32> = (0..w * h).map(|i| level(pattern[i / w % 2 * 2 + i % w % 2])).collect();
            let source = Source::new(&plane, w, h, Some(pattern)).unwrap();
            for (channel, expected) in b"RGB".iter().map(|&c| f64::from(level(c))).enumerate() {
                assert!(source.patch(channel, [0, 0, w, h]).v.iter().all(|&v| v == expected));
            }
        }
        assert!(Source::new(&[1.0; 200 * 200], 200, 200, Some(*b"RGBG")).is_none());
    }
}
