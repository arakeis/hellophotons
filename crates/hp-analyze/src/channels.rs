//! Mesures de chaque canal : fond de ciel, bruit, pixels saturés.

use hp_core::Image;
use hp_core::stats::ChannelStats;
use serde::{Deserialize, Serialize};

/// Ce qu'on mesure sur un canal.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelInfo {
    /// Niveau du fond de ciel (la médiane), entre 0 et 1.
    pub background: f32,
    /// Bruit du fond, estimé par l'écart absolu médian (MAD) ramené à un écart-type.
    pub noise: f32,
    /// Part des pixels saturés (valeur ≥ 0,999), en pourcentage.
    pub saturated_pct: f32,
}

/// Nombre de pixels lus par canal, au plus : au-delà, la mesure ne change plus.
const SAMPLES: usize = 1_000_000;

/// Mesure chaque canal sur environ un million de pixels.
pub fn measure(img: &Image) -> Vec<ChannelInfo> {
    let stride = (img.width() * img.height()).div_ceil(SAMPLES).max(1);
    ChannelStats::measure(img, stride)
        .into_iter()
        .enumerate()
        .map(|(c, s)| {
            let plane = img.plane(c);
            let (mut n, mut sat) = (0usize, 0usize);
            for &v in plane.iter().step_by(stride) {
                n += 1;
                sat += usize::from(v >= 0.999);
            }
            ChannelInfo {
                background: s.median,
                noise: s.mad,
                saturated_pct: if n == 0 { 0.0 } else { 100.0 * sat as f32 / n as f32 },
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fond_bruit_et_saturation() {
        let mut img = Image::black(100, 100, 1).unwrap();
        for (i, v) in img.plane_mut(0).iter_mut().enumerate() {
            *v = if i < 100 { 1.0 } else { 0.1 };
        }
        let m = measure(&img);
        assert_eq!(m.len(), 1);
        assert!((m[0].background - 0.1).abs() < 1e-6);
        assert_eq!(m[0].noise, 0.0);
        assert!((m[0].saturated_pct - 1.0).abs() < 1e-4);
    }
}
