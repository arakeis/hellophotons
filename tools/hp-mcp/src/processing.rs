//! Sous-ensemble local des traitements de l'application. Aucun nom de programme,
//! profil provenant du client ou paramètre de rejeu libre.
use crate::{ReadResult, dust::Found};
use hp_core::{Context, Image, Job, Process};
use hp_process::{color, deconvolution, denoise, dust, ghs, gradient};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DustSelection {
    /// Identifiants distincts renvoyés par detect_dust sur cette image, de 1 à 100.
    #[schemars(length(min = 1, max = 100))]
    ids: Vec<u32>,
    /// Même valeur que lors de la détection. Désactivé par défaut.
    #[serde(default)]
    pub diffuse: bool,
}

#[derive(Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Noise {
    /// Intensité de la réduction du bruit, en pourcentage.
    #[schemars(range(min = 0, max = 100))]
    intensity: u8,
    /// Protection des détails, en pourcentage.
    #[schemars(range(min = 0, max = 100))]
    protection: u8,
}

/// Étapes facultatives, exécutées dans l'ordre du parcours sur les pixels natifs.
#[derive(Default, Deserialize, Serialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Processing {
    /// Rejouer uniquement les zones indiquées de ByeByeDonut V4 (FITS ou XISF).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dust: Option<DustSelection>,
    /// Soustraction du gradient automatique, en pourcentage.
    #[schemars(range(min = 0, max = 100))]
    gradient: u8,
    /// Équilibrer les couleurs RVB et neutraliser le fond avec le filtre détecté.
    pub color: bool,
    /// Déconvolution en pourcentage, avec protection des étoiles.
    #[schemars(range(min = 0, max = 100))]
    sharpen: u8,
    /// Réduire le bruit avec le moteur intégré.
    #[serde(skip_serializing_if = "Option::is_none")]
    denoise: Option<Noise>,
    /// Étirement GHS automatique adapté à la cible et au filtre.
    pub stretch: bool,
}

impl Processing {
    pub fn validate(&self) -> ReadResult<()> {
        if self.gradient > 100
            || self.sharpen > 100
            || self
                .denoise
                .as_ref()
                .is_some_and(|p| p.intensity > 100 || p.protection > 100)
        {
            return Err("Les pourcentages doivent être compris entre 0 et 100.");
        }
        if let Some(d) = &self.dust
            && (d.ids.is_empty()
                || d.ids.len() > 100
                || d.ids
                    .iter()
                    .enumerate()
                    .any(|(i, id)| !(1..=100).contains(id) || d.ids[..i].contains(id)))
        {
            return Err("Indique des zones distinctes de detect_dust, entre 1 et 100.");
        }
        Ok(())
    }

    pub fn is_original(&self) -> bool {
        !self.color
            && !self.stretch
            && self.gradient == 0
            && self.sharpen == 0
            && self.denoise.as_ref().is_none_or(|d| d.intensity == 0)
            && self.dust.is_none()
    }

    pub fn apply(
        &self,
        image: &Image,
        analysis: &hp_analyze::Analysis,
        found: Option<&Found>,
        job: &Job,
    ) -> ReadResult<Option<Image>> {
        let ctx = Context {
            object: analysis.object_kind,
            narrowband: analysis.image_type.kind == hp_analyze::ImageType::BiBand,
            stretched: false,
        };
        // Chaque variante repart de la source. Une étape libère le résultat de la précédente.
        let mut result = None;
        let mut witness = None;
        if let Some(selection) = &self.dust {
            let params = found.ok_or("Détection manquante.")?.recipe(&selection.ids)?;
            result = Some(
                dust::Dust
                    .run(image, &params, job)
                    .map_err(|_| "Zones incompatibles, superposées ou trop proches du bord.")?,
            );
        }
        if self.gradient != 0 {
            result = Some(
                gradient::Gradient
                    .run(
                        result.as_ref().unwrap_or(image),
                        &json!({"intensity":self.gradient}),
                        job,
                    )
                    .map_err(|_| "Gradient impossible à estimer sur cette image.")?,
            );
        }
        if self.color {
            let params = color::ColorParams {
                filter: color::Filter::from_header(analysis.header.filter.as_deref(), ctx.narrowband),
                camera: analysis.header.camera.clone(),
                ..Default::default()
            };
            result = Some(
                color::run(result.as_ref().unwrap_or(image), &params, job)
                    .map_err(|_| "L'équilibrage exige une image RVB et des références fiables.")?
                    .0,
            );
        }
        if self.sharpen != 0 {
            result = Some(
                deconvolution::Deconvolution
                    .run(
                        result.as_ref().unwrap_or(image),
                        &json!({"strength":self.sharpen,"protectStars":true}),
                        job,
                    )
                    .map_err(|_| "Netteté impossible à calculer. Vérifie les étoiles de référence.")?,
            );
        }
        if let Some(n) = &self.denoise
            && n.intensity > 0
        {
            if self.stretch {
                let before = result.as_ref().unwrap_or(image);
                witness = Some(
                    denoise::legacy::witness(before, &ctx, n.intensity, job)
                        .map_err(|_| "Réduction du bruit impossible sur cette image.")?,
                );
            }
            result = Some(
                denoise::Denoise
                    .run(result.as_ref().unwrap_or(image), &json!(n), job)
                    .map_err(|_| "Réduction du bruit impossible sur cette image.")?,
            );
        }
        if self.stretch {
            let input = result.as_ref().unwrap_or(image);
            // Après le débruitage, la courbe se mesure sur l'image témoin, comme dans l'application.
            let params = ghs::Ghs.default_params(witness.as_ref().unwrap_or(input), &ctx);
            result = Some(
                ghs::Ghs
                    .run(input, &params, job)
                    .map_err(|_| "Étirement GHS impossible.")?,
            );
        }
        Ok(result)
    }
}
