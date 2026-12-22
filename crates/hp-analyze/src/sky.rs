//! Échantillons du fond du ciel en coordonnées de l'image linéaire.

use hp_core::{Image, Job, ProcessError, stats::median_in_place};
use serde::{Deserialize, Serialize};

use crate::Frame;

#[derive(Clone, Debug, Serialize)]
pub struct SkySample {
    pub frame: Frame,
    #[serde(skip)]
    pub levels: Vec<f32>,
    #[serde(skip)]
    pub noise: f32,
    pub manual: bool,
    pub accepted: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct SkyPoint {
    pub x: usize,
    pub y: usize,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(transparent)]
pub struct SkyPolygon(pub Vec<SkyPoint>);

impl SkyPolygon {
    fn edges(&self) -> impl Iterator<Item = (SkyPoint, SkyPoint)> + '_ {
        self.0.iter().copied().zip(self.0.iter().copied().cycle().skip(1))
    }

    fn bounds(&self) -> Option<Frame> {
        let x = self.0.iter().map(|p| p.x).min()?;
        let y = self.0.iter().map(|p| p.y).min()?;
        Some(Frame {
            x,
            y,
            width: self.0.iter().map(|p| p.x).max()? - x + 1,
            height: self.0.iter().map(|p| p.y).max()? - y + 1,
        })
    }

    pub fn is_valid(&self, image: &Image) -> bool {
        let n = self.0.len();
        if !(3..=64).contains(&n) || self.0.iter().any(|p| p.x >= image.width() || p.y >= image.height()) {
            return false;
        }
        let origin = self.0[0];
        let area: i128 = self.edges().map(|(a, b)| cross(origin, a, b)).sum();
        area != 0
            && self.edges().enumerate().all(|(i, (a, b))| {
                a != b
                    && self
                        .edges()
                        .enumerate()
                        .skip(i + 2)
                        .all(|(j, (c, d))| (i == 0 && j == n - 1) || !intersects(a, b, c, d))
            })
    }

    fn contains(&self, point: SkyPoint) -> bool {
        let mut inside = false;
        for (a, b) in self.edges() {
            if (a.y > point.y) != (b.y > point.y) {
                let left = cross(a, b, point) > 0;
                if left == (b.y > a.y) {
                    inside = !inside;
                }
            }
        }
        inside
    }

    fn intersects_frame(&self, r: Frame) -> bool {
        let right = r.x + r.width;
        let bottom = r.y + r.height;
        let corners = [
            SkyPoint { x: r.x, y: r.y },
            SkyPoint { x: right, y: r.y },
            SkyPoint { x: right, y: bottom },
            SkyPoint { x: r.x, y: bottom },
        ];
        self.contains(corners[0])
            || self
                .0
                .iter()
                .any(|p| (r.x..=right).contains(&p.x) && (r.y..=bottom).contains(&p.y))
            || self
                .edges()
                .any(|(a, b)| (0..4).any(|i| intersects(a, b, corners[i], corners[(i + 1) % 4])))
    }
}

fn cross(a: SkyPoint, b: SkyPoint, c: SkyPoint) -> i128 {
    let (x, y) = (a.x as i128, a.y as i128);
    (b.x as i128 - x) * (c.y as i128 - y) - (b.y as i128 - y) * (c.x as i128 - x)
}

fn intersects(a: SkyPoint, b: SkyPoint, c: SkyPoint, d: SkyPoint) -> bool {
    let ordered = |a: usize, b: usize, c: usize, d: usize| a.min(b) <= c.max(d) && c.min(d) <= a.max(b);
    ordered(a.x, b.x, c.x, d.x)
        && ordered(a.y, b.y, c.y, d.y)
        && cross(a, b, c).signum() * cross(a, b, d).signum() <= 0
        && cross(c, d, a).signum() * cross(c, d, b).signum() <= 0
}

struct Exclusions<'a> {
    rectangles: &'a [Frame],
    polygons: Vec<(Frame, &'a SkyPolygon)>,
}

pub fn sample(
    image: &Image,
    boxes: Option<&[Frame]>,
    protected: &[Frame],
    protected_polygons: &[SkyPolygon],
    job: &Job,
) -> Result<Vec<SkySample>, ProcessError> {
    let exclusions = Exclusions {
        rectangles: protected,
        polygons: protected_polygons
            .iter()
            .filter_map(|p| Some((p.bounds()?, p)))
            .collect(),
    };
    if let Some(boxes) = boxes {
        return boxes
            .iter()
            .map(|&frame| {
                job.step(0.20)?;
                Ok(measure(image, frame, true, &exclusions))
            })
            .collect();
    }
    let (width, height) = (image.width(), image.height());
    let nx = 24.min(width / 4).max(1);
    let ny = ((nx as f64 * height as f64 / width as f64).round() as usize)
        .clamp(1, 24)
        .min((height / 4).max(1));
    let mut samples = Vec::with_capacity(nx * ny);
    for row in 0..ny {
        job.step(0.20 * row as f32 / ny as f32)?;
        for col in 0..nx {
            let (x, y) = (col * width / nx, row * height / ny);
            let frame = Frame {
                x,
                y,
                width: (col + 1) * width / nx - x,
                height: (row + 1) * height / ny - y,
            };
            samples.push(measure(image, frame, false, &exclusions));
        }
    }
    // Une case très texturée est une mauvaise référence, même si sa médiane paraît plausible.
    let mut noises: Vec<_> = samples
        .iter()
        .filter(|s| s.accepted && !s.manual)
        .map(|s| s.noise)
        .collect();
    let typical = median_in_place(&mut noises);
    for s in &mut samples {
        if !s.manual && s.noise > (typical * 2.8).max(1e-6) {
            s.accepted = false;
        }
    }
    Ok(samples)
}

fn overlaps(a: Frame, b: Frame) -> bool {
    a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
}

fn measure(image: &Image, frame: Frame, manual: bool, exclusions: &Exclusions) -> SkySample {
    let mut result = SkySample {
        frame,
        levels: Vec::new(),
        noise: 0.0,
        manual,
        accepted: false,
    };
    if exclusions.rectangles.iter().any(|&r| overlaps(frame, r))
        || exclusions
            .polygons
            .iter()
            .any(|(bounds, polygon)| overlaps(frame, *bounds) && polygon.intersects_frame(frame))
    {
        return result;
    }

    // Une grille de mesure par boîte limite le coût sur les grandes images. Toutes les bandes
    // couleur emploient les mêmes positions et éliminent ensemble les pixels invalides.
    let sx = frame.width.min(17);
    let sy = frame.height.min(17);
    let mut planes = vec![Vec::with_capacity(sx * sy); image.channels()];
    for j in 0..sy {
        let y = frame.y + (2 * j + 1) * frame.height / (2 * sy);
        for i in 0..sx {
            let x = frame.x + (2 * i + 1) * frame.width / (2 * sx);
            let index = y * image.width() + x;
            if (0..planes.len()).all(|c| {
                let v = image.plane(c)[index];
                v.is_finite() && v > 0.0 && v < 1.0
            }) {
                for (c, values) in planes.iter_mut().enumerate() {
                    values.push(image.plane(c)[index]);
                }
            }
        }
    }
    let count = planes[0].len();
    if count < 9 || count * 5 < sx * sy * 4 {
        return result;
    }
    for values in &mut planes {
        let median = median_in_place(values);
        let mut dev: Vec<_> = values.iter().map(|v| (v - median).abs()).collect();
        let sigma = 1.4826 * median_in_place(&mut dev);
        result.noise = result.noise.max(sigma);
        for _ in 0..3 {
            let center = median_in_place(values);
            dev.clear();
            dev.extend(values.iter().map(|v| (v - center).abs()));
            let limit = (2.5 * 1.4826 * median_in_place(&mut dev)).max(1e-6);
            values.retain(|v| (*v - center).abs() <= limit);
        }
        if values.len() * 3 < count * 2 {
            return result;
        }
        result.levels.push(median_in_place(values));
    }
    result.accepted = true;
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn polygon_excludes_the_contour_and_interior_but_not_its_bounding_box() {
        let image = Image::from_planes(128, 128, 1, vec![0.06; 128 * 128]).unwrap();
        let polygon = SkyPolygon(vec![
            SkyPoint { x: 12, y: 12 },
            SkyPoint { x: 100, y: 12 },
            SkyPoint { x: 12, y: 100 },
        ]);
        assert!(polygon.is_valid(&image));
        let square = |x, y| Frame {
            x,
            y,
            width: 10,
            height: 10,
        };
        let frames = [square(24, 24), square(58, 48), square(90, 90)];
        let measurements = sample(&image, Some(&frames), &[], &[polygon], &Job::new()).unwrap();
        assert_eq!(measurements.iter().filter(|s| s.accepted).count(), 1);
        assert_eq!(measurements.iter().find(|s| s.accepted).unwrap().frame, frames[2]);
    }

    #[test]
    fn excludes_only_the_arms_of_a_concave_polygon() {
        let image = Image::from_planes(128, 128, 1, vec![0.06; 128 * 128]).unwrap();
        let point = |x, y| SkyPoint { x, y };
        let polygon = SkyPolygon(vec![
            point(10, 10),
            point(100, 10),
            point(100, 40),
            point(40, 40),
            point(40, 100),
            point(10, 100),
        ]);
        assert!(polygon.is_valid(&image));
        let measurements = sample(&image, None, &[], &[polygon], &Job::new()).unwrap();
        let sampled = |x, y| {
            measurements
                .iter()
                .find(|s| {
                    (s.frame.x..s.frame.x + s.frame.width).contains(&x)
                        && (s.frame.y..s.frame.y + s.frame.height).contains(&y)
                })
                .unwrap()
                .accepted
        };
        assert!(!sampled(24, 83));
        assert!(sampled(83, 83));
        let crossed = SkyPolygon(vec![point(10, 10), point(100, 100), point(10, 90), point(90, 10)]);
        assert!(!crossed.is_valid(&image));
    }
}
