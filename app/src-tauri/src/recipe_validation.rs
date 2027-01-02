//! Validation des archives sans réécriture des recettes ni recalcul des images.
//! Les paramètres historiques restent exacts ; les champs absents gardent les
//! valeurs par défaut de leur moteur. Aucune dimension d'une ancienne mesure
//! n'est comparée à l'image finale, qui peut avoir été recadrée depuis.
use hp_core::{Action, Entry, Params, UiMessage};
use hp_process::{
    boost::BoostParams, color::ColorParams, crop::CropParams, deconvolution, denoise, ghs::GhsParams,
    gradient::GradientParams,
};
use serde::Deserialize;

fn invalid() -> UiMessage {
    UiMessage::new(
        "error.project.invalidProcessingHistory",
        "Historique des traitements invalide dans le projet.",
    )
}

fn typed<T: serde::de::DeserializeOwned>(p: &Params) -> Result<T, UiMessage> {
    serde_json::from_value(p.clone()).map_err(|_| invalid())
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Reason {
    Empty,
    Noisy,
    Dark,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Side {
    Top,
    Bottom,
    Left,
    Right,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedSide {
    side: Side,
    reason: Reason,
    lines: usize,
    noise_ratio: f64,
}

/// Vérifie aussi les champs d'affichage ignorés par certains moteurs.
/// Serde ignore les champs supplémentaires : cela ne doit pas permettre de
/// glisser un faux réglage numérique dans un formulaire d'un autre moteur.
fn display_fields(p: &Params) -> Result<(), UiMessage> {
    for (field, max) in [
        ("intensity", 100.),
        ("protection", 100.),
        ("strength", 100.),
        ("stars", 70.),
        ("details", 100.),
        ("smoothing", 100.),
        ("tileOverlap", 1.),
    ] {
        if let Some(value) = p.get(field)
            && value
                .as_f64()
                .is_none_or(|n| !n.is_finite() || !(0.0..=max).contains(&n))
        {
            return Err(invalid());
        }
    }
    for field in [
        "correctOnly",
        "automaticPsf",
        "preserveBackground",
        "backgroundWarning",
        "division",
        "custom",
        "withStretch",
    ] {
        if p.get(field).is_some_and(|v| !v.is_boolean()) {
            return Err(invalid());
        }
    }
    if let Some(engine) = p.get("engine")
        && !matches!(
            engine.as_str(),
            Some("integrated" | "bxt" | "nxt" | "graxpert" | "sxt" | "starnet")
        )
    {
        return Err(invalid());
    }
    if let Some(options) = p.get("optics") {
        typed::<crate::rc_astro::BlurOptions>(options)?.validate()?;
    }
    Ok(())
}

pub(super) fn validate(entry: &Entry, channels: usize) -> Result<(), UiMessage> {
    if entry.action == Action::Skipped {
        return if entry.params.is_null() || entry.params.is_object() {
            Ok(())
        } else {
            Err(invalid())
        };
    }
    let p = &entry.params;
    // Certaines premières archives ne conservaient pas les réglages appliqués.
    // Un marqueur null ne transporte aucun contenu vers le HTML.
    if p.is_null() {
        return Ok(());
    }
    if !p.is_object() {
        return Err(invalid());
    }
    display_fields(p)?;
    match (entry.step, entry.process.as_str()) {
        (1, "load") => {
            if !p["file"].is_string() {
                return Err(invalid());
            }
        }
        (1, "identify") => {
            typed::<super::Identity>(p)?;
        }
        (2, "crop") => {
            let crop = CropParams::from_params(p).map_err(UiMessage::from)?;
            if !matches!(crop.rotate, 0 | 90 | 180 | 270)
                || !matches!(crop.ratio.as_str(), "free" | "3:2" | "4:3" | "16:9" | "1:1")
                || [crop.frame, crop.auto].iter().any(|f| {
                    f.width == 0
                        || f.height == 0
                        || f.x.checked_add(f.width).is_none()
                        || f.y.checked_add(f.height).is_none()
                })
            {
                return Err(invalid());
            }
            // CropParams ignore volontairement sides au calcul ; le HTML l'utilise.
            if let Some(sides) = p.get("sides") {
                for side in typed::<Vec<SavedSide>>(sides)? {
                    let _ = (side.side, side.reason, side.lines);
                    if !side.noise_ratio.is_finite() || side.noise_ratio < 0. {
                        return Err(invalid());
                    }
                }
            }
        }
        (3, "gradient.integre") => {
            let g: GradientParams = typed(p)?;
            if g.intensity > 100
                || g.points.len() + g.boxes.len() + g.protected.len() + g.protected_polygons.len() > 200
            {
                return Err(invalid());
            }
        }
        (3, "gradient.graxpert" | "gradient.graxpert.v2" | "gradient.graxpert.v3") => {}
        (4, "color.balance" | "color.gaia") => {
            ColorParams::parse(p).map_err(UiMessage::from)?;
        }
        (5, "sharp.deconvolution" | "sharp.deconvolution.v2") => {
            deconvolution::Settings::parse(p).map_err(UiMessage::from)?;
        }
        (5, "sharp.rc-astro.bxt") => {
            typed::<crate::rc_astro::Sharpen>(p)?.validate()?;
        }
        (
            6,
            "noise.integre" | "noise.integre.v2" | "noise.rc-astro.nxt" | "denoise.graxpert" | "denoise.graxpert.v2",
        ) => {
            typed::<crate::noise_preview::NoiseParams>(p)?;
            denoise::Settings::parse(p).map_err(UiMessage::from)?;
        }
        (7, "stretch.ghs") => {
            GhsParams::from_params(p, channels).map_err(UiMessage::from)?;
        }
        (7, "stretch.green") => {}
        (8, "stars.rc-astro.sxt" | "stars.starnet") => {}
        (9, "boost.objet") => {
            BoostParams::parse(p)
                .and_then(|b| b.validate())
                .map_err(UiMessage::from)?;
        }
        (10, "export") => {}
        (
            11,
            "optics.rc-astro.bxt"
            | "optics.integrated.v1"
            | "optics.integrated.v2"
            | "optics.integrated.v3"
            | "optics.integrated.v4"
            | "optics.integrated.v5"
            | "optics.integrated.v6"
            | "optics.integrated.v7",
        ) => {}
        (12, "dust.v1") => {
            hp_process::dust::check_saved(p).map_err(UiMessage::from)?;
        }
        _ => return Err(invalid()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use hp_core::{Context, Image};
    use serde_json::json;

    fn entry(step: u8, process: &str, params: Params) -> Entry {
        Entry {
            step,
            process: process.into(),
            params,
            action: Action::Applied,
            label: "Archive".into(),
            at: 0,
            duration_ms: 0,
            quality: None,
            preview_sd: None,
        }
    }

    #[test]
    fn historical_defaults_are_checked_without_rewriting_them() {
        let image = Image::black(90, 60, 3).unwrap();
        let registry = hp_process::Registry::new();
        for step in [2, 3, 4, 5, 6, 7, 9] {
            let process = registry.for_step(step).unwrap();
            let saved = entry(step, process.id(), process.default_params(&image, &Context::default()));
            let before = saved.params.clone();
            validate(&saved, 3).unwrap();
            assert_eq!(saved.params, before);
        }
        for (step, process, p) in [
            (3, "gradient.integre", json!({"intensity":75})),
            (5, "sharp.deconvolution", json!({"strength":16})),
            (6, "noise.integre", json!({"intensity":60})),
            (
                6,
                "noise.integre.v2",
                json!({"intensity":60,"protection":70,"engine":"integrated"}),
            ),
            (11, "optics.rc-astro.bxt", json!({"correctOnly":true,"version":"2.7.0"})),
        ] {
            validate(&entry(step, process, p), 3).unwrap();
        }
    }

    #[test]
    fn hostile_numeric_and_display_fields_are_rejected_for_each_form() {
        let image = Image::black(90, 60, 3).unwrap();
        let registry = hp_process::Registry::new();
        let attack = json!("\"><img src=x onerror=window.__hpSecurityInjection=1>");
        for (step, fields) in [
            (2, vec!["rotate", "mirror", "ratio"]),
            (3, vec!["intensity", "fineness"]),
            (5, vec!["strength", "protectStars"]),
            (6, vec!["intensity", "protection"]),
            (7, vec!["b", "lp", "hp"]),
            (9, vec!["contrast", "saturation"]),
        ] {
            let process = registry.for_step(step).unwrap();
            for field in fields {
                let mut p = process.default_params(&image, &Context::default());
                p[field] = attack.clone();
                assert!(validate(&entry(step, process.id(), p), 3).is_err(), "{step}: {field}");
            }
        }
        let crop = registry.for_step(2).unwrap();
        for field in ["side", "reason", "lines", "noiseRatio"] {
            let mut p = crop.default_params(&image, &Context::default());
            p["sides"] = json!([{"side":"top", "reason":"noisy", "lines":1, "noiseRatio":2.0}]);
            p["sides"][0][field] = attack.clone();
            assert!(validate(&entry(2, "crop", p), 3).is_err(), "{field}");
        }
        for (step, process, field) in [
            (3, "gradient.graxpert", "smoothing"),
            (5, "sharp.rc-astro.bxt", "stars"),
            (6, "noise.rc-astro.nxt", "intensity"),
            (11, "optics.rc-astro.bxt", "correctOnly"),
        ] {
            let p = json!({field:attack});
            assert!(validate(&entry(step, process, p), 3).is_err(), "{process}");
        }
    }
}
