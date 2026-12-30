//! Lot de partage facultatif : deux extraits par point, avant et après, et leur statut.
//!
//! Le format est celui de `tools/dust-lab/feedback_format.py`, relu par le récepteur PHP.
//! Rien ici n'utilise le réseau. Seuls les champs décrits par `Header` quittent la séance :
//! ni nom, ni en-tête, ni position dans l'image complète.
use crate::detect::{Mode, Model};
use crate::session::Session;
use crate::source::Source;
use crate::zone::Zone;
use flate2::{Compression, write::ZlibEncoder};
use hp_dust::Sign;
use rayon::prelude::*;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::io::Write;

/// Version de ByeByeDonut annoncée au récepteur.
pub const VERSION: &str = "4.2";
/// Empreinte des poids dont `data/*.bin` est tiré : `dust-v0.npz` suivi de `context-v2.npz`.
const WEIGHTS: &str = "2d594b0ea67ace6da7efd130a4c21cc153406b03f0c2840a158389ee101a0b2f";
/// Les mêmes, suivis de `data/lost-v5.bin`.
const WEIGHTS_V5: &str = "20cf7841ac63d5519387e406a47275505dcc9e7714beab908f152b5886376685";
const CONSENT: &str = "training-evaluation-v1";
const MAX_SIDE: usize = 1024;
pub const MAX_POINTS: usize = 200;
const MAX_HEADER: usize = 2 << 20;
const MAX_BODY: usize = 64 << 20;
const BLOCK: usize = 128 << 10;

/// Présentation des pixels. Le récepteur vérifie la même image dans les trois cas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Media {
    Raw,
    /// Avant et différence, compressés sans perte.
    Pairs,
    /// Avant seul quand la recette redonne l'après au bit près.
    Recipe,
}

impl Media {
    pub fn name(self) -> &'static str {
        match self {
            Self::Raw => "application/vnd.byebyedonut.feedback-v1",
            Self::Pairs => "application/vnd.byebyedonut.feedback-v1-packed",
            Self::Recipe => "application/vnd.byebyedonut.feedback-v1-recipe",
        }
    }
}

/// Lot prêt à partir, exactement tel qu'il sera envoyé.
pub struct Packet {
    pub media: Media,
    pub body: Vec<u8>,
}

/// Pourquoi une sélection ne se partage pas.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", tag = "reason")]
pub enum Unshareable {
    Count {
        maximum: usize,
    },
    /// Un extrait couvrirait trop de l'image.
    Area,
    CombinedArea,
    TooLarge,
}

/// Le geste observé, sans présumer de la qualité de la correction.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Decision {
    Validated,
    Created,
    Invalidated,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
enum Origin {
    Automatic,
    Manual,
}

/// Mesures transmises, dans le repère de l'extrait. Liste fermée.
#[derive(Serialize)]
struct Local {
    x: f64,
    y: f64,
    radius: f64,
    sign: Sign,
    score: f64,
    log_profile: [f64; 15],
    #[serde(skip_serializing_if = "Option::is_none")]
    axis_ratio: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    angle: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    inner_radius: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    log_harmonics: Option<[[f64; 20]; 5]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    halo_offset: Option<[f64; 2]>,
}

impl Local {
    fn new(zone: &Zone, [left, top]: [usize; 2]) -> Self {
        Self {
            x: zone.x - left as f64,
            y: zone.y - top as f64,
            radius: zone.radius,
            sign: zone.sign,
            score: zone.score,
            log_profile: zone.log_profile,
            axis_ratio: zone.axis_ratio,
            angle: zone.angle,
            inner_radius: zone.inner_radius,
            log_harmonics: zone.log_harmonics,
            halo_offset: zone.halo_offset,
        }
    }

    fn correction(&self) -> hp_dust::Zone {
        hp_dust::Zone {
            x: self.x,
            y: self.y,
            radius: self.radius,
            axis_ratio: self.axis_ratio,
            angle: self.angle,
            inner_radius: self.inner_radius,
            sign: self.sign,
            log_profile: self.log_profile,
            log_harmonics: self.log_harmonics,
            halo_offset: self.halo_offset,
            clipped: false,
            manual: false,
        }
    }
}

#[derive(Serialize)]
struct Item {
    width: usize,
    height: usize,
    origin: Origin,
    /// Clic de l'utilisateur pour un point ajouté.
    point: Option<[f64; 2]>,
    selected: bool,
    decision: Decision,
    zone: Local,
    /// Mesure de départ d'un point ajusté.
    initial: Option<Local>,
}

#[derive(Serialize)]
struct Header<'a> {
    schema: u8,
    consent: &'a str,
    client: &'a str,
    version: &'a str,
    detector: Model,
    weights: &'a str,
    mode: Mode,
    diffuse: bool,
    paired: bool,
    channels: usize,
    bayer: Option<&'a str>,
    items: Vec<&'a Item>,
}

/// Extrait d'un point : sa place dans l'image, connue ici seulement, et ce qui sera transmis.
pub struct Cutout {
    pub id: usize,
    pub left: usize,
    pub top: usize,
    item: Item,
}

impl Cutout {
    fn new(session: &Session, source: &Source, zone: &Zone) -> Result<Self, Unshareable> {
        let reach = (2.0 * zone.radius).max(zone.support() + 4.0).max(48.0);
        // Un coin multiple de quatre garde la phase d'une mosaïque et la grille du fond de ciel.
        let r = 4 * (reach / 4.0).ceil() as usize;
        let snap = |v: f64| 4 * (v / 4.0).round_ties_even() as usize;
        let (cx, cy) = (snap(zone.x), snap(zone.y));
        let (left, top) = (cx.saturating_sub(r), cy.saturating_sub(r));
        let width = (cx + r).min(source.width) - left;
        let height = (cy + r).min(source.height) - top;
        if width.max(height) > MAX_SIDE || 4 * width * height > source.width * source.height {
            return Err(Unshareable::Area);
        }
        let corner = [left, top];
        let gestures = || session.gestures().iter().filter(|g| g.id == zone.id);
        let added = session.is_added(zone.id);
        let selected = session.is_enabled(zone.id);
        let item = Item {
            width,
            height,
            origin: if added { Origin::Manual } else { Origin::Automatic },
            // Un point déplacé loin de son premier clic garde le geste resté dans l'extrait.
            point: added.then(|| {
                gestures()
                    .map(|g| [g.x - left as f64, g.y - top as f64])
                    .find(|&[x, y]| (0.0..width as f64).contains(&x) && (0.0..height as f64).contains(&y))
                    .unwrap_or([zone.x - left as f64, zone.y - top as f64])
            }),
            selected,
            decision: match (selected, added) {
                (false, _) => Decision::Invalidated,
                (true, true) => Decision::Created,
                (true, false) => Decision::Validated,
            },
            zone: Local::new(zone, corner),
            initial: gestures()
                .find_map(|g| g.previous.as_deref())
                .map(|z| Local::new(z, corner)),
        };
        Ok(Self {
            id: zone.id,
            left,
            top,
            item,
        })
    }

    pub fn width(&self) -> usize {
        self.item.width
    }

    pub fn height(&self) -> usize {
        self.item.height
    }

    pub fn decision(&self) -> Decision {
        self.item.decision
    }

    /// Pixels de l'extrait, plan par plan.
    fn crop(&self, data: &[f32], source: &Source) -> Vec<f32> {
        let rows = |plane: &'_ [f32]| {
            (self.top..self.top + self.height())
                .flat_map(|y| {
                    let start = y * source.width + self.left;
                    plane[start..start + self.width()].iter().copied()
                })
                .collect::<Vec<_>>()
        };
        data.chunks_exact(source.width * source.height).flat_map(rows).collect()
    }

    /// Vrai si le récepteur retrouvera l'après à partir de l'avant, au bit près.
    /// Le moindre écart, même dû à un point voisin, fait envoyer les deux extraits.
    fn replays(&self, before: &[f32], after: &[f32]) -> bool {
        let same = |a: &[f32], b: &[f32]| a.iter().zip(b).all(|(a, b)| a.to_bits() == b.to_bits());
        if !self.item.selected {
            return same(before, after);
        }
        let zone = &self.item.zone;
        let reach = zone.correction().support();
        let fits = |v: f64, side: usize| v - reach > -1.0 && ((v + reach) as usize) < side;
        if zone.log_harmonics.is_some()
            || !fits(zone.x, self.width())
            || !fits(zone.y, self.height())
            || !before.iter().all(|v| v.is_finite())
        {
            return false;
        }
        let mut result = before.to_vec();
        zone.correction().apply_f32(&mut result, self.width(), self.height()) && same(&result, after)
    }
}

/// Toute la liste, dans son ordre, points décochés compris. Une suggestion jamais cochée n'a
/// pas été jugée par l'utilisateur : la transmettre comme refusée fausserait l'apprentissage.
pub fn cutouts(session: &Session, source: &Source) -> Result<Vec<Cutout>, Unshareable> {
    let judged = |z: &&Zone| !z.is_suggestion() || session.is_enabled(z.id);
    let zones: Vec<&Zone> = session.zones().iter().filter(judged).collect();
    if !(1..=MAX_POINTS).contains(&zones.len()) {
        return Err(Unshareable::Count { maximum: MAX_POINTS });
    }
    let cutouts: Vec<_> = zones
        .into_iter()
        .map(|z| Cutout::new(session, source, z))
        .collect::<Result<_, _>>()?;
    let area: usize = cutouts.iter().map(|c| c.width() * c.height()).sum();
    if 2 * area > source.width * source.height {
        return Err(Unshareable::CombinedArea);
    }
    if 8 * area * (source.data.len() / (source.width * source.height)) > MAX_BODY {
        return Err(Unshareable::TooLarge);
    }
    Ok(cutouts)
}

fn bytes(values: &[f32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

/// Avant, puis différence éventuelle, octets de même poids réunis puis compressés.
fn compressed(before: &[f32], after: Option<&[f32]>) -> Vec<u8> {
    let words = |values: &[f32]| values.iter().map(|v| v.to_bits()).collect::<Vec<_>>();
    let mut parts = vec![words(before)];
    if let Some(after) = after {
        parts.push(
            before
                .iter()
                .zip(after)
                .map(|(a, b)| a.to_bits() ^ b.to_bits())
                .collect(),
        );
    }
    let mut encoder = ZlibEncoder::new(vec![], Compression::fast());
    for part in &parts {
        for shift in [0, 8, 16, 24] {
            let plane: Vec<u8> = part.iter().map(|v| (v >> shift) as u8).collect();
            encoder.write_all(&plane).expect("écriture en mémoire");
        }
    }
    encoder.finish().expect("écriture en mémoire")
}

fn sized(out: &mut Vec<u8>, length: usize) {
    out.extend((length as u32).to_be_bytes());
}

/// Préparer le lot. Sans `recipe`, les deux extraits de chaque point partent ensemble.
pub fn packet(
    session: &Session,
    source: &Source,
    result: &[f32],
    cutouts: &[Cutout],
    recipe: bool,
) -> Result<Packet, Unshareable> {
    let options = session.options();
    let header = serde_json::to_vec(&Header {
        schema: 1,
        consent: CONSENT,
        client: "HelloPhotons",
        version: VERSION,
        detector: options.model,
        weights: if options.model == Model::V5 {
            WEIGHTS_V5
        } else {
            WEIGHTS
        },
        mode: options.mode,
        diffuse: options.diffuse,
        paired: options.paired,
        channels: source.data.len() / (source.width * source.height),
        bayer: source.pattern.as_ref().and_then(|p| std::str::from_utf8(p).ok()),
        items: cutouts.iter().map(|c| &c.item).collect(),
    })
    .map_err(|_| Unshareable::TooLarge)?;
    let pairs: Vec<_> = cutouts
        .par_iter()
        .map(|c| {
            let (before, after) = (c.crop(source.data, source), c.crop(result, source));
            let single = recipe && c.replays(&before, &after);
            (before, after, single)
        })
        .collect();
    let raw: usize = pairs.iter().map(|(before, ..)| 8 * before.len()).sum();
    let whole = 4 + header.len() + raw;
    if header.len() > MAX_HEADER || whole > MAX_BODY {
        return Err(Unshareable::TooLarge);
    }
    let mixed = pairs.iter().any(|&(.., single)| single);
    let mut start = Vec::with_capacity(whole);
    sized(&mut start, header.len());
    start.extend(&header);
    let mut body = start.clone();
    sized(&mut body, raw);
    for (before, after, single) in &pairs {
        if mixed {
            body.push(u8::from(*single));
            if *single {
                body.extend(Sha256::digest(bytes(after)));
            }
        }
        let blocks: Vec<_> = before
            .par_chunks(BLOCK / 4)
            .zip(after.par_chunks(BLOCK / 4))
            .map(|(before, after)| compressed(before, (!single).then_some(after)))
            .collect();
        for block in blocks {
            sized(&mut body, block.len());
            body.extend(block);
        }
    }
    // Des pixels incompressibles partent tels quels.
    if body.len() >= whole {
        for (before, after, _) in &pairs {
            start.extend(bytes(before));
            start.extend(bytes(after));
        }
        return Ok(Packet {
            media: Media::Raw,
            body: start,
        });
    }
    let media = if mixed { Media::Recipe } else { Media::Pairs };
    Ok(Packet { media, body })
}
