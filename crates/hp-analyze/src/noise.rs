//! Références de ciel pour le débruitage. Les niveaux du ciel servent au classement,
//! les différences entre pixels adjacents servent à mesurer le grain.
use hp_core::{Image, Job, ProcessError, stats::median_in_place};

use crate::{Frame, sky};

pub struct References {
    pub frames: Vec<Frame>,
    pub sigma: f32,
    pub snr: Option<f32>,
    pub reliable: bool,
}

pub fn references(img: &Image, job: &Job) -> Result<References, ProcessError> {
    let samples = sky::sample(img, None, &[], &[], job)?;
    let min_size = 12;
    let mut ranked: Vec<_> = samples
        .iter()
        .filter(|s| s.accepted && s.frame.width >= min_size && s.frame.height >= min_size)
        .map(|s| {
            let level = s.levels.iter().sum::<f32>() / s.levels.len() as f32;
            (level, s.noise, s.frame)
        })
        .collect();
    ranked.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    let dark_count = (ranked.len() / 3).max(1).min(ranked.len());
    let signal = ranked.get(ranked.len() * 4 / 5).map(|s| s.0);
    ranked.truncate(dark_count);
    ranked.sort_unstable_by(|a, b| a.1.total_cmp(&b.1));

    let mut candidates: Vec<_> = ranked
        .iter()
        .take(24)
        .filter_map(|&(level, _, frame)| {
            let frame = centered(frame, 48, 48);
            adjacent_noise(img, frame).map(|noise| (level, noise, frame))
        })
        .collect();
    let mut noises: Vec<_> = candidates.iter().map(|s| s.1).collect();
    let typical = median_in_place(&mut noises);
    candidates.retain(|s| s.1 >= 0.6 * typical && s.1 <= 1.65 * typical);
    // Garder les références suffisamment éloignées pour éviter de mesurer le même halo.
    let mut chosen: Vec<(f32, f32, Frame)> = Vec::new();
    let spacing = img.width().min(img.height()) / 10;
    for reference in candidates {
        if chosen
            .iter()
            .all(|s| s.2.x.abs_diff(reference.2.x).max(s.2.y.abs_diff(reference.2.y)) >= spacing)
        {
            chosen.push(reference);
            if chosen.len() == 5 {
                break;
            }
        }
    }
    let reliable = chosen.len() >= 3;
    let sigma = median_in_place(&mut chosen.iter().map(|s| s.1).collect::<Vec<_>>());
    let sky_level = median_in_place(&mut chosen.iter().map(|s| s.0).collect::<Vec<_>>());
    let snr = signal
        .map(|signal| (signal - sky_level) / sigma)
        .filter(|snr| reliable && snr.is_finite() && *snr >= 3.0);
    let mut frames: Vec<_> = chosen.into_iter().map(|s| s.2).collect();
    if frames.is_empty() {
        frames.push(centered(Frame::full(img), 48, 48));
    }
    Ok(References {
        frames,
        sigma,
        snr,
        reliable,
    })
}

fn centered(frame: Frame, width: usize, height: usize) -> Frame {
    let width = width.min(frame.width);
    let height = height.min(frame.height);
    Frame {
        x: frame.x + (frame.width - width) / 2,
        y: frame.y + (frame.height - height) / 2,
        width,
        height,
    }
}

fn adjacent_noise(img: &Image, frame: Frame) -> Option<f32> {
    let mut differences = Vec::with_capacity(frame.width * frame.height);
    let channels = (0..img.channels())
        .map(|channel| {
            let values = img.plane(channel);
            differences.clear();
            for y in frame.y..frame.y + frame.height - 1 {
                for x in frame.x..frame.x + frame.width - 1 {
                    let i = y * img.width() + x;
                    let [a, b, c] = [values[i], values[i + 1], values[i + img.width()]];
                    if [a, b, c].iter().all(|v| v.is_finite() && *v < 0.985) {
                        differences.extend([(a - b).abs(), (a - c).abs()]);
                    }
                }
            }
            (differences.len() >= 32).then(|| median_in_place(&mut differences) / (0.6745 * std::f32::consts::SQRT_2))
        })
        .collect::<Option<Vec<f32>>>()?;
    let sigma = channels.iter().sum::<f32>() / channels.len() as f32;
    (sigma > 1e-8).then_some(sigma)
}
