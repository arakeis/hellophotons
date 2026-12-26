//! Aperçus pour l'écran : réduction, étirement d'affichage, conversion 8 bits.
//!
//! Principe : l'écran ne montre jamais 24 millions de pixels à la fois. On ne calcule et
//! n'envoie à l'interface **que ce qui se voit**, à la résolution de l'écran.
//!
//! 1. [`Pyramid`] : l'image en plusieurs tailles (1, 1/2, 1/4…), calculées une fois au chargement.
//! 2. [`DisplayStretch`] : l'étirement **d'affichage** (il ne modifie pas l'image, seulement sa vue).
//! 3. [`render`] : fabrique les pixels RGBA 8 bits d'une zone de l'image, pour une taille d'écran donnée.

mod pyramid;
mod render;
mod stretch;

pub use hp_core::stats::ChannelStats;
pub use pyramid::Pyramid;
pub use render::{Region, render, render_pixels, render_rgb_with, render_stretched_with, render_with};
pub use stretch::DisplayStretch;
