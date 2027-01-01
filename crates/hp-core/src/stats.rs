//! Mesures simples d'une image : médiane et dispersion du fond de ciel, courbe des tons moyens.
//!
//! Ces outils servent à plusieurs endroits (aperçu à l'écran, conseils des étapes, étirement),
//! d'où leur place dans le socle.

use crate::Image;

/// Mesures d'un canal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChannelStats {
    /// Valeur du milieu : sur une image du ciel, c'est le niveau du fond.
    pub median: f32,
    /// Écart absolu médian, ramené à l'écart-type d'un bruit gaussien (× 1,4826).
    pub mad: f32,
}

impl ChannelStats {
    /// Mesure chaque canal. Pour aller vite, on n'utilise qu'un pixel sur `stride` (le résultat change à peine).
    pub fn measure(img: &Image, stride: usize) -> Vec<Self> {
        (0..img.channels())
            .map(|c| {
                let mut s: Vec<f32> = img.plane(c).iter().step_by(stride.max(1)).copied().collect();
                let median = median_in_place(&mut s);
                let mut dev: Vec<f32> = s.iter().map(|v| (v - median).abs()).collect();
                let mad = 1.4826 * median_in_place(&mut dev);
                Self { median, mad }
            })
            .collect()
    }
}

/// Médiane d'une liste (la liste est réordonnée au passage).
pub fn median_in_place(v: &mut [f32]) -> f32 {
    if v.is_empty() {
        return 0.0;
    }
    let mid = v.len() / 2;
    *v.select_nth_unstable_by(mid, f32::total_cmp).1
}

/// Courbe des tons moyens (MTF), de paramètre `m` entre 0 et 1.
///
/// `MTF(x) = (m − 1)·x / ((2m − 1)·x − m)` : vaut 0 en 0, 1 en 1, et 0,5 en `x = m`.
/// Plus `m` est petit, plus les tons sombres sont éclaircis.
#[inline]
pub fn mtf(m: f32, x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    (m - 1.0) * x / ((2.0 * m - 1.0) * x - m)
}

/// Pour régler une courbe quand le fond est nul ou presque, viser au moins
/// un pas 16 bits. Cette borne porte sur le calcul du gain, jamais sur les pixels.
pub const MIN_AUTO_BACKGROUND: f32 = 1.0 / 65_535.0;

/// Réglage d'un étirement automatique « point noir + tons moyens », pour un canal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AutoCurve {
    /// Tout ce qui est sous ce niveau devient noir.
    pub black: f32,
    /// Paramètre de la courbe des tons moyens.
    pub m: f32,
}

impl AutoCurve {
    /// Point noir juste sous le bruit du fond (médiane − 2,8 × MAD), puis le fond est amené à `target`.
    pub fn from_stats(s: &ChannelStats, target: f32) -> Self {
        // Une médiane au blanc donnerait m = 1 et masquerait tous les tons intermédiaires.
        if s.median >= 1. {
            return Self { black: 0., m: 0.5 };
        }
        let target = target.clamp(0.01, 0.9);
        let black = if s.mad > 0.0 {
            (s.median - 2.8 * s.mad).clamp(0.0, 0.99)
        } else {
            0.0
        };
        let range = (1.0 - black).max(1e-6);
        let bg = ((s.median - black) / range).clamp(MIN_AUTO_BACKGROUND, 1.0);
        // On cherche m tel que MTF(m, bg) = target ; l'équation s'inverse : m = MTF(target, bg).
        Self {
            black,
            m: mtf(target, bg),
        }
    }

    /// Valeur étirée d'une valeur linéaire.
    #[inline]
    pub fn apply(&self, x: f32) -> f32 {
        let range = (1.0 - self.black).max(1e-6);
        mtf(self.m, ((x - self.black) / range).clamp(0.0, 1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_or_constant_sky_keeps_intermediate_tones() {
        for median in [0., 1e-8, 0.03, 1.02] {
            let curve = AutoCurve::from_stats(&ChannelStats { median, mad: 0. }, 0.2);
            assert_eq!(curve.apply(0.), 0.);
            assert!(curve.apply(0.0001) < 0.9);
            assert!(curve.apply(0.0001) < curve.apply(0.001));
            if median > 0. {
                assert!(curve.apply(median) > 0.);
            }
        }
    }

    #[test]
    fn mtf_basics() {
        assert_eq!(mtf(0.3, 0.0), 0.0);
        assert_eq!(mtf(0.3, 1.0), 1.0);
        assert!((mtf(0.3, 0.3) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn background_lands_on_target() {
        let data: Vec<f32> = (0..10_000)
            .map(|i| 0.03 + 0.002 * ((i % 7) as f32 - 3.0) / 3.0)
            .collect();
        let img = Image::from_planes(100, 100, 1, data).unwrap();
        let stats = ChannelStats::measure(&img, 1);
        assert!((stats[0].median - 0.03).abs() < 1e-3);
        let c = AutoCurve::from_stats(&stats[0], 0.25);
        assert!((c.apply(stats[0].median) - 0.25).abs() < 0.01);
        assert_eq!(c.apply(1.0), 1.0);
    }
}
