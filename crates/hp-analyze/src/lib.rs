//! Pré-analyse d'une image, juste après son ouverture (étape 1 du parcours).
//!
//! L'appli regarde trois choses, puis **propose** ; l'utilisateur confirme ou corrige :
//! - [`channels`] : le niveau du fond de ciel, le bruit et les pixels saturés de chaque canal ;
//! - [`image_type`] : le type d'image (mono, couleur classique, bi-bande), d'après la
//!   ressemblance des canaux et le nom du filtre ;
//! - [`header`] et [`catalog`] : ce que dit l'en-tête du fichier (objet, capteur, filtre, pose,
//!   focale) et le nom de l'objet retrouvé dans le catalogue intégré.
//!
//! Parallèle PHP : `analyze()` ressemble à une fonction qui reçoit un fichier téléversé et
//! renvoie un tableau associatif de « ce qu'on a compris », sans rien modifier.

pub mod catalog;
pub mod channels;
pub mod edges;
pub mod filter;
pub mod filter_spectrum;
pub mod header;
pub mod histogram;
pub mod image_type;
pub mod noise;
pub mod sky;
pub mod stars;

use hp_core::{Image, ObjectKind};
use serde::{Deserialize, Serialize};

pub use catalog::{CatalogEntry, lookup};
pub use channels::ChannelInfo;
pub use edges::{Edges, Frame, Reason, SideCut};
pub use header::{HeaderInfo, bayer_pattern};
pub use histogram::{Shape, histogram, shape};
pub use image_type::{ImageType, Similarity, TypeGuess};

/// L'objet retrouvé dans le catalogue, prêt à afficher.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectMatch {
    /// Désignation principale : « M 51 », « NGC 7000 »…
    pub designation: String,
    /// Autre désignation utile (le numéro NGC d'un objet Messier, par exemple).
    pub other: Option<String>,
    /// Nom courant en français : « Galaxie du Tourbillon ».
    pub name: String,
    /// Nature précise : « galaxie », « amas globulaire », « rémanent de supernova »…
    pub nature: String,
    pub kind: ObjectKind,
    pub constellation: String,
}

impl From<&CatalogEntry> for ObjectMatch {
    fn from(e: &CatalogEntry) -> Self {
        Self {
            designation: e.designation(),
            other: e.other_designation(),
            name: e.name.to_string(),
            nature: e.nature.label().to_string(),
            kind: e.nature.kind(),
            constellation: e.constellation.to_string(),
        }
    }
}

/// Tout ce que la pré-analyse a trouvé.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Analysis {
    pub width: usize,
    pub height: usize,
    pub channels: Vec<ChannelInfo>,
    pub image_type: TypeGuess,
    pub header: HeaderInfo,
    /// L'objet retrouvé dans le catalogue à partir de l'en-tête ou de l'astrométrie.
    pub object: Option<ObjectMatch>,
    #[serde(default)]
    pub object_from_sky: bool,
    /// Le type d'objet proposé (inconnu si l'objet n'a pas été reconnu).
    pub object_kind: ObjectKind,
    /// Échelle de l'image, en secondes d'arc par pixel (si focale et taille des pixels connues).
    pub scale_arcsec: Option<f64>,
    /// Champ couvert, en degrés (largeur, hauteur).
    pub field_deg: Option<(f64, f64)>,
}

/// Analyse une image et son en-tête.
///
/// - `header` : mots-clés FITS (nom, valeur) ;
/// - `properties` : propriétés XISF (identifiant, valeur), vide pour un FITS ou un TIFF.
pub fn analyze(img: &Image, header: &[(String, String)], properties: &[(String, String)]) -> Analysis {
    let info = HeaderInfo::read(header, properties);
    let channels = channels::measure(img);
    let image_type = image_type::guess(img, info.filter.as_deref());
    let object = info.object.as_deref().and_then(lookup).map(ObjectMatch::from);
    let object_kind = object.as_ref().map_or(ObjectKind::Unknown, |o| o.kind);
    let scale_arcsec = info.scale_arcsec();
    let field_deg = scale_arcsec.map(|s| (s * img.width() as f64 / 3600.0, s * img.height() as f64 / 3600.0));
    Analysis {
        width: img.width(),
        height: img.height(),
        channels,
        image_type,
        header: info,
        object,
        object_from_sky: false,
        object_kind,
        scale_arcsec,
        field_deg,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kv(k: &str, v: &str) -> (String, String) {
        (k.to_string(), v.to_string())
    }

    #[test]
    fn analyse_complete_de_l_image_de_test() {
        let img = genfits::generate(400, 300);
        let header = [
            kv("OBJECT", "M51 (synthese)"),
            kv("FOCALLEN", "800"),
            kv("XPIXSZ", "3.76"),
        ];
        let a = analyze(&img, &header, &[]);
        assert_eq!(a.image_type.kind, ImageType::Osc);
        let o = a.object.expect("M51 reconnue");
        assert_eq!(o.designation, "M 51");
        assert_eq!(o.kind, ObjectKind::Galaxy);
        assert_eq!(a.object_kind, ObjectKind::Galaxy);
        // 206,265 × 3,76 / 800 ≈ 0,97 ″/pixel ; 400 px ≈ 0,108°.
        let s = a.scale_arcsec.unwrap();
        assert!((s - 0.9695).abs() < 1e-3, "{s}");
        assert!((a.field_deg.unwrap().0 - 0.1077).abs() < 1e-3);
    }

    #[test]
    fn objet_inconnu() {
        let img = genfits::generate(64, 48);
        let a = analyze(&img, &[kv("OBJECT", "Mon ciel du jardin")], &[]);
        assert!(a.object.is_none());
        assert_eq!(a.object_kind, ObjectKind::Unknown);
        assert!(a.scale_arcsec.is_none());
    }
}

pub mod psf;

pub mod wcs;

pub mod field_catalog;
