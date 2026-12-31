//! Étape 2 bis : recherche, réglage et retrait des poussières dans la fenêtre du projet.
//!
//! L'établi garde l'image corrigée à jour pendant les réglages. L'application au projet
//! reprend ces mêmes pixels, que `Dust::run` retrouve à l'identique depuis la recette.
use crate::project::{Project, Shown};
use crate::{AppState, ProjectView, with_project};
use hp_core::{Image, Job, Params, Process, UiMessage};
use hp_dust_detect::{
    Canvas, Controls, Detector, Engine, Maps, MarkStatus, Method, Options, Refusal, Selection, Session, Sign, Sky,
    Source, Zone, tuning,
};
use hp_preview::{Pyramid, Region, render_pixels, render_stretched_with};
use hp_process::{dust, dust::Dust, steps::DUST};
use serde::{Deserialize, Serialize};
use std::convert::Infallible;
use std::sync::{Arc, LazyLock, RwLock, Weak};
use std::time::Instant;
use tauri::{
    State,
    ipc::{Channel, Response},
};

static DETECTOR: LazyLock<Detector> = LazyLock::new(Detector::default);
/// Nombre de retours en arrière gardés pendant les réglages.
const UNDO: usize = 100;
/// Rayon de départ d'un repère, puis ceux des anneaux plus petits ou plus grands.
const RADII: [f64; 5] = [60.0, 40.0, 90.0, 130.0, 190.0];

/// Partagé avec les calculs lancés hors du fil de l'interface.
pub type Shared = Arc<RwLock<Desk>>;

/// L'établi ouvert, ou ce qu'il faut pour le retrouver sans refaire les réglages.
#[derive(Default)]
pub struct Desk {
    bench: Option<Bench>,
    draft: Option<Draft>,
    /// Lot de partage préparé. Tout nouveau réglage le rend caduc.
    pub(crate) parcel: Option<Arc<crate::dust_share::Parcel>>,
}

impl Desk {
    pub(crate) fn bench(&self) -> Option<&Bench> {
        self.bench.as_ref()
    }
}

/// Réglages gardés en quittant l'étape. Aucun pixel ne reste en mémoire.
struct Draft {
    source: Weak<Shown>,
    applied: Params,
    start: Session,
    session: Session,
    undo: Vec<Session>,
}

pub(crate) struct Bench {
    source: Arc<Shown>,
    maps: Maps,
    /// Sélection déjà appliquée au projet, ou `Null`.
    applied: Params,
    /// Séance de départ : les propositions, ou la sélection appliquée.
    start: Session,
    session: Session,
    undo: Vec<Session>,
    canvas: Canvas,
    result: Arc<Pyramid>,
    sky: Sky,
}

pub(crate) fn pixels(image: &Image) -> Result<Source<'_>, UiMessage> {
    Source::new(image.data(), image.width(), image.height(), None).ok_or(UiMessage::new(
        "error.dust.minimumSize",
        "ByeByeDonut nécessite une image d’au moins 180 pixels de côté.",
    ))
}

/// Emprunte l'image et ses cartes, sans bloquer les autres champs de l'établi.
macro_rules! engine {
    ($bench:expr) => {
        Engine {
            detector: &DETECTOR,
            source: pixels($bench.source.image()).expect("image déjà vérifiée"),
            maps: &$bench.maps,
        }
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum Search {
    /// Arriver à l'étape, ou y revenir.
    Open,
    Diffuse {
        on: bool,
    },
    /// Rétablir les propositions automatiques.
    Automatic,
    /// Revenir à la séance de départ.
    Discard,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum Edit {
    Enable {
        id: usize,
        on: bool,
    },
    EnableAll {
        on: bool,
    },
    /// Sans `keep`, le réglage est seulement montré.
    Adjust {
        id: usize,
        power: u32,
        soft: u32,
        x: Option<f64>,
        y: Option<f64>,
        radius: Option<f64>,
        keep: bool,
    },
    Mark {
        x: f64,
        y: f64,
    },
    Remove {
        id: usize,
    },
    Undo,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Notice {
    /// Anneau mesuré et ajouté.
    Added { id: usize, name: String },
    /// Le clic tombe dans un point déjà listé.
    Known { id: usize, name: String },
    /// Point ajouté sans mesure fiable, décoché.
    Manual { id: usize, name: String },
    Refused {
        #[serde(flatten)]
        why: Refusal,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct ZoneView {
    id: usize,
    name: String,
    kind: &'static str,
    x: f64,
    y: f64,
    radius: f64,
    axis_ratio: f64,
    angle: f64,
    halo: Option<[f64; 2]>,
    power: u32,
    max_power: u32,
    /// Absent quand la douceur ne se règle pas.
    soft: Option<u32>,
    enabled: bool,
    /// Décoché, sur la place d'un point coché.
    blocked: bool,
    /// Déduit d'un autre couple et pas encore accepté.
    suggested: bool,
    removable: bool,
    limits: (f64, f64),
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    zones: Vec<ZoneView>,
    diffuse: bool,
    /// Vrai si la séance ne correspond plus à son point de départ.
    changed: bool,
    can_undo: bool,
}

#[derive(Debug, Serialize)]
pub struct Edited {
    view: View,
    notice: Option<Notice>,
}

fn name(zone: &Zone) -> String {
    zone.label.clone().unwrap_or_else(|| zone.id.to_string())
}

fn zone_view(session: &Session, zone: &Zone) -> ZoneView {
    let base = zone.proposal.as_deref().unwrap_or(zone);
    let controls = zone.controls.unwrap_or(tuning::settings(base));
    ZoneView {
        id: zone.id,
        name: name(zone),
        kind: match (zone.halo_offset, zone.sign) {
            (Some(_), _) => "pair",
            (_, Sign::Dark) => "dark",
            _ => "bright",
        },
        x: zone.x,
        y: zone.y,
        radius: zone.radius,
        axis_ratio: zone.axis_ratio.unwrap_or(1.0),
        angle: zone.angle.unwrap_or(0.0),
        halo: zone.halo_offset,
        power: controls.power,
        max_power: tuning::max_power(base),
        soft: zone.halo_offset.is_none().then_some(controls.soft),
        enabled: session.is_enabled(zone.id),
        blocked: session.blocker(zone.id).is_some(),
        suggested: zone.is_suggestion() && !session.is_enabled(zone.id),
        removable: session.is_added(zone.id),
        limits: base.limits(true),
    }
}

/// Les réglages réellement appliqués se consultent sans ouvrir l'établi actif.
pub(crate) fn recorded_view(params: &Params) -> Result<View, UiMessage> {
    let selection = Selection::deserialize(params)
        .map_err(|_| UiMessage::new("error.dust.selectionInvalid", "Sélection de poussières invalide."))?;
    let zones = selection
        .zones
        .iter()
        .map(|zone| {
            let base = zone.proposal.as_deref().unwrap_or(zone);
            let controls = zone.controls.unwrap_or(tuning::settings(base));
            ZoneView {
                id: zone.id,
                name: name(zone),
                kind: if zone.halo_offset.is_some() {
                    "pair"
                } else if zone.sign == Sign::Dark {
                    "dark"
                } else {
                    "bright"
                },
                x: zone.x,
                y: zone.y,
                radius: zone.radius,
                axis_ratio: zone.axis_ratio.unwrap_or(1.0),
                angle: zone.angle.unwrap_or(0.0),
                halo: zone.halo_offset,
                power: controls.power,
                max_power: tuning::max_power(base),
                soft: zone.halo_offset.is_none().then_some(controls.soft),
                enabled: true,
                blocked: false,
                suggested: false,
                removable: false,
                limits: base.limits(true),
            }
        })
        .collect();
    Ok(View {
        zones,
        diffuse: selection.diffuse,
        changed: false,
        can_undo: false,
    })
}

/// Ce que l'utilisateur perdrait en quittant : corrections retenues, points listés, options.
fn same(a: &Session, b: &Session) -> bool {
    a.active().eq(b.active()) && a.zones().len() == b.zones().len() && a.options().diffuse == b.options().diffuse
}

impl Bench {
    pub(crate) fn source(&self) -> &Shown {
        &self.source
    }

    pub(crate) fn corrected(&self) -> &[f32] {
        self.result.full().data()
    }

    /// Séance dont le projet porte exactement les corrections, si rien n'a changé depuis.
    pub(crate) fn applied_session(&self) -> Option<&Session> {
        let settled =
            !self.applied.is_null() && same(&self.session, &self.start) && !self.canvas.differs(self.session.active());
        settled.then_some(&self.session)
    }

    /// Séance affichée, avec à la place du point réglé sa version en cours d'essai.
    fn view(&self, trial: Option<&Zone>) -> View {
        let zones = self.session.zones().iter().map(|zone| {
            let zone = trial.filter(|t| t.id == zone.id).unwrap_or(zone);
            zone_view(&self.session, zone)
        });
        View {
            zones: zones.collect(),
            diffuse: self.session.options().diffuse,
            changed: !same(&self.session, &self.start),
            can_undo: !self.undo.is_empty(),
        }
    }

    /// Mettre à jour l'aperçu et le fond de ciel, dans les seules zones qui changent.
    fn show(&mut self, trial: Option<&Zone>) {
        let started = Instant::now();
        let image = self.source.image();
        let source = pixels(image).expect("image déjà vérifiée");
        let zones: Vec<&Zone> = match trial {
            Some(zone) => self.session.preview(zone).collect(),
            None => self.session.active().collect(),
        };
        if !self.canvas.differs(zones.iter().copied()) {
            return;
        }
        let mut areas = vec![];
        let canvas = &mut self.canvas;
        // L'image déjà donnée au projet n'est jamais modifiée : elle est d'abord recopiée.
        let result = Arc::make_mut(&mut self.result);
        let Ok(()) = result.edit(|image| {
            areas = canvas.show(image.data_mut(), &source, zones);
            Ok::<_, Infallible>(areas.clone())
        });
        let corrected = pixels(self.result.full()).expect("mêmes dimensions");
        self.sky.refresh(&corrected, &areas);
        self.source.remember_preview(&self.result, started);
    }

    fn become_session(&mut self, next: Session) {
        let previous = std::mem::replace(&mut self.session, next);
        self.undo.push(previous);
        if self.undo.len() > UNDO {
            self.undo.remove(0);
        }
    }

    /// Réglage demandé, appliqué à une nouvelle mesure si le centre ou le rayon change.
    fn adjust(&mut self, edit: Edit) -> Result<Option<Zone>, Refusal> {
        let Edit::Adjust {
            id,
            power,
            soft,
            x,
            y,
            radius,
            keep,
        } = edit
        else {
            return Ok(None);
        };
        let engine = engine!(self);
        let zone = self.session.zone(id).ok_or(Refusal::Position)?;
        let place = (x.unwrap_or(zone.x), y.unwrap_or(zone.y), radius.unwrap_or(zone.radius));
        let moved = place != (zone.x, zone.y, zone.radius);
        let proposal = moved
            .then(|| self.session.propose(&engine, Some(id), place, None))
            .transpose()?;
        let base = match &proposal {
            Some(found) => &found.base,
            None => zone.proposal.as_deref().unwrap_or(zone),
        };
        let current = match &proposal {
            Some(_) => tuning::settings(base),
            None => zone.controls.unwrap_or(tuning::settings(base)),
        };
        let controls = Controls {
            power: power.clamp(1, tuning::max_power(base)),
            soft: if base.halo_offset.is_some() { current.soft } else { soft },
            ..current
        };
        if !keep {
            let trial = Zone {
                controls: Some(controls),
                proposal: Some(Box::new(base.clone())),
                ..tuning::adjust(base, &controls)?
            };
            self.session.check(&engine.source, &trial)?;
            return Ok(Some(trial));
        }
        let mut next = self.session.clone();
        match proposal {
            Some(found) => next.resettle(&engine, found, controls)?,
            None => next.settle(&engine, id, controls)?,
        }
        // Régler un point, c'est vouloir le corriger.
        next.enable(id, true)?;
        self.become_session(next);
        Ok(None)
    }

    fn mark(&mut self, x: f64, y: f64) -> Result<Notice, Refusal> {
        let engine = engine!(self);
        let inside = |z: &&Zone| (z.x - x).hypot(z.y - y) <= z.radius;
        let known = |zone: &Zone| Notice::Known {
            id: zone.id,
            name: name(zone),
        };
        if let Some(zone) = self.session.active().find(|z| inside(z)) {
            return Ok(known(zone));
        }
        let mut next = self.session.clone();
        let label = next.free_name();
        let hit = next.mark(&engine, (x, y), Some(&label));
        if let (MarkStatus::Added, Some(id)) = (hit.status, hit.id) {
            self.become_session(next);
            return Ok(Notice::Added { id, name: label });
        }
        // Un point décoché n'empêche pas de trouver un autre anneau. Sans rien de mieux, le montrer.
        let listed = hit.id.and_then(|id| self.session.zone(id));
        if let Some(zone) = listed.or_else(|| self.session.zones().iter().find(inside)) {
            return Ok(known(zone));
        }
        // Sans anneau reconnu, mesurer au point cliqué. La taille la plus nette l'emporte.
        let measured = |radius| next.propose(&engine, None, (x, y, radius), Some(Method::Measured)).ok();
        let best = RADII
            .into_iter()
            .filter_map(measured)
            .max_by(|a, b| a.base.score.total_cmp(&b.base.score));
        let found = match best {
            Some(found) => found,
            None => next.propose(&engine, None, (x, y, RADII[0]), None)?,
        };
        let (id, start) = (found.base.id, tuning::settings(&found.base));
        next.keep(&engine, &found.base, found.method, start, Some(&label))?;
        let measured = found.method == Method::Measured;
        // Un réglage de départ sans mesure ne corrige rien tant que l'utilisateur ne l'a pas coché.
        next.enable(id, measured)?;
        self.become_session(next);
        Ok(if measured {
            Notice::Added { id, name: label }
        } else {
            Notice::Manual { id, name: label }
        })
    }

    fn edit(&mut self, edit: Edit) -> Edited {
        let mut trial = None;
        let mut notice = None;
        match edit {
            Edit::Enable { .. } | Edit::EnableAll { .. } => {
                let mut next = self.session.clone();
                // Une trace seulement suggérée se vérifie et se coche une par une.
                let ids: Vec<usize> = next
                    .zones()
                    .iter()
                    .filter(|z| !z.is_suggestion() || next.is_enabled(z.id))
                    .map(|z| z.id)
                    .collect();
                let changed = match edit {
                    Edit::Enable { id, on } => {
                        let done = next.enable(id, on);
                        notice = done.err().map(|why| Notice::Refused { why });
                        next.is_enabled(id) != self.session.is_enabled(id)
                    }
                    Edit::EnableAll { on } => {
                        let mut changed = false;
                        for id in ids {
                            // Un point sur la place d'un autre reste décoché.
                            changed |= next.is_enabled(id) != on && next.enable(id, on).is_ok();
                        }
                        changed
                    }
                    _ => false,
                };
                if changed {
                    self.become_session(next);
                }
            }
            Edit::Adjust { .. } => match self.adjust(edit) {
                Ok(zone) => trial = zone,
                Err(why) => notice = Some(Notice::Refused { why }),
            },
            Edit::Mark { x, y } => {
                notice = Some(self.mark(x, y).unwrap_or_else(|why| Notice::Refused { why }));
            }
            Edit::Remove { id } => {
                let mut next = self.session.clone();
                if next.remove(id) {
                    self.become_session(next);
                }
            }
            Edit::Undo => {
                if let Some(previous) = self.undo.pop() {
                    self.session = previous;
                }
            }
        }
        self.show(trial.as_ref());
        Edited {
            view: self.view(trial.as_ref()),
            notice,
        }
    }
}

/// L'image de départ de l'étape et la sélection déjà appliquée.
#[derive(Clone)]
struct Inputs {
    source: Arc<Shown>,
    applied: Params,
}

/// Ce qu'il faut pour ouvrir l'établi, si l'étape est disponible.
fn inputs(state: &AppState, project: &Project) -> Result<Inputs, UiMessage> {
    if !project.dust_available() {
        return Err(UiMessage::new(
            "error.dust.reviewAfterCrop",
            "Reviens au recadrage pour examiner les poussières.",
        ));
    }
    let step = DUST.number;
    Ok(Inputs {
        source: project.source(step),
        applied: project.default_params(step, None, &state.registry)?,
    })
}

pub(crate) fn missing() -> UiMessage {
    UiMessage::new(
        "error.dust.sourceChanged",
        "L’image a changé pendant l’examen des poussières.",
    )
}

/// Prépare l'établi hors du fil de l'interface. Chaque phase peut être interrompue.
fn open(inputs: Inputs, draft: Option<Draft>, job: &Job) -> Result<Bench, UiMessage> {
    let Inputs { source, applied } = inputs;
    let image = source.image();
    let view = pixels(image)?;
    job.step(0.0).map_err(UiMessage::from)?;
    let maps = Maps::new(&view);
    job.step(0.2).map_err(UiMessage::from)?;
    let engine = Engine {
        detector: &DETECTOR,
        source: view,
        maps: &maps,
    };
    let (start, session, undo) = match draft {
        Some(draft) => (draft.start, draft.session, draft.undo),
        None => {
            let start = if applied.is_null() {
                Session::new(&engine, Options::default())
            } else {
                let invalid = || UiMessage::new("error.dust.selectionInvalid", "Sélection de poussières invalide.");
                let saved = Selection::deserialize(&applied).map_err(|_| invalid())?;
                Session::reopen(&engine, &saved).map_err(|_| invalid())?
            };
            (start.clone(), start, vec![])
        }
    };
    job.step(0.7).map_err(UiMessage::from)?;
    let sky = Sky::new(&view);
    job.step(0.8).map_err(UiMessage::from)?;
    let mut bench = Bench {
        result: source.pyramid.clone(),
        source,
        maps,
        applied,
        start,
        session,
        undo,
        canvas: Canvas::default(),
        sky,
    };
    bench.show(None);
    job.step(1.0).map_err(UiMessage::from)?;
    Ok(bench)
}

/// Garder les réglages d'un établi fermé.
fn put_away(bench: Bench) -> Draft {
    Draft {
        source: Arc::downgrade(&bench.source),
        applied: bench.applied,
        start: bench.start,
        session: bench.session,
        undo: bench.undo,
    }
}

fn search_now(desk: &RwLock<Desk>, what: Search, inputs: Inputs, job: &Job) -> Result<View, UiMessage> {
    let Inputs { source, applied } = &inputs;
    let current = |bench: &Bench| Arc::ptr_eq(&bench.source, source) && bench.applied == *applied;
    let ready = desk.read().expect("verrou").bench.as_ref().is_some_and(current);
    if !ready {
        let draft = {
            let mut desk = desk.write().expect("verrou");
            desk.bench = None;
            desk.parcel = None;
            let known = |d: &Draft| d.source.as_ptr() == Arc::as_ptr(source) && d.applied == *applied;
            desk.draft.take().filter(known)
        };
        let bench = open(inputs.clone(), draft, job)?;
        desk.write().expect("verrou").bench = Some(bench);
    }
    if what != Search::Open {
        // La recherche se fait sans bloquer l'affichage de l'aperçu en place.
        let next = {
            let desk = desk.read().expect("verrou");
            let bench = desk.bench.as_ref().ok_or_else(missing)?;
            let engine = engine!(bench);
            match what {
                Search::Diffuse { on } => bench.session.research(
                    &engine,
                    Options {
                        diffuse: on,
                        ..*bench.session.options()
                    },
                ),
                Search::Automatic => bench.session.restart(&engine),
                _ => bench.start.clone(),
            }
        };
        // Revenir en arrière est immédiat : rien à annoncer.
        if what != Search::Discard {
            job.step(0.9).map_err(UiMessage::from)?;
        }
        let mut desk = desk.write().expect("verrou");
        desk.parcel = None;
        let bench = desk.bench.as_mut().ok_or_else(missing)?;
        if what == Search::Discard {
            bench.session = next;
            bench.undo.clear();
        } else {
            bench.become_session(next);
        }
        bench.show(None);
    }
    let desk = desk.read().expect("verrou");
    Ok(desk.bench.as_ref().ok_or_else(missing)?.view(None))
}

#[tauri::command(rename = "dust_search")]
pub async fn dust_search_ipc(
    what: Search,
    on_progress: Channel<f32>,
    state: State<'_, AppState>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<View, tauri::ipc::InvokeError> {
    let job = Job::with_progress(move |value| {
        let _ = on_progress.send(value);
    });
    native_messages.reply(search(what, &state, job).await)
}

async fn search(what: Search, state: &AppState, job: Job) -> Result<View, UiMessage> {
    let inputs = with_project(state, |p| inputs(state, p))?;
    let job = Arc::new(job);
    {
        let mut running = state.running.lock().expect("verrou");
        if running.is_some() {
            return Err(UiMessage::new("error.operation.busy", "Un calcul est déjà en cours."));
        }
        *running = Some(job.clone());
    }
    let desk = state.dust.clone();
    let result = tauri::async_runtime::spawn_blocking(move || search_now(&desk, what, inputs, &job)).await;
    *state.running.lock().expect("verrou") = None;
    result.map_err(|e| e.to_string())?
}

#[tauri::command(rename = "dust_edit")]
pub async fn dust_edit_ipc(
    edit: Edit,
    state: State<'_, AppState>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<Edited, tauri::ipc::InvokeError> {
    let desk = state.dust.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let mut desk = desk.write().expect("verrou");
        desk.parcel = None;
        Ok(desk.bench.as_mut().ok_or_else(missing)?.edit(edit))
    })
    .await;
    native_messages.reply(result.map_err(|e| e.to_string().into()).flatten())
}

/// Quitter l'étape : libérer les images et garder les réglages pour un retour.
#[tauri::command]
pub fn dust_close(state: State<'_, AppState>) {
    let mut desk = state.dust.write().expect("verrou");
    desk.parcel = None;
    if let Some(bench) = desk.bench.take() {
        desk.draft = Some(put_away(bench));
    }
}

/// Appliquer au projet les pixels de l'aperçu, avec la recette qui les redonne.
pub async fn apply(state: &AppState) -> Result<ProjectView, UiMessage> {
    let Inputs { source, applied } = with_project(state, |p| inputs(state, p))?;
    let desk = state.dust.clone();
    let started = Instant::now();
    let prepared = tauri::async_runtime::spawn_blocking(move || {
        let mut desk = desk.write().expect("verrou");
        let bench = desk
            .bench
            .as_mut()
            .filter(|b| Arc::ptr_eq(&b.source, &source) && b.applied == applied)
            .ok_or_else(missing)?;
        // Un réglage seulement montré ne part pas dans le projet.
        bench.show(None);
        let image = source.image();
        let params = serde_json::to_value(bench.session.selection(&pixels(image)?)).map_err(UiMessage::unknown)?;
        dust::check(image, &params).map_err(UiMessage::from)?;
        Ok::<_, UiMessage>((source, params, bench.result.clone()))
    })
    .await
    .map_err(|e| e.to_string())?;
    let (source, params, result) = prepared?;
    let view = {
        let mut guard = state.project.write().expect("verrou");
        let project = guard
            .as_mut()
            .ok_or(UiMessage::new("error.project.none", "Aucune image ouverte."))?;
        if !project.dust_available() || !Arc::ptr_eq(&source, &project.source(DUST.number)) {
            return Err(missing());
        }
        let shown = Shown::with_pyramid(result, source.stretch.clone());
        project.apply(
            DUST.number,
            Dust.id(),
            &Dust.history_label(source.image(), &params),
            params.clone(),
            shown,
            started.elapsed().as_millis() as u64,
        );
        state.record(project)
    };
    if let Some(bench) = state.dust.write().expect("verrou").bench.as_mut() {
        bench.applied = params;
        bench.start = bench.session.clone();
        bench.undo.clear();
    }
    Ok(view)
}

/// Présentation de l'image à l'étape, la même pour l'avant et l'après.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Display {
    Color,
    Mono,
    Sky,
}

pub async fn render(
    state: &AppState,
    display: Display,
    after: bool,
    raw: bool,
    region: Region,
) -> Result<Response, UiMessage> {
    let desk = state.dust.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let desk = desk.read().expect("verrou");
        let bench = desk.bench.as_ref().ok_or_else(missing)?;
        let pyramid = if after { &bench.result } else { &bench.source.pyramid };
        let stretch = if raw { &bench.source.raw } else { &bench.source.stretch };
        Ok(Response::new(match display {
            Display::Color => hp_preview::render(pyramid, stretch, region),
            Display::Mono => render_stretched_with(pyramid, stretch, region, |[r, g, b]| {
                [0.2126 * r + 0.7152 * g + 0.0722 * b; 3]
            }),
            Display::Sky => render_pixels(pyramid, region, |x, y, _| [bench.sky.tone(after, x, y); 3]),
        }))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
#[path = "../../../crates/hp-dust-detect/tests/common/mod.rs"]
mod common;

#[cfg(test)]
pub(crate) mod tests {
    use super::common::{H, W, scene};
    use super::*;
    use crate::project::Identity;
    use hp_analyze::ImageType;
    use hp_core::ObjectKind;
    use tauri::async_runtime::block_on;

    const DARK: (f64, f64, f64, f64) = (260.0, 300.0, 60.0, -0.03);
    const PALE: (f64, f64, f64, f64) = (690.0, 520.0, 84.0, -0.012);
    const BRIGHT: (f64, f64, f64, f64) = (690.0, 520.0, 84.0, 0.028);

    pub(crate) fn state() -> AppState {
        state_of(&[DARK, PALE])
    }

    fn state_of(traces: &[(f64, f64, f64, f64)]) -> AppState {
        let (_, dusty) = scene(traces);
        let image = Image::from_planes(W, H, 3, dusty).unwrap();
        let mut project = Project::open("NGC 6960".into(), image);
        project.confirm(Identity {
            filter_choice: None,
            object: "NGC 6960".into(),
            object_kind: ObjectKind::Nebula,
            image_type: ImageType::Osc,
        });
        project.skip(2).unwrap();
        let state = AppState::default();
        state.record(&project);
        *state.project.write().unwrap() = Some(project);
        state
    }

    pub(crate) fn look(state: &AppState, what: Search) -> View {
        block_on(search(what, state, Job::new())).unwrap()
    }

    pub(crate) fn edit(state: &AppState, edit: Edit) -> Edited {
        state.dust.write().unwrap().bench.as_mut().unwrap().edit(edit)
    }

    fn adjust(id: usize, power: u32, radius: Option<f64>, keep: bool) -> Edit {
        Edit::Adjust {
            id,
            power,
            soft: tuning::SOFT,
            x: None,
            y: None,
            radius,
            keep,
        }
    }

    fn shown(state: &AppState) -> Arc<Pyramid> {
        state.dust.read().unwrap().bench.as_ref().unwrap().result.clone()
    }

    fn current(state: &AppState) -> Arc<Shown> {
        state.project.read().unwrap().as_ref().unwrap().current.clone()
    }

    fn recipe(state: &AppState) -> Params {
        let guard = state.project.read().unwrap();
        guard.as_ref().unwrap().recipe.entries().last().unwrap().params.clone()
    }

    #[test]
    fn the_preview_the_project_and_the_recipe_give_the_same_pixels() {
        let state = state();
        let original = current(&state);
        let view = look(&state, Search::Open);
        assert_eq!(view.zones.len(), 2);
        assert!(!view.changed && !view.can_undo && view.zones.iter().all(|z| z.enabled));
        // Un essai se voit, mais ne se garde pas.
        let trial = edit(&state, adjust(1, 40, None, false));
        assert_eq!((trial.view.zones[0].power, trial.view.changed), (40, false));
        assert!(edit(&state, adjust(1, 70, None, true)).view.changed);
        edit(&state, adjust(2, 100, Some(80.0), true));
        edit(&state, adjust(2, 20, None, false));

        block_on(apply(&state)).unwrap();
        let params = recipe(&state);
        assert_eq!(params["zones"][0]["controls"]["power"], 70);
        let replayed = Dust.run(original.image(), &params, &Job::new()).unwrap();
        assert!(current(&state).image() == &replayed);
        assert!(current(&state).pyramid.levels() == Pyramid::build(replayed.clone(), 1024).levels());

        // Le projet garde ses pixels pendant un nouveau réglage, puis après son abandon.
        let view = look(&state, Search::Open);
        assert!(!view.changed && !view.can_undo);
        assert!(edit(&state, Edit::Enable { id: 1, on: false }).view.changed);
        assert!(shown(&state).full() != &replayed && current(&state).image() == &replayed);
        assert!(!look(&state, Search::Discard).changed);
        assert!(shown(&state).full() == &replayed);

        // Réouverture sans rien en mémoire, comme au prochain lancement.
        *state.dust.write().unwrap() = Desk::default();
        let view = look(&state, Search::Open);
        assert!(!view.changed && view.zones[0].power == 70);
        assert!(shown(&state).full() == &replayed);
        assert!(!edit(&state, adjust(1, 55, None, true)).view.zones.is_empty());
        block_on(apply(&state)).unwrap();
        let replayed = Dust.run(original.image(), &recipe(&state), &Job::new()).unwrap();
        assert!(current(&state).image() == &replayed);
    }

    #[test]
    fn leaving_the_step_keeps_the_settings_and_every_change_can_be_undone() {
        let state = state();
        let start = look(&state, Search::Open);
        let untouched = shown(&state).full().clone();
        edit(&state, adjust(1, 60, None, true));
        edit(&state, Edit::EnableAll { on: false });
        assert!(shown(&state).full() == current(&state).image());
        // Sans changement réel, rien à annuler de plus.
        edit(&state, Edit::Enable { id: 1, on: false });
        let draft = put_away(state.dust.write().unwrap().bench.take().unwrap());
        state.dust.write().unwrap().draft = Some(draft);
        let view = look(&state, Search::Open);
        assert!(view.changed && view.zones.iter().all(|z| !z.enabled) && view.zones[0].power == 60);
        assert!(edit(&state, Edit::Undo).view.zones.iter().all(|z| z.enabled));
        let view = edit(&state, Edit::Undo).view;
        assert_eq!(view, start);
        assert!(shown(&state).full() == &untouched);
        // Une sélection vide ne s'applique pas.
        edit(&state, Edit::EnableAll { on: false });
        assert!(block_on(apply(&state)).is_err());
        assert!(!look(&state, Search::Automatic).changed);
    }

    #[test]
    fn ticking_everything_leaves_the_suggestions_to_be_checked() {
        let couple = |x, y, dark: f64, bright| [(x, y, 60.0, -dark), (x + 210.0, y + 40.0, 60.0, bright)];
        let traces = [
            couple(200.0, 200.0, 0.03, 0.03),
            couple(620.0, 250.0, 0.03, 0.03),
            couple(300.0, 600.0, 0.0026, 0.0014),
        ];
        let state = state_of(&traces.concat());
        let start = look(&state, Search::Open);
        let ids: Vec<usize> = start.zones.iter().filter(|z| z.suggested).map(|z| z.id).collect();
        assert!(!ids.is_empty());
        edit(&state, Edit::EnableAll { on: false });
        let all = edit(&state, Edit::EnableAll { on: true }).view;
        assert!(all.zones.iter().all(|z| z.enabled != z.suggested));
        // Une fois cochées, les suggestions sont des points comme les autres.
        for id in ids {
            edit(&state, Edit::Enable { id, on: true });
        }
        let ticked = edit(&state, Edit::EnableAll { on: true }).view;
        assert!(ticked.zones.iter().all(|z| z.enabled && !z.suggested));
        let none = edit(&state, Edit::EnableAll { on: false }).view;
        assert!(none.zones.iter().all(|z| !z.enabled));
    }

    #[test]
    fn a_halo_waits_for_the_user_to_tick_it() {
        let state = state_of(&[DARK, BRIGHT]);
        let view = look(&state, Search::Open);
        let [dark, bright] = &view.zones[..] else {
            panic!("{} points", view.zones.len())
        };
        assert!((dark.kind, dark.enabled, dark.suggested) == ("dark", true, false));
        assert!((bright.kind, bright.enabled, bright.suggested) == ("bright", false, true));
        let view = edit(
            &state,
            Edit::Enable {
                id: bright.id,
                on: true,
            },
        )
        .view;
        assert!(view.zones.iter().all(|z| z.enabled && !z.suggested));
    }

    #[test]
    fn one_click_measures_a_ring_or_explains_why_not() {
        let state = state();
        look(&state, Search::Open);
        edit(&state, Edit::Enable { id: 1, on: false });
        let known = edit(&state, Edit::Mark { x: 262.0, y: 296.0 });
        assert!(matches!(known.notice, Some(Notice::Known { id: 1, .. })));
        // Ciel sans anneau : point décoché, à vérifier, puis retiré.
        let blank = edit(&state, Edit::Mark { x: 250.0, y: 700.0 });
        assert_eq!(
            blank.notice,
            Some(Notice::Manual {
                id: 3,
                name: "A".into()
            })
        );
        let point = &blank.view.zones[2];
        assert!(!point.enabled && point.removable && blank.view.changed);
        let refused = edit(&state, Edit::Mark { x: 1.0, y: 1.0 });
        assert!(matches!(refused.notice, Some(Notice::Refused { .. })));
        assert_eq!(refused.view.zones.len(), 3);
        let text = serde_json::to_value(&refused.notice).unwrap();
        assert!(text["kind"] == "refused" && text["reason"].is_string(), "{text}");
        let view = look(&state, Search::Diffuse { on: true });
        assert!(view.diffuse && view.zones.iter().any(|z| z.name == "A" && !z.enabled));
        let id = view.zones.iter().find(|z| z.name == "A").unwrap().id;
        assert!(
            edit(&state, Edit::Remove { id })
                .view
                .zones
                .iter()
                .all(|z| !z.removable)
        );
    }

    #[test]
    fn an_unticked_point_no_longer_blocks_another_one() {
        let state = state();
        let start = look(&state, Search::Open);
        let pale = &start.zones[1];
        assert!(start.zones.iter().all(|z| z.enabled && !z.blocked));
        // Agrandir une ombre jusqu'à l'autre : refusé, puis possible une fois l'autre décochée.
        let wide = |keep| Edit::Adjust {
            id: 2,
            power: 100,
            soft: tuning::SOFT,
            x: Some(pale.x - 30.0),
            y: Some(pale.y - 15.0),
            radius: Some(320.0),
            keep,
        };
        let refused = edit(&state, wide(true));
        assert!(matches!(
            refused.notice,
            Some(Notice::Refused {
                why: Refusal::Overlap { .. }
            })
        ));
        edit(&state, Edit::Enable { id: 1, on: false });
        let moved = edit(&state, wide(true));
        assert_eq!((moved.notice, moved.view.zones[1].radius), (None, 320.0));
        assert!(moved.view.zones[0].blocked);
        // Recocher l'ombre s'explique, et « Tout cocher » la laisse de côté.
        let again = edit(&state, Edit::Enable { id: 1, on: true });
        assert!(matches!(
            again.notice,
            Some(Notice::Refused {
                why: Refusal::Overlap { .. }
            })
        ));
        assert_eq!(edit(&state, Edit::EnableAll { on: true }).view, moved.view);
        // Un essai sur le point décoché ne corrige pas deux fois les mêmes pixels.
        let trial = edit(&state, adjust(1, 40, None, false));
        assert!(matches!(trial.notice, Some(Notice::Refused { .. })));
        block_on(apply(&state)).unwrap();
        let source = with_project(&state, |p| Ok(p.source(DUST.number))).unwrap();
        let replayed = Dust.run(source.image(), &recipe(&state), &Job::new()).unwrap();
        assert!(current(&state).image() == &replayed);
    }

    #[test]
    fn a_stopped_search_leaves_nothing_behind() {
        let state = state();
        let inputs = with_project(&state, |p| inputs(&state, p)).unwrap();
        let job = Job::new();
        job.cancel();
        assert!(search_now(&state.dust, Search::Open, inputs, &job).is_err());
        assert!(state.dust.read().unwrap().bench.is_none());
        assert!(block_on(apply(&state)).is_err());
    }
}
