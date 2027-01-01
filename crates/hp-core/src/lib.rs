//! Socle du moteur HelloPhotons.
//!
//! - [`Image`] : l'image telle que le moteur la manipule, des nombres à virgule 32 bits (`f32`)
//!   rangés **un plan par canal** (`[R R R…][V V V…][B B B…]`). Voir [`scale`] pour les unités.
//!   Ranger les canaux séparément rend la plupart des traitements plus simples et plus rapides.
//! - [`Process`] : le contrat que respecte chaque traitement du parcours.
//! - [`Job`] : la progression et l'annulation d'un calcul.
//! - [`Recipe`] : l'historique des actions, enregistrable en JSON.
//! - [`stats`] : mesures simples (médiane, dispersion) et courbe des tons moyens.

mod image;
mod job;
mod message;
mod process;
pub mod recipe;
pub mod scale;
pub mod stats;

pub use image::{Image, ImageError};
pub use job::Job;
pub use message::UiMessage;
pub use process::{Advice, CURVE_SAMPLES, Context, Level, ObjectKind, Params, Process, ProcessError};
pub use recipe::{Action, Entry, Recipe};

/// Plein capteur de l’ASI290. Même plafond pour le tri, les piles et leur réouverture.
pub const MAX_PLANETARY_PIXELS: usize = 1936 * 1096;
