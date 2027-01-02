//! Projet autonome : manifeste JSON versionné et images XISF flottantes dans un seul fichier.
use crate::locks::{RecoverMutex, RecoverRwLock};
use hp_core::UiMessage;
use std::{
    borrow::Cow,
    cell::RefCell,
    collections::{HashMap, HashSet},
    fs::File,
    io::{BufReader, BufWriter, Read, Seek, Write},
    path::{Path, PathBuf},
    sync::Arc,
};

use hp_core::{Action, Context, Recipe, recipe::SdPreview};
use hp_preview::DisplayStretch;
use serde::{Deserialize, Serialize};
use tauri::State;

use super::{BeforeStretch, HistoryLine, Identity, NoiseCheckpoint, Project, ProjectView, Shown, SkyGeometry};
use crate::{AppState, star_layers::Layers};

#[path = "recovery.rs"]
pub mod recovery;

const SIGNATURE: &[u8; 8] = b"HPROJ\x01\0\0";
// Le bloc de métadonnées des grands historiques spectraux est compressé.
// Les blocs XISF et les aperçus ont la même disposition dans les deux versions.
const COMPRESSED_SIGNATURE: &[u8; 8] = b"HPROJ\x02\0\0";
const MAX_EXPANDED: u64 = 64 * 1024 * 1024;
const HISTORY_LIMIT: usize = 14;
const DEFAULT_CACHE_MIB: usize = 1024;
const MIB: usize = 1024 * 1024;
const MAX_MANIFEST: u64 = 16 * 1024 * 1024;
const MAX_FRAME: u64 = 1_200_000_000;
const MAX_PREVIEW: u64 = 4 * 1024 * 1024;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameView {
    width: usize,
    height: usize,
    stretched: bool,
    can_compare: bool,
    stretch_result_custom: Option<bool>,
}

pub struct Timeline {
    pub past: Vec<Project>,
    future: Vec<Project>,
    cache_mib: usize,
    revision: u64,
}

impl Default for Timeline {
    fn default() -> Self {
        Self {
            past: Vec::new(),
            future: Vec::new(),
            cache_mib: DEFAULT_CACHE_MIB,
            revision: 0,
        }
    }
}

impl Timeline {
    pub fn clear(&mut self) {
        self.past.clear();
        self.future.clear();
    }

    pub fn record(&mut self, project: &Project) {
        if self.past.last().is_some_and(|p| {
            p.recipe == project.recipe && Arc::ptr_eq(&p.current, &project.current) && p.wcs == project.wcs
        }) {
            return;
        }
        let mut snapshot = project.clone();
        snapshot.preview = None;
        snapshot.finish_preview = None;
        self.future.clear();
        if self.past.len() == HISTORY_LIMIT {
            self.past.remove(0);
        }
        self.past.push(snapshot);
        self.revision += 1;
        self.trim();
    }

    fn trim(&mut self) {
        while self.retained_bytes() > self.cache_mib * MIB {
            if self.past.len() > 1 {
                self.past.remove(0);
            } else if self.future.pop().is_none() {
                break;
            }
        }
    }

    fn retained_bytes(&self) -> usize {
        let Some(active) = self.past.last() else { return 0 };
        let mut seen: HashSet<_> = images(active).map(|shown| Arc::as_ptr(&shown.pyramid)).collect();
        self.past[..self.past.len() - 1]
            .iter()
            .chain(&self.future)
            .flat_map(images)
            .filter(|shown| seen.insert(Arc::as_ptr(&shown.pyramid)))
            .map(|shown| shown.pyramid.bytes())
            .sum()
    }

    /// Consultation sans déplacement du curseur. Une reprise des réglages remplace
    /// le résultat de l’étape, mais conserve sa véritable image de départ.
    pub fn snapshot(&self, step: u8) -> Option<Cow<'_, Project>> {
        let active = self.past.last()?;
        let entries = active.recipe.entries();
        let target = if step == 1 {
            entries.iter().position(|e| e.process == "load")?
        } else {
            entries.iter().rposition(|e| e.step == step)?
        };
        // Identification, export et étapes passées conservent les mêmes pixels.
        let limit = entries[target + 1..]
            .iter()
            .position(|e| e.step == 7 || e.action == Action::Applied && !matches!(e.step, 1 | 10))
            .map_or(entries.len(), |i| target + 1 + i);
        let snapshot = self.past.iter().rev().find(|p| {
            let prefix = p.recipe.entries();
            (target + 1..=limit).contains(&prefix.len()) && entries.starts_with(prefix)
        });
        if snapshot.is_none() && step == 6 {
            return active.replayed_noise_snapshot().map(Cow::Owned);
        }
        snapshot.map(Cow::Borrowed)
    }

    pub fn view(&self, project: &Project, registry: &hp_process::Registry) -> ProjectView {
        let mut view = project.view(registry);
        for step in &mut view.steps {
            if step.state != "todo" && !step.adjustable && step.step.number != 10 {
                step.frame = self.snapshot(step.step.number).map(|p| FrameView {
                    width: p.current.image().width(),
                    height: p.current.image().height(),
                    stretched: p.ctx.stretched,
                    can_compare: step.state == "done" && step.step.number != 1 && p.can_compare(),
                    stretch_result_custom: p.stretch_result_custom().filter(|_| step.step.number == 7),
                });
            }
        }
        let recipe = project.recipe.entries();
        view.restorable = self
            .past
            .iter()
            .rev()
            .skip(1)
            .filter(|snapshot| recipe.starts_with(snapshot.recipe.entries()))
            .map(|snapshot| snapshot.recipe.entries().len())
            .filter(|&len| len < recipe.len())
            .chain(project.replayed_noise_index())
            .collect();
        view.restorable.sort_unstable_by(|a, b| b.cmp(a));
        view.restorable.dedup();
        view.can_redo = !self.future.is_empty();
        view.can_undo = self.past.len() > 1;
        if let Some(last) = self.future.last() {
            let upcoming = last.recipe.entries();
            if upcoming.starts_with(recipe) {
                view.future_history = upcoming[recipe.len()..].iter().map(HistoryLine::from).collect();
            }
        }
        view.revision = self.revision;
        view
    }

    fn restore(&mut self, index: Option<usize>) -> Option<Project> {
        if let Some(index) = index {
            let active = self.past.last()?;
            let prefix = active.recipe.entries().get(..index)?;
            let intermediate = if self.past.iter().any(|p| p.recipe.entries() == prefix) {
                None
            } else if active.replayed_noise_index() == Some(index) {
                // Le rejeu est une seule action. Insérer son intermédiaire à la demande.
                Some(active.replayed_noise_snapshot()?)
            } else {
                return None;
            };
            // Un retour explicite suit la branche courante, y compris pour
            // Rétablir. Annuler seul continue de suivre la chronologie réelle.
            let active = self.past.pop()?;
            self.past
                .retain(|p| active.recipe.entries().starts_with(p.recipe.entries()));
            self.past.push(active);
            if let Some(snapshot) = intermediate {
                let at = self.past.iter().position(|p| p.recipe.entries().len() > index)?;
                self.past.insert(at, snapshot);
                if self.past.len() + self.future.len() > HISTORY_LIMIT {
                    if at > 0 {
                        self.past.remove(0);
                    } else if self.future.pop().is_none() {
                        self.past.pop();
                    }
                }
            }
            let at = self.past.iter().rposition(|p| p.recipe.entries().len() == index)?;
            self.restore_at(at)
        } else if let Some(project) = self.future.first().cloned() {
            self.future.remove(0);
            self.past.push(project.clone());
            self.revision += 1;
            self.trim();
            Some(project)
        } else {
            None
        }
    }

    fn restore_at(&mut self, at: usize) -> Option<Project> {
        let project = self.past.get(at)?.clone();
        let mut future = self.past.split_off(at + 1);
        future.append(&mut self.future);
        self.future = future;
        self.revision += 1;
        self.trim();
        Some(project)
    }

    fn undo(&mut self) -> Option<Project> {
        self.restore_at(self.past.len().checked_sub(2)?)
    }
}

fn images(project: &Project) -> impl Iterator<Item = &Arc<Shown>> {
    std::iter::once(&project.current)
        .chain(project.previous.iter())
        .chain(project.before_stretch.iter().map(|b| &b.image))
        .chain(project.noise_checkpoint.iter().flat_map(|n| [&n.before, &n.after]))
        .chain(
            project
                .star_layers
                .iter()
                .flat_map(|l| [&l.original, &l.object, &l.stars]),
        )
        .chain(project.green_original.iter())
}

#[derive(PartialEq, Eq, Hash, Serialize, Deserialize)]
struct FrameRef {
    index: usize,
    stretched: bool,
    linked: bool,
    #[serde(default)]
    display: Option<Vec<Vec<(u16, u8)>>>,
}

#[derive(Serialize, Deserialize)]
struct StateRecord {
    name: String,
    recipe: Recipe,
    #[serde(default)]
    preview_ids: Vec<Option<usize>>,
    identity: Option<Identity>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    filter_proposal: Option<hp_analyze::filter::FilterChoice>,
    stretched: bool,
    header: Vec<(String, String)>,
    wcs: Option<hp_analyze::wcs::Wcs>,
    crop_source_wcs: Option<hp_analyze::wcs::Wcs>,
    image: FrameRef,
    previous: Option<FrameRef>,
    offset: Option<(usize, usize)>,
    before_stretch: Option<(FrameRef, usize)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    before_geometry: Option<SkyGeometry>,
    noise: Option<(FrameRef, FrameRef, usize, Option<Identity>)>,
    stars: Option<[FrameRef; 3]>,
    #[serde(default)]
    stars_aligned: bool,
    green: Option<(FrameRef, u8)>,
    #[serde(default)]
    green_suggested: bool,
    #[serde(default)]
    analysis: Option<hp_analyze::Analysis>,
    #[serde(default)]
    color: Option<hp_process::color::ColorAnalysis>,
}

struct Frames(
    Vec<Arc<Shown>>,
    RefCell<HashMap<FrameRef, Arc<Shown>>>,
    RefCell<HashMap<(usize, usize), Arc<Shown>>>,
);

impl Frames {
    fn star_layers(&self, original: FrameRef, object: FrameRef) -> Result<Layers, UiMessage> {
        let key = (original.index, object.index);
        let original = self.shown(original)?;
        let object = self.shown(object)?;
        let cached = self.2.borrow().get(&key).cloned();
        let stars = if let Some(stars) = cached {
            stars
        } else {
            let stars = Layers::new(original.clone(), object.clone()).stars;
            self.2.borrow_mut().insert(key, stars.clone());
            stars
        };
        Ok(Layers {
            original,
            object,
            stars,
            aligned: true,
        })
    }

    fn reference(&mut self, image: &Arc<Shown>, stretched: bool, linked: bool) -> FrameRef {
        let index = self
            .0
            .iter()
            .position(|old| Arc::ptr_eq(&old.pyramid, &image.pyramid))
            .unwrap_or_else(|| {
                self.0.push(image.clone());
                self.0.len() - 1
            });
        FrameRef {
            index,
            stretched,
            linked,
            display: Some(image.stretch.transitions()),
        }
    }

    fn shown(&self, frame: FrameRef) -> Result<Arc<Shown>, UiMessage> {
        if let Some(shown) = self.1.borrow().get(&frame) {
            return Ok(shown.clone());
        }
        let old = self.0.get(frame.index).ok_or(UiMessage::new(
            "error.project.invalidImageReference",
            "Référence d’image invalide dans le projet.",
        ))?;
        let stretch = if let Some(curves) = &frame.display {
            let display = DisplayStretch::from_transitions(curves).ok_or(UiMessage::new(
                "error.project.invalidDisplayCurve",
                "Courbe d’affichage invalide dans le projet.",
            ))?;
            // Les projets du 21/12 ont aussi enregistré les trois courbes d’avant
            // sur les images linéaires déjà étalonnées. Corriger uniquement leur vue.
            if frame.linked && !frame.stretched && curves.len() == 3 {
                display.linked_to_green()
            } else {
                display
            }
        } else if frame.stretched {
            DisplayStretch::identity(old.image().channels())
        } else if frame.linked {
            old.linked_stretch().clone()
        } else {
            old.stretch.clone()
        };
        let shown = Arc::new(Shown::with_pyramid(old.pyramid.clone(), stretch));
        self.1.borrow_mut().insert(frame, shown.clone());
        Ok(shown)
    }
}

fn stored(project: &Project, frames: &mut Frames) -> StateRecord {
    let stretched = project.ctx.stretched;
    let linked = project.recipe.last_action(4) == Some(hp_core::Action::Applied);
    StateRecord {
        name: project.name.clone(),
        recipe: project.recipe.clone(),
        preview_ids: Vec::new(),
        identity: project.identity.clone(),
        filter_proposal: project.filter_proposal.clone(),
        stretched,
        header: project.header.clone(),
        wcs: project.wcs,
        crop_source_wcs: project.crop_source_wcs,
        image: frames.reference(&project.current, stretched, linked),
        previous: project
            .previous
            .as_ref()
            .map(|p| frames.reference(p, stretched, linked && !project.can_adjust_last(4))),
        offset: project.previous_offset,
        before_stretch: project
            .before_stretch
            .as_ref()
            .map(|b| (frames.reference(&b.image, false, linked), b.recipe_len)),
        before_geometry: project.before_stretch.as_ref().map(|b| b.geometry),
        noise: project.noise_checkpoint.as_ref().map(|n| {
            (
                frames.reference(&n.before, false, linked),
                frames.reference(&n.after, false, linked),
                n.index,
                n.identity.clone(),
            )
        }),
        stars: project.star_layers.as_ref().map(|l| {
            [
                frames.reference(&l.original, true, false),
                frames.reference(&l.object, true, false),
                frames.reference(&l.stars, true, false),
            ]
        }),
        stars_aligned: project.star_layers.as_ref().is_some_and(|l| l.aligned),
        green: project
            .green_original
            .as_ref()
            .map(|g| (frames.reference(g, true, false), project.green_intensity)),
        green_suggested: project.green_suggested,
        analysis: project.analysis.clone(),
        color: project.color.clone(),
    }
}

fn context(identity: Option<&Identity>, stretched: bool) -> Context {
    Context {
        object: identity.map_or_default(|identity| identity.object_kind),
        narrowband: identity.is_some_and(|identity| identity.image_type == hp_analyze::ImageType::BiBand),
        stretched,
    }
}

fn restored(meta: StateRecord, frames: &Frames) -> Result<Project, UiMessage> {
    let image = frames.shown(meta.image)?;
    if meta
        .before_stretch
        .as_ref()
        .is_some_and(|(_, len)| *len > meta.recipe.entries().len())
        || meta
            .noise
            .as_ref()
            .is_some_and(|(_, _, index, _)| *index >= meta.recipe.entries().len())
    {
        return Err(UiMessage::new(
            "error.project.invalidProcessingHistory",
            "Historique des traitements invalide dans le projet.",
        ));
    }
    let mut p = Project::open_shown(meta.name, image);
    p.ctx = context(meta.identity.as_ref(), meta.stretched);
    if meta
        .identity
        .as_ref()
        .and_then(|i| i.filter_choice.as_ref())
        .into_iter()
        .chain(meta.filter_proposal.as_ref())
        .any(|c| !c.valid_snapshot())
    {
        return Err(UiMessage::new(
            "error.project.invalidProcessingHistory",
            "Historique des traitements invalide dans le projet.",
        ));
    }
    p.identity = meta.identity;
    p.filter_proposal = meta.filter_proposal;
    p.recipe = meta.recipe;
    p.previous = meta
        .previous
        .map(|mut frame| {
            // Les anciens projets marquaient aussi l’avant de l’étape 4 comme étalonné.
            if p.last_image_step() == Some(4) && frame.display.is_some() {
                frame.linked = false;
            }
            frames.shown(frame)
        })
        .transpose()?;
    p.previous_offset = meta.offset;
    p.header = meta.header;
    p.analysis = meta
        .analysis
        .or_else(|| Some(hp_analyze::analyze(p.current.image(), &p.header, &[])));
    if let Some(wcs) = meta.wcs {
        p.set_wcs(wcs);
    }
    p.crop_source_wcs = meta.crop_source_wcs;
    p.color = meta.color;
    p.green_suggested = meta.green_suggested;
    p.before_stretch = meta
        .before_stretch
        .map(|(frame, recipe_len)| {
            Ok::<_, UiMessage>(BeforeStretch {
                image: frames.shown(frame)?,
                recipe_len,
                geometry: meta.before_geometry.unwrap_or_else(|| legacy_geometry(&p, recipe_len)),
            })
        })
        .transpose()?;
    p.noise_checkpoint = meta
        .noise
        .map(|(before, after, index, identity)| {
            Ok::<_, UiMessage>(NoiseCheckpoint {
                before: frames.shown(before)?,
                after: frames.shown(after)?,
                index,
                context: context(identity.as_ref(), false),
                identity,
            })
        })
        .transpose()?;
    p.star_layers = meta
        .stars
        .map(|[original, object, _stars]| {
            let mut layers = frames.star_layers(original, object)?;
            if meta.stars_aligned {
                layers.validate_for(p.current.image())?;
            } else {
                // Ne pas bloquer l'accès à l'historique si le vieux projet
                // ne contient plus le cadre. Interdire toute recomposition.
                match align_legacy_layers(layers.clone(), &p.recipe) {
                    Ok(fixed) if fixed.validate_for(p.current.image()).is_ok() => layers = fixed,
                    _ => layers.aligned = false,
                }
            }
            Ok::<_, UiMessage>(layers)
        })
        .transpose()?;
    if let Some((frame, intensity)) = meta.green {
        p.green_original = Some(frames.shown(frame)?);
        p.green_intensity = intensity;
    }
    if !p.ctx.stretched && p.recipe.last_action(7) == Some(Action::Skipped) && p.last_image_step() == Some(7) {
        p.accept_existing_stretch();
    }
    Ok(p)
}

/// Deux ajustements successifs du cadre repartent de la même image.
fn legacy_crops(entries: &[hp_core::Entry]) -> Vec<&hp_core::Entry> {
    let mut changes = entries
        .iter()
        .filter(|e| e.action == Action::Applied && !matches!(e.step, 1 | 10))
        .peekable();
    let mut crops = Vec::new();
    while let Some(entry) = changes.next() {
        if entry.step == 2 && changes.peek().is_none_or(|next| next.step != 2) {
            crops.push(entry);
        }
    }
    crops
}

/// Les anciens fichiers conservaient le repère avant le dernier recadrage.
/// Remonter les éventuels recadrages antérieurs, en sens inverse.
fn legacy_geometry(p: &Project, recipe_len: usize) -> SkyGeometry {
    let mut crops = legacy_crops(&p.recipe.entries()[recipe_len..]);
    if crops.pop().is_none() {
        return SkyGeometry {
            wcs: p.wcs,
            crop_source_wcs: p.crop_source_wcs,
        };
    }
    let wcs = p.crop_source_wcs.and_then(|sky| {
        crops.into_iter().rev().try_fold(sky, |wcs, entry| {
            let crop = hp_process::crop::CropParams::from_params(&entry.params).ok()?;
            let f = crop.frame;
            let (w, h) = (f.width as f64 - 1., f.height as f64 - 1.);
            let pixel = |x: f64, y: f64| {
                let (u, v) = (x - f.x as f64, y - f.y as f64);
                let (x, y, right) = match crop.rotate {
                    90 => (h - v, u, h),
                    180 => (w - u, h - v, w),
                    270 => (v, w - u, h),
                    _ => (u, v, w),
                };
                [if crop.mirror { right - x } else { x }, y]
            };
            Some(wcs.remap(pixel(0., 0.), pixel(1., 0.), pixel(0., 1.)))
        })
    });
    SkyGeometry {
        wcs,
        crop_source_wcs: None,
    }
}

/// Les anciens projets pouvaient recadrer le fond seul. Répercuter la
/// géométrie sur les deux composants, même pour un miroir ou une rotation
/// à dimensions égales.
fn align_legacy_layers(mut layers: Layers, recipe: &Recipe) -> Result<Layers, UiMessage> {
    use hp_core::{Job, Process};
    let entries = recipe.entries();
    let Some(index) = entries.iter().rposition(|e| e.step == 8 && e.action == Action::Applied) else {
        return Ok(layers);
    };
    for entry in legacy_crops(&entries[index + 1..]) {
        layers.validate_for(layers.original.image())?;
        let crop = hp_process::crop::Crop::default();
        let transform = |shown: &Shown| {
            let image = crop
                .run(shown.image(), &entry.params, &Job::new())
                .map_err(UiMessage::from)?;
            Ok::<_, UiMessage>(Arc::new(Shown::new(image, true)))
        };
        layers = Layers::new(transform(&layers.original)?, transform(&layers.object)?);
    }
    Ok(layers)
}

#[derive(Serialize, Deserialize)]
struct Manifest {
    #[serde(default)]
    preview_count: usize,
    states: Vec<StateRecord>,
    cursor: usize,
    count: usize,
    step: u8,
    #[serde(default)]
    workspace: Option<Workspace>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Workspace {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    recovery_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    versions: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    drafts: Option<serde_json::Value>,
    #[serde(default)]
    stack_origin: Option<StackOrigin>,
    fitted: bool,
    center: [f64; 2],
    scale: f64,
    split: Option<f64>,
    raw: bool,
    stars_amount: u8,
    stars_size: u8,
    #[serde(default)]
    pub(crate) stars_v2: Option<crate::star_layers::StarFinish>,
    #[serde(default)]
    export: Option<ExportWorkspace>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StackOrigin {
    path: String,
    hash: String,
    project: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    flat_coverage: Option<FlatCoverage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    filter_choice: Option<hp_analyze::filter::FilterChoice>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    filter_sources: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum FlatCoverage {
    None,
    Mixed,
    All,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExportWorkspace {
    formats: Vec<hp_io::ExportFormat>,
    jpeg_quality: u8,
    recipe: bool,
    annotation: crate::annotation::Options,
    append_date: bool,
    append_equipment: bool,
}

pub(crate) fn save(
    path: &Path,
    past: &[Project],
    future: &[Project],
    step: u8,
    workspace: Option<Workspace>,
) -> Result<(), UiMessage> {
    save_with(path, past, future, step, workspace, encode_frame)
}

fn block_fits(size: u64, limit: u64) -> bool {
    (1..=limit).contains(&size)
}

// Le lecteur limite le XISF complet, en-tête compris. Contrôler les octets
// réellement encodés avant de recopier un très gros bloc dans le tampon.
struct FrameBuffer {
    bytes: Vec<u8>,
    limit: u64,
}

impl Write for FrameBuffer {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let size = self.bytes.len() as u64 + buf.len() as u64;
        if !buf.is_empty() && !block_fits(size, self.limit) {
            return Err(std::io::ErrorKind::FileTooLarge.into());
        }
        self.bytes.write(buf)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn encode_frame(shown: &Shown) -> Result<Vec<u8>, UiMessage> {
    encode_frame_with_limit(shown, MAX_FRAME)
}

fn encode_frame_with_limit(shown: &Shown, limit: u64) -> Result<Vec<u8>, UiMessage> {
    let mut chunk = FrameBuffer {
        bytes: Vec::new(),
        limit,
    };
    hp_io::write_xisf(
        &mut chunk,
        shown.image(),
        &[],
        hp_io::XisfOptions {
            compression: Some(hp_io::Codec::Lz4),
            shuffle: true,
        },
    )
    .map_err(|error| {
        if error.kind() == std::io::ErrorKind::FileTooLarge {
            let mb = limit / 1_000_000;
            UiMessage::new(
                "error.project.frameTooLarge",
                format!(
                    "Enregistrement impossible. Une image du projet dépasse la limite de {mb} Mo après compression."
                ),
            )
            .arg("limit", mb)
        } else {
            err(error)
        }
    })?;
    Ok(chunk.bytes)
}

fn save_with(
    path: &Path,
    past: &[Project],
    future: &[Project],
    step: u8,
    workspace: Option<Workspace>,
    mut frame: impl FnMut(&Shown) -> Result<Vec<u8>, UiMessage>,
) -> Result<(), UiMessage> {
    let mut frames = Frames(Vec::new(), RefCell::default(), RefCell::default());
    // Une même action peut appartenir à tous les états de l'historique.
    // Les JPEG sont stockés une seule fois après les blocs XISF, hors du
    // manifeste limité à 16 Mio. Les anciens lecteurs ignorent cette annexe.
    let mut previews = Vec::new();
    let mut ids = HashMap::new();
    let mut states = Vec::new();
    for project in past.iter().chain(future) {
        let mut state = stored(project, &mut frames);
        for slot in state.recipe.previews_mut() {
            state.preview_ids.push(slot.take().map(|preview| {
                *ids.entry(Arc::as_ptr(&preview)).or_insert_with(|| {
                    previews.push(preview);
                    previews.len() - 1
                })
            }));
        }
        states.push(state);
    }
    let manifest = Manifest {
        preview_count: previews.len(),
        states,
        cursor: past.len(),
        count: frames.0.len(),
        step,
        workspace,
    };
    let mut meta = serde_json::to_vec(&manifest).map_err(err)?;
    let mut signature = SIGNATURE;
    // Un CSV peut apparaître dans la proposition, l’identité et la recette
    // de chacun des 14 états. Garder le format historique dès qu’il suffit.
    if meta.len() as u64 > MAX_MANIFEST
        && meta.len() as u64 <= MAX_EXPANDED
        && manifest.states.iter().any(|state| {
            state
                .filter_proposal
                .as_ref()
                .into_iter()
                .chain(state.identity.as_ref().and_then(|i| i.filter_choice.as_ref()))
                .any(|c| {
                    c.snapshot
                        .as_ref()
                        .and_then(|s| s.definition.as_ref())
                        .is_some_and(|d| d.record.spectrum.is_some())
                })
        })
    {
        let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        encoder.write_all(&meta).map_err(err)?;
        meta = encoder.finish().map_err(err)?;
        signature = COMPRESSED_SIGNATURE;
    }
    drop(manifest);
    if meta.len() as u64 > MAX_MANIFEST {
        return Err(UiMessage::new(
            "error.project.historyTooLarge",
            "Historique trop volumineux pour ce projet.",
        ));
    }
    let dir = path.parent().ok_or(UiMessage::new(
        "error.project.directoryMissing",
        "Dossier du projet introuvable.",
    ))?;
    let mut temporary = tempfile::NamedTempFile::new_in(dir).map_err(err)?;
    {
        let mut out = BufWriter::new(temporary.as_file_mut());
        out.write_all(signature).map_err(err)?;
        out.write_all(&(meta.len() as u64).to_le_bytes()).map_err(err)?;
        out.write_all(&meta).map_err(err)?;
        for shown in frames.0 {
            let chunk = frame(&shown)?;
            out.write_all(&(chunk.len() as u64).to_le_bytes()).map_err(err)?;
            out.write_all(&chunk).map_err(err)?;
        }
        for preview in previews {
            let bytes = serde_json::to_vec(&preview).map_err(err)?;
            if !block_fits(bytes.len() as u64, MAX_PREVIEW) {
                return Err(UiMessage::new(
                    "error.project.previewTooLarge",
                    "Enregistrement impossible. Un aperçu est trop volumineux pour le projet.",
                ));
            }
            out.write_all(&(bytes.len() as u64).to_le_bytes()).map_err(err)?;
            out.write_all(&bytes).map_err(err)?;
        }
        out.flush().map_err(err)?;
    }
    temporary.as_file().sync_all().map_err(err)?;
    temporary.persist(path).map_err(err)?;
    Ok(())
}

fn read_size(reader: &mut impl Read, max: u64) -> Result<usize, UiMessage> {
    let mut buf = [0; 8];
    reader.read_exact(&mut buf).map_err(err)?;
    let size = u64::from_le_bytes(buf);
    if !block_fits(size, max) {
        return Err(UiMessage::new(
            "error.project.invalidBlockSize",
            "Taille de bloc invalide dans le projet.",
        ));
    }
    usize::try_from(size).map_err(UiMessage::unknown)
}

pub(crate) fn read_manifest(input: &mut impl Read, total: u64) -> Result<Vec<u8>, UiMessage> {
    let mut signature = [0; 8];
    input.read_exact(&mut signature).map_err(err)?;
    if &signature != SIGNATURE && &signature != COMPRESSED_SIGNATURE {
        return Err(UiMessage::new(
            "error.project.incompatibleFormat",
            "Format ou version de projet incompatible.",
        ));
    }
    let json_size = read_size(input, MAX_MANIFEST.min(total.saturating_sub(16)))?;
    let mut meta = vec![0; json_size];
    input.read_exact(&mut meta).map_err(err)?;
    if &signature == COMPRESSED_SIGNATURE {
        let mut expanded = Vec::new();
        flate2::read::ZlibDecoder::new(meta.as_slice())
            .take(MAX_EXPANDED + 1)
            .read_to_end(&mut expanded)
            .map_err(err)?;
        if expanded.len() as u64 > MAX_EXPANDED {
            return Err(UiMessage::new(
                "error.project.historyTooLarge",
                "Historique trop volumineux pour ce projet.",
            ));
        }
        return Ok(expanded);
    }
    Ok(meta)
}

pub(crate) fn load(path: &Path) -> Result<(Timeline, u8, Option<Workspace>), UiMessage> {
    load_with(path, MAX_FRAME, decode_frame)
}

fn decode_frame(bytes: &[u8]) -> Result<Shown, UiMessage> {
    let image = hp_io::read_project_frame(bytes).map_err(err)?.image;
    Ok(Shown::new(image, false))
}

fn load_with(
    path: &Path,
    frame_limit: u64,
    mut frame: impl FnMut(&[u8]) -> Result<Shown, UiMessage>,
) -> Result<(Timeline, u8, Option<Workspace>), UiMessage> {
    let file = File::open(path).map_err(err)?;
    let total = file.metadata().map_err(err)?.len();
    let mut input = BufReader::new(file);
    let meta = read_manifest(&mut input, total)?;
    let mut manifest: Manifest = serde_json::from_slice(&meta).map_err(err)?;
    // Avant de décoder les images et avant toute transmission à la fenêtre,
    // contrôler tous les états, y compris les annulations et rétablissements.
    for state in &manifest.states {
        for entry in state.recipe.entries() {
            super::recipe_validation::validate(entry, state.image.display.as_ref().map_or(3, Vec::len))?;
        }
    }
    if manifest.cursor == 0
        || manifest.cursor > manifest.states.len()
        || manifest.states.len() > HISTORY_LIMIT
        || manifest.count == 0
        || manifest.count > HISTORY_LIMIT * 12
        || manifest.preview_count > manifest.states.iter().map(|s| s.recipe.entries().len()).sum::<usize>()
    {
        return Err(UiMessage::new(
            "error.project.invalidHistory",
            "Historique invalide dans le projet.",
        ));
    }
    let mut frames = Frames(
        Vec::with_capacity(manifest.count),
        RefCell::default(),
        RefCell::default(),
    );
    for _ in 0..manifest.count {
        let remaining = total.saturating_sub(input.stream_position().map_err(err)? + 8);
        let size = read_size(&mut input, remaining.min(frame_limit))?;
        let mut chunk = vec![0; size];
        input.read_exact(&mut chunk).map_err(err)?;
        frames.0.push(Arc::new(frame(&chunk)?));
    }
    let mut previews = Vec::<Arc<SdPreview>>::new();
    for _ in 0..manifest.preview_count {
        let remaining = total.saturating_sub(input.stream_position().map_err(err)? + 8);
        let mut bytes = vec![0; read_size(&mut input, remaining.min(MAX_PREVIEW))?];
        input.read_exact(&mut bytes).map_err(err)?;
        previews.push(serde_json::from_slice(&bytes).map_err(err)?);
    }
    for state in &mut manifest.states {
        if state.preview_ids.is_empty() {
            continue;
        }
        if state.preview_ids.len() != state.recipe.entries().len() {
            return Err(UiMessage::new(
                "error.project.incompletePreviewHistory",
                "Historique des aperçus SD incomplet.",
            ));
        }
        for (slot, id) in state.recipe.previews_mut().zip(&state.preview_ids) {
            if let Some(i) = id {
                *slot = Some(
                    previews
                        .get(*i)
                        .ok_or(UiMessage::new("error.project.previewMissing", "Aperçu SD introuvable."))?
                        .clone(),
                );
            }
        }
    }
    let mut past = manifest
        .states
        .into_iter()
        .map(|state| restored(state, &frames))
        .collect::<Result<Vec<_>, _>>()?;
    let future = past.split_off(manifest.cursor);
    Ok((
        Timeline {
            past,
            future,
            ..Timeline::default()
        },
        manifest.step,
        manifest.workspace,
    ))
}

fn err(error: impl std::fmt::Display) -> UiMessage {
    UiMessage::new("error.project.file", format!("Projet HelloPhotons · {error}")).detail(error)
}

#[tauri::command(rename = "save_project")]
pub async fn save_project_ipc(
    path: PathBuf,
    step: u8,
    workspace: Option<Workspace>,
    state: State<'_, AppState>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<(), tauri::ipc::InvokeError> {
    native_messages.reply(save_project(path, step, workspace, state).await)
}

async fn save_project(
    path: PathBuf,
    step: u8,
    workspace: Option<Workspace>,
    state: State<'_, AppState>,
) -> Result<(), UiMessage> {
    let (past, future) = snapshot(&state)?;
    tauri::async_runtime::spawn_blocking(move || save(&path, &past, &future, step, workspace))
        .await
        .map_err(err)?
}

fn snapshot(state: &AppState) -> Result<(Vec<Project>, Vec<Project>), UiMessage> {
    let guard = state.project.read_safe();
    let project = guard
        .as_ref()
        .ok_or(UiMessage::new("error.project.none", "Aucune image ouverte."))?;
    let mut history = state.timeline.acquire();
    history.record(project);
    Ok((history.past.clone(), history.future.clone()))
}

#[tauri::command(rename = "open_project")]
pub async fn open_project_ipc(
    path: PathBuf,
    state: State<'_, AppState>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<(ProjectView, u8, Option<Workspace>), tauri::ipc::InvokeError> {
    native_messages.reply(open_project(path, state).await)
}

async fn open_project(
    path: PathBuf,
    state: State<'_, AppState>,
) -> Result<(ProjectView, u8, Option<Workspace>), UiMessage> {
    let (timeline, step, workspace) = tauri::async_runtime::spawn_blocking(move || load(&path))
        .await
        .map_err(err)??;
    Ok((install(timeline, &state)?, step, workspace))
}

fn install(mut timeline: Timeline, state: &AppState) -> Result<ProjectView, UiMessage> {
    let mut active = timeline
        .past
        .last()
        .cloned()
        .ok_or(UiMessage::new("error.project.empty", "Projet vide."))?;
    configure(&mut active, state);
    let mut project = state.project.write_safe();
    let mut history = state.timeline.acquire();
    timeline.cache_mib = history.cache_mib;
    timeline.revision = history.revision + 1;
    timeline.trim();
    let view = timeline.view(&active, &state.registry);
    *project = Some(active);
    *history = timeline;
    *state.generation.acquire() += 1;
    Ok(view)
}

pub(crate) fn configure(project: &mut Project, state: &AppState) {
    let external = state.external_status.read_safe();
    project.optics_cli = external.cli(crate::rc_astro::Tool::Correct);
    project.star_engine_available = external.stars.available || state.starnet.read_safe().is_some();
}

#[tauri::command(rename = "restore_history")]
pub fn restore_history_ipc(
    index: Option<usize>,
    previous: Option<bool>,
    state: State<'_, AppState>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<ProjectView, tauri::ipc::InvokeError> {
    native_messages.reply(restore_history(index, previous, state))
}

fn restore_history(
    index: Option<usize>,
    previous: Option<bool>,
    state: State<'_, AppState>,
) -> Result<ProjectView, UiMessage> {
    let mut target = state.project.write_safe();
    let mut history = state.timeline.acquire();
    let restored = if previous == Some(true) {
        history.undo()
    } else {
        history.restore(index)
    };
    let mut project = restored.ok_or(UiMessage::new(
        "error.history.snapshotUnavailable",
        "Aucun instantané disponible pour cette action.",
    ))?;
    configure(&mut project, &state);
    let view = history.view(&project, &state.registry);
    *target = Some(project);
    *state.generation.acquire() += 1;
    Ok(view)
}

#[tauri::command]
pub fn history_cache(limit_mib: usize, state: State<'_, AppState>) -> Option<ProjectView> {
    let project = state.project.read_safe();
    let mut history = state.timeline.acquire();
    history.cache_mib = limit_mib.clamp(128, 4096);
    history.trim();
    project.as_ref().map(|p| history.view(p, &state.registry))
}

/// Les copies de variantes sont écrites avant la confirmation de cette reprise.
#[tauri::command(rename = "resume_history_step")]
pub fn resume_history_step_ipc(
    index: usize,
    revision: u64,
    state: State<'_, AppState>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<ProjectView, tauri::ipc::InvokeError> {
    native_messages.reply((|| {
        let mut target = state.project.write_safe();
        let mut history = state.timeline.acquire();
        if history.revision != revision {
            return Err(UiMessage::new(
                "error.history.snapshotUnavailable",
                "Aucun instantané disponible pour cette action.",
            ));
        }
        let mut project = history.restore(Some(index)).ok_or_else(|| {
            UiMessage::new(
                "error.history.snapshotUnavailable",
                "Aucun instantané disponible pour cette action.",
            )
        })?;
        history.future.clear();
        configure(&mut project, &state);
        let view = history.view(&project, &state.registry);
        *target = Some(project);
        *state.generation.acquire() += 1;
        Ok(view)
    })())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saving_and_reopening_still_work_after_a_panic_under_both_locks() {
        let state = AppState::default();
        let image = hp_core::Image::from_planes(2, 1, 1, vec![0.1, 1.02]).unwrap();
        let project = Project::open("test.fits".into(), image.clone());
        *state.project.write_safe() = Some(project);
        let failure = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _project = state.project.write_safe();
            let _history = state.timeline.acquire();
            panic!("test de récupération des verrous");
        }));
        assert!(failure.is_err() && state.project.is_poisoned() && state.timeline.is_poisoned());

        let (past, future) = snapshot(&state).unwrap();
        assert!(!state.project.is_poisoned() && !state.timeline.is_poisoned());
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.hellophotons");
        save(&path, &past, &future, 1, None).unwrap();
        let (timeline, _, _) = load(&path).unwrap();
        assert_eq!(timeline.past.last().unwrap().current.image(), &image);
        assert!(snapshot(&state).is_ok());
    }

    #[test]
    fn calibrated_sky_stays_neutral_without_changing_the_previous_view() {
        let frame = |levels: [f32; 3]| {
            let data = levels
                .into_iter()
                .flat_map(|v| (0..64 * 64).map(move |i| v + (i % 7 - 3) as f32 * 0.0001))
                .collect();
            hp_core::Image::from_planes(64, 64, 3, data).unwrap()
        };
        let sky = 0.01127;
        let mut p = Project::open("iris.fits".into(), frame([0.01123, sky, 0.01328]));
        let source = p.current.clone();
        let neutral = frame([sky; 3]);
        let rgb = |curve: &DisplayStretch| [0, 1, 2].map(|c| curve.apply(c, sky));
        let target = source.stretch.apply(1, sky);
        assert!(target > 0 && source.stretch.apply(2, sky) == 0);
        assert_eq!(rgb(source.color_display(true, false)), [target; 3]);
        p.apply(
            4,
            "color.gaia",
            "Gaia",
            serde_json::json!({}),
            Shown::new(neutral.clone(), false),
            0,
        );
        assert_eq!(rgb(&p.current.stretch), [target; 3]);
        let mut frames = Frames(vec![], RefCell::default(), RefCell::default());
        let mut record = stored(&p, &mut frames);
        // Ancien manifeste : mêmes trois courbes et même drapeau des deux côtés.
        record.image.display = Some(source.stretch.transitions());
        record.previous.as_mut().unwrap().linked = true;
        let mut reopened = restored(record, &frames).unwrap();
        assert_eq!(reopened.current.image(), &neutral);
        assert_eq!(rgb(&reopened.current.stretch), [target; 3]);
        assert_eq!(reopened.source(4).stretch.transitions(), source.stretch.transitions());
        reopened.apply(
            5,
            "sharp",
            "Netteté",
            serde_json::json!({}),
            Shown::new(neutral, false),
            0,
        );
        assert_eq!(rgb(&reopened.current.stretch), [target; 3]);
    }

    #[test]
    fn history_cache_counts_only_pyramids_not_used_by_the_active_project() {
        let image = hp_core::Image::black(90, 60, 1).unwrap();
        let mut project = Project::open("test.fits".into(), image.clone());
        let mut history = Timeline {
            cache_mib: 0,
            ..Timeline::default()
        };
        history.record(&project);
        project.skip(2).unwrap();
        history.record(&project);
        assert_eq!(history.past.len(), 2);
        assert_eq!(history.retained_bytes(), 0);
        project.current = Arc::new(Shown::new(image, true));
        history.record(&project);
        assert_eq!(history.past.len(), 1);
        assert!(Arc::ptr_eq(&history.past[0].current, &project.current));
    }

    #[test]
    fn reopening_keeps_the_stretch_proposed_after_the_noise() {
        let registry = hp_process::Registry::new();
        let params = serde_json::json!({"intensity": 60, "protection": 70});
        let mut p = Project::open("test.fits".into(), genfits::generate(160, 128));
        let process = registry.for_step(6).unwrap();
        let result = process.run(p.current.image(), &params, &hp_core::Job::new()).unwrap();
        p.apply(6, process.id(), "Bruit", params, Shown::new(result, false), 0);
        let proposed = p.default_params(7, None, &registry).unwrap();
        let mut history = Timeline::default();
        history.record(&p);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("bruit.hellophotons");
        save(&path, &history.past, &[], 9, None).unwrap();
        let (history, _, _) = load(&path).unwrap();
        let reopened = history.past.last().unwrap();
        assert_eq!(reopened.current.image(), p.current.image());
        assert_eq!(reopened.recipe, p.recipe);
        assert_eq!(reopened.default_params(7, None, &registry).unwrap(), proposed);
        let basis = reopened.stretch_basis(reopened.source(7));
        assert!(basis.uses_witness(), "l'image d'avant le bruit est retrouvée");
    }

    #[test]
    fn replay_restores_the_revised_noise_not_a_matching_length() {
        let image = |value| hp_core::Image::from_planes(2, 1, 1, vec![value, 0.9]).unwrap();
        let mut p = Project::open("test.fits".into(), image(0.1));
        let mut history = Timeline::default();
        history.record(&p);
        for (intensity, value) in [(70, 0.2), (25, 0.3)] {
            let first = intensity == 70;
            if !first {
                p.rewind_noise_for_replay().unwrap();
            }
            p.apply(
                6,
                "noise.integre",
                "Bruit",
                serde_json::json!({"intensity":intensity}),
                Shown::new(image(value), false),
                0,
            );
            if first {
                history.record(&p);
            }
            p.skip(7).unwrap();
            if first {
                history.record(&p);
            }
            p.skip(8).unwrap();
            history.record(&p);
        }
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("branche.hellophotons");
        save(&path, &history.past, &[], 9, None).unwrap();
        let (mut history, _, _) = load(&path).unwrap();
        let active = history.past.last().unwrap();
        let view = history.view(active, &hp_process::Registry::new());
        assert_eq!(view.restorable, [2, 1]);
        assert_eq!(history.snapshot(6).unwrap().current.image(), &image(0.3));
        assert!(history.restore(Some(3)).is_none());
        let revised = history.restore(Some(2)).unwrap();
        assert_eq!(revised.current.image(), &image(0.3));
        assert_eq!(revised.source(6).image(), &image(0.1));
        assert_eq!(revised.recipe.entries()[1].params["intensity"], 25);
        assert!(revised.can_adjust(6) && !revised.ctx.stretched);
        assert_eq!(history.undo().unwrap().current.image(), &image(0.1));
        assert_eq!(history.restore(None).unwrap().recipe, revised.recipe);
        assert_eq!(history.restore(None).unwrap().recipe, p.recipe);
    }

    #[test]
    fn legacy_late_crop_realigns_stars_and_restart_restores_sky() {
        use hp_analyze::wcs::Wcs;
        use hp_core::{Image, Params};
        let image = Image::from_planes(3, 2, 1, vec![0.2, 0.3, 0.4, 0.5, 0.6, 0.7]).unwrap();
        let mut p = Project::open("sky.fits".into(), image.clone());
        let sky = Wcs {
            reference: [1., 1.],
            sky: [35., 45.],
            cd: [[-0.001, 0.], [0., 0.001]],
        };
        p.set_wcs(sky);
        p.apply(
            7,
            "stretch.ghs",
            "Étirement",
            Params::Null,
            Shown::new(image.clone(), true),
            0,
        );
        let original = p.current.clone();
        let object = Image::black(3, 2, 1).unwrap();
        p.apply(
            8,
            "stars.starnet",
            "Étoiles",
            Params::Null,
            Shown::new(object.clone(), true),
            0,
        );
        let old_layers = Layers::new(original, p.current.clone());
        let frame = hp_analyze::Frame {
            x: 1,
            y: 0,
            width: 2,
            height: 2,
        };
        let cut = |img: &Image| hp_process::crop::transform(img, frame, 90, true);
        let crop = serde_json::json!({
            "frame":frame, "auto":frame, "rotate":90, "ratio":"free", "mirror":true
        });
        p.apply(2, "crop", "Recadrage", crop, Shown::new(cut(&object), true), 0);
        p.apply(9, "boost.objet", "Finition", Params::Null, p.current.as_is(), 0);
        let frame = hp_analyze::Frame::full(p.current.image());
        let turn = |img: &Image| hp_process::crop::transform(img, frame, 180, false);
        let crop = serde_json::json!({
            "frame":frame, "auto":frame, "rotate":180, "ratio":"free", "mirror":false
        });
        p.apply(2, "crop", "Rotation", crop, Shown::new(turn(&cut(&object)), true), 0);
        p.star_layers = Some(old_layers);
        assert_ne!(p.wcs, Some(sky));
        let mut frames = Frames(vec![], RefCell::default(), RefCell::default());
        let mut incomplete = stored(&p, &mut frames);
        incomplete.stars_aligned = false;
        incomplete.recipe.last_mut().unwrap().params = Params::Null;
        let mut blocked = restored(incomplete, &frames).unwrap();
        assert!(blocked.can_run(9).is_err());
        assert!(crate::annotation::Source::from_project(&blocked, None).is_err());
        blocked.restart_stretch().unwrap();
        assert_eq!(blocked.current.image(), &image);
        let mut record = stored(&p, &mut frames);
        record.stars_aligned = false;
        record.before_geometry = None;
        let repaired = restored(record, &frames).unwrap();
        let saved = stored(&repaired, &mut frames);
        for mut opened in [repaired, restored(saved, &frames).unwrap()] {
            assert!(opened.linear_guide().is_none());
            let layers = opened.star_layers.as_ref().unwrap();
            assert_eq!(layers.compose(opened.current.image(), 100, 100), turn(&cut(&image)));
            opened.restart_stretch().unwrap();
            assert_eq!(opened.current.image(), &image);
            assert_eq!(opened.wcs, Some(sky));
            assert_eq!(Wcs::from_header(&opened.header), Some(sky));
            assert!(opened.star_layers.is_none());
        }
    }

    #[test]
    fn old_skipped_stretch_restores_the_original_display_without_reprocessing() {
        let image = hp_core::Image::from_planes(2, 1, 1, vec![0.2, 0.8]).unwrap();
        let mut p = Project::open("test.fits".into(), image.clone());
        let mut frames = Frames(vec![], RefCell::default(), RefCell::default());
        let mut record = stored(&p, &mut frames);
        p.skip(7).unwrap();
        record.recipe = p.recipe;
        let reopened = restored(record, &frames).unwrap();
        assert_eq!(reopened.current.image(), &image);
        assert_eq!(
            reopened.current.stretch.transitions(),
            reopened.current.raw.transitions()
        );
        assert!(reopened.can_run(8).is_ok() && reopened.can_run(9).is_ok());
    }

    #[test]
    fn undo_restores_distinct_snapshots_with_the_same_recipe_length() {
        let image = hp_core::Image::black(2, 1, 1).unwrap();
        let mut project = Project::open("test.fits".into(), image);
        let mut timeline = Timeline::default();
        timeline.record(&project);
        assert!(timeline.undo().is_none());
        project.wcs = Some(hp_analyze::wcs::Wcs {
            reference: [0.0, 0.0],
            sky: [10.0, 25.0],
            cd: [[-0.01, 0.0], [0.0, 0.01]],
        });
        timeline.record(&project);
        assert!(timeline.undo().unwrap().wcs.is_none());
        assert_eq!(timeline.restore(None).unwrap().wcs, project.wcs);
    }
    #[test]
    fn project_reopens_pixels_and_history_without_original() {
        let image = hp_core::Image::from_planes(2, 1, 1, vec![0.2, 0.9]).unwrap();
        let mut project = Project::open("fichier déplacé.fits".into(), image.clone());
        let mut timeline = Timeline::default();
        timeline.record(&project);
        project.skip(2).unwrap();
        timeline.record(&project);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.hellophotons");
        save(&path, &timeline.past, &[], 3, None).unwrap();
        let (mut timeline, step, workspace) = load(&path).unwrap();
        assert_eq!(step, 3);
        assert!(workspace.is_none());
        assert_eq!(timeline.past.last().unwrap().current.image(), &image);
        assert_eq!(timeline.past.last().unwrap().recipe, project.recipe);
        assert_eq!(timeline.restore(Some(1)).unwrap().recipe.entries().len(), 1);
        assert_eq!(timeline.restore(None).unwrap().recipe, project.recipe);
    }

    #[test]
    fn color_filter_reopens_and_undoes_without_losing_corrections() {
        use hp_analyze::filter::{FilterChoice, FilterKind};
        let mut p = Project::open("filtre.fits".into(), genfits::generate(128, 96));
        p.confirm(Identity::proposed(&hp_analyze::analyze(p.current.image(), &[], &[])));
        for (step, process) in [(2, "crop"), (11, "optics.integrated.v7"), (3, "gradient.integre")] {
            p.apply(
                step,
                process,
                "Traitement conservé",
                hp_core::Params::Null,
                Shown::new(genfits::generate(120, 88), false),
                1,
            );
        }
        let pixels = p.current.image().clone();
        let original = p.clone();
        let mut timeline = Timeline::default();
        timeline.record(&p);
        p.change_color_filter(FilterChoice {
            raw: "".into(),
            name: "ZWO Duo-Band".into(),
            kind: FilterKind::DualBand,
            confirmed: true,
            record: None,
            snapshot: None,
        })
        .unwrap();
        timeline.record(&p);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("filtre.hellophotons");
        save(&path, &timeline.past, &[], 4, None).unwrap();
        let (mut timeline, step, _) = load(&path).unwrap();
        assert_eq!(step, 4);
        let reopened = timeline.past.last().unwrap();
        assert_eq!(reopened.current.image(), &pixels);
        assert_eq!(reopened.recipe, p.recipe);
        assert_eq!(reopened.identity, p.identity);
        assert!(reopened.color_filter_changed());
        let undone = timeline.undo().unwrap();
        assert_eq!(undone.current.image(), &pixels);
        assert_eq!(undone.identity, original.identity);
        assert_eq!(undone.recipe, original.recipe);
        let redone = timeline.restore(None).unwrap();
        assert_eq!(redone.current.image(), &pixels);
        assert_eq!(redone.identity, p.identity);
    }

    #[test]
    fn browsing_reopened_steps_preserves_the_active_recipe_and_redo() {
        let image = |w, v| hp_core::Image::from_planes(w, 2, 1, vec![v; w * 2]).unwrap();
        let mut p = Project::open("test.fits".into(), image(8, 0.1));
        let mut timeline = Timeline::default();
        timeline.record(&p);
        p.confirm(Identity::proposed(&hp_analyze::analyze(p.current.image(), &[], &[])));
        timeline.record(&p);
        let crop = serde_json::json!({
            "frame": {"x": 2, "y": 0, "width": 4, "height": 2},
            "auto": {"x": 0, "y": 0, "width": 8, "height": 2},
            "ratio": "free", "rotate": 0, "mirror": false
        });
        p.apply(2, "crop", "Recadrage", crop, Shown::new(image(4, 0.1), false), 0);
        timeline.record(&p);
        for (step, value) in [(11, 0.2), (3, 0.3), (4, 0.4), (4, 0.5)] {
            p.apply(
                step,
                match step {
                    11 => "optics.integrated.v7",
                    3 => "gradient.integre",
                    _ => "color.balance",
                },
                "Test",
                serde_json::json!({}),
                Shown::new(image(4, value), false),
                0,
            );
            timeline.record(&p);
        }
        p.skip(6).unwrap();
        timeline.record(&p);
        p.apply(
            7,
            "stretch.ghs",
            "Étirement",
            hp_process::Registry::new()
                .for_step(7)
                .unwrap()
                .default_params(p.current.image(), &p.ctx),
            Shown::new(image(4, 0.6), true),
            0,
        );
        timeline.record(&p);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.hellophotons");
        save(&path, &timeline.past, &[], 3, None).unwrap();
        let (mut history, _, _) = load(&path).unwrap();
        let active = history.past.last().unwrap();
        let recipe = active.recipe.clone();
        let view = history.view(active, &hp_process::Registry::new());
        assert_eq!(view.steps[0].frame.as_ref().unwrap().width, 8);
        let frame = view.steps[1].frame.as_ref().unwrap();
        assert_eq!(frame.width, 4);
        assert!(frame.can_compare && !frame.stretched);
        assert_eq!(history.snapshot(2).unwrap().previous_offset, Some((2, 0)));
        assert!(!view.steps[5].frame.as_ref().unwrap().can_compare);
        assert_eq!(history.snapshot(6).unwrap().current.image(), &image(4, 0.5));
        assert_eq!(history.snapshot(11).unwrap().current.image(), &image(4, 0.2));
        let colors = history.snapshot(4).unwrap();
        assert_eq!(colors.current.image(), &image(4, 0.5));
        assert_eq!(colors.previous.as_ref().unwrap().image(), &image(4, 0.3));
        assert_eq!(history.past.last().unwrap().recipe, recipe);
        let before_skip = history.restore(Some(7)).unwrap();
        assert_eq!(before_skip.recipe.last_action(6), None);
        assert!(history.snapshot(7).is_none());
        assert_eq!(
            history.restore(None).unwrap().recipe.last_action(6),
            Some(Action::Skipped)
        );
        assert_eq!(history.restore(None).unwrap().recipe, recipe);
        history.past.drain(..4);
        assert!(history.snapshot(11).is_none());
    }

    #[test]
    #[ignore = "écrit le petit projet couleur du scénario HP_UI_CONTRACT dans HP_CONTRACT_PROJECT"]
    fn write_contract_project() {
        let path = PathBuf::from(std::env::var_os("HP_CONTRACT_PROJECT").unwrap());
        let mut p = Project::open("synthetique.fits".into(), genfits::generate(900, 600));
        let mut timeline = Timeline::default();
        timeline.record(&p);
        p.confirm(Identity {
            filter_choice: None,
            object: "Test".into(),
            object_kind: hp_core::ObjectKind::Galaxy,
            image_type: hp_analyze::ImageType::Osc,
        });
        p.skip(2).unwrap();
        timeline.record(&p);
        save(&path, &timeline.past, &[], 3, None).unwrap();
    }

    #[test]
    fn noise_previews_are_shared_in_session_but_not_saved_in_project() {
        let image = hp_core::Image::from_planes(2, 1, 1, vec![0.2, 0.9]).unwrap();
        let project = Project::open("session.fits".into(), image);
        let source = project.source(6);
        let cli = crate::rc_astro::Cli {
            path: "/missing/rc-astro".into(),
            version: None,
        };
        source
            .rc_noise
            .lock()
            .unwrap()
            .insert(cli.clone(), 43, source.pyramid.clone());
        *source.integrated_noise.lock().unwrap() =
            Some((hp_process::denoise::Settings::default(), source.pyramid.clone()));
        let mut timeline = Timeline::default();
        timeline.record(&project);
        assert!(
            timeline.past[0]
                .source(6)
                .rc_noise
                .lock()
                .unwrap()
                .get(&cli, 43)
                .is_some()
        );
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("session.hellophotons");
        save(&path, &timeline.past, &[], 6, None).unwrap();
        let (loaded, _, _) = load(&path).unwrap();
        let source = loaded.past.last().unwrap().source(6);
        assert!(source.rc_noise.lock().unwrap().get(&cli, 43).is_none());
        assert!(source.integrated_noise.lock().unwrap().is_none());
    }

    #[test]
    fn star_recomposition_preserves_negative_residuals_after_reopening() {
        let original = Arc::new(Shown::new(
            hp_core::Image::from_planes(2, 1, 1, vec![0.2, 0.8]).unwrap(),
            true,
        ));
        let object = Arc::new(Shown::new(
            hp_core::Image::from_planes(2, 1, 1, vec![0.3, 0.2]).unwrap(),
            true,
        ));
        let adjusted = hp_core::Image::from_planes(2, 1, 1, vec![0.35, 0.25]).unwrap();
        let layers = Layers::new(original, object);
        let expected = layers.compose(&adjusted, 100, 100);
        let mut project = Project::open("signed-stars.fits".into(), adjusted);
        project.star_layers = Some(layers);
        let mut timeline = Timeline::default();
        timeline.record(&project);
        project.exported(&[], &[], 0);
        timeline.record(&project);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("stars.hellophotons");
        save(&path, &timeline.past, &[], 10, None).unwrap();
        let (loaded, _, _) = load(&path).unwrap();
        let restored = loaded.past.last().unwrap();
        let layers = restored.star_layers.as_ref().unwrap();
        assert!(layers.stars.image().plane(0)[0] < 0.0);
        assert!(Arc::ptr_eq(
            &layers.stars,
            &loaded.past[0].star_layers.as_ref().unwrap().stars
        ));
        assert_eq!(layers.compose(restored.current.image(), 100, 100), expected);
    }

    #[test]
    #[ignore = "nécessite un projet réparé et son export PNG de contrôle"]
    fn real_repaired_project_reopens_and_matches_export() {
        let project_path = std::env::var_os("HP_PROJECT_PATH").unwrap();
        let export_path = std::env::var_os("HP_EXPORT_PATH").unwrap();
        let (timeline, step, _) = load(Path::new(&project_path)).unwrap();
        assert_eq!(step, 10);
        let project = timeline.past.last().unwrap();
        let layers = project.star_layers.as_ref().unwrap();
        assert!(layers.stars.image().data().iter().any(|v| *v < 0.0));
        let image = layers.compose(project.current.image(), 100, 100);
        let mut encoded = Vec::new();
        hp_io::write_png(&mut encoded, &image).unwrap();
        let exported = std::fs::read(export_path).unwrap();
        assert!(
            encoded == exported,
            "Le PNG après réouverture diffère de l’export avant sauvegarde ({} / {} octets).",
            encoded.len(),
            exported.len()
        );
    }

    #[test]
    fn project_preserves_linear_color_values_beyond_display_limits() {
        let image = hp_core::Image::from_planes(2, 1, 3, vec![-0.03, 1.52, 0.1, 1., 0.05, 0.92]).unwrap();
        let project = Project::open("couleurs.fits".into(), image.clone());
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("couleurs.hellophotons");
        save(&path, &[project], &[], 4, None).unwrap();
        let (timeline, _, _) = load(&path).unwrap();
        assert_eq!(timeline.past.last().unwrap().current.image(), &image);
    }

    #[test]
    fn block_limits_include_the_last_byte() {
        for limit in [MAX_FRAME, MAX_PREVIEW] {
            for size in [0, limit - 1, limit, limit + 1, u64::MAX] {
                let accepted = size != 0 && size <= limit;
                assert_eq!(block_fits(size, limit), accepted);
                assert_eq!(read_size(&mut size.to_le_bytes().as_slice(), limit).is_ok(), accepted);
            }
        }
    }

    #[test]
    fn frame_limit_applies_to_encoded_bytes_and_keeps_the_previous_project() {
        let project = Project::open("M51.fits".into(), hp_core::Image::black(256, 256, 1).unwrap());
        let encoded = encode_frame(&project.current).unwrap().len() as u64;
        assert!(encoded < project.current.image().bytes() as u64);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("m51.hellophotons");
        // Même chemin que la sauvegarde réelle, avec une limite ramenée à quelques Ko.
        let write = |limit, step| {
            save_with(&path, std::slice::from_ref(&project), &[], step, None, |shown| {
                encode_frame_with_limit(shown, limit)
            })
        };
        write(encoded, 2).unwrap();
        let before = std::fs::read(&path).unwrap();
        let error = write(encoded - 1, 3).unwrap_err();
        assert_eq!(error.code, "error.project.frameTooLarge");
        assert_eq!(std::fs::read(&path).unwrap(), before);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
        let (timeline, step, _) = load_with(&path, encoded, decode_frame).unwrap();
        assert_eq!(step, 2);
        assert_eq!(timeline.past[0].current.image(), project.current.image());
        assert!(load_with(&path, encoded - 1, decode_frame).is_err());
    }

    #[test]
    fn oversized_preview_prevents_publication() {
        let mut project = Project::open("M51.fits".into(), hp_core::Image::black(2, 1, 1).unwrap());
        project.recipe.last_mut().unwrap().preview_sd = Some(Arc::new(SdPreview {
            width: 2,
            height: 1,
            screen_stretch: true,
            data_url: "a".repeat(MAX_PREVIEW as usize),
        }));
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("m51.hellophotons");
        assert_eq!(
            save(&path, &[project], &[], 2, None).unwrap_err().code,
            "error.project.previewTooLarge"
        );
        assert!(!path.exists());
    }

    #[test]
    fn large_filter_curve_preserves_a_full_timeline() {
        use hp_analyze::filter::{FilterChoice, FilterRecord, Resolver};
        let raw = "Courbe de contrôle";
        let points: Vec<_> = (0..20_000)
            .map(|i| [400. + i as f64 * 0.013, (i as f64 * 0.02).sin().abs()])
            .collect();
        let source = serde_json::json!({"quality":"unverified", "source":"Test", "conditions":""});
        let record: FilterRecord = serde_json::from_value(serde_json::json!({
            "id":"user-10", "model":raw, "manufacturer":"", "revision":1, "origin":"user",
            "physicalKind":"unknown", "processingKind":"unknown", "aliases":[],
            "spectrum":{"bands":[], "provenance":source, "curve":{
                "unit":"fraction", "file":"test.csv", "points":points, "provenance":source
            }}
        }))
        .unwrap();
        let records = [record];
        let resolved = Resolver::with_personal(&records).resolve(Some(raw));
        let choice = FilterChoice::from_metadata(raw, &resolved, &records);
        let image = genfits::generate(128, 96);
        let mut p = Project::open("spectre.fits".into(), image.clone());
        p.analysis = Some(hp_analyze::analyze(&image, &p.header, &[]));
        let mut identity = Identity::proposed(p.analysis.as_ref().unwrap());
        identity.filter_choice = Some(choice.clone());
        p.filter_proposal = Some(choice.clone());
        p.confirm(identity);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("courbe.hellophotons");
        save(&path, &vec![p.clone(); HISTORY_LIMIT], &[], 1, None).unwrap();
        let mut signature = [0; 8];
        File::open(&path).unwrap().read_exact(&mut signature).unwrap();
        assert_eq!(&signature, COMPRESSED_SIGNATURE);
        let (timeline, _, _) = load(&path).unwrap();
        assert_eq!(timeline.past.len(), HISTORY_LIMIT);
        for state in timeline.past {
            assert_eq!(state.filter_proposal.as_ref(), Some(&choice));
            assert_eq!(state.identity, p.identity);
            assert_eq!(state.recipe, p.recipe);
            assert_eq!(state.current.image(), &image);
        }
    }

    #[test]
    fn filter_snapshots_reopen_without_the_original_catalogue() {
        use hp_analyze::filter::{ChoiceSource, FilterChoice, Resolver};
        let raw = "L-eXtreme";
        let result = Resolver::builtins().resolve(Some(raw));
        let proposal = FilterChoice::from_metadata(raw, &result, &[]);
        let mut choice = proposal.clone();
        choice.confirmed = true;
        // Révision qui n’existe plus dans l’application installée.
        choice.record.as_mut().unwrap().revision = 17;
        let s = choice.snapshot.as_mut().unwrap();
        s.source = ChoiceSource::Selection;
        let d = s.definition.as_mut().unwrap();
        d.record.revision = 17;
        d.record.aliases.push("Ancien nom".into());
        assert_eq!(d.properties["passbands"][0]["centerNm"], 656.3);
        assert!(d.properties["sourceUrls"][0].as_str().unwrap().starts_with("https://"));
        let image = genfits::generate(128, 96);
        let mut p = Project::open("ancienne.fits".into(), image.clone());
        p.header = vec![("FILTER".into(), raw.into())];
        p.analysis = Some(hp_analyze::analyze(&image, &p.header, &[]));
        p.filter_proposal = Some(proposal.clone());
        let mut history = Timeline::default();
        history.record(&p);
        let mut identity = Identity::proposed(p.analysis.as_ref().unwrap());
        identity.filter_choice = Some(choice.clone());
        p.confirm(identity);
        history.record(&p);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("autonome.hellophotons");
        save(&path, &history.past, &[], 1, None).unwrap();
        let (mut loaded, _, _) = load(&path).unwrap();
        let restored = loaded.past.last().unwrap();
        assert_eq!(restored.current.image(), &image);
        assert_eq!(restored.header, p.header);
        assert_eq!(restored.recipe, p.recipe);
        assert_eq!(
            restored.identity.as_ref().unwrap().filter_choice.as_ref(),
            Some(&choice)
        );
        assert_eq!(loaded.undo().unwrap().filter_proposal, Some(proposal));
        let mut broken = choice;
        broken.record.as_mut().unwrap().revision = 18;
        assert!(!broken.valid_snapshot());
    }

    #[test]
    fn project_restores_the_gaia_profile_from_the_applied_recipe() {
        let mut profile = hp_process::color_profile::ResponseProfile::from_csv(
            "Caméra et filtre",
            "nm,r,v,b\n400,0,0,0\n500,0,0.2,0.8\n600,0.8,0.2,0\n700,0,0,0",
        )
        .unwrap();
        profile.filter_in_rgb = Some(true);
        assert!(restore_gaia_profile(profile).for_gaia().is_ok());
    }

    #[test]
    fn legacy_gaia_profile_reopens_without_inventing_a_declaration() {
        let profile = serde_json::from_value(serde_json::json!({
            "name": "Caméra et filtre",
            "rows": [[400, 0, 0.2, 0.8, 1], [700, 0.8, 0.2, 0, 1]]
        }))
        .unwrap();
        let restored = restore_gaia_profile(profile);
        assert!(restored.weights().is_ok());
        assert!(restored.for_gaia().is_err());
    }

    fn restore_gaia_profile(
        profile: hp_process::color_profile::ResponseProfile,
    ) -> hp_process::color_profile::ResponseProfile {
        let image = hp_core::Image::black(90, 60, 3).unwrap();
        let mut project = Project::open("couleurs.fits".into(), image);
        let settings = hp_process::color::ColorParams {
            response_profile: Some(profile.clone()),
            ..Default::default()
        };
        project.apply(
            4,
            "color.gaia",
            "Couleurs étalonnées",
            serde_json::to_value(&settings).unwrap(),
            crate::project::Shown::new(project.current.image().clone(), false),
            0,
        );
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("couleurs.hellophotons");
        save(&path, &[project], &[], 4, None).unwrap();
        let (timeline, _, _) = load(&path).unwrap();
        let restored = timeline.past.last().unwrap();
        let params = restored.default_params(4, None, &hp_process::Registry::new()).unwrap();
        let settings = hp_process::color::ColorParams::parse(&params).unwrap();
        assert_eq!(settings.response_profile.as_ref(), Some(&profile));
        settings.response_profile.unwrap()
    }

    #[test]
    fn project_reads_archives_without_workspace_or_saved_curves() {
        let image = hp_core::Image::black(90, 60, 1).unwrap();
        let project = Project::open("ancien.fits".into(), image.clone());
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ancien.hellophotons");
        save(&path, &[project], &[], 2, None).unwrap();
        let data = std::fs::read(&path).unwrap();
        let end = 16 + u64::from_le_bytes(data[8..16].try_into().unwrap()) as usize;
        let mut meta: serde_json::Value = serde_json::from_slice(&data[16..end]).unwrap();
        meta.as_object_mut().unwrap().remove("workspace");
        let active = meta["states"][0].as_object_mut().unwrap();
        active.remove("analysis");
        active.remove("color");
        active
            .get_mut("image")
            .unwrap()
            .as_object_mut()
            .unwrap()
            .remove("display");
        let json = serde_json::to_vec(&meta).unwrap();
        let mut previous = Vec::new();
        previous.extend_from_slice(SIGNATURE);
        previous.extend_from_slice(&(json.len() as u64).to_le_bytes());
        previous.extend_from_slice(&json);
        previous.extend_from_slice(&data[end..]);
        std::fs::write(&path, previous).unwrap();
        let (timeline, step, workspace) = load(&path).unwrap();
        assert_eq!(step, 2);
        assert!(workspace.is_none());
        assert_eq!(timeline.past[0].current.image(), &image);
    }

    #[test]
    fn hostile_settings_in_redo_are_rejected_before_decoding_any_image() {
        let p = Project::open("source.fits".into(), hp_core::Image::black(90, 60, 3).unwrap());
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("hostile.hellophotons");
        save(&path, &[p], &[], 2, None).unwrap();
        let mut input = File::open(&path).unwrap();
        let size = input.metadata().unwrap().len();
        let mut meta: serde_json::Value = serde_json::from_slice(&read_manifest(&mut input, size).unwrap()).unwrap();
        let mut future = meta["states"][0].clone();
        future["recipe"]["entries"][0]["step"] = 2.into();
        future["recipe"]["entries"][0]["process"] = "crop".into();
        future["recipe"]["entries"][0]["params"] =
            serde_json::json!({"rotate":"<img src=x onerror=window.__hpSecurityInjection=1>"});
        meta["states"].as_array_mut().unwrap().push(future);
        // Curseur toujours sur le premier état ; le deuxième n'est que du redo.
        let json = serde_json::to_vec(&meta).unwrap();
        let mut output = File::create(&path).unwrap();
        output.write_all(SIGNATURE).unwrap();
        output.write_all(&(json.len() as u64).to_le_bytes()).unwrap();
        output.write_all(&json).unwrap();
        drop(output); // Aucun bloc image : l'erreur doit précéder son décodage.
        let error = load(&path).err().unwrap();
        assert_eq!(error.code, "operation.invalidParameters");
    }

    #[test]
    #[ignore = "corpus local fourni dans HP_SECURITY_CORPUS (liste JSON de chemins)"]
    fn legacy_security_corpus_preserves_recipes_pixels_and_workspace() {
        use sha2::{Digest, Sha256};
        let files: Vec<PathBuf> = serde_json::from_str(&std::env::var("HP_SECURITY_CORPUS").unwrap()).unwrap();
        assert!(!files.is_empty());
        for path in files {
            let mut input = File::open(&path).unwrap();
            let size = input.metadata().unwrap().len();
            let original: Manifest = serde_json::from_slice(&read_manifest(&mut input, size).unwrap()).unwrap();
            let (timeline, step, workspace) = load(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            let restored: Vec<_> = timeline.past.iter().chain(&timeline.future).collect();
            assert_eq!(restored.len(), original.states.len());
            for (p, state) in restored.iter().zip(&original.states) {
                let mut recipe = p.recipe.clone();
                // Les JPEG sont réattachés depuis l'annexe au chargement.
                for slot in recipe.previews_mut() {
                    *slot = None;
                }
                assert_eq!(recipe, state.recipe, "recette modifiée dans {}", path.display());
            }
            let pixels = |p: &Project| {
                let mut digest = Sha256::new();
                for v in p.current.image().data() {
                    digest.update(v.to_bits().to_le_bytes());
                }
                format!("{:x}", digest.finalize())
            };
            let before: Vec<_> = restored.iter().map(|p| pixels(p)).collect();
            let dir = tempfile::tempdir().unwrap();
            let output = dir.path().join("roundtrip.hellophotons");
            save(&output, &timeline.past, &timeline.future, step, workspace.clone()).unwrap();
            let (again, same_step, same_workspace) = load(&output).unwrap();
            assert_eq!(same_step, step);
            assert_eq!(same_workspace, workspace);
            for ((p, expected), state) in again.past.iter().chain(&again.future).zip(before).zip(restored) {
                assert_eq!(pixels(p), expected, "pixels modifiés dans {}", path.display());
                assert_eq!(p.recipe, state.recipe);
            }
            eprintln!(
                "COMPATIBLE {} · {} états · pixels et recettes identiques",
                path.display(),
                original.states.len()
            );
        }
    }

    #[test]
    #[ignore = "nécessite le FITS et la solution astrométrique de M8"]
    fn real_m8_reopens_with_display_workspace_and_redo() {
        let input = PathBuf::from(std::env::var_os("HP_REAL_M8").unwrap());
        let file = hp_io::read_fits(&input.join("field.fits")).unwrap();
        let wcs = crate::astrometry::read_solution(&std::fs::read_to_string(input.join("field.wcs")).unwrap()).unwrap();
        let mut project = Project::open("original-indisponible.fits".into(), file.image);
        project.analysis = Some(hp_analyze::analyze(
            project.current.image(),
            &[],
            &[("Instrument:Telescope:Name".into(), "Champ M8".into())],
        ));
        project.header = file.header;
        project.set_wcs(wcs);
        let before = project.current.clone();
        let mut history = Timeline::default();
        history.record(&project);
        let registry = hp_process::Registry::new();
        let process = registry.for_step(7).unwrap();
        let params = process.default_params(before.image(), &project.ctx);
        let stretched = super::super::run_step(
            process.as_ref(),
            7,
            before.image(),
            &project.ctx,
            &params,
            &hp_core::Job::new(),
        )
        .unwrap();
        project.apply(7, process.id(), process.done_label(), params, stretched, 0);
        history.record(&project);
        history.undo().unwrap();
        let workspace = Workspace {
            recovery_title: None,
            versions: None,
            drafts: None,
            stack_origin: Some(StackOrigin {
                path: "absent/bilan.hpstack.json".into(),
                hash: "a".repeat(64),
                project: None,
                flat_coverage: Some(FlatCoverage::None),
                filter_choice: None,
                filter_sources: Vec::new(),
            }),
            fitted: false,
            center: [1432.0, 1932.0],
            scale: 1.31,
            split: Some(0.35),
            raw: true,
            stars_amount: 65,
            stars_size: 80,
            stars_v2: None,
            export: Some(ExportWorkspace {
                formats: vec![hp_io::ExportFormat::Fits, hp_io::ExportFormat::Png],
                jpeg_quality: 90,
                recipe: true,
                annotation: crate::annotation::Options {
                    catalog: true,
                    signature: "Lagune".into(),
                    ..crate::annotation::Options::default()
                },
                append_date: true,
                append_equipment: false,
            }),
        };
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("m8.hellophotons");
        save(&file, &history.past, &history.future, 7, Some(workspace.clone())).unwrap();
        let (mut restored, step, saved_workspace) = load(&file).unwrap();
        assert_eq!(step, 7);
        assert_eq!(saved_workspace, Some(workspace));
        let reopened = restored.past.last().unwrap();
        assert_eq!(reopened.current.image(), before.image());
        assert_eq!(
            reopened.analysis.as_ref().unwrap().header.telescope.as_deref(),
            Some("Champ M8")
        );
        assert_eq!(reopened.wcs, Some(wcs));
        assert_eq!(reopened.current.stretch.transitions(), before.stretch.transitions());
        let future = restored.restore(None).unwrap();
        assert_eq!(future.current.image(), project.current.image());
        assert_eq!(
            future.current.stretch.transitions(),
            project.current.stretch.transitions()
        );
        assert_eq!(
            future.previous.unwrap().stretch.transitions(),
            project.previous.unwrap().stretch.transitions()
        );
        if let Some(output) = std::env::var_os("HP_M8_PROJECT") {
            std::fs::copy(&file, output).unwrap();
        }
    }
}
