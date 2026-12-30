//! Une poussière mesurée. Les champs reprennent la recette `dust.v1` relue par `hp-dust`.
pub use hp_dust::Sign;
use serde::{Deserialize, Serialize};

fn no(v: &bool) -> bool {
    !v
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Zone {
    pub id: usize,
    pub x: f64,
    pub y: f64,
    pub radius: f64,
    pub sign: Sign,
    /// Absent des premières recettes V4.
    #[serde(default)]
    pub score: f64,
    pub log_profile: [f64; 15],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axis_ratio: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub angle: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inner_radius: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log_harmonics: Option<[[f64; 20]; 5]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub halo_offset: Option<[f64; 2]>,
    /// Profil et rayon de la première proposition, gardés d'une mesure à l'autre.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed_profile: Option<[f64; 15]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed_radius: Option<f64>,
    /// Origine d'une zone qui ne vient pas de la recherche automatique.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guided: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "no")]
    pub manual: bool,
    #[serde(default, skip_serializing_if = "no")]
    pub edge_gain: bool,
    #[serde(default, skip_serializing_if = "no")]
    pub clipped: bool,
    /// Mesure avant réglage, pour toujours redoser à partir du même profil.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposal: Option<Box<Zone>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub controls: Option<Controls>,
}

/// Réglages d'une zone. L'intensité et la douceur sont en pourcentage, le bord intérieur en pixels.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Controls {
    pub power: u32,
    pub soft: u32,
    pub inner: f64,
    pub sign: Sign,
}

/// Origine d'une trace déduite du décalage d'un couple sûr.
pub(crate) const COMPANION: &str = "companion";
/// Origine d'une ombre dessinée par le réseau.
pub(crate) const LOST: &str = "network";
/// Anneau trouvé par la V4 que le réseau ne confirme pas.
pub(crate) const UNCONFIRMED: &str = "unconfirmed";

/// Rayons acceptés pour une zone placée à la main.
pub const MANUAL_RADII: (f64, f64) = (21.0, 336.0);

pub fn in_range(v: f64, (low, high): (f64, f64)) -> bool {
    (low..=high).contains(&v)
}

impl From<&Zone> for hp_dust::Zone {
    fn from(z: &Zone) -> Self {
        Self {
            x: z.x,
            y: z.y,
            radius: z.radius,
            axis_ratio: z.axis_ratio,
            angle: z.angle,
            inner_radius: z.inner_radius,
            sign: z.sign,
            log_profile: z.log_profile,
            log_harmonics: z.log_harmonics,
            halo_offset: z.halo_offset,
            clipped: z.clipped,
            manual: z.manual,
        }
    }
}

impl Zone {
    pub fn support(&self) -> f64 {
        hp_dust::Zone::from(self).support()
    }

    pub fn overlapping<'a>(&self, zones: &'a [Self]) -> Option<&'a Self> {
        let own = hp_dust::Zone::from(self);
        zones
            .iter()
            .find(|d| d.id != self.id && own.closer_than(&(*d).into(), 0.05 * (self.radius + d.radius)))
    }

    /// Même anneau, à une nouvelle mesure près.
    pub(crate) fn resembles(&self, other: &Self) -> bool {
        self.sign == other.sign
            && (self.x - other.x).hypot(self.y - other.y) <= 0.5 * other.radius
            && (self.radius / other.radius - 1.0).abs() <= 0.3
    }

    /// Trace sans preuve suffisante, que l'utilisateur doit encore vérifier.
    pub fn is_suggestion(&self) -> bool {
        matches!(self.guided.as_deref(), Some(COMPANION | UNCONFIRMED))
    }

    pub(crate) fn is_lost(&self) -> bool {
        self.guided.as_deref() == Some(LOST)
    }

    pub fn limits(&self, manual: bool) -> (f64, f64) {
        if manual && self.halo_offset.is_none() {
            return MANUAL_RADII;
        }
        let base = self.seed_radius.unwrap_or(self.radius);
        (0.70 * base, 1.40 * base)
    }

    /// Rectangle englobant, bornes supérieures exclues, avant découpe à l'image.
    pub fn footprint(&self) -> [isize; 4] {
        let r = self.support();
        let cut = |v: f64| v.trunc() as isize;
        [
            cut(self.x - r),
            cut(self.y - r),
            cut(self.x + r) + 1,
            cut(self.y + r) + 1,
        ]
    }
}

/// Raison d'un refus, à traduire dans l'interface.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", tag = "reason")]
pub enum Refusal {
    /// Pixels saturés, nuls ou hors de l'image.
    Signal,
    /// Trop peu de directions avec du ciel visible.
    SkySectors {
        visible: usize,
    },
    LowContrast,
    TwoEdges,
    Overlap {
        point: String,
    },
    /// Bords trop flous ou contraste trop irrégulier.
    Unstable,
    /// La croix sort de l'image ou le rayon sort de la plage.
    Position,
    /// Un halo, alors que seules les ombres sont recherchées.
    Bright,
    TooManyPoints,
    /// Pas assez de ciel mesurable pour proposer un réglage de départ.
    TooFewPixels,
    /// La mesure a échoué et cette zone ne se règle pas à la main.
    Measurement,
    /// Intensité, douceur ou bord intérieur hors limites.
    Controls,
    /// Une ombre et son halo décalé se règlent ensemble, par leur seule intensité.
    PairTogether,
    PairSign,
    /// Sélection enregistrée pour une autre image, ou illisible.
    Selection,
}
