//! Rejeu de la sélection de ByeByeDonut sur les plans linéaires d'origine.
//! Les positions sont exprimées en centres de pixels, à partir de (0, 0).
use hp_core::{Advice, Context, Image, Job, Level, Params, Process, ProcessError};
use hp_dust::Zone;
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

impl Selection {
    fn validate(&self, image: &Image) -> Result<(), ProcessError> {
        self.validate_dimensions(image.width(), image.height(), image.channels())
    }

    fn validate_dimensions(&self, width: usize, height: usize, channels: usize) -> Result<(), ProcessError> {
        if !matches!(self.version, 1..=3)
            || (self.version == 3) != self.zones.iter().any(Zone::paired)
            || (self.width, self.height, self.channels) != (width, height, channels)
            || !matches!(channels, 1 | 3)
            || self.zones.is_empty()
            || width
                .checked_mul(height)
                .is_none_or(|n| self.zones.len() > n / (80 * 80))
        {
            return Err(ProcessError::BadParams(hp_core::UiMessage::new(
                "error.dust.selectionImageMismatch",
                "Sélection de poussières incompatible avec cette image.",
            )));
        }
        hp_dust::check_all(&self.zones, self.width, self.height, self.version).map_err(|i| {
            ProcessError::BadParams(
                hp_core::UiMessage::new(
                    "error.dust.zone",
                    format!("Zone de poussière {} invalide ou superposée.", i + 1),
                )
                .arg("index", i + 1),
            )
        })
    }
}

/// Vérifier qu'une sélection convient à cette image, sans la rejouer.
pub fn check(image: &Image, params: &Params) -> Result<(), ProcessError> {
    parse(image, params).map(|_| ())
}

/// Valider une recette historique dont l'image de départ n'est plus conservée.
pub fn check_saved(params: &Params) -> Result<(), ProcessError> {
    let s = Selection::deserialize(params).map_err(|e| ProcessError::BadParams(e.to_string().into()))?;
    s.validate_dimensions(s.width, s.height, s.channels)
}

fn parse(image: &Image, params: &Params) -> Result<Selection, ProcessError> {
    let selection = Selection::deserialize(params).map_err(|e| ProcessError::BadParams(e.to_string().into()))?;
    selection.validate(image)?;
    Ok(selection)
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
            Advice::localized(
                Level::Unavailable,
                hp_core::UiMessage::new("advice.dust.linear.title", "Image déjà étirée"),
                hp_core::UiMessage::new("advice.dust.linear.sentence", "Reviens au recadrage dans l’historique."),
            )
        } else {
            Advice::localized(
                Level::Available,
                hp_core::UiMessage::new("advice.dust.detect.title", "Recherche automatique"),
                hp_core::UiMessage::new(
                    "advice.dust.detect.sentence",
                    "Les ombres et les halos trouvés sont montrés sur l’image avant d’être retirés.",
                ),
            )
        }
    }

    fn default_params(&self, _: &Image, _: &Context) -> Params {
        Params::Null
    }

    fn run(&self, img: &Image, params: &Params, job: &Job) -> Result<Image, ProcessError> {
        job.step(0.0)?;
        let selection = parse(img, params)?;
        let mut result = img.clone();
        for (i, zone) in selection.zones.iter().enumerate() {
            if !zone.apply_f32(result.data_mut(), selection.width, selection.height) {
                return Err(ProcessError::BadParams(hp_core::UiMessage::new(
                    "error.dust.planesMismatch",
                    "Plans de poussière incompatibles.",
                )));
            }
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
    fn clipped_radial_ring_stays_inside_each_row() {
        let (image, mut p) = fixture();
        p["version"] = json!(2);
        p["zones"] = json!([{
            "x":290,"y":80,"radius":40,"sign":"dark","log_profile":vec![-0.02;15],
            "axis_ratio":1,"angle":0
        }]);
        let run = |recipe: &Params| Dust.run(&image, recipe, &Job::new());
        assert!(run(&p).is_err());
        p["zones"][0]["clipped"] = json!(true);
        let result = run(&p).unwrap();
        for channel in 0..3 {
            let i = 80 * 320 + 319;
            assert!(result.plane(channel)[i] > image.plane(channel)[i]);
            assert_eq!(result.plane(channel)[i + 1], image.plane(channel)[i + 1]);
        }
        p["zones"][0]["x"] = json!(310);
        assert!(run(&p).is_err());
        p["zones"][0]["manual"] = json!(true);
        assert!(run(&p).is_ok());
        p["zones"][0]["log_profile"] = json!(vec![-0.18; 15]);
        assert!(run(&p).is_ok());
        p["zones"][0]["log_profile"] = json!(vec![-0.181; 15]);
        assert!(run(&p).is_err());
        p["zones"][0]["log_profile"] = json!(vec![-0.02; 15]);
        p["zones"][0]["x"] = json!(320);
        assert!(run(&p).is_err());
        p["zones"][0]["x"] = json!(310);
        p["zones"][0]["y"] = json!(10);
        assert!(run(&p).is_err());
        p["zones"][0]["y"] = json!(80);
        p["zones"][0]["log_harmonics"] = json!(vec![vec![0.01; 20]; 5]);
        assert!(run(&p).is_err());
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
