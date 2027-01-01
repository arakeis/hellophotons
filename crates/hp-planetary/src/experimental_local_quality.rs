//! Research prototype, opt-in feature. App comparison only; no persisted recipe changes.
//! Each zone selects its own frames. Bilinear node weights form a partition of
//! unity; source pixels are sampled once with the composed displacement.
use crate::global::{Guide, Patch, Shift};
use crate::local::Field;
use crate::quality::{Analysis, Error, Measurement};
use crate::stack::{decode, sample};
use crate::video::{Format, VideoReader};
use hp_core::{Image, Job};
use serde::Serialize;
use std::time::Instant;
mod automatic;
pub use automatic::{Automatic, Zone};

#[derive(Clone, Copy, Serialize)]
pub struct Settings {
    pub percent: usize,
    pub step: usize,
    pub radius: i32,
    /// Optional second mesh: spacing and patch radius, independently selectable.
    pub extra: Option<(usize, i32)>,
    /// Choose positions, window sizes and density from the reference image.
    pub automatic: bool,
    /// Independent source-frame parity, or all source frames.
    pub parity: Option<u32>,
}

#[derive(Serialize)]
pub struct Report {
    pub settings: Settings,
    pub reference: u32,
    pub candidates: usize,
    pub selected_per_node: usize,
    pub reference_indices: Vec<u32>,
    pub indices: Vec<u32>,
    pub cols: usize,
    pub rows: usize,
    pub layers: Vec<Layer>,
    pub active_nodes: Vec<bool>,
    pub local_selected: Vec<Vec<u32>>,
    pub global_selected: Vec<u32>,
    pub fallback_fraction: f64,
    pub changed_fraction: f64,
    pub reference_ms: f64,
    pub automatic: Option<Automatic>,
    pub zones: Vec<Zone>,
}

#[derive(Serialize)]
pub struct Layer {
    pub step: usize,
    pub radius: i32,
    pub cols: usize,
    pub rows: usize,
    pub offset: usize,
}

impl Layer {
    fn coordinates(&self, i: usize) -> (i32, i32) {
        (
            ((i % self.cols) * self.step) as i32,
            ((i / self.cols) * self.step) as i32,
        )
    }
    fn nodes(&self) -> usize {
        self.cols * self.rows
    }
}

pub struct Result {
    /// Global selection, global alignment; global selection, local alignment;
    /// local selection, global alignment; local selection, local alignment.
    pub images: [Image; 4],
    pub report: Report,
}

fn shifted(m: &Measurement, origin: &Measurement) -> Shift {
    Shift {
        dx: m.shift.dx - origin.shift.dx,
        dy: m.shift.dy - origin.shift.dy,
        confidence: m.shift.confidence,
    }
}

fn scalar(g: &Guide, x: f32, y: f32) -> Option<f32> {
    sample(&g.data, g.w, g.h, 1, x, y).map(|p| p[0])
}

// Quality is measured before local resampling, on Bayer-suppressed luminance.
// Normalizing by mean brightness reduces changes caused by transparency.
fn quality(g: &Guide, x: i32, y: i32, radius: i32, shift: Shift) -> Option<f64> {
    let (mut energy, mut light, mut n) = (0., 0., 0usize);
    for py in (y - radius..y + radius).step_by(2) {
        for px in (x - radius..x + radius).step_by(2) {
            let (sx, sy) = (px as f32 + shift.dx, py as f32 + shift.dy);
            let p = scalar(g, sx, sy)? as f64;
            let dx = (scalar(g, sx + 1., sy)? - scalar(g, sx - 1., sy)?) as f64;
            let dy = (scalar(g, sx, sy + 1.)? - scalar(g, sx, sy - 1.)?) as f64;
            energy += dx * dx + dy * dy;
            light += p;
            n += 1;
        }
    }
    let mean = light / n as f64;
    (mean > 0.01).then_some(energy / n as f64 / (mean * mean))
}

fn select(scores: &[Vec<f64>], global: &[bool], active: &[bool], take: usize) -> Vec<Vec<bool>> {
    let mut result = vec![vec![false; active.len()]; scores.len()];
    for (node, &enabled) in active.iter().enumerate() {
        let mut order: Vec<_> = (0..scores.len()).collect();
        // Candidate order is the global ranking: deterministic ties and fallback.
        if enabled {
            order.sort_by(|&a, &b| scores[b][node].total_cmp(&scores[a][node]).then(a.cmp(&b)));
        }
        for (rank, i) in order.into_iter().enumerate() {
            result[i][node] = if enabled { rank < take } else { global[i] };
        }
    }
    result
}

fn neighbours(x: usize, y: usize, step: usize, cols: usize) -> [(usize, f64); 4] {
    let i = y / step * cols + x / step;
    let (u, v) = ((x % step) as f64 / step as f64, (y % step) as f64 / step as f64);
    [
        (i, (1. - u) * (1. - v)),
        (i + 1, u * (1. - v)),
        (i + cols, (1. - u) * v),
        (i + cols + 1, u * v),
    ]
}

struct Accumulator {
    sums: Vec<f64>,
    weights: Vec<f64>,
}
impl Accumulator {
    fn new(len: usize, channels: usize) -> Self {
        Self {
            sums: vec![0.; len * channels],
            weights: vec![0.; len],
        }
    }
    fn add(&mut self, i: usize, p: [f32; 3], weight: f64, len: usize, channels: usize) {
        for (c, value) in p.iter().enumerate().take(channels) {
            self.sums[i + c * len] += *value as f64 * weight;
        }
        self.weights[i] += weight;
    }
    fn finish(self, w: usize, h: usize, channels: usize) -> Image {
        let data = self
            .sums
            .iter()
            .enumerate()
            .map(|(i, &s)| {
                let weight = self.weights[i % (w * h)];
                if weight > 0. { (s / weight) as f32 } else { f32::NAN }
            })
            .collect();
        Image::from_planes(w, h, channels, data).expect("validated allocation")
    }
}

pub fn run(
    reader: &mut impl VideoReader,
    a: &Analysis,
    settings: Settings,
    job: &Job,
) -> std::result::Result<Result, Error> {
    run_inner(reader, a, settings, None, job)
}

/// The app comparison respects exclusions without promoting extra global frames.
/// Selection resolves the percentage on the original ranking, before exclusions.
/// The local candidate pool excludes these frames as well. This is separate from
/// native Stack/provenance until the experimental recipe can be saved faithfully.
pub fn run_excluding(
    reader: &mut impl VideoReader,
    a: &Analysis,
    settings: Settings,
    exclude: &[u32],
    job: &Job,
) -> std::result::Result<Result, Error> {
    if exclude.is_empty() {
        return run(reader, a, settings, job);
    }
    if settings.parity.is_some() || !(1..=100).contains(&settings.percent) {
        return Err(Error::Selection);
    }
    let selection = crate::selection::Selection {
        percent: settings.percent as u8,
        exclude: exclude.to_vec(),
        include: vec![],
    };
    let take = selection.resolve(a)?.len();
    let excluded: std::collections::BTreeSet<_> = exclude.iter().copied().collect();
    // Internal view only, never persisted as an Analysis checkpoint: its source
    // count still validates the reader while its ranked pool omits exclusions.
    let filtered = Analysis {
        ranked: a
            .ranked
            .iter()
            .filter(|m| !excluded.contains(&m.index))
            .map(|m| Measurement {
                index: m.index,
                disk: m.disk,
                score: m.score,
                shift: m.shift,
            })
            .collect(),
        rejected: a.rejected.clone(),
        width: a.width,
        height: a.height,
        swap: a.swap,
        format: a.format,
        count: a.count,
        anchor: a.anchor,
    };
    run_inner(reader, &filtered, settings, Some(take), job)
}

fn run_inner(
    reader: &mut impl VideoReader,
    a: &Analysis,
    settings: Settings,
    take_override: Option<usize>,
    job: &Job,
) -> std::result::Result<Result, Error> {
    let Settings {
        percent,
        step,
        radius,
        extra,
        automatic,
        parity,
    } = settings;
    if !(1..=100).contains(&percent)
        || !(16..=128).contains(&step)
        || !(12..=64).contains(&radius)
        || extra.is_some_and(|(s, r)| !(16..=128).contains(&s) || !(12..=64).contains(&r))
        || parity.is_some_and(|p| p > 1)
    {
        return Err(Error::Selection);
    }
    let d = reader.description();
    if (d.width as usize, d.height as usize, d.format, d.readable) != (a.width, a.height, a.format, a.count) {
        return Err(Error::Source);
    }
    let frames: Vec<_> = a
        .ranked
        .iter()
        .filter(|m| parity.is_none_or(|p| m.index % 2 == p))
        .collect();
    if frames.len() < 4 {
        return Err(Error::Empty);
    }
    let (w, h) = (a.width, a.height);
    let channels = if matches!(a.format, Format::Mono8 | Format::Mono16) {
        1
    } else {
        3
    };
    let (cols, rows) = (w.div_ceil(step) + 1, h.div_ceil(step) + 1);
    let mut layers = vec![Layer {
        step,
        radius,
        cols,
        rows,
        offset: 0,
    }];
    if let Some((step, radius)) = extra {
        layers.push(Layer {
            step,
            radius,
            cols: w.div_ceil(step) + 1,
            rows: h.div_ceil(step) + 1,
            offset: cols * rows,
        });
    }
    let nodes = layers.iter().map(Layer::nodes).sum::<usize>();
    if frames.len() * nodes > 4_000_000 {
        return Err(Error::Budget);
    }
    let origin = &a.ranked[0]; // One coordinate system only; no shared reference pixels.
    let take = take_override.unwrap_or((frames.len() * percent).div_ceil(100));
    if take == 0 || take > frames.len() {
        return Err(Error::Selection);
    }
    let global: Vec<_> = (0..frames.len()).map(|i| i < take).collect();
    let reference_count = (frames.len() / 10).max(1);
    let reference_indices = frames[..reference_count].iter().map(|m| m.index).collect();
    let reference_start = Instant::now();
    let mut reference = Guide {
        w,
        h,
        data: vec![0.; w * h],
    };
    let mut counts = vec![0usize; w * h];
    for m in &frames[..reference_count] {
        if job.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let image = Guide::new(&reader.frame(m.index).map_err(|_| Error::Read)?, a.swap);
        let shift = shifted(m, origin);
        for y in 0..h {
            for x in 0..w {
                if let Some(p) = scalar(&image, x as f32 + shift.dx, y as f32 + shift.dy) {
                    reference.data[y * w + x] += p;
                    counts[y * w + x] += 1;
                }
            }
        }
    }
    for (p, n) in reference.data.iter_mut().zip(counts) {
        if n > 0 {
            *p /= n as f32;
        }
    }
    let reference_ms = reference_start.elapsed().as_secs_f64() * 1000.;
    if automatic {
        return automatic::run(
            reader,
            a,
            &frames,
            &reference,
            (reference_indices, reference_ms, take),
            settings,
            job,
        );
    }
    let disk = origin.disk;
    let active: Vec<_> = layers
        .iter()
        .flat_map(|layer| {
            (0..layer.nodes()).map(|i| {
                let (x, y) = layer.coordinates(i);
                let radius = layer.radius;
                let near = (x as f32 - disk.x).hypot(y as f32 - disk.y) <= disk.preview_half as f32;
                near && x > radius + 3
                    && y > radius + 3
                    && x + radius + 3 < w as i32
                    && y + radius + 3 < h as i32
                    && quality(&reference, x, y, radius, Shift::default()).is_some_and(|q| q > 0.00001)
            })
        })
        .collect();
    let mut fields = Vec::new();
    let mut scores = vec![vec![f64::NEG_INFINITY; nodes]; frames.len()];
    let mut fallback = 0usize;
    for (k, m) in frames.iter().enumerate() {
        job.step(0.45 * k as f32 / frames.len() as f32)
            .map_err(|_| Error::Cancelled)?;
        let g = Guide::new(&reader.frame(m.index).map_err(|_| Error::Read)?, a.swap);
        let shift = shifted(m, origin);
        let mut frame_fields = Vec::new();
        for layer in &layers {
            let mut field = Field {
                step: layer.step,
                cols: layer.cols,
                nodes: vec![None; layer.nodes()],
            };
            for (i, node) in field.nodes.iter_mut().enumerate() {
                let index = layer.offset + i;
                if !active[index] {
                    continue;
                }
                let (x, y) = layer.coordinates(i);
                let radius = layer.radius;
                *node = Patch { x, y, radius, step: 2 }
                    .track(&reference, &g, shift, 2)
                    .filter(|s| s.confidence >= 0.85 && (s.dx - shift.dx).hypot(s.dy - shift.dy) <= 1.5);
                fallback += usize::from(node.is_none());
                scores[k][index] = quality(&g, x, y, radius, shift).unwrap_or(f64::NEG_INFINITY);
            }
            frame_fields.push(field);
        }
        fields.push(frame_fields);
    }
    // A zone with missing data in any candidate keeps the global selection.
    let active: Vec<_> = active
        .iter()
        .enumerate()
        .map(|(i, &v)| v && scores.iter().all(|row| row[i].is_finite()))
        .collect();
    let chosen = select(&scores, &global, &active, take);
    let enabled = active.iter().filter(|&&b| b).count();
    let changed = chosen
        .iter()
        .zip(&global)
        .map(|(row, &g)| row.iter().zip(&active).filter(|(v, on)| **on && **v != g).count())
        .sum::<usize>();
    let mut sums: [Accumulator; 4] = std::array::from_fn(|_| Accumulator::new(w * h, channels));
    // Stable source order, independent of global or local rank.
    let mut order: Vec<_> = (0..frames.len()).collect();
    order.sort_by_key(|&k| frames[k].index);
    for (n, &k) in order.iter().enumerate() {
        job.step(0.45 + 0.55 * n as f32 / frames.len() as f32)
            .map_err(|_| Error::Cancelled)?;
        if !global[k] && !chosen[k].iter().any(|&v| v) {
            continue;
        }
        let pixels = decode(&reader.frame(frames[k].index).map_err(|_| Error::Read)?, a.swap, job)?;
        let shift = shifted(frames[k], origin);
        for y in 0..h {
            if job.is_cancelled() {
                return Err(Error::Cancelled);
            }
            for x in 0..w {
                let i = y * w + x;
                let mut weight = 0.;
                for layer in &layers {
                    weight += neighbours(x, y, layer.step, layer.cols)
                        .iter()
                        .filter(|&&(node, _)| chosen[k][layer.offset + node])
                        .map(|&(_, v)| v)
                        .sum::<f64>();
                }
                weight /= layers.len() as f64;
                if !global[k] && weight == 0. {
                    continue;
                }
                let (mut dx, mut dy) = (0., 0.);
                for field in &fields[k] {
                    let (sx, sy) = field.at(x, y, shift);
                    dx += sx;
                    dy += sy;
                }
                dx /= layers.len() as f32;
                dy /= layers.len() as f32;
                let raw = sample(&pixels, w, h, channels, x as f32 + shift.dx, y as f32 + shift.dy);
                let local = sample(&pixels, w, h, channels, x as f32 + dx, y as f32 + dy);
                if global[k] {
                    if let Some(p) = raw {
                        sums[0].add(i, p, 1., w * h, channels);
                    }
                    if let Some(p) = local {
                        sums[1].add(i, p, 1., w * h, channels);
                    }
                }
                if weight > 0. {
                    if let Some(p) = raw {
                        sums[2].add(i, p, weight, w * h, channels);
                    }
                    if let Some(p) = local {
                        sums[3].add(i, p, weight, w * h, channels);
                    }
                }
            }
        }
    }
    let local_selected = (0..nodes)
        .map(|i| {
            frames
                .iter()
                .enumerate()
                .filter(|(k, _)| chosen[*k][i])
                .map(|(_, m)| m.index)
                .collect()
        })
        .collect();
    Ok(Result {
        images: sums.map(|s| s.finish(w, h, channels)),
        report: Report {
            settings,
            reference: origin.index,
            candidates: frames.len(),
            selected_per_node: take,
            reference_indices,
            indices: frames.iter().map(|m| m.index).collect(),
            cols,
            rows,
            layers,
            active_nodes: active,
            local_selected,
            global_selected: frames[..take].iter().map(|m| m.index).collect(),
            fallback_fraction: fallback as f64 / (frames.len() * enabled.max(1)) as f64,
            changed_fraction: changed as f64 / (frames.len() * enabled.max(1)) as f64,
            reference_ms,
            automatic: None,
            zones: vec![],
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn each_zone_selects_its_sharpest_frames_and_background_keeps_global() {
        let scores = vec![vec![9., 1., 0.], vec![8., 2., 0.], vec![2., 8., 0.], vec![1., 9., 0.]];
        let selected = select(&scores, &[true, true, false, false], &[true, true, false], 2);
        assert_eq!(
            selected,
            vec![
                vec![true, false, true],
                vec![true, false, true],
                vec![false, true, false],
                vec![false, true, false]
            ]
        );
    }
    #[test]
    fn blend_preserves_constant_signal_and_selected_exposure_across_boundaries() {
        let scores = vec![vec![9., 1., 2., 8.], vec![1., 9., 8., 2.]];
        let chosen = select(&scores, &[true, false], &[true; 4], 1);
        for y in 0..32 {
            for x in 0..32 {
                let weights: Vec<f64> = chosen
                    .iter()
                    .map(|row| {
                        neighbours(x, y, 32, 2)
                            .iter()
                            .filter(|&&(i, _)| row[i])
                            .map(|&(_, w)| w)
                            .sum()
                    })
                    .collect();
                assert!((weights.iter().sum::<f64>() - 1.).abs() < 1e-12);
                let mut s = Accumulator::new(1, 1);
                for weight in weights {
                    s.add(0, [0.25, 0., 0.], weight, 1, 1);
                }
                assert_eq!(s.finish(1, 1, 1).data(), &[0.25]);
            }
        }
    }
}
