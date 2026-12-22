//! La recette : la liste des actions faites sur l'image, dans l'ordre.
//!
//! C'est l'historique affiché à gauche de l'écran. Elle s'enregistre en JSON à côté de l'image
//! exportée, pour savoir plus tard comment l'image a été obtenue (et la refaire).

use serde::{Deserialize, Serialize};

use crate::Params;
use std::sync::Arc;

/// Ce qui a été fait à une étape.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    /// Le traitement a été appliqué.
    Applied,
    /// L'utilisateur a choisi de passer l'étape.
    Skipped,
}

/// Empreinte de tous les pixels et indicateurs du rendu flottant, sans LUT.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FrameMetrics {
    pub fingerprint: String,
    pub values: std::collections::BTreeMap<String, f64>,
}

/// Contrat de mesure indépendant du texte traduit et des paramètres du moteur.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Quality {
    pub algorithm: String,
    pub algorithm_version: u32,
    pub application_version: String,
    pub metrics_version: u32,
    pub engine_version: Option<String>,
    pub model_version: Option<String>,
    pub preview_reused: bool,
    pub compute_ms: Option<u64>,
    pub before: Option<FrameMetrics>,
    pub after: FrameMetrics,
    #[serde(default)]
    pub effects: std::collections::BTreeMap<String, f64>,
}

/// Vue de consultation uniquement. Le calcul et les empreintes utilisent les pixels pleine taille.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SdPreview {
    pub width: usize,
    pub height: usize,
    pub screen_stretch: bool,
    pub data_url: String,
}

/// Une ligne de la recette.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// Numéro de l'étape du parcours (1 à 10).
    pub step: u8,
    pub action: Action,
    /// Identifiant du traitement (vide pour une étape passée).
    pub process: String,
    /// Texte de l'historique. Exemple : « Image étirée ».
    pub label: String,
    pub params: Params,
    /// Heure de l'action, en secondes depuis le 1er janvier 1970 (UTC).
    pub at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quality: Option<Quality>,
    #[serde(default, rename = "previewSd", skip_serializing_if = "Option::is_none")]
    pub preview_sd: Option<Arc<SdPreview>>,
    /// Durée de la commande, en millisecondes (peut réutiliser un aperçu).
    pub duration_ms: u64,
}

/// La recette complète d'un projet.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Recipe {
    /// Nom du fichier d'origine (jamais modifié).
    pub source: String,
    #[serde(default)]
    pub schema_version: u32,
    entries: Vec<Entry>,
}

impl Recipe {
    pub fn new(source: impl Into<String>) -> Self {
        Self {
            source: source.into(),
            schema_version: 2,
            entries: Vec::new(),
        }
    }

    pub fn push(&mut self, e: Entry) {
        if e.quality.is_some() {
            self.schema_version = 2;
        }
        self.entries.push(e);
    }

    pub fn last_mut(&mut self) -> Option<&mut Entry> {
        self.entries.last_mut()
    }

    pub fn truncate(&mut self, len: usize) {
        self.entries.truncate(len);
    }

    /// Les actions, de la plus ancienne à la plus récente.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Les instantanés du projet mutualisent les aperçus des actions communes.
    pub fn previews_mut(&mut self) -> impl Iterator<Item = &mut Option<Arc<SdPreview>>> {
        self.entries.iter_mut().map(|e| &mut e.preview_sd)
    }

    /// La dernière action faite à une étape, s'il y en a une.
    pub fn last_action(&self, step: u8) -> Option<Action> {
        self.entries.iter().rev().find(|e| e.step == step).map(|e| e.action)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("une recette se convertit toujours en JSON")
    }

    pub fn from_json(s: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(s)
    }
}

/// Heure actuelle en secondes depuis le 1er janvier 1970.
pub fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(step: u8, action: Action) -> Entry {
        Entry {
            step,
            action,
            process: "test".into(),
            label: "Test".into(),
            params: serde_json::json!({ "force": 0.5 }),
            at: 1_766_000_000,
            quality: None,
            preview_sd: None,
            duration_ms: 12,
        }
    }

    #[test]
    fn last_action_per_step() {
        let mut r = Recipe::new("m51.fits");
        r.push(entry(7, Action::Skipped));
        r.push(entry(3, Action::Applied));
        r.push(entry(7, Action::Applied));
        assert_eq!(r.last_action(7), Some(Action::Applied));
        assert_eq!(r.last_action(3), Some(Action::Applied));
        assert_eq!(r.last_action(5), None);
    }

    #[test]
    fn json_round_trip() {
        let mut r = Recipe::new("m51.fits");
        r.push(entry(2, Action::Applied));
        r.push(entry(5, Action::Skipped));
        let back = Recipe::from_json(&r.to_json()).unwrap();
        assert_eq!(back, r);
        assert!(r.to_json().contains("\"skipped\""));
    }
}
