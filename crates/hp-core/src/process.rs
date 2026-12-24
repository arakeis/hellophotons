//! Le contrat d'un traitement (plugin interne ou externe).
//!
//! Chaque étape du parcours s'appuie sur un ou plusieurs traitements qui respectent ce contrat.
//! Parallèle PHP : une `interface` que chaque classe de traitement implémente.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{Image, Job, UiMessage};

/// Réglages d'un traitement, en JSON : simples à afficher, à enregistrer dans la recette et à relire.
pub type Params = serde_json::Value;

/// Ce que l'analyse pense d'une étape. Colore le bouton principal (modèle d'états des mockups).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    /// L'étape apporte clairement quelque chose : bouton bleu, sans « Passer ».
    Recommended,
    /// L'étape est possible mais pas indispensable : bouton clair et « Passer ».
    Available,
    /// L'étape ne peut pas se faire (logiciel absent, pas encore codée…) : cadenas.
    Unavailable,
}

/// Le conseil d'une étape : un niveau, une phrase pour l'utilisateur, un diagnostic chiffré.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Advice {
    pub level: Level,
    /// Titre court du diagnostic. Exemple : « Image encore linéaire ».
    pub title: String,
    /// Une phrase simple. Exemple : « Le fond de ciel est presque noir : il faut l'étirer. »
    pub sentence: String,
    #[serde(skip)]
    pub title_message: Option<UiMessage>,
    #[serde(skip)]
    pub sentence_message: Option<UiMessage>,
}

impl Advice {
    pub fn new(level: Level, title: impl Into<String>, sentence: impl Into<String>) -> Self {
        Self {
            level,
            title: title.into(),
            sentence: sentence.into(),
            title_message: None,
            sentence_message: None,
        }
    }

    pub fn localized(level: Level, title: UiMessage, sentence: UiMessage) -> Self {
        Self {
            level,
            title: title.to_string(),
            sentence: sentence.to_string(),
            title_message: Some(title),
            sentence_message: Some(sentence),
        }
    }
}

/// Le type d'objet photographié : il adapte les conseils et les réglages par défaut.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ObjectKind {
    Galaxy,
    Nebula,
    Cluster,
    #[default]
    Unknown,
}

/// Ce qu'un traitement sait du projet, en plus de l'image.
#[derive(Clone, Debug, Default)]
pub struct Context {
    pub object: ObjectKind,
    /// Vrai une fois l'image étirée (phase 2).
    pub stretched: bool,
    /// Vrai pour une image bi-bande : chaque couleur est alors traitée séparément.
    pub narrowband: bool,
}

/// Nombre de points d'une courbe de tons renvoyée par [`Process::curves`] (16 bits de précision).
pub const CURVE_SAMPLES: usize = 1 << 16;

/// Pourquoi un traitement n'a pas abouti.
#[derive(Debug, Error)]
pub enum ProcessError {
    #[error("calcul annulé")]
    Cancelled,
    #[error("réglage incorrect : {0}")]
    BadParams(UiMessage),
    #[error("{0}")]
    Failed(UiMessage),
}

impl From<ProcessError> for UiMessage {
    fn from(error: ProcessError) -> Self {
        match error {
            ProcessError::Cancelled => Self::cancelled(),
            ProcessError::BadParams(message) => {
                let fallback = format!("réglage incorrect : {message}");
                let mut message = if message.code == "operation.failed" {
                    Self::new("operation.invalidParameters", &fallback).detail(message)
                } else {
                    message
                };
                message.fallback = fallback;
                message
            }
            ProcessError::Failed(message) => message,
        }
    }
}

/// Un traitement du parcours.
pub trait Process: Send + Sync {
    /// Identifiant stable, écrit dans la recette. Exemple : `"stretch.provisoire"`.
    fn id(&self) -> &'static str;

    /// Ce qui s'écrit dans l'historique une fois le traitement appliqué. Exemple : « Image étirée ».
    fn done_label(&self) -> &'static str;

    /// La ligne d'historique, avec des détails tirés des réglages (taille, angle…).
    /// Par défaut : [`Process::done_label`]. `img` est l'image de départ du traitement.
    fn history_label(&self, _img: &Image, _params: &Params) -> String {
        self.done_label().to_string()
    }

    /// Regarde l'image et dit si l'étape est recommandée, seulement disponible ou indisponible.
    fn advise(&self, img: &Image, ctx: &Context) -> Advice;

    /// Réglages par défaut, adaptés à l'image et au type d'objet.
    fn default_params(&self, img: &Image, ctx: &Context) -> Params;

    /// Le calcul. Il appelle `job.step(…)` régulièrement et s'arrête si on annule.
    fn run(&self, img: &Image, params: &Params, job: &Job) -> Result<Image, ProcessError>;

    /// Pour un traitement qui applique une courbe de tons (un étirement) : la courbe de chaque canal,
    /// sur [`CURVE_SAMPLES`] points de 0 à 1. Sert à l'aperçu en direct, sans recalculer l'image.
    /// Les autres traitements gardent la réponse par défaut : pas de courbe.
    fn curves(&self, _img: &Image, _params: &Params) -> Result<Option<Vec<Vec<f32>>>, ProcessError> {
        Ok(None)
    }
}
