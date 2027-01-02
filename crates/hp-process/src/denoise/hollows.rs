//! Bruit par zone, et limite des creux qui descendent plus bas que le grain normal de leur zone.
//! Ces creux sont ordinaires dans le grain, mais l'étirement en fait des points noirs.
//! Une seule règle pour toutes les images : rien ne dépend de l'objet ni du filtre.
use hp_analyze::Frame;
use hp_core::{Image, stats::median_in_place};
use rayon::prelude::*;

pub const ZONE: usize = 64;
/// Profondeur tolérée sous le niveau attendu, en multiples du bruit de la zone.
const DEPTH: f32 = 2.0;
/// Le niveau attendu est la médiane d'un carré de 9 pixels de côté.
const RADIUS: usize = 4;
/// Longueur de chaque côté d'un trait sombre recherché.
const REACH: isize = 5;

/// Bruit par zone de 64 pixels, lissé entre zones voisines puis interpolé.
pub struct Zones {
    /// Première zone couverte, en zones.
    x: usize,
    y: usize,
    nx: usize,
    ny: usize,
    cells: Vec<f32>,
}

/// Niveau de bruit de chaque zone d'une partie de l'image, à partir d'écarts lus dans `halo`.
pub fn levels(part: Frame, residual: impl Fn(usize) -> f32 + Sync, halo: Frame) -> Vec<f32> {
    zones_of(part)
        .into_par_iter()
        .map(|zone| {
            let mut v: Vec<f32> = (zone.y..zone.y + zone.height)
                .flat_map(|y| {
                    let start = (y - halo.y) * halo.width + zone.x - halo.x;
                    start..start + zone.width
                })
                .map(|i| residual(i).abs())
                .filter(|v| v.is_finite())
                .collect();
            spread(&mut v)
        })
        .collect()
}

fn spread(v: &mut [f32]) -> f32 {
    if v.is_empty() { 0.0 } else { 1.4826 * median_in_place(v) }
}

/// Les zones d'une partie qui commence sur une limite de zone.
fn zones_of(part: Frame) -> Vec<Frame> {
    (part.y..part.y + part.height)
        .step_by(ZONE)
        .flat_map(|y| {
            (part.x..part.x + part.width).step_by(ZONE).map(move |x| Frame {
                x,
                y,
                width: ZONE.min(part.x + part.width - x),
                height: ZONE.min(part.y + part.height - y),
            })
        })
        .collect()
}

impl Zones {
    /// Toute l'image, à partir du niveau brut de ses zones.
    pub fn smoothed(raw: Vec<f32>, width: usize) -> Self {
        let nx = width.div_ceil(ZONE);
        let ny = raw.len() / nx;
        Self::around(raw, [0, 0], nx, [0, 0, nx, ny], [nx, ny])
    }

    /// Médiane de chaque zone et de ses voisines. `raw` couvre `origin` et au-delà, `kept` est gardé.
    fn around(raw: Vec<f32>, origin: [usize; 2], stride: usize, kept: [usize; 4], full: [usize; 2]) -> Self {
        let [x, y, nx, ny] = kept;
        let cells = (0..nx * ny)
            .map(|i| {
                let (x, y) = (x + i % nx, y + i / nx);
                let mut v: Vec<f32> = (y.saturating_sub(1)..=(y + 1).min(full[1] - 1))
                    .flat_map(|yy| {
                        let start = (yy - origin[1]) * stride;
                        let (x0, x1) = (x.saturating_sub(1), (x + 1).min(full[0] - 1));
                        raw[start + x0 - origin[0]..=start + x1 - origin[0]].iter().copied()
                    })
                    .filter(|v| *v > 0.0)
                    .collect();
                if v.is_empty() { 0.0 } else { median_in_place(&mut v) }
            })
            .collect();
        Self { x, y, nx, ny, cells }
    }

    /// Prépare la lecture ligne par ligne, à partir de la colonne `x`.
    pub fn columns(&self, x: usize, width: usize) -> Columns<'_> {
        let places: Vec<_> = (x..x + width).map(|x| place(x, self.x, self.nx)).collect();
        let lines = self
            .cells
            .par_chunks_exact(self.nx)
            .flat_map_iter(|line| {
                places
                    .iter()
                    .map(|&(a, b, part)| line[a] * (1.0 - part) + line[b] * part)
            })
            .collect();
        Columns {
            zones: self,
            lines,
            width,
        }
    }
}

/// Zones déjà interpolées dans le sens de la largeur.
pub struct Columns<'a> {
    zones: &'a Zones,
    lines: Vec<f32>,
    width: usize,
}

impl Columns<'_> {
    /// Bruit de chaque pixel de la ligne `y`.
    /// La valeur d'un pixel ne dépend que de sa place dans l'image, pas de la partie demandée.
    pub fn row(&self, y: usize, out: &mut [f32]) {
        let (a, b, part) = place(y, self.zones.y, self.zones.ny);
        let line = |y: usize| &self.lines[y * self.width..(y + 1) * self.width];
        for ((v, top), bottom) in out.iter_mut().zip(line(a)).zip(line(b)) {
            *v = top * (1.0 - part) + bottom * part;
        }
    }
}

/// Les deux zones qui encadrent un pixel, et la part de la seconde.
fn place(p: usize, first: usize, count: usize) -> (usize, usize, f32) {
    let f = ((p as f32 + 0.5) / ZONE as f32 - 0.5).max(0.0);
    let i = f as usize;
    let last = first + count - 1;
    (i.min(last) - first, (i + 1).min(last) - first, f - i as f32)
}

/// Zones utiles à une partie de l'image : première colonne, première ligne, nombre de colonnes et de lignes.
fn useful(frame: Frame, full: [usize; 2]) -> [usize; 4] {
    let axis = |from: usize, size: usize, full: usize| {
        let last = full.div_ceil(ZONE) - 1;
        let first = place(from, 0, last + 1).0;
        let end = place(from + size - 1, 0, last + 1).1;
        (first, end + 1 - first)
    };
    let (x, nx) = axis(frame.x, frame.width, full[0]);
    let (y, ny) = axis(frame.y, frame.height, full[1]);
    [x, y, nx, ny]
}

/// Zones à mesurer : les utiles et leurs voisines, en pixels.
fn measured(frame: Frame, full: [usize; 2]) -> Frame {
    let [x, y, nx, ny] = useful(frame, full);
    let (x0, y0) = (x.saturating_sub(1) * ZONE, y.saturating_sub(1) * ZONE);
    Frame {
        x: x0,
        y: y0,
        width: ((x + nx + 1) * ZONE).min(full[0]) - x0,
        height: ((y + ny + 1) * ZONE).min(full[1]) - y0,
    }
}

/// Ce qu'il faut avoir débruité pour corriger `frame` exactement comme dans l'image entière.
pub fn reach(frame: Frame, width: usize, height: usize) -> Frame {
    let zones = measured(frame, [width, height]);
    let (x, y) = (zones.x.saturating_sub(RADIUS), zones.y.saturating_sub(RADIUS));
    Frame {
        x,
        y,
        width: (zones.x + zones.width + RADIUS).min(width) - x,
        height: (zones.y + zones.height + RADIUS).min(height) - y,
    }
}

/// Huit directions, dix voisins chacune (cinq de chaque côté), pixel central exclu.
fn directions() -> [[(isize, isize); 2 * REACH as usize]; 8] {
    std::array::from_fn(|k| {
        let (s, c) = (k as f32 * std::f32::consts::PI / 8.0).sin_cos();
        let d = c.abs().max(s.abs());
        std::array::from_fn(|i| {
            let t = i as isize - REACH;
            let t = if t >= 0 { t + 1 } else { t } as f32;
            ((t * c / d).round() as isize, (t * s / d).round() as isize)
        })
    })
}

/// Une image partielle, lue avec les coordonnées de l'image entière.
struct View<'a> {
    data: &'a [f32],
    window: Frame,
    full: [usize; 2],
}

impl View<'_> {
    fn at(&self, x: usize, y: usize) -> f32 {
        self.data[(y - self.window.y) * self.window.width + x - self.window.x]
    }

    /// Lignes du carré autour d'un pixel, coupé aux bords de l'image.
    fn square(&self, x: usize, y: usize) -> impl Iterator<Item = &[f32]> {
        let (x0, x1) = (x.saturating_sub(RADIUS), (x + RADIUS).min(self.full[0] - 1));
        (y.saturating_sub(RADIUS)..=(y + RADIUS).min(self.full[1] - 1)).map(move |y| {
            let start = (y - self.window.y) * self.window.width;
            &self.data[start + x0 - self.window.x..=start + x1 - self.window.x]
        })
    }

    /// Vrai si plus de la moitié des voisins dépassent `limit`, donc si leur médiane la dépasse.
    fn median_above(&self, x: usize, y: usize, limit: f32) -> bool {
        let (mut over, mut total) = (0, 0);
        for row in self.square(x, y) {
            total += row.len() as u32;
            over += row.iter().map(|v| u32::from(*v > limit)).sum::<u32>();
        }
        2 * over > total
    }

    fn median(&self, x: usize, y: usize, v: &mut Vec<f32>) -> f32 {
        v.clear();
        self.square(x, y).for_each(|row| v.extend_from_slice(row));
        let mid = v.len() / 2;
        *v.select_nth_unstable_by(mid, f32::total_cmp).1
    }

    /// Bruit des zones utiles à `frame` : écarts à la médiane locale, un pixel sur neuf.
    fn noise(&self, frame: Frame) -> Zones {
        let part = measured(frame, self.full);
        let raw: Vec<f32> = zones_of(part)
            .into_par_iter()
            .map(|zone| {
                let mut buffer = Vec::new();
                let mut v = Vec::new();
                // Un pixel sur trois dans chaque sens, compté depuis le coin de l'image entière.
                for y in (zone.y.next_multiple_of(3)..zone.y + zone.height).step_by(3) {
                    for x in (zone.x.next_multiple_of(3)..zone.x + zone.width).step_by(3) {
                        let gap = (self.at(x, y) - self.median(x, y, &mut buffer)).abs();
                        if gap.is_finite() {
                            v.push(gap);
                        }
                    }
                }
                spread(&mut v)
            })
            .collect();
        let full = self.full.map(|n| n.div_ceil(ZONE));
        Zones::around(
            raw,
            [part.x / ZONE, part.y / ZONE],
            part.width.div_ceil(ZONE),
            useful(frame, self.full),
            full,
        )
    }
}

/// Remonte les creux de `frame`. `img` couvre `window` ; la même hausse va à tous les canaux,
/// la couleur ne change pas. Un pixel n'est jamais assombri.
pub fn raise(img: &mut Image, window: Frame, frame: Frame, full: [usize; 2]) {
    let channels = img.channels();
    let light: Vec<f32> = (0..img.plane_len())
        .into_par_iter()
        .map(|i| (0..channels).map(|c| img.plane(c)[i]).sum::<f32>() / channels as f32)
        .collect();
    let view = View {
        data: &light,
        window,
        full,
    };
    let noise = view.noise(frame);
    let noise = noise.columns(frame.x, frame.width);
    let directions = directions();
    let mut lift = vec![0.0f32; frame.width * frame.height];
    lift.par_chunks_exact_mut(frame.width).enumerate().for_each_init(
        || (vec![0.0f32; frame.width], Vec::new()),
        |(sigma, buffer), (row, lift)| {
            let y = frame.y + row;
            noise.row(y, sigma);
            for (k, lift) in lift.iter_mut().enumerate() {
                let x = frame.x + k;
                let value = view.at(x, y);
                let limit = DEPTH * sigma[k];
                // Zéro exact : bord vide d'un empilement ou d'une mosaïque.
                if value == 0.0 || !value.is_finite() || !view.median_above(x, y, value + limit) {
                    continue;
                }
                let level = view.median(x, y, buffer);
                // Un creux aligné avec ses voisins abaisse le niveau attendu : c'est un trait sombre.
                let mut line = 0.0f32;
                for direction in &directions {
                    let mut v = direction.map(|(dx, dy)| {
                        let x = (x as isize + dx).clamp(0, full[0] as isize - 1) as usize;
                        let y = (y as isize + dy).clamp(0, full[1] as isize - 1) as usize;
                        view.at(x, y) - level
                    });
                    v.sort_unstable_by(f32::total_cmp);
                    line = line.min(0.5 * (v[4] + v[5]));
                }
                // La plus basse de huit directions descend d'environ un bruit par simple hasard.
                line = (line + sigma[k]).min(0.0);
                *lift = (level - limit + line - value).max(0.0);
            }
        },
    );
    for c in 0..channels {
        for (y, lift) in lift.chunks_exact(frame.width).enumerate() {
            let start = (frame.y - window.y + y) * window.width + frame.x - window.x;
            for (v, lift) in img.plane_mut(c)[start..start + frame.width].iter_mut().zip(lift) {
                *v += lift;
            }
        }
    }
}
