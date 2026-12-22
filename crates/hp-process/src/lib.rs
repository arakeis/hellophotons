//! Plugins internes de HelloPhotons.
//!
//! - [`steps`] : le catalogue des 10 étapes du parcours (nom, phase, facultative…).
//! - [`Registry`] : quel traitement fait quelle étape.
//! - Un module par traitement : [`crop`], [`gradient`] et [`ghs`].

pub mod background_guard;
pub mod boost;
pub mod color;
mod color_boost;
pub mod color_profile;
pub mod crop;
pub mod deconvolution;
pub mod denoise;
pub mod dust;

pub mod ghs;
pub mod gradient;
pub mod green;
mod local_contrast;
pub mod noise_quality;
pub mod optics;
mod registry;
pub mod steps;

pub use registry::Registry;
