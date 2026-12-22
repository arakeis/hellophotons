//! Compare le grain résiduel, à exposition identique, dans le fond et autour des étoiles.
use hp_analyze::{Frame, noise::References, stars};
use hp_core::{Image, Job, stats::median_in_place};
use serde::Serialize;

#[derive(Clone, Copy, Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Risk {
    SmoothSky,
    UnevenGrain,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Warning {
    pub risk: Risk,
    pub frame: Frame,
    pub intensity: u8,
}

struct Sample {
    frame: Frame,
    ring: Option<(usize, usize)>,
    before: f32,
}

pub struct Checks {
    sky: Vec<Sample>,
    stars: Vec<Sample>,
}

impl Checks {
    pub fn prepare(img: &Image, references: &References) -> Self {
        let sky = if references.reliable {
            references
                .frames
                .iter()
                .filter_map(|&frame| Sample::new(img, frame, None))
                .collect()
        } else {
            Vec::new()
        };

        let mut positions = Vec::<(usize, usize)>::new();
        let stars = stars::detect(img, &Job::new())
            .unwrap_or_default()
            .into_iter()
            .filter_map(|star| {
                let x = star.x as usize;
                let y = star.y as usize;
                let outer = (star.fwhm * 5.0).round().clamp(13.0, 27.0) as usize;
                if x < outer
                    || y < outer
                    || x + outer >= img.width()
                    || y + outer >= img.height()
                    || positions
                        .iter()
                        .any(|&(px, py)| px.abs_diff(x).max(py.abs_diff(y)) < 60)
                {
                    return None;
                }
                positions.push((x, y));
                let frame = Frame {
                    x: x - outer,
                    y: y - outer,
                    width: 2 * outer + 1,
                    height: 2 * outer + 1,
                };
                let inner = (star.fwhm * 1.65).ceil().max(4.0) as usize;
                Sample::new(img, frame, Some((inner, outer)))
            })
            .take(8)
            .collect();
        Self { sky, stars }
    }

    pub fn assess(&self, intensity: u8, mut processed: impl FnMut(Frame) -> Image) -> Option<Warning> {
        if intensity == 0 {
            return None;
        }
        let mut sky: Vec<_> = self
            .sky
            .iter()
            .filter_map(|sample| {
                let after = processed(sample.frame);
                sample.remaining(&after).map(|ratio| (ratio, sample.frame))
            })
            .collect();
        if sky.len() < 3 {
            return None;
        }
        sky.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let (sky_ratio, sky_frame) = sky[sky.len() / 2];
        if sky_ratio < 0.57 {
            let mut halos = self
                .stars
                .iter()
                .filter_map(|sample| {
                    let after = processed(sample.frame);
                    sample
                        .remaining(&after)
                        .filter(|&ratio| ratio - sky_ratio > 0.17 && ratio > 1.40 * sky_ratio)
                        .map(|ratio| (ratio, sample.frame))
                })
                .collect::<Vec<_>>();
            if halos.len() >= 2 {
                halos.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
                return Some(Warning {
                    risk: Risk::UnevenGrain,
                    frame: halos[0].1,
                    intensity: gentler(intensity),
                });
            }
        }
        (sky_ratio < 0.35).then_some(Warning {
            risk: Risk::SmoothSky,
            frame: sky_frame,
            intensity: gentler(intensity),
        })
    }
}

fn gentler(intensity: u8) -> u8 {
    // Réglage de départ : l'utilisateur le voit dans la loupe avant de l'appliquer.
    (0.72 * f32::from(intensity)).round() as u8
}

impl Sample {
    fn new(img: &Image, frame: Frame, ring: Option<(usize, usize)>) -> Option<Self> {
        let before = grain(img, frame, ring)?;
        (before > 1e-7).then_some(Self { frame, ring, before })
    }

    fn remaining(&self, after: &Image) -> Option<f32> {
        Some(grain(after, Frame::full(after), self.ring)? / self.before)
    }
}

/// Différences secondes : un fond incliné ou le profil lent d'un halo ne comptent pas comme grain.
fn grain(img: &Image, frame: Frame, ring: Option<(usize, usize)>) -> Option<f32> {
    let cx = frame.width / 2;
    let cy = frame.height / 2;
    let mut scales = Vec::new();
    for channel in 0..img.channels() {
        let plane = img.plane(channel);
        let mut roughness = Vec::new();
        for y in 1..frame.height.saturating_sub(1) {
            for x in 1..frame.width.saturating_sub(1) {
                if let Some((inner, outer)) = ring {
                    let distance = x.abs_diff(cx).pow(2) + y.abs_diff(cy).pow(2);
                    if distance < inner * inner || distance > outer * outer {
                        continue;
                    }
                }
                let i = (frame.y + y) * img.width() + frame.x + x;
                let middle = plane[i];
                let neighbours = [
                    plane[i - 1],
                    plane[i + 1],
                    plane[i - img.width()],
                    plane[i + img.width()],
                ];
                if middle.is_finite() && middle < 0.985 && neighbours.iter().all(|v| v.is_finite() && *v < 0.985) {
                    roughness.push((neighbours[0] + neighbours[1] - 2.0 * middle).abs());
                    roughness.push((neighbours[2] + neighbours[3] - 2.0 * middle).abs());
                }
            }
        }
        if roughness.len() < 64 {
            return None;
        }
        scales.push(median_in_place(&mut roughness));
    }
    Some(median_in_place(&mut scales))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::denoise;

    #[test]
    fn distinguishes_light_smoothing_from_a_flat_sky_and_noisy_halos() {
        let size = 96;
        let img = Image::from_planes(
            size,
            size,
            1,
            (0..size * size)
                .map(|i| 0.05 + ((i.wrapping_mul(2345671) % 17747) as f32 / 17747.0 - 0.5) * 0.01)
                .collect(),
        )
        .unwrap();
        let frames: Vec<_> = [0, 24, 48, 72]
            .map(|x| Frame {
                x,
                y: 0,
                width: 24,
                height: 24,
            })
            .into();
        let ring = Frame {
            x: 25,
            y: 35,
            width: 41,
            height: 41,
        };
        let checks = Checks {
            sky: frames
                .into_iter()
                .map(|f| Sample::new(&img, f, None).unwrap())
                .collect(),
            stars: vec![
                Sample::new(&img, ring, Some((5, 20))).unwrap(),
                Sample::new(&img, Frame { x: 1, ..ring }, Some((5, 20))).unwrap(),
            ],
        };
        let render = |frame, ratio| {
            let mut region = denoise::extract(&img, frame);
            region
                .data_mut()
                .iter_mut()
                .for_each(|v| *v = 0.05 + (*v - 0.05) * ratio);
            region
        };
        assert!(checks.assess(90, |frame| render(frame, 0.70)).is_none());
        assert_eq!(
            checks.assess(75, |frame| render(frame, 0.29)).unwrap().risk,
            Risk::SmoothSky
        );
        let report = checks
            .assess(74, |frame| render(frame, if frame.y == 35 { 0.73 } else { 0.42 }))
            .unwrap();
        assert_eq!(report.risk, Risk::UnevenGrain);
        assert!(report.intensity < 74);
        assert_eq!(report.frame.y, 35);
    }
}
