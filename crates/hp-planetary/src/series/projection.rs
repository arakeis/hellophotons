//! Reprojection orthographique d'empilements courts, avant toute accentuation.
//! Grille de sortie centrée, nord en haut, est céleste à gauche.
//! Les positions sont celles de l'observateur à l'UTC moyen de chaque pile.
use super::{Error, sample};
use hp_core::{Image, Job};
use serde::{Deserialize, Serialize};

/// Rapport des rayons polaire et équatorial de Jupiter (Horizons, km).
const Q: f64 = 66854. / 71492.;

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Jupiter {
    /// Méridien central, système III, longitude ouest.
    pub west_deg: f64,
    /// Latitude planétographique du centre apparent du disque.
    pub latitude_deg: f64,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Geometry {
    pub x: f64,
    pub y: f64,
    pub equatorial_px: f64,
    /// Angle horaire du pôle nord depuis le haut de l'image.
    pub north_deg: f64,
    /// None : recentrage, orientation et échelle uniquement.
    pub jupiter: Option<Jupiter>,
}

#[derive(Clone, Copy)]
struct View {
    sin: f64,
    cos: f64,
}
impl View {
    fn new(pos: Jupiter) -> Result<Self, Error> {
        if !(0. ..360.).contains(&pos.west_deg) || !(-90. ..=90.).contains(&pos.latitude_deg) {
            return Err(Error::Geometry);
        }
        // La normale et la direction du centre ne coïncident pas sur un ellipsoïde.
        let (s, c) = pos.latitude_deg.to_radians().sin_cos();
        let (sin, cos) = (s * Q * Q).atan2(c).sin_cos();
        Ok(Self { sin, cos })
    }
    // Rayon de visée t. x = est planétaire, n = nord projeté.
    // Résoudre x² + z² + (p/Q)² = 1 et garder l'intersection avant.
    fn surface(self, x: f64, n: f64) -> Option<(f64, f64)> {
        let k = 1. / (Q * Q) - 1.;
        let a = 1. + k * self.sin * self.sin;
        let b = k * n * self.sin * self.cos;
        let c = x * x + n * n + k * (n * self.cos).powi(2) - 1.;
        let det = b * b - a * c;
        if det <= 0. {
            return None;
        }
        let t = (det.sqrt() - b) / a;
        Some((t * self.cos - n * self.sin, t * self.sin + n * self.cos))
    }
}

/// Projection source → référence en une seule interpolation. Aucun bouclage
/// du limbe. Une surface non visible dans la source reste NaN.
pub fn project(src: &Image, from: Geometry, to: Geometry, half: usize, job: &Job) -> Result<Image, Error> {
    if !(1..=1024).contains(&half)
        || !(1. ..=half as f64).contains(&to.equatorial_px)
        || !(1. ..=src.width().min(src.height()) as f64 / 2.).contains(&from.equatorial_px)
        || !(0. ..src.width() as f64).contains(&from.x)
        || !(0. ..src.height() as f64).contains(&from.y)
        || !(-180. ..=180.).contains(&from.north_deg)
    {
        return Err(Error::Geometry);
    }
    let globe = match (from.jupiter, to.jupiter) {
        (None, None) => None,
        (Some(f), Some(t)) => {
            let (s, c) = (f.west_deg - t.west_deg).to_radians().sin_cos();
            Some((View::new(f)?, View::new(t)?, s, c))
        }
        _ => return Err(Error::Geometry),
    };
    let (sin, cos) = from.north_deg.to_radians().sin_cos();
    let side = 2 * half;
    let mut out = vec![f32::NAN; side * side * src.channels()];
    for row in 0..side {
        if row % 16 == 0 {
            job.step(row as f32 / side as f32).map_err(|_| Error::Cancelled)?
        }
        for col in 0..side {
            let x = (col as f64 - half as f64) / to.equatorial_px;
            let n = (half as f64 - row as f64) / to.equatorial_px;
            let (u, v) = if let Some((source, target, s, c)) = globe {
                let Some((z, p)) = target.surface(x, n) else { continue };
                let depth = z * c - x * s;
                // La normale extérieure doit pointer vers l'observateur.
                if depth * source.cos + p * source.sin / (Q * Q) <= 0. {
                    continue;
                }
                (x * c + z * s, p * source.cos - depth * source.sin)
            } else {
                (x, n)
            };
            let sx = from.x + from.equatorial_px * (u * cos + v * sin);
            let sy = from.y + from.equatorial_px * (u * sin - v * cos);
            for k in 0..src.channels() {
                out[(k * side + row) * side + col] = sample(src, k, sx, sy);
            }
        }
    }
    job.step(1.).map_err(|_| Error::Cancelled)?;
    Image::from_planes(side, side, src.channels(), out).map_err(|_| Error::Geometry)
}

/// Entrées déjà projetées. La sortie ne garde que le support commun des
/// mesures. Les filtres sont affectés explicitement dans l'ordre R, V, B.
pub fn combine(views: &[Image], rgb: bool, job: &Job) -> Result<Image, Error> {
    let Some(first) = views.first() else {
        return Err(Error::Geometry);
    };
    let (w, h, n) = (first.width(), first.height(), first.channels());
    if views.len() < 2
        || (rgb && (views.len() != 3 || n != 1))
        || views.iter().any(|v| (v.width(), v.height(), v.channels()) != (w, h, n))
    {
        return Err(Error::Geometry);
    }
    let channels = if rgb { 3 } else { n };
    let mut data = vec![f32::NAN; w * h * channels];
    let mut valid = false;
    for i in 0..w * h {
        if i % 8192 == 0 {
            job.step(i as f32 / (w * h) as f32).map_err(|_| Error::Cancelled)?
        }
        if views.iter().any(|v| (0..n).any(|k| !v.plane(k)[i].is_finite())) {
            continue;
        }
        valid = true;
        for k in 0..channels {
            data[k * w * h + i] = if rgb {
                views[k].plane(0)[i]
            } else {
                (views.iter().map(|v| v.plane(k)[i] as f64).sum::<f64>() / views.len() as f64) as f32
            }
        }
    }
    if !valid {
        return Err(Error::Geometry);
    }
    job.step(1.).map_err(|_| Error::Cancelled)?;
    Image::from_planes(w, h, channels, data).map_err(|_| Error::Geometry)
}
