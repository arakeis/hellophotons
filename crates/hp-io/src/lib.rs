//! Lecture et écriture des fichiers image : FITS et XISF (lecture et écriture), TIFF (lecture),
//! et export de l'image finale en PNG, JPEG et TIFF 16 bits (voir [`export`]).
//!
//! Le format FITS est le format des astronomes. Il est décrit par une norme publique
//! (« Definition of the Flexible Image Transport System », IAU FITS Working Group).
//! Un fichier FITS, c'est :
//! 1. un **en-tête** en texte : des lignes de 80 caractères `MOT-CLÉ = valeur`, terminé par `END` ;
//! 2. les **données** en binaire, juste après ;
//! 3. le tout découpé en blocs de 2 880 octets (on complète avec des espaces ou des zéros).
//!
//! Le format XISF est celui de PixInsight (norme publique XISF 1.0) : un en-tête XML,
//! puis les données, éventuellement compressées. Voir [`read_xisf`].

mod any;
mod export;
mod fingerprint;
mod fits_read;
mod fits_write;
mod message;
mod scale;
mod tiff_read;
mod xisf_codec;
mod xisf_read;
mod xisf_write;

pub use any::{Format, OpenError, SaveError, read_image, save_image};
pub use export::{ExportError, ExportFormat, export, to_u8, to_u16, write_jpeg, write_png, write_tiff16};
pub use fingerprint::sampled_sha256;
pub use fits_read::{
    FitsFile, FitsHeader, ImageFile, ReadError, read_fits, read_fits_bytes, read_fits_header, read_linear_fits,
    read_sensor_fits,
};
pub use fits_write::{WriteError, write_fits, write_fits_with_white};
pub use scale::{ScaleReport, ScaleSource};
pub use tiff_read::{TiffError, read_planetary_tiff, read_tiff, read_tiff_bytes};
pub use xisf_codec::Codec;
pub use xisf_read::{
    XisfError, read_planetary_frame, read_project_frame, read_sensor_xisf, read_xisf, read_xisf_bytes,
    read_xisf_keywords,
};
pub use xisf_write::{XisfOptions, write_xisf};
