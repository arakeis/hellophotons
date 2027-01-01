//! Les déplacements indiquent où lire la source pour un pixel de la référence.
//! Corrélation normalisée et ajustement parabolique : méthode et seuils expérimentaux
//! HelloPhotons dans docs/PLAN-PLANETAIRE-V2-P2.md. Les comparaisons P0 ne sont pas
//! une attribution de l'algorithme aux logiciels témoins.
use crate::video::{Format, Frame};
use serde::Serialize;

#[derive(Clone, Copy, Debug, Default, Serialize, serde::Deserialize)]
pub struct Shift {
    pub dx: f32,
    pub dy: f32,
    pub confidence: f32,
}

pub(crate) struct Guide {
    pub w: usize,
    pub h: usize,
    pub data: Vec<f32>,
}

impl Guide {
    // Filtre binomial séparable avant la mesure : il annule la fréquence de la
    // mosaïque Bayer, sans arrondir les données 16 bits ni déplacer les pixels.
    pub fn new(frame: &Frame, swap: bool) -> Self {
        let (w, h) = (frame.width, frame.height);
        let mut data: Vec<f32> = match frame.format {
            Format::Mono16 | Format::Rggb16 => frame.samples16(swap).map(|x| x as f32 / 65535.).collect(),
            Format::Rgb16 | Format::Bgr16 => frame
                .rgb16_pixels(swap)
                .map(|[r, g, b]| (r as f32 + 2. * g as f32 + b as f32) / (4. * 65535.))
                .collect(),
            Format::Bgr8 => frame
                .bytes()
                .as_chunks::<3>()
                .0
                .iter()
                .map(|p| (p[0] as f32 + 2. * p[1] as f32 + p[2] as f32) / 1020.)
                .collect(),
            _ => frame.bytes().iter().map(|&x| x as f32 / 255.).collect(),
        };
        let mut tmp = vec![0.; w * h];
        let blur = |v: &[f32], i: usize, s: usize| {
            (v[i - 2 * s] + v[i + 2 * s] + 4. * (v[i - s] + v[i + s]) + 6. * v[i]) / 16.
        };
        for y in 0..h {
            for x in 2..w - 2 {
                let i = y * w + x;
                tmp[i] = blur(&data, i, 1);
            }
        }
        for (i, value) in data.iter_mut().enumerate().take((h - 2) * w).skip(2 * w) {
            *value = blur(&tmp, i, w);
        }
        Self { w, h, data }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Patch {
    pub x: i32,
    pub y: i32,
    pub radius: i32,
    pub step: usize,
}

impl Patch {
    // Corrélation normalisée sur le même support pour tous les candidats.
    pub fn track(self, base: &Guide, image: &Guide, seed: Shift, range: i32) -> Option<Shift> {
        let (sx, sy) = (seed.dx.round() as i32, seed.dy.round() as i32);
        let w = base.w as i32;
        let h = base.h as i32;
        let start_x = (self.x - self.radius).max(2).max(2 + range - sx);
        let start_y = (self.y - self.radius).max(2).max(2 + range - sy);
        let end_x = (self.x + self.radius).min(w - 2).min(w - 2 - range - sx);
        let end_y = (self.y + self.radius).min(h - 2).min(h - 2 - range - sy);
        if end_x - start_x < self.radius || end_y - start_y < self.radius {
            return None;
        }
        let score = |dx: i32, dy: i32| {
            let (mut aa, mut bb, mut ab, mut a, mut b, mut n) = (0f64, 0f64, 0f64, 0f64, 0f64, 0f64);
            for y in (start_y..end_y).step_by(self.step) {
                for x in (start_x..end_x).step_by(self.step) {
                    let p = base.data[(y * w + x) as usize] as f64;
                    let q = image.data[((y + dy) * w + x + dx) as usize] as f64;
                    a += p;
                    b += q;
                    aa += p * p;
                    bb += q * q;
                    ab += p * q;
                    n += 1.;
                }
            }
            let (va, vb) = (aa - a * a / n, bb - b * b / n);
            if va < n * 1e-6 || vb < n * 1e-6 {
                return -1.;
            }
            ((ab - a * b / n) / (va * vb).sqrt()).clamp(-1., 1.)
        };
        let mut best = (-1., sx, sy);
        for y in sy - range..=sy + range {
            for x in sx - range..=sx + range {
                let value = score(x, y);
                if value > best.0 {
                    best = (value, x, y);
                }
            }
        }
        let (c, x, y) = best;
        if c < 0.65 || (x - sx).abs() == range || (y - sy).abs() == range {
            return None;
        }
        let peak = |l: f64, r: f64| {
            let d = l + r - 2. * c;
            if d >= -1e-8 {
                0.
            } else {
                ((l - r) / (2. * d)).clamp(-0.5, 0.5) as f32
            }
        };
        Some(Shift {
            dx: x as f32 + peak(score(x - 1, y), score(x + 1, y)),
            dy: y as f32 + peak(score(x, y - 1), score(x, y + 1)),
            confidence: c as f32,
        })
    }
}
