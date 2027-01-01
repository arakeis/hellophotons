//! Fast reference-based AP placement. Research prototype, not an optical seeing estimator.
//!
//! Consulted sources and the boundary of this implementation:
//! - Shi & Tomasi, CVPR 1994, doi:10.1109/CVPR.1994.323794: retain the smaller
//!   eigenvalue of the gradient matrix, so a bright straight edge alone is not
//!   mistaken for a feature that determines both displacement components.
//! - Bretzner & Lindeberg, CVIU 1998, doi:10.1006/cviu.1998.0650,
//!   https://people.kth.se/~tony/papers/BreLin98-CVIU.pdf: motivates adapting
//!   correlation support to local structure. NOT reproduced: Gaussian
//!   scale-space extrema, temporal scale matching and full corner/blob tracker.
//!   For speed we test four box supports using summed gradient matrices and
//!   retain the smallest support meeting a reliability proxy. These thresholds,
//!   spacing and coverage policy are HelloPhotons heuristics, not their theorem.
//! - Löfdahl 2010, https://arxiv.org/abs/1009.3401: shift accuracy depends on
//!   field size, noise and blur. His solar Shack-Hartmann/SDF experiments are
//!   not a validation of our planetary NCC tracker. We keep the original NCC
//!   tracker here to avoid changing the correlation metric alongside geometry; its peak
//!   interpolation and correlation metric is deferred.
//! - Popowicz et al. 2017, doi:10.1007/s11207-017-1211-3: quality ranking and
//!   trackability are different questions. Their 36-metric comparison informs
//!   a later ranking study; MFGS/HSM/DCT are NOT silently substituted here.
//! - Hirsch et al. 2011, doi:10.1051/0004-6361/200913955, and Bian et al. 2024,
//!   doi:10.1088/1538-3873/ad96e3: motivate local support and distinguish lucky
//!   selection from blind deconvolution. No PSF inference or deconvolution here.
//! - Denker et al. 2018, https://arxiv.org/abs/1802.00760: solar quality/AO
//!   context consulted, not assumed for these planetary captures. Mackay 2013,
//!   https://arxiv.org/abs/1303.5108: Fourier-domain selection is deferred; it
//!   changes the reconstruction rather than just choosing spatial AP support.
//! - An adaptive lucky imaging method..., doi:10.1049/ipr2.13312 (2024/25):
//!   consulted but its learned turbulence classification and GAN restoration
//!   are excluded: latency, external training and generated-detail evaluation
//!   would confound this experiment.
//! - AutoStakkert manual and PSS README (links in RECHERCHE.md): technical
//!   references for overlap, brightness/structure gates and local selection,
//!   not scientific proofs of our automatic size choice. No third-party code
//!   copied. Dauvergne's RCE2026 slides are software context, not an algorithm.

use super::{Accumulator, Report, Result, Settings, quality, select, shifted};
use crate::global::{Guide, Patch};
use crate::quality::{Analysis, Disk, Error, Measurement};
use crate::stack::{decode, sample};
use crate::video::{Format, VideoReader};
use hp_core::Job;
use serde::Serialize;
use std::time::Instant;

const SIZES: [usize; 4] = [24, 40, 64, 96];
const MAX_ZONES: usize = 192;
const PRECISION: f64 = 0.15;

#[derive(Clone, Debug, Serialize)]
pub struct Zone {
    pub index: usize,
    pub x: usize,
    pub y: usize,
    pub size: usize,
    pub information: f64,
    pub predicted_error: f64,
}
#[derive(Serialize)]
pub struct Automatic {
    pub method: &'static str,
    pub placement_ms: f64,
    pub mapping_ms: f64,
    pub reference_noise_proxy: f64,
    pub per_frame_noise_proxy: f64,
    pub target_precision_proxy: f64,
    pub examined_centres: usize,
    pub proposed_zones: usize,
    pub cap_reached: bool,
    pub covered_signal_fraction: f64,
}

// Four summed-area planes let every window query cost four reads per plane,
// rather than rescanning all candidate patches. O(image pixels) preparation,
// O(candidate centres × four sizes) window tests. Box weighting is explicitly
// an approximation, not the Gaussian scale-space construction of BreLin98.
struct Moments {
    w: usize,
    planes: Vec<[f64; 4]>,
}
impl Moments {
    fn new(g: &Guide) -> Self {
        let w = g.w + 1;
        let mut planes = vec![[0.; 4]; w * (g.h + 1)];
        for y in 1..g.h - 1 {
            let mut row = [0.; 4];
            for x in 1..g.w - 1 {
                let i = y * g.w + x;
                let dx = (g.data[i + 1] - g.data[i - 1]) as f64 * 0.5;
                let dy = (g.data[i + g.w] - g.data[i - g.w]) as f64 * 0.5;
                let values = [g.data[i] as f64, dx * dx, dx * dy, dy * dy];
                for k in 0..4 {
                    row[k] += values[k];
                    planes[(y + 1) * w + x + 1][k] = planes[y * w + x + 1][k] + row[k];
                }
            }
        }
        Self { w, planes }
    }
    fn window(&self, x: usize, y: usize, r: usize) -> [f64; 4] {
        let [a, b, c, d] = [
            (y - r) * self.w + x - r,
            (y - r) * self.w + x + r,
            (y + r) * self.w + x - r,
            (y + r) * self.w + x + r,
        ]
        .map(|i| self.planes[i]);
        std::array::from_fn(|k| d[k] + a[k] - b[k] - c[k])
    }
}

fn noise(g: &Guide, peak: f64, reference_count: usize) -> (f64, f64) {
    // Robust diagonal high-pass, with an explicit signal-relative floor.
    // sqrt(N) is a proxy for the noise of a contributing frame: interpolation
    // and the Bayer-suppression filter correlate noise, so this is not a camera
    // noise calibration or a formal uncertainty bound on an NCC shift.
    let mut hh = Vec::new();
    for y in (3..g.h - 3).step_by(4) {
        for x in (3..g.w - 3).step_by(4) {
            let i = y * g.w + x;
            if (g.data[i] as f64) < peak * 0.05 {
                hh.push(((g.data[i] - g.data[i + 1] - g.data[i + g.w] + g.data[i + g.w + 1]) * 0.5).abs() as f64);
            }
        }
    }
    // A close-up can contain no dark sky. Falling back to a zero-noise
    // estimate would turn noise into "good features". Whole-field MAD is
    // conservative in that case: genuine fine texture may inflate the proxy,
    // so more/larger support can be required. This is not a seeing measurement.
    if hh.len() < 32 {
        hh.clear();
        for y in (3..g.h - 3).step_by(4) {
            for x in (3..g.w - 3).step_by(4) {
                let i = y * g.w + x;
                hh.push(((g.data[i] - g.data[i + 1] - g.data[i + g.w] + g.data[i + g.w + 1]) * 0.5).abs() as f64);
            }
        }
    }
    let reference = if hh.is_empty() {
        0.
    } else {
        let mid = hh.len() / 2;
        *hh.select_nth_unstable_by(mid, f64::total_cmp).1 * 1.4826
    };
    (
        reference,
        (reference * (reference_count as f64).sqrt()).max(peak * 0.003),
    )
}

fn place(
    g: &Guide,
    disk: Disk,
    reference_count: usize,
    border: [usize; 4],
    job: &Job,
) -> std::result::Result<(Vec<Zone>, Automatic), Error> {
    let clock = Instant::now();
    let peak = g.data.iter().copied().fold(0., f32::max) as f64;
    let (reference_noise, frame_noise) = noise(g, peak, reference_count);
    let mut result = Automatic {
        method: "gradient-matrix/minimum-reliable-box-v1",
        placement_ms: 0.,
        mapping_ms: 0.,
        reference_noise_proxy: reference_noise,
        per_frame_noise_proxy: frame_noise,
        target_precision_proxy: PRECISION,
        examined_centres: 0,
        proposed_zones: 0,
        cap_reached: false,
        covered_signal_fraction: 0.,
    };
    let moments = Moments::new(g);
    let mut candidates = Vec::new();
    for y in (16..g.h.saturating_sub(16)).step_by(8) {
        if job.is_cancelled() {
            return Err(Error::Cancelled);
        }
        for x in (16..g.w.saturating_sub(16)).step_by(8) {
            if peak <= 0.
                || (g.data[y * g.w + x] as f64) < peak * 0.12
                || (x as f32 - disk.x).hypot(y as f32 - disk.y) > disk.preview_half as f32
            {
                continue;
            }
            result.examined_centres += 1;
            for size in SIZES {
                let r = size / 2;
                if x < r + border[0] || y < r + border[1] || x + r + border[2] >= g.w || y + r + border[3] >= g.h {
                    continue;
                }
                let [light, xx, xy, yy] = moments.window(x, y, r);
                let area = (size * size) as f64;
                let mean = light / area;
                let trace = xx + yy;
                let eigen = ((trace - ((xx - yy).powi(2) + 4. * xy * xy).sqrt()) * 0.5).max(0.);
                // Shi–Tomasi supplies the two-direction criterion. The numeric
                // gates below are our bounded, testable engineering choices.
                // Large patches are tried only if a smaller one cannot reach
                // the chosen error proxy; no promise of optical optimality.
                let error = frame_noise / eigen.max(1e-30).sqrt();
                if mean < peak * 0.06
                    || eigen < trace * 0.015
                    || eigen / area < frame_noise.powi(2) * 0.06
                    || error > PRECISION
                {
                    continue;
                }
                let information = (eigen / area).sqrt() / mean.max(1e-12);
                candidates.push(Zone {
                    index: 0,
                    x,
                    y,
                    size,
                    information,
                    predicted_error: error,
                });
                break;
            }
        }
    }
    // Score-dependent non-maximum suppression, with spacing proportional to
    // support, gives an image-dependent count rather than a requested N.
    // The 0.65 factor and 192-AP cap are ours: overlap/latency controls, not
    // coefficients taken from Shi–Tomasi or an estimate of isoplanatic angle.
    candidates.sort_by(|a, b| {
        b.information
            .total_cmp(&a.information)
            .then(a.y.cmp(&b.y))
            .then(a.x.cmp(&b.x))
    });
    let mut zones: Vec<Zone> = Vec::new();
    for mut c in candidates {
        if zones.iter().any(|z| {
            ((z.x as f64 - c.x as f64).powi(2) + (z.y as f64 - c.y as f64).powi(2)).sqrt()
                < 0.65 * z.size.min(c.size) as f64
        }) {
            continue;
        }
        c.index = zones.len();
        zones.push(c);
        if zones.len() == MAX_ZONES {
            result.cap_reached = true;
            break;
        }
    }
    zones.sort_by_key(|z| (z.size, z.y, z.x));
    for (i, z) in zones.iter_mut().enumerate() {
        z.index = i;
    }
    result.proposed_zones = zones.len();
    result.placement_ms = clock.elapsed().as_secs_f64() * 1000.;
    Ok((zones, result))
}

#[derive(Clone, Copy)]
struct Influence {
    indices: [usize; 4],
    weights: [f32; 4],
    background: f32,
}
impl Influence {
    fn empty() -> Self {
        Self {
            indices: [0; 4],
            weights: [0.; 4],
            background: 1.,
        }
    }
    fn add(&mut self, index: usize, weight: f32) {
        let mut smallest = 0;
        for i in 1..4 {
            if self.weights[i] < self.weights[smallest] {
                smallest = i;
            }
        }
        if weight > self.weights[smallest] {
            self.indices[smallest] = index;
            self.weights[smallest] = weight;
        }
    }
    fn normalize(&mut self) {
        let total: f32 = self.weights.iter().sum();
        self.background = (1. - total).max(0.);
        if total > 1. {
            for w in &mut self.weights {
                *w /= total;
            }
        }
    }
}
fn mapping(g: &Guide, zones: &[Zone], active: &[bool]) -> (Vec<Influence>, f64) {
    let mut map = vec![Influence::empty(); g.w * g.h];
    for z in zones.iter().filter(|z| active[z.index]) {
        // The tracking box and interpolation support are distinct, as in the
        // fixed mesh. Tent support reaches 0.75×box width from the centre.
        // A global prior fills weak/uncovered areas continuously; do not
        // normalize a lone vanishing AP to unit weight at its outer edge.
        let r = z.size as f32 * 0.75;
        let ir = r.ceil() as usize;
        for y in z.y.saturating_sub(ir)..=(z.y + ir).min(g.h - 1) {
            for x in z.x.saturating_sub(ir)..=(z.x + ir).min(g.w - 1) {
                let weight =
                    (1. - (x as f32 - z.x as f32).abs() / r).max(0.) * (1. - (y as f32 - z.y as f32).abs() / r).max(0.);
                map[y * g.w + x].add(z.index, weight);
            }
        }
    }
    let peak = g.data.iter().copied().fold(0., f32::max);
    let (mut lit, mut covered) = (0usize, 0usize);
    for (p, i) in g.data.iter().zip(&mut map) {
        i.normalize();
        if *p > peak * 0.12 {
            lit += 1;
            covered += usize::from(i.background < 0.9);
        }
    }
    (map, covered as f64 / lit.max(1) as f64)
}

pub(super) fn run(
    reader: &mut impl VideoReader,
    a: &Analysis,
    frames: &[&Measurement],
    reference: &Guide,
    reference_info: (Vec<u32>, f64, usize),
    settings: Settings,
    job: &Job,
) -> std::result::Result<Result, Error> {
    let (reference_indices, reference_ms, take) = reference_info;
    let origin = &a.ranked[0];
    let (w, h) = (a.width, a.height);
    let channels = if matches!(a.format, Format::Mono8 | Format::Mono16) {
        1
    } else {
        3
    };
    let global: Vec<_> = (0..frames.len()).map(|i| i < take).collect();
    let mut border = [3usize; 4];
    for m in frames {
        let s = shifted(m, origin);
        border[0] = border[0].max((-s.dx).ceil().max(0.) as usize + 3);
        border[1] = border[1].max((-s.dy).ceil().max(0.) as usize + 3);
        border[2] = border[2].max(s.dx.ceil().max(0.) as usize + 3);
        border[3] = border[3].max(s.dy.ceil().max(0.) as usize + 3);
    }
    let (zones, mut automatic) = place(reference, origin.disk, reference_indices.len(), border, job)?;
    let mut scores = vec![vec![f64::NEG_INFINITY; zones.len()]; frames.len()];
    let mut fields = Vec::new();
    for (k, m) in frames.iter().enumerate() {
        job.step(0.45 * k as f32 / frames.len() as f32)
            .map_err(|_| Error::Cancelled)?;
        let g = Guide::new(&reader.frame(m.index).map_err(|_| Error::Read)?, a.swap);
        let shift = shifted(m, origin);
        let mut field = Vec::with_capacity(zones.len());
        for z in &zones {
            let (x, y, radius) = (z.x as i32, z.y as i32, z.size as i32 / 2);
            field.push(
                Patch { x, y, radius, step: 2 }
                    .track(reference, &g, shift, 2)
                    .filter(|s| s.confidence >= 0.85 && (s.dx - shift.dx).hypot(s.dy - shift.dy) <= 1.5),
            );
            scores[k][z.index] = quality(&g, x, y, radius, shift).unwrap_or(f64::NEG_INFINITY);
        }
        fields.push(field);
    }
    let active: Vec<_> = (0..zones.len())
        .map(|i| scores.iter().all(|row| row[i].is_finite()))
        .collect();
    let chosen = select(&scores, &global, &active, take);
    let start = Instant::now();
    let (map, covered) = mapping(reference, &zones, &active);
    automatic.mapping_ms = start.elapsed().as_secs_f64() * 1000.;
    automatic.covered_signal_fraction = covered;
    let mut sums: [Accumulator; 4] = std::array::from_fn(|_| Accumulator::new(w * h, channels));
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
                let influence = map[i];
                let (mut weight, mut dx, mut dy) =
                    (if global[k] { influence.background } else { 0. }, shift.dx, shift.dy);
                for (&index, &coefficient) in influence.indices.iter().zip(&influence.weights) {
                    if coefficient == 0. {
                        continue;
                    }
                    let local = fields[k][index].unwrap_or(shift);
                    dx += coefficient * (local.dx - shift.dx);
                    dy += coefficient * (local.dy - shift.dy);
                    if chosen[k][index] {
                        weight += coefficient;
                    }
                }
                if !global[k] && weight == 0. {
                    continue;
                }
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
                        sums[2].add(i, p, weight as f64, w * h, channels);
                    }
                    if let Some(p) = local {
                        sums[3].add(i, p, weight as f64, w * h, channels);
                    }
                }
            }
        }
    }
    let enabled = active.iter().filter(|&&b| b).count();
    let fallback = fields
        .iter()
        .map(|f| f.iter().zip(&active).filter(|(s, on)| **on && s.is_none()).count())
        .sum::<usize>();
    let changed = chosen
        .iter()
        .zip(&global)
        .map(|(row, &g)| row.iter().zip(&active).filter(|(v, on)| **on && **v != g).count())
        .sum::<usize>();
    let local_selected = (0..zones.len())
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
            cols: 0,
            rows: 0,
            layers: vec![],
            active_nodes: active,
            local_selected,
            global_selected: frames[..take].iter().map(|m| m.index).collect(),
            fallback_fraction: fallback as f64 / (frames.len() * enabled.max(1)) as f64,
            changed_fraction: changed as f64 / (frames.len() * enabled.max(1)) as f64,
            reference_ms,
            automatic: Some(automatic),
            zones,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn guide(texture: bool) -> Guide {
        let (w, h) = (192, 192);
        let data = (0..w * h)
            .map(|i| {
                let x = (i % w) as f32;
                let y = (i / w) as f32;
                let disk = ((65. - (x - 96.).hypot(y - 96.)) / 4.).clamp(0., 1.);
                0.01 + disk
                    * (0.3
                        + if texture {
                            0.06 * (x * 0.5).sin() * (y * 0.6).cos()
                        } else {
                            0.
                        })
            })
            .collect();
        Guide { w, h, data }
    }
    fn disk() -> Disk {
        Disk {
            x: 96.,
            y: 96.,
            radius: 65.,
            preview_half: 80,
        }
    }
    #[test]
    fn integral_matrix_matches_direct_sums() {
        let g = guide(true);
        let moments = Moments::new(&g);
        let result = moments.window(80, 84, 12);
        let mut expected = [0.; 4];
        for y in 72..96 {
            for x in 68..92 {
                let i = y * g.w + x;
                let dx = (g.data[i + 1] - g.data[i - 1]) as f64 * 0.5;
                let dy = (g.data[i + g.w] - g.data[i - g.w]) as f64 * 0.5;
                for (k, v) in [g.data[i] as f64, dx * dx, dx * dy, dy * dy].into_iter().enumerate() {
                    expected[k] += v;
                }
            }
        }
        for (a, b) in result.iter().zip(expected) {
            assert!((a - b).abs() < 1e-9);
        }
    }
    #[test]
    fn positions_and_sizes_depend_on_structure_and_remain_bounded() {
        let (rich, _) = place(&guide(true), disk(), 16, [3; 4], &Job::new()).unwrap();
        let (smooth, _) = place(&guide(false), disk(), 16, [3; 4], &Job::new()).unwrap();
        assert!(!rich.is_empty());
        assert!(rich.len() > smooth.len());
        assert!(rich.len() <= MAX_ZONES);
        assert!(
            rich.iter()
                .all(|z| SIZES.contains(&z.size) && z.predicted_error <= PRECISION)
        );
        let (again, _) = place(&guide(true), disk(), 16, [3; 4], &Job::new()).unwrap();
        assert_eq!(
            rich.iter().map(|z| (z.x, z.y, z.size)).collect::<Vec<_>>(),
            again.iter().map(|z| (z.x, z.y, z.size)).collect::<Vec<_>>()
        );
    }
    #[test]
    fn flat_field_and_single_direction_edge_do_not_create_spurious_features() {
        for edge in [false, true] {
            let g = Guide {
                w: 192,
                h: 192,
                data: (0..192 * 192)
                    .map(|i| if edge && i % 192 > 96 { 0.4 } else { 0.2 })
                    .collect(),
            };
            let (zones, _) = place(&g, disk(), 16, [3; 4], &Job::new()).unwrap();
            assert!(zones.is_empty());
        }
    }
    #[test]
    fn interpolation_has_a_continuous_global_prior_and_unit_exposure() {
        let g = guide(true);
        let zones = vec![Zone {
            index: 0,
            x: 96,
            y: 96,
            size: 40,
            information: 1.,
            predicted_error: 0.1,
        }];
        let (map, _) = mapping(&g, &zones, &[true]);
        for i in &map {
            assert!((i.weights.iter().sum::<f32>() + i.background - 1.).abs() < 1e-6);
        }
        assert_eq!(map[96 * 192 + 96].background, 0.);
        assert_eq!(map[96 * 192 + 126].background, 1.);
        assert!(map[96 * 192 + 125].background > 0.96);
    }
    #[test]
    fn cancellation_is_honoured() {
        let job = Job::new();
        job.cancel();
        assert!(matches!(
            place(&guide(true), disk(), 16, [3; 4], &job),
            Err(Error::Cancelled)
        ));
    }

    #[test]
    fn a_noisy_flat_closeup_without_sky_does_not_create_alignment_points() {
        let mut seed = 1234567u32;
        let data = (0..192 * 192)
            .map(|_| {
                let mut value = 0.;
                for _ in 0..12 {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    value += (seed >> 8) as f32 / 16777216.;
                }
                0.2 + (value - 6.) * 0.001
            })
            .collect();
        let g = Guide { w: 192, h: 192, data };
        let (zones, _) = place(&g, disk(), 16, [3; 4], &Job::new()).unwrap();
        assert!(zones.is_empty());
    }

    #[test]
    #[ignore = "manual latency benchmark on a synthetic full-budget sensor"]
    fn placement_bench_at_full_sensor_budget() {
        let (w, h) = (1936, 1096);
        let data = (0..w * h)
            .map(|i| {
                let x = (i % w) as f32;
                let y = (i / w) as f32;
                0.3 + 0.06 * (x * 0.5).sin() * (y * 0.6).cos()
            })
            .collect();
        let g = Guide { w, h, data };
        let disk = Disk {
            x: w as f32 / 2.,
            y: h as f32 / 2.,
            radius: 500.,
            preview_half: 1000,
        };
        let mut times = Vec::new();
        for _ in 0..10 {
            let (_, report) = place(&g, disk, 16, [3; 4], &Job::new()).unwrap();
            times.push(report.placement_ms);
        }
        times.sort_by(f64::total_cmp);
        println!(
            "Synthetic {} pixels: min {:.3}ms, median {:.3}ms, max {:.3}ms (image preparation excluded)",
            w * h,
            times[0],
            (times[4] + times[5]) / 2.,
            times[9]
        );
    }
}
