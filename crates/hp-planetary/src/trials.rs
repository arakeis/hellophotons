//! Six aperçus emboîtés. Un seul décodage par image, deux sommes par rang pair/impair.
use crate::{
    Preview,
    quality::{Analysis, Error},
    stack::{decode, decode_bayer, sample},
    video::{Format, VideoReader},
};
use hp_core::Job;
use serde::Serialize;

pub const RATES: [u8; 6] = [5, 10, 25, 50, 75, 100];

#[derive(Serialize)]
pub struct Trial {
    pub rate: u8,
    pub frames: usize,
    pub detail: f64,
    pub grain: f64,
    #[serde(skip)]
    pub preview: Preview,
}

#[derive(Default, Clone, Copy)]
struct Pixel {
    sum: [f64; 3],
    count: usize,
}

impl Pixel {
    fn add(&mut self, value: [f32; 3]) {
        for (sum, v) in self.sum.iter_mut().zip(value) {
            *sum += f64::from(v);
        }
        self.count += 1;
    }

    fn light(&self) -> f64 {
        (0.299 * self.sum[0] + 0.587 * self.sum[1] + 0.114 * self.sum[2]) / self.count.max(1) as f64
    }
}

// Lissage séparable avant de comparer les gradients. On ignore la bordure du filtre.
fn smooth(mut values: Vec<f64>, w: usize) -> Vec<f64> {
    let weights = [1., 8., 28., 56., 70., 56., 28., 8., 1.];
    let mut out = vec![0.; values.len()];
    for step in [1, w] {
        for i in 4 * step..values.len() - 4 * step {
            out[i] = weights
                .iter()
                .enumerate()
                .map(|(k, a)| a * values[i - 4 * step + k * step])
                .sum::<f64>()
                / 256.;
        }
        std::mem::swap(&mut values, &mut out);
    }
    values
}

fn measure(pixels: &[[Pixel; 2]], side: usize, radius: usize, n: usize) -> Result<(f64, f64), Error> {
    let half = (radius * 3 / 5).min(side / 2 - 5);
    // Inclure le support du lissage et des différences centrées dans la vérification.
    let margin = side / 2 - half - 5;
    for row in pixels.chunks_exact(side).skip(margin).take(side - 2 * margin) {
        if row[margin..side - margin].iter().any(|[a, b]| a.count + b.count != n) {
            return Err(Error::Selection);
        }
    }
    let [a, b] = [0, 1].map(|j| smooth(pixels.iter().map(|p| p[j].light()).collect(), side));
    let mut power = 0.;
    let mut noise = 0.;
    let mut light = 0.;
    let mut count = 0.;
    // Deux groupes déséquilibrés d'une image au plus. Ramener le bruit à celui de leur moyenne.
    let factor = (n / 2) as f64 * n.div_ceil(2) as f64 / (n as f64).powi(2);
    for y in side / 2 - half..side / 2 + half {
        for x in side / 2 - half..side / 2 + half {
            let i = y * side + x;
            let [u, v] = pixels[i];
            light += (u.light() + v.light()) * 0.5;
            for step in [1, side] {
                power += (a[i + step] - a[i - step]) * (b[i + step] - b[i - step]) * 0.25;
            }
            noise += (u.light() - v.light() - (a[i] - b[i])).powi(2) * factor;
            count += 1.;
        }
    }
    if light <= 0. || !light.is_finite() || !power.is_finite() || !noise.is_finite() {
        return Err(Error::Selection);
    }
    Ok(((power.max(0.) * count).sqrt() / light, (noise * count).sqrt() / light))
}

/// Calcul exploratoire sur le cadrage central. La pile finale reste calculée en plein champ.
pub fn compare(reader: &mut impl VideoReader, analysis: &Analysis, job: &Job) -> Result<Vec<Trial>, Error> {
    compare_excluding(reader, analysis, &[], job)
}

pub fn compare_excluding(
    reader: &mut impl VideoReader,
    analysis: &Analysis,
    exclude: &[u32],
    job: &Job,
) -> Result<Vec<Trial>, Error> {
    let d = reader.description();
    let (w, h) = (analysis.width, analysis.height);
    if (w, h, analysis.format, analysis.count) != (d.width as usize, d.height as usize, d.format, d.readable) {
        return Err(Error::Source);
    }
    let bayer = matches!(d.format, Format::Rggb8 | Format::Grbg8);
    let excluded: std::collections::BTreeSet<_> = exclude.iter().copied().collect();
    let usable = analysis.ranked();
    let included = |m: &&crate::quality::Measurement| !excluded.contains(&m.index);
    let counts = RATES.map(|p| {
        usable
            .iter()
            .take((usable.len() * p as usize).div_ceil(100))
            .filter(included)
            .count()
    });
    let ranked: Vec<_> = usable.iter().filter(included).collect();
    let n = ranked.len();
    if n + exclude.len() != usable.len() {
        return Err(Error::Selection);
    }
    if counts[0] < 2 || counts.windows(2).any(|p| p[0] == p[1]) {
        return Err(Error::Selection);
    }
    let first = &ranked[0];
    let radius = first.disk.radius.round() as usize;
    // Une exclusion peut déplacer le centre de référence, sans changer l'échelle du tri.
    let half = usable[0].disk.preview_half;
    let side = 2 * half;
    let channels = if matches!(d.format, Format::Mono8 | Format::Mono16) {
        1
    } else {
        3
    };
    let mut pixels = vec![[Pixel::default(); 2]; side * side];
    let mut trials = Vec::new();
    for (rank, m) in ranked.iter().enumerate() {
        job.step(rank as f32 / n as f32).map_err(|_| Error::Cancelled)?;
        let frame = reader.frame(m.index).map_err(|_| Error::Read)?;
        let dx = m.shift.dx - first.shift.dx;
        let dy = m.shift.dy - first.shift.dy;
        // La grille source avance d’un pixel par point. Ajouter le voisin
        // droit et inférieur requis par l’interpolation bilinéaire.
        let bounds = |center: f32, shift: f32, limit: usize| {
            let lo = (center.round() - half as f32 + shift).floor();
            let hi = (center.round() + (side - 1) as f32 - half as f32 + shift).floor() + 2.;
            (lo as usize).min(limit)..(hi as usize).min(limit)
        };
        let (cols, rows) = if bayer {
            (bounds(first.disk.x, dx, w), bounds(first.disk.y, dy, h))
        } else {
            (0..w, 0..h)
        };
        if cols.is_empty() || rows.is_empty() {
            return Err(Error::Selection);
        }
        let decoded = if bayer {
            decode_bayer(&frame, cols.clone(), rows.clone(), job)?
        } else {
            decode(&frame, analysis.swap, job)?
        };
        for y in 0..side {
            if job.is_cancelled() {
                return Err(Error::Cancelled);
            }
            let sy = first.disk.y.round() + y as f32 - half as f32 + dy;
            for x in 0..side {
                let sx = first.disk.x.round() + x as f32 - half as f32 + dx;
                if let Some(mut rgb) = sample(
                    &decoded,
                    cols.len(),
                    rows.len(),
                    channels,
                    sx - cols.start as f32,
                    sy - rows.start as f32,
                ) {
                    if channels == 1 {
                        rgb = [rgb[0]; 3]
                    }
                    pixels[y * side + x][rank % 2].add(rgb);
                }
            }
        }
        let frames = rank + 1;
        if frames == counts[trials.len()] {
            let (detail, grain) = measure(&pixels, side, radius, frames)?;
            let mut rgb = Vec::with_capacity(side * side * 3);
            for [a, b] in &pixels {
                for c in 0..3 {
                    rgb.push(((a.sum[c] + b.sum[c]) * 255. / (a.count + b.count).max(1) as f64).round() as u8);
                }
            }
            trials.push(Trial {
                rate: RATES[trials.len()],
                frames,
                detail,
                grain,
                preview: Preview {
                    width: side as u32,
                    height: side as u32,
                    rgb,
                },
            });
        }
    }
    job.step(1.).map_err(|_| Error::Cancelled)?;
    Ok(trials)
}
