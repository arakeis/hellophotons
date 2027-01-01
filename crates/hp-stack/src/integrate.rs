use crate::{Channel, ProgressData};
use crate::{ProgressEvent, Stage};
mod bands;
mod cache;
pub use cache::{CacheInfo, stack_cache};
mod projections;
use super::*;
use crate::{
    calibration::{Correction, Pool},
    live::Live,
    measure::Star,
};
use projections::Projections;
use rayon::prelude::*;
use std::collections::HashSet;
use std::io::{Read, Write};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Group {
    pub lights: Vec<Frame>,
    pub calibration: Calibrations,
}
impl Group {
    pub(crate) fn validate_gain_scope(&self) -> Result<()> {
        if self
            .calibration
            .dark_gain_override
            .as_ref()
            .is_some_and(|a| !a.matches_group(&self.lights))
        {
            return Err(calibration::expired_gain().into());
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Method {
    #[default]
    Weighted,
    Mean,
    Median,
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Priority {
    #[default]
    Balanced,
    Sharp,
    Faint,
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Reject {
    #[default]
    Auto,
    None,
    Sigma,
    Winsor,
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Normalize {
    #[default]
    Global,
    None,
    Local,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub priority: Priority,
    pub method: Method,
    pub reject: Reject,
    pub low: f32,
    pub high: f32,
    pub normalize: Normalize,
    pub drizzle: bool,
    /// Corriger les pixels défectueux avant l'alignement.
    pub cosmetic: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            priority: Priority::Balanced,
            method: Method::Weighted,
            reject: Reject::Auto,
            low: 3.5,
            high: 3.5,
            normalize: Normalize::Global,
            drizzle: false,
            cosmetic: true,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub groups: Vec<Group>,
    pub folder: PathBuf,
    pub reference: Option<String>,
    pub settings: Settings,
    pub confirmed_filter: bool,
    pub economic: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Aligned {
    pub hash: String,
    pub metrics: Metrics,
    pub registration: Registration,
    pub weight: f32,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Bounds {
    pub x: i32,
    pub y: i32,
    pub width: usize,
    pub height: usize,
    pub channels: usize,
    pub scale: usize,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Preparation {
    pub reference: usize,
    pub frames: Vec<Aligned>,
    pub bounds: Bounds,
    pub masters: Vec<Master>,
    pub workspace: u64,
    pub free: Option<u64>,
    pub seconds: f64,
    pub key: String,
    /// Poses impossibles à aligner. `frames` ne contient que les autres.
    #[serde(default)]
    pub asides: Vec<Aside>,
}
/// Pose laissée hors du calcul. Le fichier d'origine reste intact.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Aside {
    pub hash: String,
    pub name: String,
    pub reason: String,
    #[serde(skip)]
    pub reason_message: Option<UiMessage>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub version: u32,
    pub plan: Plan,
    pub preparation: Preparation,
    pub path: PathBuf,
    pub fits: PathBuf,
    pub hash: String,
    pub rejected: u64,
    pub available: u64,
    pub empty: u64,
    /// Pixels défectueux corrigés par groupe de poses, sans objet si désactivé.
    #[serde(default)]
    pub defects: Option<Vec<usize>>,
    pub comparison: preview::Comparison,
    pub released: u64,
    pub elapsed_ms: u64,
}
#[derive(Serialize, Deserialize)]
struct Catalog {
    metrics: Metrics,
    stars: Vec<Star>,
}
pub(crate) struct Prepared {
    pub info: Preparation,
    pub corrections: Vec<Correction>,
    /// Recette limitée aux poses alignées, dans l'ordre de `info.frames`.
    pub plan: Plan,
}

/// En dessous, aucune transformation ne peut être contrôlée.
const MIN_STARS: usize = 4;

impl Plan {
    pub(crate) fn frames(&self) -> impl Iterator<Item = &Frame> {
        self.groups.iter().flat_map(|g| g.lights.iter())
    }
    pub(crate) fn validate(&self) -> Result<()> {
        let first = self.frames().next().ok_or(UiMessage::new(
            "error.stack.plan.noLights",
            "Choisis des brutes à empiler.",
        ))?;
        if !self.folder.is_absolute() || !self.folder.is_dir() {
            return Err(UiMessage::new(
                "error.stack.plan.workspaceUnavailable",
                "Choisis un dossier de travail accessible.",
            )
            .into());
        }
        if self.frames().count() < 2 {
            return Err(UiMessage::new(
                "error.stack.plan.tooFewLights",
                "Il faut au moins deux brutes pour empiler.",
            )
            .into());
        }
        if !matches!(first.bayer.as_str(), "" | "RGGB" | "GRBG" | "GBRG" | "BGGR") {
            return Err(UiMessage::new("error.stack.plan.unknownBayer", "Motif de Bayer inconnu.").into());
        }
        let mut seen = HashSet::new();
        let first_spectrum = self.groups[0].calibration.packed_spectrum(first);
        for group in &self.groups {
            if group.lights.is_empty() {
                return Err(UiMessage::new("error.stack.plan.emptyGroup", "Groupe vide.").into());
            }
            group.validate_gain_scope()?;
            let spectrum = group.calibration.packed_spectrum(&group.lights[0]);
            if spectrum != first_spectrum || spectrum.is_some_and(|s| !s.valid()) {
                return Err(UiMessage::new(
                    "error.stack.plan.filterConflict",
                    "Les fiches du filtre diffèrent entre les groupes. Vérifie le filtre des brutes et des flats.",
                )
                .into());
            }
            for f in &group.lights {
                if f.kind != Kind::Light
                    || f.master
                    || !seen.insert(&f.hash)
                    || f.exposure <= 0.
                    || !first.compatible(f)
                    || f.object != first.object
                    || f.filter != first.filter
                    || !f.same_filter(first)
                    || f.bits != first.bits
                {
                    return Err(UiMessage::new(
                        "error.stack.plan.incompatibleLight",
                        format!(
                            "{} · vérifie la cible, le filtre, les réglages, la durée et les doublons.",
                            f.name()
                        ),
                    )
                    .arg("frame", f.name())
                    .into());
                }
                if f.night != first.night && !self.confirmed_filter {
                    return Err(UiMessage::new(
                        "error.stack.plan.confirmFilter",
                        "Confirme le filtre commun avant de réunir les nuits.",
                    )
                    .into());
                }
                group.calibration.validate(f)?;
            }
        }
        if self.settings.drizzle && seen.len() < 3 {
            return Err(UiMessage::new(
                "error.stack.plan.tooFewForDrizzle",
                "Drizzle indisponible avec moins de trois poses.",
            )
            .into());
        }
        if !(1.5..=10.).contains(&self.settings.low) || !(1.5..=10.).contains(&self.settings.high) {
            return Err(UiMessage::new("error.stack.plan.rejectionRange", "Seuil de rejet hors limites.").into());
        }
        Ok(())
    }
    pub fn prepare(&self, progress: &Progress) -> Result<Preparation> {
        self.prepare_with(progress, None)
    }
    /// `show` reçoit des vues du calcul en cours, sans effet sur lui.
    pub fn prepare_with(&self, progress: &Progress, show: Option<&Show>) -> Result<Preparation> {
        let (prepared, _access) = self.compute(progress, &mut self.live(show))?;
        Ok(prepared.info)
    }
    fn live<'a>(&self, show: Option<&'a Show<'a>>) -> Option<Live<'a>> {
        Some(Live::new(show?, self.frames().next()?))
    }
    fn compute(&self, progress: &Progress, live: &mut Option<Live>) -> Result<(Prepared, fs::File)> {
        self.validate()?;
        let root = self.folder.join("Masters HelloPhotons");
        let mut pool = Pool::new();
        let mut corrections = vec![];
        let mut catalogs = vec![];
        let count = self.frames().count();
        // Seuls ces trois réglages changent les pixels projetés. Le rejet et les
        // poids sont appliqués à la lecture. Garder les anciennes reprises accessibles.
        let projection = Settings {
            normalize: self.settings.normalize,
            drizzle: self.settings.drizzle,
            cosmetic: self.settings.cosmetic,
            ..Settings::default()
        };
        let root_cache = self.folder.join(".hp-stack");
        let mut key = signature(&("hp-stack.9", &self.groups, &self.reference, &projection))?;
        if !root_cache.join(&key).join("0.raw").exists() {
            let previous = signature(&("hp-stack.9", &self.groups, &self.reference, &self.settings))?;
            if root_cache.join(&previous).join("0.raw").exists() {
                key = previous;
            }
        }
        let access = cache::access(&self.folder, self.economic.then_some(key.as_str()))?;
        let cache = cache::directory(&root_cache.join("mesures"))?;
        for group in &self.groups {
            let correction = group.calibration.build(&group.lights[0], &root, &mut pool, progress)?;
            let batch = signature(&group.calibration)?;
            for f in &group.lights {
                progress(ProgressEvent::frame(Stage::Measure, catalogs.len(), count, f))?;
                let version = if f.bayer.is_empty() { "v1" } else { "v2-roworder" };
                let id = signature(&(version, &batch, f))?;
                let path = cache.join(format!("{id}.json"));
                let c = if let Some(c) = fs::read(&path)
                    .ok()
                    .and_then(|b| serde_json::from_slice::<Catalog>(&b).ok())
                {
                    let unchanged = inventory::cache::unchanged(f).map_err(|e| {
                        UiMessage::new(
                            "error.stack.inventory.unreadableFrame",
                            format!("{} · fichier illisible. {e}", f.name()),
                        )
                        .arg("frame", f.name())
                        .detail(e)
                    })?;
                    if !unchanged {
                        return Err(UiMessage::new(
                            "error.stack.inventory.changedSinceScan",
                            format!("{} a changé depuis l’inventaire.", f.name()),
                        )
                        .arg("frame", f.name())
                        .into());
                    }
                    c
                } else {
                    let mut im = f.load().map_err(|e| {
                        UiMessage::new(
                            "error.stack.inventory.unreadableFrame",
                            format!("{} · fichier illisible. {e}", f.name()),
                        )
                        .arg("frame", f.name())
                        .detail(e)
                    })?;
                    correction.apply(&mut im)?;
                    let (metrics, stars) = measure::analyse(&im, f, true);
                    if let Some(live) = live {
                        live.pose(&im, f, catalogs.len(), &stars);
                    }
                    let c = Catalog { metrics, stars };
                    atomic_write(&path, &serde_json::to_vec(&c)?, true)?;
                    c
                };
                catalogs.push(c);
                corrections.push(correction.clone());
            }
        }
        let frames: Vec<_> = self.frames().collect();
        let first = frames[0];
        let candidates = if let Some(id) = &self.reference {
            let i = frames.iter().position(|f| &f.hash == id).ok_or(UiMessage::new(
                "error.stack.align.referenceNotInGroup",
                "Référence absente du groupe.",
            ))?;
            if catalogs[i].stars.len() < MIN_STARS {
                return Err(UiMessage::new(
                    "error.stack.align.referenceTooFewStars",
                    format!("{} · trop peu d’étoiles pour servir de référence.", frames[i].name()),
                )
                .arg("frame", frames[i].name())
                .into());
            }
            vec![i]
        } else {
            // Éviter les vues pauvres en références, puis départager par finesse et rondeur.
            let typical = median(&mut catalogs.iter().map(|c| c.metrics.stars as f32).collect::<Vec<_>>());
            let rank = |m: &Metrics| m.width / m.round.max(0.1) * (typical / m.stars.max(1) as f32).max(1.).sqrt();
            let mut order: Vec<usize> = (0..count).filter(|&i| catalogs[i].stars.len() >= MIN_STARS).collect();
            order.sort_by(|&i, &j| rank(&catalogs[i].metrics).total_cmp(&rank(&catalogs[j].metrics)));
            order.truncate(3);
            order
        };
        // Une référence isolée (autre champ, passage nuageux) ferait écarter les
        // bonnes poses. Sans majorité alignée, essayer les deux suivantes.
        let mut best: Option<(usize, Vec<Result<Registration>>, usize)> = None;
        for reference in candidates {
            let target = &catalogs[reference].stars;
            let mut results = vec![];
            for (i, c) in catalogs.iter().enumerate() {
                progress(ProgressEvent::frame(Stage::Align, i, count, frames[i]))?;
                results.push(if i == reference {
                    Ok(Registration::reference(target.len()))
                } else if c.stars.len() < MIN_STARS {
                    Err(UiMessage::new(
                        "error.stack.align.tooFewFrameStars",
                        match c.stars.len() {
                            0 => "Aucune étoile fiable.".into(),
                            1 => "Seulement 1 étoile fiable.".into(),
                            n => format!("Seulement {n} étoiles fiables."),
                        },
                    )
                    .arg("count", c.stars.len())
                    .into())
                } else {
                    align::register(target, &c.stars, first.width, first.height)
                });
            }
            let ok = results.iter().filter(|r| r.is_ok()).count();
            if best.as_ref().is_none_or(|b| ok > b.2) {
                best = Some((reference, results, ok));
            }
            if ok * 2 > count {
                break;
            }
        }
        let (reference, results, ok) = best.ok_or(UiMessage::new(
            "error.stack.align.tooFewStars",
            "Trop peu d’étoiles sur toutes les poses pour les aligner.",
        ))?;
        if ok < 2 {
            return Err(UiMessage::new(
                "error.stack.align.noneAligned",
                "Aucune pose ne s’aligne sur la référence. Vérifie la cible ou change de référence.",
            )
            .into());
        }
        if self.settings.drizzle && ok < 3 {
            return Err(UiMessage::new(
                "error.stack.align.tooFewForDrizzle",
                "Drizzle indisponible avec moins de trois poses alignées.",
            )
            .into());
        }
        // Un fichier entier n'est pas moins bruité que son arrondi. Le bruit est
        // mesuré sur des moyennes 2 × 2 pour un capteur couleur.
        let noises: Vec<f32> = catalogs
            .iter()
            .zip(&results)
            .zip(&frames)
            .map(|((c, r), f)| {
                let floor = quantum(f) * if f.bayer.is_empty() { 0.3 } else { 0.15 };
                r.as_ref()
                    .map_or(f32::NAN, |r| (c.metrics.noise.max(floor) * r.gain).max(1e-10))
            })
            .collect();
        let typical = median(&mut noises.iter().copied().filter(|n| n.is_finite()).collect::<Vec<_>>());
        let mut aligned = vec![];
        let mut asides = vec![];
        let mut kept = vec![];
        for (i, (c, result)) in catalogs.iter().zip(results).enumerate() {
            let r = match result {
                Ok(r) => r,
                Err(e) => {
                    asides.push(Aside {
                        hash: frames[i].hash.clone(),
                        name: frames[i].name(),
                        reason: e.to_string(),
                        reason_message: Some(ui_error(e.as_ref())),
                    });
                    continue;
                }
            };
            kept.push(i);
            let m = &c.metrics;
            // Un fond écrêté à zéro perd une partie de son bruit et donnerait à
            // sa pose presque tout le poids. Elle reçoit alors le bruit médian.
            // Un dark retiré peut laisser un fond nul sans rien écrêter.
            let raw = frames[i].bits > 0 && corrections[i].subtract.is_none();
            let clipped = raw && m.background * r.gain < typical && noises[i] < typical / 2.;
            let noise = if clipped || noises[i] < typical / 8. {
                typical
            } else {
                noises[i]
            };
            let width = m.width.max(0.5);
            let weight = if self.settings.method != Method::Weighted {
                1.
            } else {
                match self.settings.priority {
                    Priority::Sharp => 1. / width.powi(2),
                    Priority::Faint => 1. / noise.powi(2),
                    // Proche de l'optimum en bruit, avec un léger avantage aux poses nettes.
                    Priority::Balanced => 1. / (noise.powi(2) * width),
                }
            };
            aligned.push(Aligned {
                hash: frames[i].hash.clone(),
                metrics: m.clone(),
                registration: r,
                weight,
            });
        }
        let mean = aligned.iter().map(|a| a.weight).sum::<f32>() / ok as f32;
        if !mean.is_finite() || mean <= 0. {
            return Err(UiMessage::new("error.stack.align.invalidWeights", "Pondération indéterminée.").into());
        }
        aligned.iter_mut().for_each(|a| a.weight /= mean);
        let bounds = extent(&aligned, first, self.settings.drizzle)?;
        let workspace = (bounds.width * bounds.height * bounds.channels * 4) as u64 * (ok as u64 + 1);
        let info = Preparation {
            frames: aligned,
            bounds,
            reference: kept.iter().position(|&i| i == reference).ok_or(UiMessage::new(
                "error.stack.align.referenceMissing",
                "Référence absente.",
            ))?,
            masters: pool.into_values().map(|p| p.0).collect(),
            key,
            workspace,
            free: free_space(&self.folder),
            seconds: kept.iter().map(|&i| frames[i].exposure).sum(),
            asides,
        };
        let text: String = match info.asides.len() {
            0 => "Références contrôlées".into(),
            1 => "1 pose impossible à aligner, mise de côté".into(),
            n => format!("{n} poses impossibles à aligner, mises de côté"),
        };
        progress(ProgressEvent::notice(
            Stage::Align,
            count,
            count,
            UiMessage::new("stack.progress.aligned", text).arg("excluded", info.asides.len()),
        ))?;
        let corrections = kept.iter().map(|&i| corrections[i].clone()).collect();
        let plan = self.without(&info.asides);
        Ok((
            Prepared {
                info,
                corrections,
                plan,
            },
            access,
        ))
    }
    fn without(&self, asides: &[Aside]) -> Self {
        let mut plan = self.clone();
        for g in &mut plan.groups {
            g.lights.retain(|f| asides.iter().all(|a| a.hash != f.hash));
            // Seul le moteur peut réduire le groupe après la validation, en cas d'échec de recalage.
            if let Some(approval) = &mut g.calibration.dark_gain_override {
                for aside in asides {
                    approval.lights.remove(&aside.hash);
                }
            }
        }
        plan.groups.retain(|g| !g.lights.is_empty());
        plan
    }
}

fn extent(frames: &[Aligned], first: &Frame, drizzle: bool) -> Result<Bounds> {
    let (w, h) = (first.width as f64, first.height as f64);
    let (mut l, mut r, mut u, mut d) = (0f64, w, 0f64, h);
    for frame in frames {
        for x in [-0.5, w - 0.5] {
            for y in [-0.5, h - 0.5] {
                let (xx, yy) = frame.registration.transform.map(x, y);
                l = l.min(xx + 0.5);
                r = r.max(xx + 0.5);
                u = u.min(yy + 0.5);
                d = d.max(yy + 0.5);
            }
        }
    }
    let scale = if drizzle { 2 } else { 1 };
    let width = ((r - 1e-7).ceil() - (l + 1e-7).floor()) as usize * scale;
    let height = ((d - 1e-7).ceil() - (u + 1e-7).floor()) as usize * scale;
    let channels = if first.bayer.is_empty() { first.channels } else { 3 };
    if width.saturating_mul(height).saturating_mul(channels) > 600_000_000 {
        return Err(UiMessage::new(
            "error.stack.align.extentTooLarge",
            "Champ projeté trop grand. Vérifie les correspondances.",
        )
        .into());
    }
    Ok(Bounds {
        x: (l + 1e-7).floor() as i32,
        y: (u + 1e-7).floor() as i32,
        width,
        height,
        channels,
        scale,
    })
}
pub(crate) fn develop(im: Image, bayer: &str) -> Result<Image> {
    if bayer.is_empty() {
        return Ok(im);
    }
    let (w, h) = (im.width(), im.height());
    let pattern = bayer.as_bytes();
    if !matches!(bayer, "RGGB" | "BGGR" | "GRBG" | "GBRG") || im.channels() != 1 {
        return Err(UiMessage::new("error.stack.project.invalidBayer", "Motif de Bayer invalide.").into());
    }
    let mut out = Image::black(w, h, 3)?;
    let pixels = im.data();
    for (c, &color) in b"RGB".iter().enumerate() {
        // La mosaïque se répète tous les deux pixels. Garder l'ordre de la
        // fenêtre 3 × 3 pour reproduire exactement les arrondis des sommes.
        let mut offsets = [[0isize; 4]; 4];
        let mut lengths = [0; 4];
        for phase in 0..4 {
            if pattern[phase] == color {
                continue;
            }
            for dy in -1isize..=1 {
                for dx in -1isize..=1 {
                    let neighbor = phase ^ (dy.unsigned_abs() * 2 + dx.unsigned_abs());
                    if pattern[neighbor] == color {
                        offsets[phase][lengths[phase]] = dy * w as isize + dx;
                        lengths[phase] += 1;
                    }
                }
            }
        }
        out.plane_mut(c).par_chunks_mut(w).enumerate().for_each(|(y, row)| {
            for (x, p) in row.iter_mut().enumerate() {
                let i = y * w + x;
                let phase = (y % 2) * 2 + x % 2;
                if lengths[phase] == 0 {
                    *p = pixels[i];
                } else if x > 0 && x + 1 < w && y > 0 && y + 1 < h {
                    let mut sum = 0.;
                    let mut n = 0;
                    for &offset in &offsets[phase][..lengths[phase]] {
                        let value = pixels[i.wrapping_add_signed(offset)];
                        if value.is_finite() {
                            sum += value;
                            n += 1;
                        }
                    }
                    *p = if n > 0 { sum / n as f32 } else { f32::NAN };
                } else {
                    *p = bayer_neighbor(&im, pattern, color, x, y);
                }
            }
        });
    }
    Ok(out)
}

/// Aux bords, la fenêtre ne contient qu'une partie des voisins.
fn bayer_neighbor(im: &Image, pattern: &[u8], color: u8, x: usize, y: usize) -> f32 {
    let (w, h) = (im.width(), im.height());
    let (mut sum, mut n) = (0., 0);
    for j in y.saturating_sub(1)..=(y + 1).min(h - 1) {
        for i in x.saturating_sub(1)..=(x + 1).min(w - 1) {
            let v = im.data()[j * w + i];
            if pattern[2 * (j % 2) + i % 2] == color && v.is_finite() {
                sum += v;
                n += 1;
            }
        }
    }
    if n > 0 { sum / n as f32 } else { f32::NAN }
}

/// Calibration sur la grille native avant dématriçage. Contraintes des masters et
/// alternatives : docs/RECHERCHE-STACKING-MULTINUITS.md (étude, pas spécification exhaustive).
pub(crate) fn calibrated(frame: &Frame, correction: &Correction) -> Result<Image> {
    let mut im = frame.load()?;
    correction.apply(&mut im)?;
    develop(im, &frame.bayer)
}
/// Pas de numérisation. Les images flottantes n'en ont pas de connu.
fn quantum(frame: &Frame) -> f32 {
    f32::from(u8::from(frame.bits > 0))
}
/// Pose corrigée, encore en mosaïque.
fn repaired(frame: &Frame, correction: &Correction, defects: Option<&Vec<Vec<usize>>>) -> Result<Image> {
    let mut im = frame.load()?;
    correction.apply(&mut im)?;
    if let Some(list) = defects {
        cosmetic::repair(&mut im, list, !frame.bayer.is_empty());
    }
    Ok(im)
}
#[inline]
pub(crate) fn interpolate(im: &Image, c: usize, x: f64, y: f64) -> f32 {
    let (w, h) = (im.width(), im.height());
    let Some(point) = footprint(w, h, x, y) else {
        return f32::NAN;
    };
    bilinear(im.plane(c), point)
}

#[derive(Clone, Copy)]
struct Footprint {
    indices: [usize; 4],
    dx: f32,
    dy: f32,
}
#[inline]
fn footprint(w: usize, h: usize, x: f64, y: f64) -> Option<Footprint> {
    if x < -0.5 || x >= w as f64 - 0.5 || y < -0.5 || y >= h as f64 - 0.5 {
        return None;
    }
    let x = x.clamp(0., (w - 1) as f64);
    let y = y.clamp(0., (h - 1) as f64);
    let (i, j) = (x as usize, y as usize);
    let (dx, dy) = ((x - i as f64) as f32, (y - j as f64) as f32);
    let (k, l) = ((i + 1).min(w - 1), (j + 1).min(h - 1));
    Some(Footprint {
        indices: [j * w + i, j * w + k, l * w + i, l * w + k],
        dx,
        dy,
    })
}

#[inline]
fn bilinear(a: &[f32], point: Footprint) -> f32 {
    let Footprint {
        indices: [i, j, k, l],
        dx,
        dy,
    } = point;
    let (p, q, r, s) = (a[i], a[j], a[k], a[l]);
    if p.is_finite() && q.is_finite() && r.is_finite() && s.is_finite() {
        return (p + (q - p) * dx) * (1. - dy) + (r + (s - r) * dx) * dy;
    }
    let (mut sum, mut norm) = (0., 0.);
    for (v, weight) in [
        (p, (1. - dx) * (1. - dy)),
        (q, dx * (1. - dy)),
        (r, (1. - dx) * dy),
        (s, dx * dy),
    ] {
        if v.is_finite() {
            sum += v * weight;
            norm += weight
        }
    }
    if norm > 0. { sum / norm } else { f32::NAN }
}

// Grille d'écarts au fond de la référence. Chaque nœud compare les mêmes
// positions célestes pour ne pas soustraire la nébuleuse elle-même.
struct Levels {
    global: f32,
    local: Vec<f32>,
}
impl Levels {
    fn fit(im: &Image, reference: &Image, c: usize, t: Transform, gain: f32, mode: Normalize) -> Self {
        if mode == Normalize::None {
            return Self {
                global: 0.,
                local: vec![],
            };
        }
        let mut grid = vec![];
        let mut all = vec![];
        for j in 0..8 {
            for i in 0..8 {
                let mut diffs = vec![];
                for y in (j * im.height() / 8..(j + 1) * im.height() / 8).step_by((im.height() / 192).max(1)) {
                    for x in (i * im.width() / 8..(i + 1) * im.width() / 8).step_by((im.width() / 192).max(1)) {
                        let (u, v) = t.map(x as f64, y as f64);
                        let d = interpolate(reference, c, u, v) - gain * im.plane(c)[y * im.width() + x];
                        if d.is_finite() {
                            diffs.push(d)
                        }
                    }
                }
                all.extend_from_slice(&diffs);
                grid.push(if diffs.len() >= 8 { median(&mut diffs) } else { f32::NAN });
            }
        }
        let global = median(&mut all);
        grid.iter_mut().filter(|v| !v.is_finite()).for_each(|v| *v = global);
        Self {
            global,
            local: if mode == Normalize::Local { grid } else { vec![] },
        }
    }
    #[inline]
    fn at(&self, x: f64, y: f64, w: usize, h: usize) -> f32 {
        if self.local.is_empty() {
            return self.global;
        }
        let x = (x * 8. / w as f64 - 0.5).clamp(0., 7.);
        let y = (y * 8. / h as f64 - 0.5).clamp(0., 7.);
        let (i, j) = ((x as usize).min(6), (y as usize).min(6));
        let (a, b) = ((x - i as f64) as f32, (y - j as f64) as f32);
        let p = &self.local[j * 8 + i..];
        ((1. - a) * p[0] + a * p[1]) * (1. - b) + ((1. - a) * p[8] + a * p[9]) * b
    }
}
/// Projection d'une goutte carrée (pixfrac 0,8) sur la grille double.
/// Les surfaces sont calculées dans les axes de sortie, sans élargir les
/// échantillons par une interpolation préalable du champ aligné.
/// Adaptation simplifiée de Fruchter et Hook (2002), https://doi.org/10.1086/338393 :
/// après dématriçage, pixfrac fixe, gouttes non tournées, similitude sans correction
/// générale de distorsion. Chaque projection est normalisée par sa propre couverture
/// avant intégration ; ce n'est pas l'accumulation globale des surfaces du Drizzle publié.
/// Voir docs/REFERENCES-SCIENTIFIQUES.md pour la portée de cette adaptation.
fn drizzle_plane(out: &mut [f32], im: &Image, c: usize, b: Bounds, t: Transform, level: &Levels, gain: f32) {
    let mut surface = vec![0f32; out.len()];
    let radius = 0.8 * t.a.hypot(t.b);
    for y in 0..im.height() {
        for x in 0..im.width() {
            let v = im.plane(c)[y * im.width() + x] * gain + level.at(x as f64, y as f64, im.width(), im.height());
            if !v.is_finite() {
                continue;
            }
            let (u, z) = t.map(x as f64, y as f64);
            let u = (u - b.x as f64 + 0.5) * 2.;
            let z = (z - b.y as f64 + 0.5) * 2.;
            for j in ((z - radius).floor() as usize)..((z + radius).ceil() as usize).min(b.height) {
                let dy = (z + radius).min(j as f64 + 1.) - (z - radius).max(j as f64);
                for i in ((u - radius).floor() as usize)..((u + radius).ceil() as usize).min(b.width) {
                    let dx = (u + radius).min(i as f64 + 1.) - (u - radius).max(i as f64);
                    let s = (dx * dy) as f32;
                    let k = j * b.width + i;
                    out[k] += v * s;
                    surface[k] += s;
                }
            }
        }
    }
    out.par_iter_mut()
        .zip(surface)
        .for_each(|(v, s)| *v = if s > 0. { *v / s } else { f32::NAN });
}
fn project(im: &Image, reference: &Image, m: &Aligned, b: Bounds, mode: Normalize) -> Result<Image> {
    let mut out = Image::black(b.width, b.height, b.channels)?;
    let t = m.registration.transform;
    let inv = t.inverse();
    let gain = if mode == Normalize::None {
        1.
    } else {
        m.registration.gain
    };
    if b.channels == 3 && b.scale == 1 {
        // Même transformation pour les trois couleurs. Calculer une seule
        // fois les quatre indices et les fractions pour chaque position.
        let (w, h) = (im.width(), im.height());
        let levels: [Levels; 3] = std::array::from_fn(|c| Levels::fit(im, reference, c, t, gain, mode));
        let planes = [im.plane(0), im.plane(1), im.plane(2)];
        let n = out.plane_len();
        let (red, rest) = out.data_mut().split_at_mut(n);
        let (green, blue) = rest.split_at_mut(n);
        (
            red.par_chunks_mut(b.width),
            green.par_chunks_mut(b.width),
            blue.par_chunks_mut(b.width),
        )
            .into_par_iter()
            .enumerate()
            .for_each(|(y, (r, g, bp))| {
                for x in 0..b.width {
                    let (u, v) = inv.map(b.x as f64 + x as f64, b.y as f64 + y as f64);
                    let Some(point) = footprint(w, h, u, v) else {
                        r[x] = f32::NAN;
                        g[x] = f32::NAN;
                        bp[x] = f32::NAN;
                        continue;
                    };
                    let at = |c: usize| bilinear(planes[c], point) * gain + levels[c].at(u, v, w, h);
                    r[x] = at(0);
                    g[x] = at(1);
                    bp[x] = at(2);
                }
            });
        return Ok(out);
    }
    for c in 0..b.channels {
        let level = Levels::fit(im, reference, c, t, gain, mode);
        if b.scale == 2 {
            drizzle_plane(out.plane_mut(c), im, c, b, t, &level, gain);
            continue;
        }
        out.plane_mut(c)
            .par_chunks_mut(b.width)
            .enumerate()
            .for_each(|(y, row)| {
                for (x, p) in row.iter_mut().enumerate() {
                    let (u, v) = inv.map(b.x as f64 + x as f64, b.y as f64 + y as f64);
                    *p = interpolate(im, c, u, v) * gain + level.at(u, v, im.width(), im.height());
                }
            });
    }
    Ok(out)
}

fn aligned_cache(path: &Path, img: &Image) -> Result<String> {
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
    let mut sha = Sha256::new();
    for slice in img.data().chunks(262144) {
        #[cfg(target_endian = "little")]
        let bytes = zerocopy::IntoBytes::as_bytes(slice);
        #[cfg(target_endian = "big")]
        let bytes = &slice.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<_>>()[..];
        sha.update(bytes);
        tmp.write_all(bytes)?;
    }
    sync_file(tmp.as_file())?;
    tmp.persist(path)?;
    let hash = format!("{:x}", sha.finalize());
    atomic_write(&path.with_extension("sha256"), hash.as_bytes(), true)?;
    Ok(hash)
}
pub(crate) fn read_aligned(path: &Path, b: Bounds) -> Result<Image> {
    let raw = fs::read(path)?;
    Ok(Image::from_planes(
        b.width,
        b.height,
        b.channels,
        raw.as_chunks::<4>().0.iter().copied().map(f32::from_le_bytes).collect(),
    )?)
}
fn cache_valid(path: &Path, len: usize) -> bool {
    if !path.metadata().is_ok_and(|v| v.len() == len as u64) {
        return false;
    }
    let Ok(expected) = fs::read_to_string(path.with_extension("sha256")) else {
        return false;
    };
    file_hash(path).is_ok_and(|h| h == expected)
}

/// Bruit de chaque projection, par canal, et relief de l'image de référence.
/// Des poses prises sous un voile, ramenées au même signal, ont un bruit
/// plusieurs fois plus fort.
struct Grain {
    noise: Vec<Vec<f32>>,
    /// Hauteur de chaque pixel au-dessus de son entourage. Nulle sur une
    /// nébuleuse étendue, égale au signal au cœur d'une étoile.
    relief: Vec<f32>,
    /// Fond du ciel par canal, repli hors du champ de la référence.
    sky: Vec<f32>,
    /// Pas de numérisation par pose, 0 pour des fichiers flottants.
    steps: Vec<f32>,
    tolerances: Vec<f32>,
}
type Rows = Vec<Vec<f32>>;
/// Douze lignes par canal. Même sélection en mémoire et après reprise.
fn sample_rows(path: &Path, b: Bounds, current: Option<&Image>) -> Result<Rows> {
    use std::io::{Seek, SeekFrom};
    let mut file = if current.is_none() {
        Some(fs::File::open(path)?)
    } else {
        None
    };
    let mut bytes = vec![0u8; b.width * 4];
    let mut rows = vec![];
    for c in 0..b.channels {
        let mut values = Vec::with_capacity(12 * b.width);
        for k in 0..12 {
            let y = (2 * k + 1) * b.height / 24;
            let start = (c * b.height + y) * b.width;
            if let Some(im) = current {
                values.extend_from_slice(&im.data()[start..start + b.width]);
            } else if let Some(file) = &mut file {
                file.seek(SeekFrom::Start((start * 4) as u64))?;
                file.read_exact(&mut bytes)?;
                values.extend(bytes.as_chunks::<4>().0.iter().copied().map(f32::from_le_bytes));
            }
        }
        rows.push(values);
    }
    Ok(rows)
}
/// Bruit d'une suite de lignes. Les écarts sont pris à quatre pixels du capteur,
/// au-delà de la corrélation due au dématriçage et à l'interpolation.
fn spread(values: impl Fn(usize) -> f32, len: usize, b: Bounds) -> Option<f32> {
    let lag = 4 * b.scale;
    let mut diffs: Vec<_> = (0..len)
        .filter(|i| i % b.width + lag < b.width)
        .map(|i| (values(i) - values(i + lag)).abs())
        .filter(|d| d.is_finite())
        .collect();
    (diffs.len() >= 200).then(|| median(&mut diffs) * 1.04836)
}
/// Bruit de chaque pose, sans la structure du champ. Dans la Voie lactée, les
/// étoiles faibles couvrent tout : seule la différence entre deux poses les
/// annule. Trois poses suffisent à séparer leurs bruits respectifs.
pub(crate) fn grain(rows: &[Rows], reference: usize, floors: &[f32], b: Bounds) -> Vec<Vec<f32>> {
    let n = rows.len();
    (0..b.channels)
        .map(|c| {
            let len = rows[0][c].len();
            let alone: Vec<_> = (0..n)
                .map(|k| spread(|i| rows[k][c][i], len, b).unwrap_or(0.))
                .collect();
            let pair = |k: usize, m: usize| spread(|i| rows[k][c][i] - rows[m][c][i], len, b).map(|d| d * d);
            let mut order: Vec<usize> = (0..n).filter(|&k| k != reference).collect();
            order.sort_by(|&i, &j| alone[i].total_cmp(&alone[j]));
            let partner = order.get(order.len() / 2).copied();
            let own = partner.and_then(|m| {
                let between = pair(reference, m)?;
                let mut found: Vec<_> = order
                    .iter()
                    .filter(|&&k| k != m)
                    .filter_map(|&k| Some((between + pair(k, reference)? - pair(k, m)?) / 2.))
                    .collect();
                (!found.is_empty()).then(|| median(&mut found).clamp(0.02 * between, 0.98 * between))
            });
            (0..n)
                .map(|k| {
                    let v = match own {
                        Some(own) if k == reference => own.sqrt(),
                        Some(own) => pair(k, reference).map_or(alone[k], |d| (d - own).max(0.02 * d).sqrt()),
                        None => alone[k],
                    };
                    v.max(floors[k])
                })
                .collect()
        })
        .collect()
}
/// Relief d'une projection, lu sur un cercle de six pixels, puis fond du ciel
/// par canal. Le relief réunit la hauteur au-dessus du cercle et l'écart entre
/// pixels voisins : un léger étalement change beaucoup les flancs d'une étoile
/// brillante. La pente régulière d'une nébuleuse ne compte dans aucun des deux.
/// Indéterminé (NaN) hors de son champ.
fn relief(image: &Image, b: Bounds) -> Result<(Vec<f32>, Vec<f32>)> {
    let v = image.data();
    let (w, h) = (b.width, b.height);
    let (r, d) = (6 * b.scale as isize, 4 * b.scale as isize);
    let sky = v.chunks(w * h).map(|p| median(&mut sample(p))).collect();
    // Points opposés deux à deux.
    let ring = [(r, 0), (-r, 0), (0, r), (0, -r), (d, d), (-d, -d), (d, -d), (-d, d)];
    let height = (0..v.len())
        .into_par_iter()
        .map(|i| {
            let (c, y, x) = (i / (w * h), i / w % h, i % w);
            let mut middles = [0f32; 4];
            let mut slope = 0f32;
            let mut last = f32::NAN;
            let mut n = 0;
            for (m, (dx, dy)) in ring.into_iter().enumerate() {
                let mut found = f32::NAN;
                let (a, e) = (x as isize + dx, y as isize + dy);
                if a >= 0 && e >= 0 && a < w as isize && e < h as isize {
                    let k = v[(c * h + e as usize) * w + a as usize];
                    if k.is_finite() {
                        found = k;
                    }
                }
                if m % 2 == 1 && (found - last).is_finite() {
                    middles[n] = (found + last) / 2.;
                    n += 1;
                    if m < 4 {
                        slope += (found - last).abs() / 12.;
                    }
                }
                last = found;
            }
            if n < 2 {
                return f32::NAN;
            }
            let (mut low, mut high) = (v[i], v[i]);
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let (a, e) = (x as isize + dx * b.scale as isize, y as isize + dy * b.scale as isize);
                if a >= 0 && e >= 0 && a < w as isize && e < h as isize {
                    // min et max ignorent les valeurs manquantes.
                    let k = v[(c * h + e as usize) * w + a as usize];
                    (low, high) = (low.min(k), high.max(k));
                }
            }
            // Un plan incliné varie de deux fois sa pente sur trois pixels, par axe.
            (v[i] - median(&mut middles[..n])).abs() + (high - low - 2. * slope).max(0.)
        })
        .collect();
    Ok((height, sky))
}

/// Part du relief d'une étoile qui peut varier d'une pose à l'autre avec la
/// turbulence, sans être une anomalie.
const SEEING: f32 = 0.1;
/// Écart type minimal d'un fichier entier, en pas de numérisation. À 3,5 fois
/// cette valeur, un simple arrondi n'est jamais écarté.
const ROUNDING: f32 = 0.3;
/// Variation du pic d'une étoile, au carré de sa largeur, tenue pour ordinaire.
const STEADY: f32 = 0.1;
/// Part du relief tolérée par unité de variation au-delà. L'étalement mesuré est
/// une médiane : vers les bords du champ, il peut être deux fois plus fort.
const BLUR: f32 = 1.5;

/// Tolérance de chaque pose sur les étoiles, en part du relief. Une pose plus nette
/// ou plus floue que les autres montre des étoiles d'une autre hauteur : écarter
/// les cœurs les plus nets creuserait l'image.
fn tolerances(widths: &[f32]) -> Vec<f32> {
    let typical = median(&mut widths.to_vec());
    widths
        .iter()
        .map(|w| {
            let change = (w / typical).max(typical / w).powi(2) - 1.;
            // Une largeur illisible ne donne aucun droit de plus.
            SEEING
                + BLUR
                    * if change.is_finite() {
                        (change - STEADY).max(0.)
                    } else {
                        0.
                    }
        })
        .collect()
}
#[derive(Clone, Copy)]
struct Height {
    relief: f32,
    sky: f32,
}
/// Ce que l'on sait de chaque pose pour juger ses écarts.
#[derive(Clone, Copy)]
struct Known<'a> {
    noise: &'a [f32],
    /// Pas de numérisation des fichiers entiers, à l'échelle de la référence.
    steps: &'a [f32],
    /// Pas de la pose médiane, pour une dispersion commune.
    step: f32,
    tolerances: &'a [f32],
}

#[derive(Default)]
struct Scratch {
    values: Vec<(f32, usize)>,
    tmp: Vec<f32>,
}
impl Scratch {
    fn combine(
        &mut self,
        weights: &[f32],
        s: &Settings,
        watch: usize,
        known: Known,
        height: Height,
    ) -> (f32, u32, bool) {
        let n = self.values.len();
        if n == 0 {
            return (f32::NAN, 0, false);
        }
        if n == 1 {
            return (self.values[0].0, 0, false);
        }
        let reject = match s.reject {
            r if n >= 5 => r,
            _ => Reject::None,
        };
        let mut removed = 0;
        let mut flagged = false;
        if reject == Reject::Auto {
            let center = self.outliers(s, known, height);
            let tmp = &self.tmp;
            let mut k = 0;
            self.values.retain(|&(_, i)| {
                let keep = tmp[k] == 0.;
                k += 1;
                removed += u32::from(!keep);
                flagged |= !keep && i == watch;
                keep
            });
            if self.values.is_empty() {
                return (center, 0, false);
            }
        } else if reject != Reject::None {
            self.tmp.clear();
            self.tmp.extend(self.values.iter().map(|p| p.0));
            let mut center = median(&mut self.tmp);
            self.tmp.iter_mut().for_each(|v| *v = (*v - center).abs());
            // Des valeurs entières identiques donneraient une dispersion nulle.
            let least = known.noise.iter().copied().fold(f32::INFINITY, f32::min);
            let least = (0.25 * least).max(ROUNDING * known.step);
            let mut sigma = (1.4826 * median(&mut self.tmp)).max(least);
            if sigma > 0. && reject == Reject::Winsor {
                let mut sum = 0f64;
                let mut square = 0f64;
                for &(v, _) in &self.values {
                    let z = (v - center).clamp(-2.5 * sigma, 2.5 * sigma) as f64;
                    sum += z;
                    square += z * z;
                }
                let mean = sum / n as f64;
                center += mean as f32;
                sigma = (((square / n as f64 - mean * mean).max(0.).sqrt() * 1.02) as f32).max(least);
            }
            let eps = 1e-7 * center.abs().max(1.);
            let (lo, hi) = (center - (s.low * sigma).max(eps), center + (s.high * sigma).max(eps));
            self.values.retain(|&(v, i)| {
                if v >= lo && v <= hi {
                    true
                } else {
                    removed += 1;
                    flagged |= i == watch;
                    false
                }
            });
            if self.values.is_empty() {
                return (center, 0, false);
            }
        }
        let value = if s.method == Method::Median {
            self.tmp.clear();
            self.tmp.extend(self.values.iter().map(|p| p.0));
            median(&mut self.tmp)
        } else {
            let (mut sum, mut norm) = (0f64, 0f64);
            for &(v, i) in &self.values {
                let w = weights[i] as f64;
                sum += w * v as f64;
                norm += w;
            }
            (sum / norm) as f32
        };
        (value, removed, flagged)
    }
    /// Rejet automatique. Chaque écart est rapporté au bruit de sa propre pose.
    /// Ce bruit mesuré sert aussi de plancher, car la dispersion estimée sur
    /// cinq valeurs est parfois trop faible par hasard. À partir de douze poses,
    /// la dispersion observée est fiable et peut descendre plus bas. Inscrit 1 dans `tmp`
    /// pour chaque valeur à écarter et renvoie le centre.
    /// Variante empirique HelloPhotons : seuils d'effectif, plancher de quantification
    /// et tolérance au relief stellaire. La littérature comparée dans
    /// docs/RECHERCHE-STACKING-MULTINUITS.md ne définit pas ces formules ;
    /// les poids ne sont pas revendiqués optimaux au sens de Zackay et Ofek.
    fn outliers(&mut self, s: &Settings, known: Known, height: Height) -> f32 {
        let n = self.values.len();
        self.tmp.clear();
        self.tmp.extend(self.values.iter().map(|p| p.0));
        let mut center = median(&mut self.tmp);
        let floor = 1e-7 * center.abs().max(1e-3);
        let unit = |i: usize| known.noise[i].max(floor);
        for (t, &(v, i)) in self.tmp.iter_mut().zip(&self.values) {
            *t = (v - center).abs() / unit(i);
        }
        let mut spread = (1.4826 * median(&mut self.tmp)).max(1.);
        if n >= 12 {
            // Borner les écarts extrêmes, puis réestimer centre et dispersion.
            let (mut sum, mut norm, mut square) = (0f64, 0f64, 0f64);
            for &(v, i) in &self.values {
                let u = unit(i) as f64;
                let z = (((v - center) as f64) / u).clamp(-2.5 * spread as f64, 2.5 * spread as f64);
                sum += z / u;
                norm += 1. / (u * u);
                square += z * z;
            }
            center += (sum / norm) as f32;
            spread = ((square / n as f64).sqrt() as f32 * 1.02).max(0.5);
        }
        let relief = if height.relief.is_finite() {
            height.relief
        } else {
            (center - height.sky).max(0.)
        };
        for (t, &(v, i)) in self.tmp.iter_mut().zip(&self.values) {
            let d = v - center;
            let own = (spread * unit(i)).max(ROUNDING * known.steps[i]);
            let limit = if d < 0. { s.low } else { s.high } * own.hypot(known.tolerances[i] * relief);
            *t = f32::from(d.abs() > limit);
        }
        center
    }
}
struct Combined {
    image: Image,
    mask: Vec<u8>,
    rejected: u64,
    available: u64,
    empty: u64,
}
// Les projections se lisent par bandes entrelacées. Sur exFAT, lire à
// l’avance sur des centaines de flux évince les pages avant de les utiliser.
fn open_projection(path: &PathBuf) -> std::io::Result<fs::File> {
    let file = fs::File::open(path)?;
    #[cfg(target_os = "macos")]
    {
        use std::os::fd::AsRawFd;
        // SAFETY: descripteur valide détenu par file, arguments entiers requis
        // par ces deux commandes Darwin. Ce sont des indications facultatives.
        unsafe {
            libc::fcntl(file.as_raw_fd(), libc::F_RDAHEAD, 0);
            libc::fcntl(file.as_raw_fd(), libc::F_NOCACHE, 1);
        }
    }
    Ok(file)
}

fn integrate(
    projections: &Projections,
    prep: &Preparation,
    grain: &Grain,
    settings: &Settings,
    watch: usize,
    progress: &Progress,
) -> Result<Combined> {
    let b = prep.bounds;
    let mut image = Image::black(b.width, b.height, b.channels)?;
    let weights: Vec<_> = prep.frames.iter().map(|a| a.weight).collect();
    let mut mask = vec![0u8; image.plane_len()];
    let len = image.data().len();
    let plane = image.plane_len();
    let mut rejected = 0;
    let mut available = 0;
    let mut empty = 0;
    let step = median(&mut grain.steps.clone());
    let known = |c: usize| Known {
        noise: &grain.noise[c],
        steps: &grain.steps,
        step,
        tolerances: &grain.tolerances,
    };
    // Dissocier les longues lectures du rythme de calcul et d'annulation.
    let chunk = bands::compute_pixels(prep.frames.len());
    let announce = |done: usize| {
        let part = done % plane * 100 / plane;
        let channel = match b.channels {
            3 => [Channel::Red, Channel::Green, Channel::Blue][done / plane],
            _ => Channel::Field,
        };
        progress(ProgressEvent::new(
            Stage::Integrate,
            done,
            len,
            format!("{} · {part} %", channel.legacy()),
            ProgressData::Channel { channel, percent: part },
        ))
    };
    announce(0)?;
    projections.visit(len, announce, |start, size, bytes| {
        for (index, slice) in image.data_mut()[start..start + size].chunks_mut(chunk).enumerate() {
            let offset = index * chunk;
            let done = start + offset;
            if done > 0 {
                announce(done)?;
            }
            let mut stats = vec![(0u32, 0u32, false); slice.len()];
            slice.par_iter_mut().zip(&mut stats).enumerate().for_each_init(
                Scratch::default,
                |scratch, (j, (out, counters))| {
                    scratch.values.clear();
                    for (k, v) in bytes.iter().enumerate() {
                        let f = f32::from_le_bytes(v[(offset + j) * 4..(offset + j) * 4 + 4].try_into().unwrap());
                        if f.is_finite() {
                            scratch.values.push((f, k));
                        }
                    }
                    let count = scratch.values.len() as u32;
                    let c = (done + j) / plane;
                    let height = Height {
                        relief: grain.relief[done + j],
                        sky: grain.sky[c],
                    };
                    let (value, n, flag) = scratch.combine(&weights, settings, watch, known(c), height);
                    *out = value;
                    *counters = (n, count, flag);
                },
            );
            for (j, (n, count, flag)) in stats.into_iter().enumerate() {
                rejected += n as u64;
                available += count as u64;
                empty += u64::from(count == 0);
                if flag {
                    let k = (done + j) % mask.len();
                    mask[k] = 1;
                }
            }
        }
        Ok(())
    })?;
    if available == 0 {
        return Err(UiMessage::new("error.stack.integrate.noContribution", "Aucune contribution valide.").into());
    }
    progress(ProgressEvent::notice(
        Stage::Integrate,
        len,
        len,
        UiMessage::new("stack.progress.fullField", "Champ maximal calculé"),
    ))?;
    Ok(Combined {
        image,
        mask,
        rejected,
        available,
        empty,
    })
}
impl Plan {
    pub fn run(&self, progress: &Progress) -> Result<Report> {
        self.run_with(progress, None)
    }
    /// `show` reçoit des vues du calcul en cours, sans effet sur lui.
    pub fn run_with(&self, progress: &Progress, show: Option<&Show>) -> Result<Report> {
        let start = std::time::Instant::now();
        let mut live = self.live(show);
        // Garder le même verrou depuis la mesure jusqu’à la fin de la sauvegarde de reprise.
        let (prepared, _access) = self.compute(progress, &mut live)?;
        let b = prepared.info.bounds;
        let cache = cache::directory(&self.folder.join(".hp-stack").join(&prepared.info.key))?;
        let lock = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(cache.join("calcul.lock"))?;
        lock.try_lock().map_err(|_| {
            UiMessage::new(
                "error.stack.integrate.alreadyRunning",
                "Cet empilement est déjà en cours.",
            )
        })?;
        cache::retention(&cache, self.economic)?;
        let count = prepared.info.frames.len();
        let bytes = b.width * b.height * b.channels * 4;
        let paths: Vec<_> = (0..count).map(|i| cache.join(format!("{i}.raw"))).collect();
        let mut valid = vec![];
        for (i, p) in paths.iter().enumerate() {
            progress(ProgressEvent::notice(
                Stage::Resume,
                i,
                count,
                UiMessage::new(
                    "stack.progress.checkingWorkspace",
                    "Vérification des fichiers de travail",
                ),
            ))?;
            valid.push(cache_valid(p, bytes));
        }
        let needed = (valid.iter().filter(|v| !**v).count() as u64 + 1) * bytes as u64;
        if let Some(free) = free_space(&self.folder)
            && free < needed
        {
            return Err(UiMessage::new(
                "error.stack.integrate.space",
                format!(
                    "Espace insuffisant. Il faut encore {:.2} Go pour le calcul.",
                    needed as f64 / 1e9
                ),
            )
            .arg("gb", (needed as f64 / 1e7).round() / 100.0)
            .into());
        }
        let mut projections = Projections::new(paths, valid, bytes, self.economic);
        let result = self.stack(prepared, &mut projections, progress, live, start);
        if let Err(error) = &result
            && let Err(save) = projections.checkpoint()
        {
            return Err(UiMessage::new(
                "error.stack.integrate.checkpointFailed",
                format!("{error} Sauvegarde des poses incomplète : {save}"),
            )
            .detail(format!("{error} · {save}"))
            .into());
        }
        result
    }

    fn stack(
        &self,
        prepared: Prepared,
        projections: &mut Projections,
        progress: &Progress,
        mut live: Option<Live>,
        start: std::time::Instant,
    ) -> Result<Report> {
        let Prepared {
            info,
            corrections,
            plan,
        } = prepared;
        let b = info.bounds;
        let frames: Vec<_> = plan.frames().collect();
        let count = frames.len();
        // Rechercher les défauts sur les acquisitions, avant toute projection.
        // Toutes les poses viennent du même capteur : une nuit trop courte
        // profite des autres. Chaque nuit ajoute ses propres défauts.
        let bayer = !frames[0].bayer.is_empty();
        let transforms: Vec<_> = info.frames.iter().map(|a| a.registration.transform).collect();
        let star = info
            .frames
            .iter()
            .map(|a| a.metrics.width)
            .fold(f32::INFINITY, f32::min);
        let search = |range: std::ops::Range<usize>| {
            let total = cosmetic::examined(range.len()).len();
            let mut done = 0;
            let size = (frames[0].width, frames[0].height);
            cosmetic::defects(&transforms[range.clone()], bayer, quantum(frames[0]), star, size, |k| {
                let f = frames[range.start + k];
                progress(ProgressEvent::frame(Stage::Cosmetic, done, total, f))?;
                done += 1;
                let mut im = f.load()?;
                corrections[range.start + k].apply(&mut im)?;
                Ok(im)
            })
        };
        let common = if self.settings.cosmetic {
            search(0..count)?
        } else {
            None
        };
        let mut defects = vec![];
        let mut group_of = vec![];
        for g in &plan.groups {
            let start = group_of.len();
            let range = start..start + g.lights.len();
            let own = if common.is_some() && plan.groups.len() > 1 && range.len() >= 3 {
                search(range.clone())?
            } else {
                None
            };
            group_of.resize(range.end, defects.len());
            defects.push(match (&common, own) {
                (Some(all), Some(own)) => Some(cosmetic::union(all, &own)),
                (all, _) => all.clone(),
            });
        }
        let load = |i: usize| repaired(frames[i], &corrections[i], defects[group_of[i]].as_ref());
        let reference = develop(load(info.reference)?, &frames[info.reference].bayer)?;
        let mut order: Vec<usize> = (0..count).collect();
        order.sort_by(|&i, &j| info.frames[i].metrics.width.total_cmp(&info.frames[j].metrics.width));
        let witness = order[order.len() / 2];
        let watch = info
            .frames
            .iter()
            .enumerate()
            .filter_map(|(i, f)| f.metrics.trail.map(|[x, y, u, v]| (i, (u - x).hypot(v - y))))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|p| p.0)
            .unwrap_or(witness);
        let mut rows = vec![];
        projections.produce(|i, valid, path| {
            let f = frames[i];
            // Le debayering s'annonce à part : l'alignement ne commence qu'une
            // fois les trois couleurs complètes.
            let mosaic = !valid && !f.bayer.is_empty();
            if !mosaic {
                progress(ProgressEvent::frame(Stage::Project, i, count, f))?;
            }
            if !valid {
                let mut im = load(i)?;
                if mosaic {
                    progress(ProgressEvent::frame(Stage::Debayer, i, count, f))?;
                    im = develop(im, &f.bayer)?;
                    progress(ProgressEvent::frame(Stage::Project, i, count, f))?;
                }
                let out = project(&im, &reference, &info.frames[i], b, self.settings.normalize)?;
                rows.push(sample_rows(path, b, Some(&out))?);
                if let Some(live) = &mut live {
                    live.add(&out, b, info.frames[i].weight, i + 1 == count);
                }
                Ok(Some(out))
            } else {
                if let Some(live) = &mut live {
                    live.resume(path, b, info.frames[i].weight, i + 1 == count);
                }
                rows.push(sample_rows(path, b, None)?);
                Ok(None)
            }
        })?;
        drop(reference);
        progress(ProgressEvent::notice(
            Stage::Project,
            count,
            count,
            UiMessage::new(
                "stack.progress.projected",
                if count == 1 {
                    "1 pose alignée".into()
                } else {
                    format!("{count} poses alignées")
                },
            )
            .arg("count", count),
        ))?;
        // Un fichier entier ne peut pas être moins bruité que son arrondi.
        let steps: Vec<_> = frames
            .iter()
            .zip(&info.frames)
            .map(|(f, a)| {
                let gain = if self.settings.normalize == Normalize::None {
                    1.
                } else {
                    a.registration.gain
                };
                quantum(f) * gain
            })
            .collect();
        let floors: Vec<_> = steps.iter().map(|s| ROUNDING * s).collect();
        // Une traînée sur la référence passerait pour du relief. Garder le plus
        // faible de deux poses, car une étoile figure sur les deux.
        let (mut height, sky) = relief(projections.read(info.reference, b)?.as_ref(), b)?;
        let second = (0..count)
            .filter(|&i| i != info.reference)
            .max_by(|&i, &j| info.frames[i].weight.total_cmp(&info.frames[j].weight));
        if let Some(i) = second {
            let (other, _) = relief(projections.read(i, b)?.as_ref(), b)?;
            height.par_iter_mut().zip(other).for_each(|(a, b)| *a = a.min(b));
        }
        let grain = Grain {
            noise: grain(&rows, info.reference, &floors, b),
            relief: height,
            sky,
            steps,
            tolerances: tolerances(&info.frames.iter().map(|a| a.metrics.width).collect::<Vec<_>>()),
        };
        let mut combined = integrate(projections, &info, &grain, &self.settings, watch, progress)?;
        if combined.image.data().iter().all(|v| !v.is_finite()) {
            return Err(UiMessage::new(
                "error.stack.integrate.emptyResult",
                "Aucune contribution valide après l’empilement.",
            )
            .into());
        }
        progress(ProgressEvent::notice(
            Stage::Report,
            0,
            1,
            UiMessage::new("stack.progress.buildingComparisons", "Préparation des comparaisons"),
        ))?;
        if let Some(live) = &mut live {
            live.result(&combined.image, b);
        }
        let comparison = preview::comparison(
            &combined.image,
            &combined.mask,
            |i| projections.read(i, b),
            &info,
            witness,
            watch,
        )?;
        let f = frames[info.reference];
        let scale = f.white_for(combined.image.data());
        combined.image.data_mut().par_iter_mut().for_each(|x| *x /= scale);
        let name: String = f
            .object
            .chars()
            .map(|c| if c.is_alphanumeric() || c == '-' { c } else { '_' })
            .take(60)
            .collect();
        let directory = tempfile::Builder::new()
            .prefix(&format!("{}-empilement-", if name.is_empty() { "Ciel" } else { &name }))
            .tempdir_in(&self.folder)?
            .keep();
        let fits = directory.join(format!("{}-{}-poses.fits", name, count));
        let path = directory.join("bilan.hpstack.json");
        let mut cards = vec![
            ("OBJECT", quoted(&f.object)),
            ("FILTER", quoted(&f.filter)),
            ("INSTRUME", quoted(&f.camera)),
            ("NCOMBINE", count.to_string()),
            ("LIVETIME", info.seconds.to_string()),
            ("CREATOR", quoted("HelloPhotons")),
            ("IMAGETYP", quoted("Stack")),
            ("HPSTACK", "T".into()),
            ("HPSCALE", scale.to_string()),
            // En multinuits, la référence géométrique peut être une pose tardive.
            (
                "DATE-OBS",
                quoted(
                    frames
                        .iter()
                        .map(|frame| frame.date.as_str())
                        .filter(|date| !date.is_empty())
                        .min()
                        .unwrap_or(""),
                ),
            ),
        ];
        if frames.iter().all(|other| other.exposure == f.exposure) {
            cards.push(("EXPTIME", f.exposure.to_string()));
        }
        if let Some(fl) = f.focal {
            cards.push(("FOCALLEN", fl.to_string()))
        }
        // Conserver les indices de pointage et l’échantillonnage, jamais le WCS
        // de la brute dont les coordonnées changent avec le champ maximal.
        let source = fs::read(&f.path)?;
        if digest(&source) != f.hash {
            return Err(UiMessage::new(
                "error.stack.align.referenceChanged",
                "La référence a changé pendant le calcul.",
            )
            .into());
        }
        let meta = inventory::read_acquisition(&f.path, &source)?.header;
        let get = |key: &str| meta.iter().find(|(k, _)| k == key).map(|(_, v)| v.trim());
        for key in ["TELESCOP", "OBJCTRA", "OBJCTDEC"] {
            if let Some(value) = get(key) {
                cards.push((key, quoted(value)))
            }
        }
        for key in ["RA", "DEC", "XPIXSZ", "YPIXSZ", "PIXSIZE"] {
            if let Some(mut value) = get(key).and_then(|v| v.parse::<f64>().ok()).filter(|x| x.is_finite()) {
                if key.contains("PIX") {
                    value /= b.scale as f64;
                }
                cards.push((key, value.to_string()))
            }
        }
        progress(ProgressEvent::notice(
            Stage::Write,
            0,
            2,
            UiMessage::new("stack.progress.writingFits", "Image linéaire FITS 32 bits"),
        ))?;
        save_fits(&fits, &combined.image, &cards)?;
        let hash = file_hash(&fits)?;
        progress(ProgressEvent::notice(
            Stage::Write,
            1,
            2,
            UiMessage::new("stack.progress.writingReport", "Rapport et extraits autonomes"),
        ))?;
        let mut report = Report {
            version: 1,
            plan: plan.clone(),
            preparation: info,
            path: path.clone(),
            fits,
            hash,
            rejected: combined.rejected,
            available: combined.available,
            empty: combined.empty,
            defects: self
                .settings
                .cosmetic
                .then(|| {
                    defects
                        .iter()
                        .map(|g| Some(g.as_ref()?.iter().map(Vec::len).sum()))
                        .collect()
                })
                .flatten(),
            comparison,
            released: 0,
            elapsed_ms: start.elapsed().as_millis() as u64,
        };
        atomic_write(&path, &serde_json::to_vec(&report)?, false)?;
        progress(ProgressEvent::notice(
            Stage::Verify,
            0,
            3,
            UiMessage::new("stack.progress.checkingFits", "Relecture du FITS"),
        ))?;
        verify_pixels(&report.fits, &combined.image)?;
        progress(ProgressEvent::notice(
            Stage::Verify,
            1,
            3,
            UiMessage::new("stack.progress.checkingReport", "Réouverture du bilan"),
        ))?;
        let reopened = load_report(&path)?;
        if serde_json::to_vec(&reopened)? != serde_json::to_vec(&report)? || file_hash(&report.fits)? != report.hash {
            return Err(UiMessage::new(
                "error.stack.verify.outputFailed",
                "Contrôle de sortie impossible. Fichiers de travail conservés.",
            )
            .into());
        }
        progress(ProgressEvent::notice(
            Stage::Verify,
            2,
            3,
            UiMessage::new("stack.progress.checkingMasters", "Contrôle des masters"),
        ))?;
        for m in &report.preparation.masters {
            if file_hash(&m.frame.path)? != m.frame.hash {
                return Err(UiMessage::new(
                    "error.stack.verify.masterChanged",
                    "Master absent ou modifié. Temporaires conservés.",
                )
                .into());
            }
        }
        progress(ProgressEvent::notice(
            Stage::Verify,
            3,
            3,
            UiMessage::new("stack.progress.outputsChecked", "Fichiers contrôlés"),
        ))?;
        if self.economic {
            report.released = projections.release();
            report.elapsed_ms = start.elapsed().as_millis() as u64;
            atomic_write(&path, &serde_json::to_vec(&report)?, true)?;
        }
        Ok(report)
    }
}
pub fn load_report(path: &Path) -> Result<Report> {
    let mut report: Report = serde_json::from_slice(&read_document(path)?).map_err(|_| {
        UiMessage::new(
            "error.stack.report.invalid",
            "Ce fichier n’est pas un bilan d’empilement HelloPhotons.",
        )
    })?;
    report.validate_archive()?;
    let file = report
        .fits
        .file_name()
        .ok_or(UiMessage::new("error.stack.report.unnamedFits", "FITS sans nom"))?;
    report.fits = path.with_file_name(file);
    report.path = path.to_owned();
    Ok(report)
}

impl Report {
    /// Même contrôle pour un bilan autonome ou inclus dans un projet .hpstack.
    /// Les fichiers peuvent être hors ligne : aucune lecture du disque ici.
    pub fn validate_archive(&self) -> Result<()> {
        let report = self;
        let n = report.preparation.frames.len();
        if report.version != 1
            || n < 2
            || report.preparation.reference >= n
            || report.plan.frames().count() != n
            || report.comparison.witness >= n
            || report.comparison.watch >= n
            || report.comparison.stars.len() != 5
            || !valid_hash(&report.hash)
            || report.plan.groups.iter().any(|g| {
                g.lights
                    .iter()
                    .chain(&g.calibration.dark)
                    .chain(&g.calibration.flat)
                    .chain(&g.calibration.dark_flat)
                    .chain(&g.calibration.bias)
                    .any(|f| !f.valid_archive())
            })
            || report.preparation.frames.iter().any(|f| !valid_hash(&f.hash))
            || report.preparation.asides.iter().any(|f| !valid_hash(&f.hash))
            || report
                .preparation
                .masters
                .iter()
                .any(|m| !m.frame.valid_archive() || m.sources.iter().any(|h| !valid_hash(h)))
            || report
                .plan
                .frames()
                .zip(&report.preparation.frames)
                .any(|(f, a)| f.hash != a.hash)
        {
            return Err(UiMessage::new("error.stack.report.incompatible", "Bilan incompatible.").into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::gauss;
    #[test]
    fn bayer_matches_the_full_window_at_every_phase_and_border() {
        for (w, h) in [(1, 1), (2, 5), (21, 18), (22, 17)] {
            let mut im = Image::black(w, h, 1).unwrap();
            let mut g = gauss(17);
            for (i, p) in im.data_mut().iter_mut().enumerate() {
                *p = match i % 29 {
                    0 => f32::NAN,
                    4 => f32::INFINITY,
                    11 => -0.0,
                    _ => g(),
                };
            }
            for pattern in ["GBRG", "BGGR", "RGGB", "GRBG"] {
                let rgb = develop(im.clone(), pattern).unwrap();
                for (c, &color) in b"RGB".iter().enumerate() {
                    for (i, &v) in rgb.plane(c).iter().enumerate() {
                        let (x, y) = (i % w, i / w);
                        let expected = if pattern.as_bytes()[2 * (y % 2) + x % 2] == color {
                            im.data()[i]
                        } else {
                            bayer_neighbor(&im, pattern.as_bytes(), color, x, y)
                        };
                        assert_eq!(v.to_bits(), expected.to_bits(), "{pattern} {x} {y} {c}");
                    }
                }
            }
        }
    }

    #[test]
    fn shared_rgb_geometry_matches_each_independent_plane() {
        let mut im = Image::black(69, 53, 3).unwrap();
        let mut g = gauss(19);
        for (i, p) in im.data_mut().iter_mut().enumerate() {
            *p = if i % 17 == 0 { f32::NAN } else { g() };
        }
        let mut m = Aligned {
            hash: String::new(),
            metrics: Metrics::default(),
            registration: Registration::reference(25),
            weight: 1.,
        };
        m.registration.gain = 1.15;
        m.registration.transform = Transform {
            a: 0.99,
            b: 0.1,
            tx: 2.7,
            ty: -1.55,
        };
        let b = Bounds {
            x: -5,
            y: -3,
            width: 75,
            height: 59,
            channels: 3,
            scale: 1,
        };
        for mode in [Normalize::None, Normalize::Global, Normalize::Local] {
            let rgb = project(&im, &im, &m, b, mode).unwrap();
            for c in 0..3 {
                let mono = Image::from_planes(im.width(), im.height(), 1, im.plane(c).to_vec()).unwrap();
                let expected = project(&mono, &mono, &m, Bounds { channels: 1, ..b }, mode).unwrap();
                for (&x, &y) in rgb.plane(c).iter().zip(expected.data()) {
                    assert!(x.to_bits() == y.to_bits() || (x.is_nan() && y.is_nan()));
                }
            }
        }
    }

    #[test]
    fn rounding_is_not_rejected() {
        let scratch = |reject, level: f32, sigma: f32| {
            let mut g = gauss(7);
            let mut all = Scratch::default();
            let settings = Settings {
                reject,
                ..Settings::default()
            };
            let mut removed = 0;
            for _ in 0..500 {
                all.values = (0..30).map(|i| ((level + sigma * g()).round(), i)).collect();
                let height = Height { relief: 0., sky: 20. };
                let known = Known {
                    noise: &[0.3; 30],
                    steps: &[1.; 30],
                    step: 1.,
                    tolerances: &[SEEING; 30],
                };
                removed += all.combine(&[1.; 30], &settings, 0, known, height).1;
            }
            removed as f32 / 15000.
        };
        for reject in [Reject::Auto, Reject::Winsor, Reject::Sigma] {
            for (level, sigma) in [(20.2, 0.25), (20.35, 0.2), (20.5, 0.3)] {
                let part = scratch(reject, level, sigma);
                assert!(part < 0.002, "{reject:?} {level} {sigma} : {part}");
            }
        }
    }
}
