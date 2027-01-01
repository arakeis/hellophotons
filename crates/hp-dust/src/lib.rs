//! Correction des poussières sur les plans linéaires mono, Bayer ou RVB.
//! Les coordonnées désignent les centres de pixels à partir de (0, 0).
//! Modèle empirique ByeByeDonut : profil logarithmique radial/harmonique et gain
//! achromatique, avec plafonds. Définition et limites : tools/dust-lab/README.md.
//! Cette correction multiplicative estimée ne remplace pas une calibration par flats.
use serde::{Deserialize, Serialize};

mod ffi;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sign {
    Dark,
    Bright,
}

impl Sign {
    pub fn of(v: f64) -> Self {
        if v < 0.0 { Self::Dark } else { Self::Bright }
    }

    pub fn factor(self) -> f64 {
        if self == Self::Dark { -1.0 } else { 1.0 }
    }
}

/// Les seules mesures nécessaires au calcul du gain.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Zone {
    pub x: f64,
    pub y: f64,
    pub radius: f64,
    pub axis_ratio: Option<f64>,
    pub angle: Option<f64>,
    pub inner_radius: Option<f64>,
    pub sign: Sign,
    pub log_profile: [f64; 15],
    pub log_harmonics: Option<[[f64; 20]; 5]>,
    pub halo_offset: Option<[f64; 2]>,
    #[serde(default)]
    pub clipped: bool,
    #[serde(default)]
    pub manual: bool,
}

/// Plafond du profil, en logarithme. Une trace marquée à la main et coupée par le bord peut
/// dépasser celui des détections automatiques, ombre ou halo. Le gain reste achromatique.
pub fn profile_limit(manual_edge: bool) -> f64 {
    if manual_edge { 0.18 } else { 0.05 }
}

/// Contrôle commun à l'écran, au projet et à la relecture d'une recette : chaque zone tient
/// dans l'image et aucune n'en touche une autre. Renvoie le rang de la première refusée.
pub fn check_all(zones: &[Zone], width: usize, height: usize, version: u8) -> Result<(), usize> {
    let refused = |&(i, z): &(usize, &Zone)| {
        !z.valid_for(width, height, version) || zones[..i].iter().any(|other| z.overlaps(other))
    };
    zones.iter().enumerate().find(refused).map_or(Ok(()), |(i, _)| Err(i))
}

impl Zone {
    pub fn paired(&self) -> bool {
        self.halo_offset.is_some()
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        self.closer_than(other, 0.0)
    }

    /// Vrai si deux empreintes se touchent, ou passent à moins de `margin` pixels l'une de
    /// l'autre. Une paire compte pour deux disques, pas pour tout l'espace qui les entoure.
    pub fn closer_than(&self, other: &Self, margin: f64) -> bool {
        let limit = self.reach() + other.reach() + margin;
        let near = |[x, y]: [f64; 2]| other.centers().any(|[u, v]| (x - u).hypot(y - v) < limit);
        self.centers().any(near)
    }

    /// Vrai si la correction peut changer ce pixel.
    pub fn covers(&self, x: f64, y: f64) -> bool {
        self.centers().any(|[u, v]| (x - u).hypot(y - v) <= self.reach())
    }

    fn centers(&self) -> impl Iterator<Item = [f64; 2]> {
        let halo = self.halo_offset.map(|[dx, dy]| [self.x + dx, self.y + dy]);
        [[self.x, self.y]].into_iter().chain(halo)
    }

    /// Rayon d'un seul anneau, extinction comprise.
    fn reach(&self) -> f64 {
        self.radius * if self.log_harmonics.is_some() { 1.95 } else { 1.45 }
    }

    pub fn valid_for(&self, width: usize, height: usize, version: u8) -> bool {
        // Une mesure manuelle peut s'approcher d'un seul bord si la
        // couronne tient entièrement du côté des trois autres bords.
        let r = if self.clipped {
            if self.axis_ratio.is_none() || self.paired() || self.log_harmonics.is_some() {
                return false;
            }
            let margins = [self.x, self.y, width as f64 - self.x, height as f64 - self.y];
            if self.manual && margins.iter().filter(|&&m| m >= self.radius).count() >= 3 {
                0.0
            } else {
                0.5 * self.radius
            }
        } else {
            self.support()
        };
        let limit = profile_limit(self.clipped && self.manual);
        self.valid_shape(version)
            && (r..width as f64 - r).contains(&self.x)
            && (r..height as f64 - r).contains(&self.y)
            && self
                .log_profile
                .iter()
                .all(|v| (0.0..=limit).contains(&(self.sign.factor() * v)))
            && self
                .log_harmonics
                .iter()
                .flatten()
                .flatten()
                .all(|v| v.is_finite() && v.abs() <= 2.0)
    }

    // La première recette ne connaissait que les cercles de la grille.
    // En V4, le rayon est le demi-grand axe. Le disque englobant reste
    // conservateur pour les vérifications de bord et de chevauchement.
    fn valid_shape(&self, version: u8) -> bool {
        if let Some([dx, dy]) = self.halo_offset
            && (self.sign != Sign::Dark
                || self.axis_ratio != Some(1.0)
                || self.angle != Some(0.0)
                || self.inner_radius.is_none()
                || self.log_harmonics.is_some()
                || !(0.25..=1.35).contains(&(dx.hypot(dy) / self.radius)))
        {
            return false;
        }
        match (self.axis_ratio, self.angle) {
            (None, None) => self.inner_radius.is_none() && (30.0..=240.0).contains(&self.radius),
            (Some(q), Some(angle)) => {
                version >= 2
                    && (21.0..=336.0).contains(&self.radius)
                    && (0.75..=1.0).contains(&q)
                    && angle.abs() <= std::f64::consts::FRAC_PI_2
                    && self.inner_radius.is_none_or(|r| r > 0.0 && r < self.radius)
            }
            _ => false,
        }
    }

    /// Rayon du disque hors duquel aucun pixel ne change.
    pub fn support(&self) -> f64 {
        self.reach() + self.halo_offset.map_or(0.0, |[dx, dy]| dx.hypot(dy))
    }

    /// Trace laissée dans le logarithme de l'image, à cette distance du centre.
    pub fn profile(&self, dx: f64, dy: f64) -> f64 {
        let shadow = self.single_profile(dx, dy);
        match self.halo_offset {
            Some([x, y]) => shadow - self.single_profile(dx - x, dy - y),
            None => shadow,
        }
    }

    fn single_profile(&self, dx: f64, dy: f64) -> f64 {
        // Échantillons à 0,05, 0,15, … rayon. Les termes angulaires
        // s'annulent au centre, la moyenne y reste constante.
        let (dx, dy) = match (self.axis_ratio, self.angle) {
            (Some(q), Some(angle)) => {
                let (s, c) = angle.sin_cos();
                (c * dx + s * dy, (c * dy - s * dx) / q)
            }
            _ => (dx, dy),
        };
        let distance = dx.hypot(dy) / self.radius;
        let index = (distance * 10.0 - 0.5).max(0.0);
        let i = index as usize;
        let interpolate = |values: &[f64]| {
            if index > (values.len() - 1) as f64 {
                return 0.0;
            }
            let a = values[i];
            a + (values.get(i + 1).copied().unwrap_or(a) - a) * index.fract()
        };
        let Some([mean, c1, s1, c2, s2]) = &self.log_harmonics else {
            return interpolate(&self.log_profile);
        };
        let theta = dy.atan2(dx);
        let angular = interpolate(c1) * theta.cos()
            + interpolate(s1) * theta.sin()
            + interpolate(c2) * (2.0 * theta).cos()
            + interpolate(s2) * (2.0 * theta).sin();
        self.sign.factor() * (interpolate(mean) + angular * (distance / 0.05).min(1.0)).clamp(0.0, 0.12)
    }

    /// Applique une zone dans une image planaire, après contrôle de ses dimensions.
    pub fn apply_f32(&self, data: &mut [f32], width: usize, height: usize) -> bool {
        self.apply(data, width, height, |v| v as f32)
    }

    fn apply<T: Copy + Into<f64>>(
        &self,
        data: &mut [T],
        width: usize,
        height: usize,
        store: impl Fn(f64) -> T,
    ) -> bool {
        let Some(plane) = width.checked_mul(height) else {
            return false;
        };
        if plane == 0
            || !data.len().is_multiple_of(plane)
            || !matches!(data.len() / plane, 1 | 3)
            || !self.valid_for(width, height, 3)
        {
            return false;
        }
        let r = self.support();
        // Une somme arrondie sur le dernier bord ne doit jamais changer de ligne.
        let last_x = ((self.x + r) as usize).min(width - 1);
        let last_y = ((self.y + r) as usize).min(height - 1);
        for y in (self.y - r).max(0.0) as usize..=last_y {
            for x in (self.x - r).max(0.0) as usize..=last_x {
                let profile = self.profile(x as f64 - self.x, y as f64 - self.y);
                if profile == 0.0 {
                    continue;
                }
                let gain = (-profile).exp();
                for channel in data.chunks_exact_mut(plane) {
                    let sample = &mut channel[y * width + x];
                    let value = (*sample).into();
                    if value.is_finite() {
                        *sample = store(value * gain);
                    }
                }
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zone(x: f64, y: f64, radius: f64, sign: Sign) -> Zone {
        Zone {
            x,
            y,
            radius,
            axis_ratio: Some(1.0),
            angle: Some(0.0),
            inner_radius: Some(0.5 * radius),
            sign,
            log_profile: [0.03 * sign.factor(); 15],
            log_harmonics: None,
            halo_offset: None,
            clipped: false,
            manual: false,
        }
    }

    #[test]
    fn a_pair_leaves_room_beside_its_two_rings() {
        let pair = Zone {
            halo_offset: Some([120.0, 0.0]),
            ..zone(300.0, 400.0, 100.0, Sign::Dark)
        };
        let beside = zone(360.0, 220.0, 25.0, Sign::Bright);
        let on_halo = zone(420.0, 300.0, 25.0, Sign::Bright);
        // Dans le cercle qui englobe la paire, mais hors des deux anneaux.
        assert!((beside.x - pair.x).hypot(beside.y - pair.y) < pair.support());
        assert!(!pair.overlaps(&beside) && !beside.overlaps(&pair));
        assert!(pair.overlaps(&on_halo) && on_halo.overlaps(&pair));
        let changed = |z: &Zone| {
            let mut data = vec![1.0f32; 900 * 800];
            assert!(z.apply_f32(&mut data, 900, 800));
            data.iter().map(|&v| v != 1.0).collect::<Vec<_>>()
        };
        let (a, b) = (changed(&pair), changed(&beside));
        assert!(a.iter().zip(&b).all(|(a, b)| !(a & b)));
        let covered = |i: usize| pair.covers((i % 900) as f64, (i / 900) as f64);
        assert!(a.iter().enumerate().all(|(i, &on)| !on || covered(i)));
    }

    #[test]
    fn a_shadow_and_a_halo_have_the_same_limits() {
        for sign in [Sign::Dark, Sign::Bright] {
            for (manual, level, valid) in [(true, 0.17, true), (true, 0.19, false), (false, 0.06, false)] {
                let edge = Zone {
                    clipped: true,
                    manual,
                    log_profile: [level * sign.factor(); 15],
                    ..zone(400.0, 760.0, 100.0, sign)
                };
                assert_eq!(edge.valid_for(900, 800, 3), valid, "{sign:?} {manual} {level}");
            }
        }
    }
}
