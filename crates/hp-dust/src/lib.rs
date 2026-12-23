//! Correction des poussières sur les plans linéaires mono, Bayer ou RVB.
//! Les coordonnées désignent les centres de pixels à partir de (0, 0).
use serde::Deserialize;

mod ffi;

#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Sign {
    Dark,
    Bright,
}

#[derive(Deserialize)]
pub struct Zone {
    x: f64,
    y: f64,
    radius: f64,
    axis_ratio: Option<f64>,
    angle: Option<f64>,
    inner_radius: Option<f64>,
    sign: Sign,
    log_profile: [f64; 15],
    log_harmonics: Option<[[f64; 20]; 5]>,
    halo_offset: Option<[f64; 2]>,
    #[serde(default)]
    clipped: bool,
    #[serde(default)]
    manual: bool,
}

impl Zone {
    pub fn paired(&self) -> bool {
        self.halo_offset.is_some()
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        (self.x - other.x).hypot(self.y - other.y) < self.support() + other.support()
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
        // Les ombres de bord mesurées à la main peuvent dépasser le plafond
        // des détections automatiques. Le coefficient reste achromatique.
        let limit = if self.clipped && self.manual && self.sign == Sign::Dark {
            0.18
        } else {
            0.05
        };
        self.valid_shape(version)
            && (r..width as f64 - r).contains(&self.x)
            && (r..height as f64 - r).contains(&self.y)
            && self
                .log_profile
                .iter()
                .all(|v| (0.0..=limit).contains(&(self.direction() * v)))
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

    fn support(&self) -> f64 {
        self.radius * if self.log_harmonics.is_some() { 1.95 } else { 1.45 }
            + self.halo_offset.map_or(0.0, |[dx, dy]| dx.hypot(dy))
    }

    fn direction(&self) -> f64 {
        if self.sign == Sign::Dark { -1.0 } else { 1.0 }
    }

    fn profile(&self, dx: f64, dy: f64) -> f64 {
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
        self.direction() * (interpolate(mean) + angular * (distance / 0.05).min(1.0)).clamp(0.0, 0.12)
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
