//! Étirement d'affichage.
//!
//! Une image linéaire est presque noire : le fond de ciel vaut ~0,03 sur une échelle de 0 à 1.
//! Pour la **voir**, on applique à l'affichage seulement une courbe qui éclaircit les tons sombres.
//! L'image elle-même n'est pas modifiée.
//!
//! Méthode (documentation publique de l'« auto-étirement d'écran ») : voir [`AutoCurve`] :
//! point noir juste sous le bruit du fond, puis courbe des tons moyens qui amène le fond à une cible.
//! Une image déjà étirée (phase 2) s'affiche telle quelle : [`DisplayStretch::identity`].

use hp_core::stats::{AutoCurve, ChannelStats};

/// Un étirement d'affichage, prêt à l'emploi : une table de correspondance par canal.
///
/// La table donne directement la valeur 8 bits de l'écran pour 65 536 niveaux d'entrée.
/// Parallèle PHP : un tableau associatif pré-calculé plutôt qu'un calcul à chaque pixel.
#[derive(Clone)]
pub struct DisplayStretch {
    luts: Vec<Vec<u8>>,
}

/// Nombre d'entrées de la table : 16 bits de précision en entrée.
const LUT_SIZE: usize = 1 << 16;

impl DisplayStretch {
    /// Points où la valeur d'écran change, pour retrouver la courbe au pixel près.
    pub fn transitions(&self) -> Vec<Vec<(u16, u8)>> {
        self.luts
            .iter()
            .map(|lut| {
                lut.iter()
                    .enumerate()
                    .filter(|&(i, value)| i == 0 || *value != lut[i - 1])
                    .map(|(i, &value)| (i as u16, value))
                    .collect()
            })
            .collect()
    }

    pub fn from_transitions(transitions: &[Vec<(u16, u8)>]) -> Option<Self> {
        if !matches!(transitions.len(), 1 | 3) {
            return None;
        }
        let luts = transitions
            .iter()
            .map(|channel| {
                if channel.first()?.0 != 0 || channel.windows(2).any(|p| p[0].0 >= p[1].0) {
                    return None;
                }
                let mut lut = vec![0; LUT_SIZE];
                for (i, &(start, value)) in channel.iter().enumerate() {
                    let end = channel.get(i + 1).map_or(LUT_SIZE, |&(end, _)| usize::from(end));
                    lut[usize::from(start)..end].fill(value);
                }
                Some(lut)
            })
            .collect::<Option<_>>()?;
        Some(Self { luts })
    }

    /// Étirement automatique : le fond de ciel est amené à `target` (0,25 = un quart de la luminosité).
    pub fn auto(stats: &[ChannelStats], target: f32) -> Self {
        Self::from_fn(stats.len(), |c, x| AutoCurve::from_stats(&stats[c], target).apply(x))
    }

    /// Conserve l’éclaircissement du vert, référence de l’étalonnage, pour tout le RVB.
    /// Une seule table suffit : `apply` la partage entre les trois canaux.
    pub fn linked_to_green(&self) -> Self {
        Self {
            luts: vec![self.luts[self.luts.len() / 2].clone()],
        }
    }

    /// Affichage sans étirement, pour une image déjà étirée.
    pub fn identity(channels: usize) -> Self {
        Self::from_fn(channels, |_, x| x)
    }

    /// Aperçu d'un étirement : une courbe par canal, échantillonnée régulièrement de 0 à 1
    /// (voir `Process::curves`). L'aperçu se met à jour sans recalculer l'image.
    pub fn from_curves(curves: &[Vec<f32>]) -> Self {
        Self::from_fn(curves.len(), |c, x| {
            let curve = &curves[c];
            let i = (x * (curve.len() - 1) as f32).round() as usize;
            curve[i.min(curve.len() - 1)]
        })
    }

    fn from_fn(channels: usize, f: impl Fn(usize, f32) -> f32) -> Self {
        let luts = (0..channels)
            .map(|c| {
                (0..LUT_SIZE)
                    .map(|i| {
                        let y = f(c, i as f32 / (LUT_SIZE - 1) as f32);
                        (y.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
                    })
                    .collect()
            })
            .collect();
        Self { luts }
    }

    /// Valeur d'écran (0 à 255) d'une valeur d'image du canal `c`.
    #[inline]
    pub fn apply(&self, c: usize, v: f32) -> u8 {
        let i = (v.clamp(0.0, 1.0) * (LUT_SIZE - 1) as f32) as usize;
        self.luts[c.min(self.luts.len() - 1)][i]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hp_core::Image;

    #[test]
    fn background_lands_on_target() {
        // Fond de ciel à 0,03 avec un peu de bruit.
        let data: Vec<f32> = (0..10_000)
            .map(|i| 0.03 + 0.002 * ((i % 7) as f32 - 3.0) / 3.0)
            .collect();
        let img = Image::from_planes(100, 100, 1, data).unwrap();
        let stats = ChannelStats::measure(&img, 1);
        let s = DisplayStretch::auto(&stats, 0.25);
        let shown = s.apply(0, stats[0].median) as f32 / 255.0;
        assert!((shown - 0.25).abs() < 0.02, "fond affiché à {shown}");
        assert_eq!(s.apply(0, 1.0), 255);
    }

    #[test]
    fn identity_keeps_values() {
        let s = DisplayStretch::identity(3);
        assert!((127..=128).contains(&s.apply(2, 0.5)));
        assert_eq!(s.apply(0, 0.0), 0);
    }
}
