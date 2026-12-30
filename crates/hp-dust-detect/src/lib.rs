//! Détection et mesure des poussières de ByeByeDonut.
//!
//! La V5 cherche les ombres avec un réseau qui lit le champ entier (`lost`). La recherche
//! par anneaux de la V4, comparée à `tools/dust-lab`, garde les halos, les couples et le
//! pointage. La correction des pixels appartient toujours à `hp-dust`.
mod companions;
mod detect;
mod fit;
mod geometry;
mod grid;
mod guide;
mod lost;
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
pub use lost::maps as lost_maps;
pub use session::{Canvas, Engine, Gesture, GestureStatus, Method, Proposal, Selection, Session};
pub use sky::Sky;
pub use source::{Maps, Pattern, STEP, Source};
pub use zone::{Controls, MANUAL_RADII, Refusal, Sign, Zone};
