//! Séries d'empilements courts. Les ticks SER valent 100 ns depuis le 1er janvier 1.
pub mod projection;
use hp_core::{Image, Job};

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum Error {
    #[error("invalidSeriesTime")]
    Time,
    #[error("invalidSeriesGeometry")]
    Geometry,
    #[error("cancelled")]
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Interval {
    pub first: u64,
    pub mean: u64,
    pub last: u64,
}

const LAST: u64 = 3_155_378_975_999_999_999;

/// Heure représentative des seules contributions à l'empilement. Calculer
/// les différences avant passage en flottant pour conserver les petits écarts.
pub fn interval(times: impl IntoIterator<Item = (u64, f64)>, offset: i64) -> Result<Interval, Error> {
    let (mut first, mut last) = (0, 0);
    let (mut sum, mut weights) = (0., 0.);
    for (tick, weight) in times {
        let t = tick.checked_add_signed(offset).ok_or(Error::Time)?;
        if !(1..=LAST).contains(&tick) || t <= last || t > LAST || !(0.1..=1.).contains(&weight) {
            return Err(Error::Time);
        }
        if first == 0 {
            first = t;
        }
        last = t;
        sum += (t - first) as f64 * weight;
        weights += weight;
    }
    if first == 0 {
        return Err(Error::Time);
    }
    let mean = first + ((sum / weights).round() as u64).min(last - first);
    Ok(Interval { first, mean, last })
}

/// Angle observé du champ par rapport au cadrage de référence, positif
/// dans le sens horaire à l'écran. Aucune hypothèse sur le mouvement du globe.
#[derive(Clone, Copy, Debug)]
pub struct Field {
    pub x: f64,
    pub y: f64,
    pub clockwise_deg: f64,
}

impl Field {
    /// Rééchantillonnage inverse sur une grille commune sans changement d'échelle.
    /// Les pixels hors champ ou sans support restent absents.
    pub fn frame(self, src: &Image, half: usize, job: &Job) -> Result<Image, Error> {
        let (w, h) = (src.width(), src.height());
        if !(1..=1024).contains(&half)
            || !(0.0..w as f64).contains(&self.x)
            || !(0.0..h as f64).contains(&self.y)
            || !(-180.0..=180.).contains(&self.clockwise_deg)
        {
            return Err(Error::Geometry);
        }
        let side = 2 * half;
        let (sin, cos) = self.clockwise_deg.to_radians().sin_cos();
        let mut pixels = vec![f32::NAN; side * side * src.channels()];
        for row in 0..side {
            if row % 16 == 0 {
                job.step(row as f32 / side as f32).map_err(|_| Error::Cancelled)?
            }
            let dy = row as f64 - half as f64;
            for col in 0..side {
                let dx = col as f64 - half as f64;
                let x = self.x + cos * dx - sin * dy;
                let y = self.y + sin * dx + cos * dy;
                for k in 0..src.channels() {
                    pixels[(k * side + row) * side + col] = sample(src, k, x, y);
                }
            }
        }
        job.step(1.).map_err(|_| Error::Cancelled)?;
        Image::from_planes(side, side, src.channels(), pixels).map_err(|_| Error::Geometry)
    }
}

fn sample(src: &Image, k: usize, x: f64, y: f64) -> f32 {
    let (w, h) = (src.width(), src.height());
    if x < -1e-9 || y < -1e-9 || x > (w - 1) as f64 + 1e-9 || y > (h - 1) as f64 + 1e-9 {
        return f32::NAN;
    }
    let (x, y) = (x.clamp(0., (w - 1) as f64), y.clamp(0., (h - 1) as f64));
    let (i, j) = (x as usize, y as usize);
    let (u, v) = ((i + 1).min(w - 1), (j + 1).min(h - 1));
    let blend = |a: f32, b: f32, t: f64| {
        if t < 1e-9 {
            a
        } else if t > 1. - 1e-9 {
            b
        } else {
            a + (b - a) * t as f32
        }
    };

    let p = src.plane(k);
    let line = |r: usize| blend(p[r * w + i], p[r * w + u], x.fract());
    blend(line(j), line(v), y.fract())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_ticks_with_correction_and_unequal_weights() {
        let t = 638_713_702_242_561_773;
        let i = interval([(t, 1.), (t + 9, 0.5)], -2).unwrap();
        assert_eq!((i.first, i.mean, i.last), (t - 2, t + 1, t + 7));
        assert_eq!(interval([(t, 1.), (t, 1.)], 0), Err(Error::Time));
        assert_eq!(interval([(LAST, 1.)], 1), Err(Error::Time));
        assert_eq!(interval([(1, 1.)], -2), Err(Error::Time));
        assert_eq!(interval([], 0), Err(Error::Time));
    }

    #[test]
    fn field_is_rigid_and_missing_pixels_stay_missing() {
        let mut data = vec![0.; 64];
        data[4 * 8 + 4] = 0.5; // centre
        data[6 * 8 + 4] = 1.; // détail au sud
        data[2 * 8 + 3] = 0.75; // objet hors du disque
        data[6 * 8 + 5] = f32::NAN;
        let src = Image::from_planes(8, 8, 1, data).unwrap();
        let field = Field {
            x: 4.,
            y: 4.,
            clockwise_deg: 90.,
        };
        let result = field.frame(&src, 4, &Job::new()).unwrap();
        assert_eq!(result.data()[4 * 8 + 4], 0.5);
        assert_eq!(result.data()[4 * 8 + 6], 1.);
        assert_eq!(result.data()[5 * 8 + 2], 0.75);
        assert!(result.data()[3 * 8 + 6].is_nan());
        assert!(result.data()[0].is_nan());
        let job = Job::new();
        job.cancel();
        assert!(matches!(field.frame(&src, 4, &job), Err(Error::Cancelled)));
        let f = Field {
            x: 4.5,
            clockwise_deg: 0.,
            ..field
        };
        let result = f.frame(&src, 4, &Job::new()).unwrap();
        assert_eq!(result.data()[4 * 8 + 4], 0.25);
        assert!(result.data()[6 * 8 + 4].is_nan());
    }
}
