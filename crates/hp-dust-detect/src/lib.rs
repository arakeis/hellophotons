//! Détection et mesure des poussières, portage Rust du moteur V4 de ByeByeDonut.
//!
//! Le moteur Python de `tools/dust-lab` reste la référence de comparaison pendant la
//! migration. La correction des pixels appartient toujours à `hp-dust`.
mod companions;
mod detect;
mod fit;
mod geometry;
mod grid;
mod guide;
mod networks;
mod paired;
mod polar;
mod session;
pub mod sharing;
mod sky;
mod source;
pub mod tuning;
mod zone;

pub use detect::{Detector, Mode, Model, Options};
pub use guide::{Mark, MarkStatus};
pub use session::{Canvas, Engine, Gesture, GestureStatus, Method, Proposal, Selection, Session};
pub use sky::Sky;
pub use source::{Maps, Pattern, STEP, Source};
pub use zone::{Controls, MANUAL_RADII, Refusal, Sign, Zone};
