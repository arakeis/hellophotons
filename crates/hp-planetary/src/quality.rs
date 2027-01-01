//! Suivi provisoire et classement indépendants des réglages d'empilement.
//! Mesure de gradient et seuils expérimentaux HelloPhotons : docs/PLAN-PLANETAIRE-V2-P2.md.
//! Aucun emprunt à un logiciel témoin n'est déduit des comparaisons P0.
pub use crate::global::Shift;
use crate::global::{Guide, Patch};
use crate::video::{Format, Frame, VideoReader};
use hp_core::Job;
use serde::Serialize;

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum Error {
    #[error("cancelled")]
    Cancelled,
    #[error("sizeOverflow")]
    Budget,
    #[error("noUsableFrames")]
    Empty,
    #[error("invalidSelection")]
    Selection,
    #[error("unreadableFrame")]
    Read,
    #[error("sourceChanged")]
    Source,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Rejection {
    Unreadable,
    NoDisk,
    Clipped,
    Saturated,
    Unaligned,
}

#[derive(Clone, Copy, Debug, Serialize, serde::Deserialize)]
pub struct Disk {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    /// Demi-côté du cadrage commun avec marge autour des structures allongées.
    #[serde(rename = "previewHalf")]
    pub preview_half: usize,
}
#[derive(Debug, Serialize, serde::Deserialize)]
pub struct Measurement {
    pub index: u32,
    pub disk: Disk,
    pub score: f32,
    pub shift: Shift,
}
#[derive(Debug, Serialize, serde::Deserialize)]
#[serde(try_from = "Checkpoint")]
pub struct Analysis {
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) swap: bool,
    pub(crate) format: Format,
    pub(crate) count: u32,
    pub(crate) anchor: Option<u32>,
    pub(crate) ranked: Vec<Measurement>,
    pub(crate) rejected: Vec<(u32, Rejection)>,
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Checkpoint {
    width: usize,
    height: usize,
    swap: bool,
    format: Format,
    count: u32,
    anchor: Option<u32>,
    ranked: Vec<Measurement>,
    rejected: Vec<(u32, Rejection)>,
}

fn within_budget(width: usize, height: usize, count: u32) -> bool {
    width.min(height) >= 24
        && width
            .checked_mul(height)
            .is_some_and(|n| n <= hp_core::MAX_PLANETARY_PIXELS)
        && count <= 200_000
}

// Un classement rouvert peut alimenter l'alignement et des allocations. Vérifier
// les dimensions, toutes les coordonnées et la partition des indices avant usage.
impl TryFrom<Checkpoint> for Analysis {
    type Error = Error;
    fn try_from(c: Checkpoint) -> Result<Self, Error> {
        let Checkpoint {
            width,
            height,
            swap,
            format,
            count,
            anchor,
            ranked,
            rejected,
        } = c;
        if !within_budget(width, height, count)
            || ranked.is_empty()
            || ranked.len() + rejected.len() != count as usize
            || ranked
                .windows(2)
                .any(|p| p[0].score < p[1].score || (p[0].score == p[1].score && p[0].index >= p[1].index))
            || anchor != ranked.iter().map(|m| m.index).min()
        {
            return Err(Error::Selection);
        }
        let mut seen = vec![false; count as usize];
        for i in ranked.iter().map(|m| m.index).chain(rejected.iter().map(|r| r.0)) {
            if i >= count || std::mem::replace(&mut seen[i as usize], true) {
                return Err(Error::Selection);
            }
        }
        for m in &ranked {
            let d = m.disk;
            if !(0. ..width as f32).contains(&d.x)
                || !(0. ..height as f32).contains(&d.y)
                || !(1. ..=width.max(height) as f32).contains(&d.radius)
                || !(8..=512).contains(&d.preview_half)
                || !m.score.is_finite()
                || m.score < 0.
                || !m.shift.confidence.is_finite()
                || !m.shift.dx.is_finite()
                || !m.shift.dy.is_finite()
                || m.shift.dx.abs() > width as f32
                || m.shift.dy.abs() > height as f32
            {
                return Err(Error::Selection);
            }
        }
        Ok(Self {
            width,
            height,
            swap,
            format,
            count,
            anchor,
            ranked,
            rejected,
        })
    }
}

impl Analysis {
    pub fn swap(&self) -> bool {
        self.swap
    }
    pub fn matches_source(&self, d: &crate::video::Description) -> bool {
        (self.width, self.height, self.count, self.format)
            == (d.width as usize, d.height as usize, d.readable, d.format)
    }
    pub fn ranked(&self) -> &[Measurement] {
        &self.ranked
    }
    pub fn rejected(&self) -> &[(u32, Rejection)] {
        &self.rejected
    }
    pub fn anchor(&self) -> Option<u32> {
        self.anchor
    }
}

/// Même repérage pendant l’inspection et le tri. Une capture hors budget
/// reste consultable en plein champ, sans allocation du guide.
pub fn inspect_disk(frame: &Frame, swap: bool) -> Option<Disk> {
    if !within_budget(frame.width, frame.height, 1) {
        return None;
    }
    locate(&Guide::new(frame, swap), frame, swap).ok()
}

fn locate(image: &Guide, frame: &Frame, swap: bool) -> Result<Disk, Rejection> {
    let Guide { w, h, data } = image;
    let (w, h) = (*w, *h);
    let mut hist = [0usize; 256];
    for &p in data.iter().step_by(3) {
        hist[(p * 255.) as usize] += 1;
    }
    let mut total = 0;
    let sky = hist
        .iter()
        .position(|&n| {
            total += n;
            total > w * h / 30
        })
        .unwrap_or(0) as f32
        / 255.;
    let peak = data[2 * w..(h - 2) * w].iter().copied().fold(0., f32::max);
    if peak - sky < 0.015 {
        return Err(Rejection::NoDisk);
    }
    let threshold = sky + (peak - sky) * 0.25;
    let mut mask: Vec<bool> = data.iter().map(|&v| v > threshold).collect();
    let mut queue = Vec::new();
    let mut largest = 0;
    let mut disk = None;
    // Composante principale : un satellite séparé ne tire pas le centre du globe.
    for i in 2 * w..(h - 2) * w {
        if !mask[i] {
            continue;
        }
        mask[i] = false;
        queue.push(i);
        let (mut n, mut sx, mut sy, mut edge) = (0usize, 0u64, 0u64, false);
        let (mut left, mut right, mut top, mut bottom) = (w, 0, h, 0);
        while let Some(k) = queue.pop() {
            let (x, y) = (k % w, k / w);
            left = left.min(x);
            right = right.max(x);
            top = top.min(y);
            bottom = bottom.max(y);
            n += 1;
            sx += x as u64;
            sy += y as u64;
            if x <= 2 || y <= 2 || x >= w - 3 || y >= h - 3 {
                edge = true;
                continue;
            }
            for next in [k - 1, k + 1, k - w, k + w] {
                if mask[next] {
                    mask[next] = false;
                    queue.push(next);
                }
            }
        }
        if n > largest {
            largest = n;
            let x = sx as f32 / n as f32;
            let y = sy as f32 / n as f32;
            let radius = (n as f32 / std::f32::consts::PI).sqrt();
            let extent = (x - left as f32)
                .max(right as f32 - x)
                .max(y - top as f32)
                .max(bottom as f32 - y);
            disk = Some((
                Disk {
                    x,
                    y,
                    radius,
                    preview_half: ((radius * 1.65).max(extent * 1.25).ceil() as usize).clamp(8, 512),
                },
                edge,
            ));
        }
    }
    let (disk, edge) = disk.filter(|_| largest >= 80).ok_or(Rejection::NoDisk)?;
    if edge {
        return Err(Rejection::Clipped);
    }
    let saturated = match frame.format {
        Format::Mono16 | Format::Rggb16 => frame.samples16(swap).filter(|&x| x == u16::MAX).count(),
        Format::Rgb16 | Format::Bgr16 => frame.rgb16_pixels(swap).filter(|p| p.contains(&u16::MAX)).count(),
        Format::Bgr8 => frame
            .bytes()
            .as_chunks::<3>()
            .0
            .iter()
            .filter(|p| p.contains(&255))
            .count(),
        _ => frame.bytes().iter().filter(|&&p| p == 255).count(),
    };
    if saturated >= (largest / 100).max(4) {
        return Err(Rejection::Saturated);
    }
    Ok(disk)
}

fn sharpness(g: &Guide, disk: Disk) -> f32 {
    // Mesure centrale à l'intérieur du limbe, après filtrage, normalisée par l'éclairement.
    let r = (disk.radius * 0.42) as usize;
    let (cx, cy) = (disk.x.round() as usize, disk.y.round() as usize);
    let (mut power, mut light, mut n) = (0f64, 0f64, 0f64);
    for y in cy.saturating_sub(r).max(3)..=(cy + r).min(g.h - 4) {
        for x in cx.saturating_sub(r).max(3)..=(cx + r).min(g.w - 4) {
            let i = y * g.w + x;
            let dx = g.data[i + 1] - g.data[i - 1];
            let dy = g.data[i + g.w] - g.data[i - g.w];
            power += (dx * dx + dy * dy) as f64;
            light += g.data[i] as f64;
            n += 1.;
        }
    }
    ((power * n).sqrt() / light.max(1e-8) * 0.5) as f32
}

pub fn analyze(reader: &mut impl VideoReader, swap: bool, job: &Job) -> Result<Analysis, Error> {
    analyze_observed(reader, swap, job, |_, _| {})
}

/// L’observateur reçoit les pixels déjà lus, sans copie ni nouvel accès au SER.
/// Une image absente ou rejetée avance le compteur sans fournir de note.
pub fn analyze_observed(
    reader: &mut impl VideoReader,
    swap: bool,
    job: &Job,
    mut observe: impl FnMut(u32, Option<(&Frame, &Measurement)>),
) -> Result<Analysis, Error> {
    let d = reader.description();
    let (width, height, count) = (d.width as usize, d.height as usize, d.readable);
    if !within_budget(width, height, count) {
        return Err(Error::Budget);
    }
    let mut out = Analysis {
        width,
        height,
        format: d.format,
        count,
        swap,
        anchor: None,
        ranked: vec![],
        rejected: vec![],
    };
    let mut anchor: Option<(Disk, Guide)> = None;
    for index in 0..count {
        job.step(index as f32 / count as f32).map_err(|_| Error::Cancelled)?;
        let Ok(frame) = reader.frame(index) else {
            observe(index, None);
            out.rejected.push((index, Rejection::Unreadable));
            continue;
        };
        let mut measure = || {
            let g = Guide::new(&frame, swap);
            let disk = locate(&g, &frame, swap)?;
            let score = sharpness(&g, disk);
            let shift = if let Some((origin, ref guide)) = anchor {
                let radius = (origin.radius * 1.35).ceil() as i32;
                let patch = Patch {
                    x: origin.x.round() as i32,
                    y: origin.y.round() as i32,
                    radius,
                    step: (radius / 40).max(1) as usize,
                };
                patch
                    .track(
                        guide,
                        &g,
                        Shift {
                            dx: disk.x - origin.x,
                            dy: disk.y - origin.y,
                            confidence: 0.,
                        },
                        3,
                    )
                    .ok_or(Rejection::Unaligned)?
            } else {
                anchor = Some((disk, g));
                out.anchor = Some(index);
                Shift {
                    confidence: 1.,
                    ..Default::default()
                }
            };
            Ok(Measurement {
                index,
                disk,
                score,
                shift,
            })
        };
        let result = measure();
        observe(index, result.as_ref().ok().map(|m| (&frame, m)));
        match result {
            Ok(m) => out.ranked.push(m),
            Err(reason) => out.rejected.push((index, reason)),
        }
    }
    out.ranked
        .sort_by(|a, b| b.score.total_cmp(&a.score).then(a.index.cmp(&b.index)));
    job.step(1.).map_err(|_| Error::Cancelled)?;
    Ok(out)
}
