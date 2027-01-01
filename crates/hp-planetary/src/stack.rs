//! Empilement planétaire linéaire. Les coordonnées source sont (x + dx, y + dy).
use crate::global::{Guide, Shift};
use crate::local::Field;
use crate::quality::{Analysis, Error};
use crate::selection::Selection;
use crate::video::{Format, Frame, VideoReader};
use hp_core::{Image, Job};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Options {
    pub selection: Selection,
    pub local: bool,
    pub weighted: bool,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Contribution {
    pub index: u32,
    pub weight: f64,
    pub shift: Shift,
    pub field: Option<Field>,
}

#[derive(Debug)]
pub struct Stack {
    pub image: Image,
    pub coverage: Vec<u32>,
    pub reference: u32,
    pub contributions: Vec<Contribution>,
    pub options: Options,
}

// Un canal mono ou trois canaux entrelacés dans l'ordre RVB. Le dématriçage
// conserve la fraction de chaque moyenne, sans passer par l'aperçu 8 bits.
pub(crate) fn decode(frame: &Frame, swap: bool, job: &Job) -> Result<Vec<f32>, Error> {
    let bytes = frame.bytes();
    match frame.format {
        Format::Mono8 => Ok(bytes.iter().map(|&v| v as f32 / 255.).collect()),
        Format::Mono16 => Ok(frame.mono16(swap).unwrap().map(|v| v as f32 / 65535.).collect()),
        Format::Bgr8 => Ok(bytes
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [p[2], p[1], p[0]])
            .map(|v| v as f32 / 255.)
            .collect()),
        Format::Rgb16 | Format::Bgr16 => Ok(frame.rgb16_pixels(swap).flatten().map(|v| v as f32 / 65535.).collect()),
        Format::Rggb8 | Format::Grbg8 | Format::Rggb16 => {
            decode_bayer(frame, swap, 0..frame.width, 0..frame.height, job)
        }
    }
}

// Le motif et les voisins sont toujours repérés dans l’image source, même
// si le classement ne demande que les pixels du cadrage de comparaison.
pub(crate) fn decode_bayer(
    frame: &Frame,
    swap: bool,
    cols: std::ops::Range<usize>,
    rows: std::ops::Range<usize>,
    job: &Job,
) -> Result<Vec<f32>, Error> {
    let bytes = frame.bytes();
    let (w, h) = (frame.width, frame.height);
    let phase = usize::from(frame.format == Format::Grbg8);
    let wide = frame.format == Format::Rggb16;
    let max = if wide { 65535. } else { 255. };
    let mut out = Vec::with_capacity(cols.len() * rows.len() * 3);
    for y in rows {
        if job.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let top = if y == 0 { 1 } else { y - 1 };
        let bottom = if y == h - 1 { h - 2 } else { y + 1 };
        for x in cols.clone() {
            let left = if x == 0 { 1 } else { x - 1 };
            let right = if x == w - 1 { w - 2 } else { x + 1 };
            let p = |x: usize, y: usize| {
                let i = y * w + x;
                if wide {
                    frame.sample16(i, swap) as f32
                } else {
                    bytes[i] as f32
                }
            };
            let v = p(x, y);
            let u = (p(left, y) + p(right, y)) * 0.5;
            let t = (p(x, top) + p(x, bottom)) * 0.5;
            let rgb = match ((x ^ phase) & 1, y & 1) {
                (0, 1) => [t, v, u],
                (1, 0) => [u, v, t],
                (a, _) => {
                    let diag = (p(left, top) + p(left, bottom) + p(right, top) + p(right, bottom)) * 0.25;
                    let green = (u + t) * 0.5;
                    if a == 0 { [v, green, diag] } else { [diag, green, v] }
                }
            };
            out.extend(rgb.map(|v| v / max));
        }
    }
    Ok(out)
}

pub fn stack(reader: &mut impl VideoReader, analysis: &Analysis, options: Options, job: &Job) -> Result<Stack, Error> {
    let d = reader.description();
    let (w, h) = (analysis.width, analysis.height);
    if (w, h, analysis.format, analysis.count) != (d.width as usize, d.height as usize, d.format, d.readable) {
        return Err(Error::Source);
    }
    let mut selected = options.selection.resolve(analysis)?;
    let reference = selected[0];
    let channels = if matches!(d.format, Format::Mono8 | Format::Mono16) {
        1
    } else {
        3
    };
    let len = w * h;
    let nodes = (w.div_ceil(32) + 1) * (h.div_ceil(32) + 1);
    if options.local && nodes * selected.len() > 4_000_000 {
        return Err(Error::Budget);
    }
    if job.is_cancelled() {
        return Err(Error::Cancelled);
    }
    let guide = if options.local {
        let f = reader.frame(reference.index).map_err(|_| Error::Read)?;
        Some(Guide::new(&f, analysis.swap))
    } else {
        None
    };
    // Ordre source stable, y compris si plusieurs notes sont égales.
    selected.sort_by_key(|m| m.index);
    let mut sums = vec![0f64; channels * len];
    let mut weights = vec![0f64; len];
    let mut coverage = vec![0u32; len];
    let mut contributions = Vec::with_capacity(selected.len());
    for (n, m) in selected.iter().enumerate() {
        job.step(n as f32 / selected.len() as f32)
            .map_err(|_| Error::Cancelled)?;
        let frame = reader.frame(m.index).map_err(|_| Error::Read)?;
        let weight = if options.weighted && reference.score > 0. {
            (m.score as f64 / reference.score as f64).max(0.1)
        } else {
            1.
        };
        let shift = Shift {
            dx: m.shift.dx - reference.shift.dx,
            dy: m.shift.dy - reference.shift.dy,
            confidence: m.shift.confidence,
        };
        let field = if let Some(base) = &guide
            && m.index != reference.index
        {
            Some(Field::build(
                base,
                &Guide::new(&frame, analysis.swap),
                reference.disk,
                shift,
                job,
            )?)
        } else {
            None
        };
        let pixels = decode(&frame, analysis.swap, job)?;
        for y in 0..h {
            if job.is_cancelled() {
                return Err(Error::Cancelled);
            }
            for x in 0..w {
                let (dx, dy) = field.as_ref().map_or((shift.dx, shift.dy), |f| f.at(x, y, shift));
                let Some(values) = sample(&pixels, w, h, channels, x as f32 + dx, y as f32 + dy) else {
                    continue;
                };
                let i = y * w + x;
                for c in 0..channels {
                    sums[i + c * len] += values[c] as f64 * weight;
                }
                weights[i] += weight;
                coverage[i] += 1;
            }
        }
        contributions.push(Contribution {
            index: m.index,
            weight,
            shift,
            field,
        });
    }
    let mut image = Image::black(w, h, channels).map_err(|_| Error::Budget)?;
    for (i, p) in image.data_mut().iter_mut().enumerate() {
        let weight = weights[i % len];
        *p = if weight > 0. {
            (sums[i] / weight) as f32
        } else {
            f32::NAN
        };
    }
    job.step(1.).map_err(|_| Error::Cancelled)?;
    Ok(Stack {
        image,
        coverage,
        reference: reference.index,
        contributions,
        options,
    })
}

#[inline]
pub(crate) fn sample(pixels: &[f32], w: usize, h: usize, channels: usize, sx: f32, sy: f32) -> Option<[f32; 3]> {
    if sx < 0. || sy < 0. || sx > (w - 1) as f32 || sy > (h - 1) as f32 {
        return None;
    }
    let (ix, iy) = (sx as usize, sy as usize);
    let (tx, ty) = (sx - ix as f32, sy - iy as f32);
    let a = (iy * w + ix) * channels;
    let b = (iy * w + (ix + 1).min(w - 1)) * channels;
    let step = if iy + 1 < h { w * channels } else { 0 };
    let mut rgb = [0.; 3];
    for c in 0..channels {
        let row = |k: usize| pixels[a + c + k] * (1. - tx) + pixels[b + c + k] * tx;
        let value = row(0) * (1. - ty) + row(step) * ty;
        rgb[c] = value;
    }
    Some(rgb)
}
