//! Rejeu de la sélection de ByeByeDonut sur les plans linéaires d'origine.
//! Les positions sont exprimées en centres de pixels, à partir de (0, 0).
use hp_core::{Advice, Context, Image, Job, Level, Params, Process, ProcessError};
use serde::Deserialize;

pub struct Dust;

#[derive(Deserialize)]
struct Selection {
    version: u8,
    width: usize,
    height: usize,
    channels: usize,
    zones: Vec<Zone>,
}

#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Sign {
    Dark,
    Bright,
}

#[derive(Deserialize)]
struct Zone {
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
}

impl Selection {
    fn validate(&self, image: &Image) -> Result<(), ProcessError> {
        if !matches!(self.version, 1..=3)
            || (self.version == 3) != self.zones.iter().any(|z| z.halo_offset.is_some())
            || (self.width, self.height, self.channels) != (image.width(), image.height(), image.channels())
            || self.zones.is_empty()
            || self.zones.len() > image.plane_len() / (80 * 80)
        {
            return Err(ProcessError::BadParams(
                "Sélection de poussières incompatible avec cette image.".into(),
            ));
        }
        for (i, z) in self.zones.iter().enumerate() {
            let r = z.support();
            if !z.valid_shape(self.version)
                || !(r..self.width as f64 - r).contains(&z.x)
                || !(r..self.height as f64 - r).contains(&z.y)
                || !z
                    .log_profile
                    .iter()
                    .all(|v| (0.0..=0.05).contains(&(z.direction() * v)))
                || z.log_harmonics
                    .iter()
                    .flatten()
                    .flatten()
                    .any(|v| !v.is_finite() || v.abs() > 2.0)
                || self.zones[..i]
                    .iter()
                    .any(|other| (z.x - other.x).hypot(z.y - other.y) < r + other.support())
            {
                return Err(ProcessError::BadParams(format!(
                    "Zone de poussière {} invalide ou superposée.",
                    i + 1
                )));
            }
        }
        Ok(())
    }
}

impl Zone {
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

    fn apply(&self, image: &mut Image) {
        let r = self.support();
        let stride = image.width();
        let plane = image.plane_len();
        for y in (self.y - r) as usize..=(self.y + r) as usize {
            for x in (self.x - r) as usize..=(self.x + r) as usize {
                let profile = self.profile(x as f64 - self.x, y as f64 - self.y);
                if profile == 0.0 {
                    continue;
                }
                let gain = (-profile).exp();
                for channel in image.data_mut().chunks_exact_mut(plane) {
                    let sample = &mut channel[y * stride + x];
                    if sample.is_finite() {
                        *sample = (f64::from(*sample) * gain) as f32;
                    }
                }
            }
        }
    }
}

impl Process for Dust {
    fn id(&self) -> &'static str {
        "dust.v1"
    }
    fn done_label(&self) -> &'static str {
        "Traces de poussière corrigées"
    }

    fn history_label(&self, _: &Image, params: &Params) -> String {
        let n = params["zones"].as_array().map_or(0, Vec::len);
        if n == 1 {
            "ByeByeDonut · 1 zone corrigée".into()
        } else {
            format!("ByeByeDonut · {n} zones corrigées")
        }
    }

    fn advise(&self, _: &Image, ctx: &Context) -> Advice {
        if ctx.stretched {
            Advice::new(
                Level::Unavailable,
                "Image déjà étirée",
                "Reviens au recadrage dans l’historique.",
            )
        } else {
            Advice::new(
                Level::Available,
                "Recherche automatique",
                "Vérifie chaque zone dans la fenêtre ByeByeDonut avant de l’appliquer au projet.",
            )
        }
    }

    fn default_params(&self, _: &Image, _: &Context) -> Params {
        Params::Null
    }

    fn run(&self, img: &Image, params: &Params, job: &Job) -> Result<Image, ProcessError> {
        job.step(0.0)?;
        let selection = Selection::deserialize(params).map_err(|e| ProcessError::BadParams(e.to_string()))?;
        selection.validate(img)?;
        let mut result = img.clone();
        for (i, zone) in selection.zones.iter().enumerate() {
            zone.apply(&mut result);
            job.step((i + 1) as f32 / selection.zones.len() as f32)?;
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fixture() -> (Image, Params) {
        let data = [0.1, 0.2, 0.5].into_iter().flat_map(|x| vec![x; 320 * 160]).collect();
        let image = Image::from_planes(320, 160, 3, data).unwrap();
        let params = json!({"version":1,"width":320,"height":160,"channels":3,"zones":[
            {"x":80,"y":80,"radius":40,"sign":"dark","log_profile":vec![-0.02;15]},
            {"x":240,"y":80,"radius":40,"sign":"bright","log_profile":vec![0.03;15],
             "log_harmonics":vec![[0.09;20],[0.06;20],[0.;20],[0.;20],[0.;20]]}
        ]});
        (image, params)
    }

    #[test]
    fn mixed_selection_preserves_chroma_and_untouched_pixels() {
        let (mut image, params) = fixture();
        image.plane_mut(2)[80 * 320 + 81] = f32::NAN;
        let result = Dust.run(&image, &params, &Job::new()).unwrap();
        for channel in 0..3 {
            for (x, level) in [
                (0, 0.),
                (80, -0.02),
                (139, 0.),
                (200, 0.03),
                (240, 0.09),
                (241, 0.12),
                (280, 0.12),
                (319, 0.),
            ] {
                let i = 80 * 320 + x;
                assert_eq!(
                    result.plane(channel)[i],
                    (f64::from(image.plane(channel)[i]) * f64::exp(-level)) as f32
                );
            }
        }
        assert!(result.plane(2)[80 * 320 + 81].is_nan());
    }

    #[test]
    fn rotated_ellipse_and_legacy_recipes() {
        let (image, mut p) = fixture();
        let z = &mut p["zones"][0];
        z["axis_ratio"] = json!(0.8);
        z["angle"] = json!(std::f64::consts::FRAC_PI_2);
        z["inner_radius"] = json!(13.3);
        z["radius"] = json!(39.7);
        let run = |recipe: &Params| Dust.run(&image, recipe, &Job::new());
        assert!(run(&p).is_err());
        p["version"] = json!(2);
        let out = run(&p).unwrap();
        assert_eq!(out.plane(0)[80 * 320 + 132], 0.1);
        assert!(out.plane(0)[132 * 320 + 80] > 0.1);
        for (key, bad) in [
            ("angle", 3.),
            ("axis_ratio", 0.7),
            ("inner_radius", 40.),
            ("radius", 19.),
        ] {
            let mut invalid = p.clone();
            invalid["zones"][0][key] = json!(bad);
            assert!(run(&invalid).is_err());
        }
    }

    #[test]
    fn paired_shadow_and_halo_are_replayed_together() {
        let (image, mut p) = fixture();
        p["zones"][0]["axis_ratio"] = json!(1.);
        p["zones"][0]["angle"] = json!(0.);
        p["zones"][0]["inner_radius"] = json!(12.);
        p["zones"][0]["halo_offset"] = json!([20., 0.]);
        let run = |recipe: &Params| Dust.run(&image, recipe, &Job::new());
        assert!(run(&p).is_err());
        p["version"] = json!(3);
        let output = run(&p).unwrap();
        // Profil constant. Les contributions s'annulent dans la partie commune.
        for (x, exponent) in [(0, 0.), (30, 0.02), (90, 0.), (150, -0.02)] {
            for c in 0..3 {
                let i = 80 * 320 + x;
                let expected = f64::from(image.plane(c)[i]) * f64::exp(exponent);
                assert_eq!(output.plane(c)[i], expected as f32);
            }
        }
        for (key, bad) in [
            ("x", json!(70)),
            ("x", json!(90)),
            ("sign", json!("bright")),
            ("halo_offset", json!([0, 0])),
            ("halo_offset", json!([75, 0])),
            ("axis_ratio", json!(0.9)),
            ("log_harmonics", json!(vec![[0.; 20]; 5])),
        ] {
            let mut invalid = p.clone();
            invalid["zones"][0][key] = bad;
            assert!(run(&invalid).is_err(), "{key}");
        }
    }

    #[test]
    fn checks_geometry_profiles_and_cancellation_before_applying() {
        let (image, params) = fixture();
        for (path, bad) in [
            ("/width", json!(321)),
            ("/version", json!(3)),
            ("/zones/0/x", json!(0)),
            ("/zones/1/x", json!(210)),
            ("/zones/0/log_profile/3", json!(0.01)),
            ("/zones/1/log_harmonics/2/3", json!(3)),
            ("/zones", json!([])),
        ] {
            let mut p = params.clone();
            *p.pointer_mut(path).unwrap() = bad;
            assert!(Dust.run(&image, &p, &Job::new()).is_err(), "{path}");
        }
        let job = Job::new();
        job.cancel();
        assert!(matches!(Dust.run(&image, &params, &job), Err(ProcessError::Cancelled)));
    }
}
