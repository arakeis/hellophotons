//! Application HelloPhotons : les commandes que l'interface peut appeler.
//!
//! Parallèle PHP : chaque `#[tauri::command]` est comme une action de contrôleur.
//! L'interface l'appelle par son nom, avec des paramètres, et reçoit une réponse.
//! Les aperçus sont renvoyés en **octets bruts** (pas de JSON) : c'est beaucoup plus rapide.
//!
//! Les calculs longs tournent hors du fil de l'interface (`spawn_blocking`) : l'écran ne gèle jamais.

mod annotation;
mod astrometry;
pub mod batch;
mod color_preview;
mod diagnostics;
mod dust;
mod dust_share;
mod executable_consent;
mod filters;
mod finishing;
mod gaia;
mod graxpert;
pub mod laboratory;
mod locks;
mod native_message;
mod noise_apply;
mod noise_preview;
mod optics;
mod planetary;
mod power;
mod project;
mod project_files;
mod quality;
mod rc_astro;
mod recipe_sd;
mod sharp_preview;
mod sky_catalog;
mod stacking;
mod star_layers;
mod starnet;
mod version_notice;

use crate::locks::{RecoverMutex, RecoverRwLock};
use hp_core::UiMessage;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};
use std::time::Instant;

use hp_core::{Job, Params, Process, ProcessError};
use hp_io::ExportFormat;
use hp_preview::{Region, render};
use hp_process::Registry;
use hp_process::boost::{BoostEdit, BoostParams};
use hp_process::color;
use hp_process::gradient::{self, GradientAnalysis, GradientParams};
use hp_process::green::{self, Green};
use project::{Identity, Project, ProjectView, Shown, run_step as compute_step};
use serde::{Deserialize, Serialize};
use tauri::ipc::{Channel, Response};
use tauri::{Manager, PhysicalPosition, PhysicalSize, State, WebviewWindow};

/// État partagé entre les commandes.
struct AppState {
    filters: filters::Library,
    catalog_root: Option<PathBuf>,
    gaia_cache_root: Option<PathBuf>,
    registry: Registry,
    timeline: Mutex<project::file::Timeline>,
    /// Le projet ouvert. `RwLock` : plusieurs aperçus peuvent être lus en même temps.
    project: RwLock<Option<Project>>,
    /// Numéro du projet ouvert : un calcul lancé sur un projet refermé entre-temps est ignoré.
    generation: Mutex<u64>,
    /// Le calcul en cours, pour pouvoir l'annuler.
    running: Mutex<Option<Arc<Job>>>,
    external_status: RwLock<rc_astro::Status>,
    graxpert_status: RwLock<graxpert::Status>,
    starnet: RwLock<Option<starnet::Installation>>,
    starnet_root: Option<PathBuf>,
    starnet_check: Mutex<()>,
    starnet_download: Mutex<Option<Arc<Job>>>,
    finishing: Arc<finishing::Cache>,
    dust: dust::Shared,
    finish_revision: std::sync::atomic::AtomicU64,
    external_revision: std::sync::atomic::AtomicU64,
    external_runner: Arc<hp_external::Runner>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            filters: filters::Library::default(),
            catalog_root: None,
            gaia_cache_root: None,
            registry: Registry::new(),
            timeline: Mutex::default(),
            project: RwLock::default(),
            generation: Mutex::default(),
            running: Mutex::default(),
            external_status: RwLock::default(),
            graxpert_status: RwLock::default(),
            starnet: RwLock::default(),
            starnet_root: None,
            starnet_check: Mutex::default(),
            starnet_download: Mutex::default(),
            finishing: Arc::default(),
            dust: Arc::default(),
            finish_revision: Default::default(),
            external_revision: Default::default(),
            external_runner: Arc::default(),
        }
    }
}

impl AppState {
    fn record(&self, project: &Project) -> ProjectView {
        let mut timeline = self.timeline.acquire();
        timeline.record(project);
        timeline.view(project, &self.registry)
    }

    fn graxpert_cli(&self, noise: bool) -> Option<rc_astro::Cli> {
        self.graxpert_status.read_safe().cli(noise)
    }
    fn noise_cli(&self) -> Option<rc_astro::Cli> {
        self.external_status.read_safe().cli(rc_astro::Tool::Noise)
    }
}

#[tauri::command(rename = "external_tools")]
async fn external_tools_ipc(
    path: Option<PathBuf>,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<rc_astro::Status, tauri::ipc::InvokeError> {
    let result = async {
        let choice = match path {
            Some(path) if rc_astro::executable_matches(&path) => {
                executable_consent::allowed(&app, executable_consent::Tool::RcAstro, &path)
                    .map(Some)
                    .ok_or(path)
            }
            other => Ok(other),
        };
        external_tools(choice, state).await
    }
    .await;
    native_messages.reply(result)
}

/// `Err` désigne un programme qui doit d'abord être choisi dans la fenêtre du système.
async fn external_tools(
    choice: Result<Option<PathBuf>, PathBuf>,
    state: State<'_, AppState>,
) -> Result<rc_astro::Status, UiMessage> {
    use std::sync::atomic::Ordering;
    let revision = state.external_revision.fetch_add(1, Ordering::SeqCst) + 1;
    let status = tauri::async_runtime::spawn_blocking(move || choice.map_or_else(rc_astro::unchosen, rc_astro::probe))
        .await
        .map_err(|error| error.to_string())?;
    let mut project = state.project.write_safe();
    if state.external_revision.load(Ordering::SeqCst) != revision {
        return Err(UiMessage::new(
            "error.external.checkSuperseded",
            "Une vérification plus récente a été lancée.",
        ));
    }
    if let Some(project) = project.as_mut() {
        project.optics_cli = status.cli(rc_astro::Tool::Correct);
        project.star_engine_available = status.stars.available || state.starnet.read_safe().is_some();
    }
    *state.external_status.write_safe() = status.clone();
    Ok(status)
}

#[tauri::command(rename = "external_optics_step")]
fn external_optics_step_ipc(
    state: State<'_, AppState>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<Option<project::StepView>, tauri::ipc::InvokeError> {
    native_messages.reply(external_optics_step(state))
}

fn external_optics_step(state: State<'_, AppState>) -> Result<Option<project::StepView>, UiMessage> {
    with_project(&state, |p| Ok(p.optics_step(&state.registry)))
}

#[tauri::command]
fn external_diagnostic(
    state: State<'_, AppState>,
    native_messages: native_message::NativeMessages,
) -> serde_json::Value {
    if native_messages.structured() {
        serde_json::json!(state.external_runner.diagnostic_message())
    } else {
        serde_json::json!(state.external_runner.diagnostic())
    }
}

#[tauri::command]
fn updater_configured(app: tauri::AppHandle) -> bool {
    should_enable_updater(&app)
}

fn should_enable_updater<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> bool {
    // L’AppImage est le paquet de mise à jour Linux. Un .deb suit le gestionnaire de paquets.
    #[cfg(target_os = "linux")]
    if app.env().appimage.is_none() {
        return false;
    }
    let Some(settings) = app.config().plugins.0.get("updater") else {
        return false;
    };
    let Ok(config) = serde_json::from_value::<tauri_plugin_updater::Config>(settings.clone()) else {
        return false;
    };
    !config.pubkey.trim().is_empty()
        && !config.dangerous_insecure_transport_protocol
        && !config.dangerous_accept_invalid_certs
        && !config.dangerous_accept_invalid_hostnames
        && !config.endpoints.is_empty()
        && config.endpoints.iter().all(|url| {
            url.scheme() == "https" && url.host_str().is_some() && url.username().is_empty() && url.password().is_none()
        })
}

fn register_updater<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> tauri::Result<()> {
    if should_enable_updater(app) {
        app.plugin(tauri_plugin_updater::Builder::new().build())?;
    }
    Ok(())
}

#[cfg(all(test, target_os = "macos"))]
mod updater_startup {
    use super::*;
    use tauri::test::{mock_builder, mock_context, noop_assets};

    #[test]
    fn unsigned_build_starts_without_an_updater_configuration() {
        let context = mock_context(noop_assets());
        let app = mock_builder().build(context).unwrap();
        register_updater(app.handle()).unwrap();
        assert!(!should_enable_updater(app.handle()));
    }

    #[test]
    fn signed_configuration_registers_the_plugin() {
        use tauri_plugin_updater::UpdaterExt;

        let mut context = mock_context(noop_assets());
        context.config_mut().plugins.0.insert(
            "updater".into(),
            serde_json::json!({
                "pubkey": "cle-de-test",
                "endpoints": ["https://example.test/latest.json"],
                "requireSignedVersion": true,
            }),
        );
        let app = mock_builder().build(context).unwrap();
        register_updater(app.handle()).unwrap();
        assert!(should_enable_updater(app.handle()));
        assert!(
            app.updater_builder()
                .executable_path("/tmp/HelloPhotons.app/Contents/MacOS/hellophotons")
                .build()
                .is_ok()
        );
    }
}

/// Ce que l'interface reçoit après l'ouverture : le projet et les temps mesurés.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Opened {
    project: ProjectView,
    read_ms: f64,
    prepare_ms: f64,
    analyze_ms: f64,
    solve_on_open: bool,
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

/// Lit (ou crée) une image hors du fil de l'interface, puis l'installe comme projet courant.
async fn open_with(
    name: String,
    state: &AppState,
    try_astrometry: bool,
    from_stack: Option<hp_analyze::filter::FilterChoice>,
    load: impl FnOnce() -> Result<hp_io::ImageFile, UiMessage> + Send + 'static,
) -> Result<Opened, UiMessage> {
    let (mut project, read_ms, prepare_ms, analyze_ms) = tauri::async_runtime::spawn_blocking(move || {
        let t = Instant::now();
        let file = load()?;
        let read_ms = ms(t);
        let t = Instant::now();
        let analysis = hp_analyze::analyze(&file.image, &file.header, &file.properties);
        let analyze_ms = ms(t);
        let t = Instant::now();
        let mut p = Project::open(name, file.image);
        p.record_load((read_ms + analyze_ms + ms(t)) as u64);
        p.header = file.header;
        p.analysis = Some(analysis);
        if let Some(wcs) = hp_analyze::wcs::Wcs::from_header(&p.header) {
            p.set_wcs(wcs);
        }
        Ok::<_, UiMessage>((p, read_ms, ms(t), analyze_ms))
    })
    .await
    .map_err(|e| e.to_string())??;
    if let Some(choice) = from_stack {
        // Le FILTER du FITS empilé est un libellé de groupe. Il ne doit pas
        // réinterpréter un choix antérieur à partir du catalogue installé.
        if let Some(a) = project.analysis.as_mut()
            && let Some(sim) = a.image_type.similarity
            && !matches!(hp_analyze::filter::normalize(&choice.raw).as_str(), "hoo" | "sho")
        {
            a.image_type = hp_analyze::image_type::decide(sim, None);
        }
        project.filter_proposal = Some(choice);
    } else {
        state.filters.propose(&mut project);
    }
    let solve_on_open =
        try_astrometry && project.wcs.is_none() && (astrometry::bundled().is_some() || astrometry::locate().is_some());
    let mut guard = state.project.write_safe();
    let external = state.external_status.read_safe();
    project.optics_cli = external.cli(rc_astro::Tool::Correct);
    project.star_engine_available = external.stars.available || state.starnet.read_safe().is_some();
    state.timeline.acquire().clear();
    let view = state.record(&project);
    *guard = Some(project);
    *state.generation.acquire() += 1;
    Ok(Opened {
        project: view,
        read_ms,
        prepare_ms,
        analyze_ms,
        solve_on_open,
    })
}

/// Ouvre un fichier FITS, XISF ou TIFF (le format est choisi d'après l'extension).
#[tauri::command(rename = "open_image")]
async fn open_image_ipc(
    path: PathBuf,
    stack_input: Option<stacking::StackInput>,
    state: State<'_, AppState>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<Opened, tauri::ipc::InvokeError> {
    native_messages.reply(open_image(path, stack_input, state).await)
}

async fn open_image(
    path: PathBuf,
    stack_input: Option<stacking::StackInput>,
    state: State<'_, AppState>,
) -> Result<Opened, UiMessage> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let solve = stack_input.is_none()
        || std::env::var_os("HP_AUTOTEST").is_none()
        || std::env::var("HP_UI_STACK").as_deref() == Ok("solve");
    let from_stack = stack_input.as_ref().and_then(|input| input.filter_choice.clone());
    open_with(name, &state, solve, from_stack, move || {
        if let Some(input) = stack_input {
            return input.read(&path);
        }
        hp_io::read_image(&path).map_err(UiMessage::from)
    })
    .await
}

/// Lit le projet ouvert, ou renvoie une erreur s'il n'y en a pas.
fn with_project<T>(state: &AppState, f: impl FnOnce(&Project) -> Result<T, UiMessage>) -> Result<T, UiMessage> {
    let guard = state.project.read_safe();
    f(guard
        .as_ref()
        .ok_or(UiMessage::new("error.project.noImage", "aucune image ouverte"))?)
}

/// Enregistre l'image courante en XISF ou en FITS (d'après l'extension), avec ses mots-clés.
#[tauri::command(rename = "save_image")]
async fn save_image_ipc(
    path: PathBuf,
    finish: Option<FinishExport>,
    state: State<'_, AppState>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<(), tauri::ipc::InvokeError> {
    native_messages.reply(save_image(path, finish, &state).await)
}

async fn save_image(path: PathBuf, finish: Option<FinishExport>, state: &AppState) -> Result<(), UiMessage> {
    let finish = finish.unwrap_or_default();
    let (source, header) = with_project(state, |p| {
        Ok((annotation::Source::from_project(p, finish.stars_v2)?, p.header.clone()))
    })?;
    tauri::async_runtime::spawn_blocking(move || hp_io::save_image(&path, &finish.primary_image(&source), &header))
        .await
        .map_err(UiMessage::unknown)?
        .map_err(UiMessage::from)
}

/// Ce que l'interface reçoit après un export : les fichiers créés et le projet à jour.
#[derive(Serialize)]
struct Exported {
    files: Vec<String>,
    project: ProjectView,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct FinishExport {
    stars_amount: Option<u8>,
    stars_size: Option<u8>,
    stars_v2: Option<star_layers::StarFinish>,
    annotation: Option<annotation::Options>,
}

impl FinishExport {
    /// Même image principale pour Enregistrer l’image et Exporter. Sans calque
    /// ni annotation, éviter de dupliquer le tableau de pixels en mémoire.
    fn primary_image<'a>(&self, source: &'a annotation::Source) -> std::borrow::Cow<'a, hp_core::Image> {
        let options = self.annotation.clone().unwrap_or_default().drawn();
        if source.layers.is_none() && !options.overlays() {
            return std::borrow::Cow::Borrowed(source.image.image());
        }
        std::borrow::Cow::Owned(source.rasterize(
            &options,
            self.stars_amount.unwrap_or(100),
            self.stars_size.unwrap_or(100),
        ))
    }
}

/// Étape 10 : exporte l'image courante dans les formats choisis.
/// `base` : dossier + nom choisis par l'utilisateur, sans extension. `recipe` : écrit aussi
/// `base.recette.json`, la liste des étapes et de leurs réglages.
#[tauri::command(rename = "export_image")]
async fn export_image_ipc(
    base: PathBuf,
    formats: Vec<ExportFormat>,
    jpeg_quality: u8,
    recipe: bool,
    finish: Option<FinishExport>,
    state: State<'_, AppState>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<Exported, tauri::ipc::InvokeError> {
    native_messages.reply(export_image(base, formats, jpeg_quality, recipe, finish, state).await)
}

async fn export_image(
    base: PathBuf,
    formats: Vec<ExportFormat>,
    jpeg_quality: u8,
    recipe: bool,
    finish: Option<FinishExport>,
    state: State<'_, AppState>,
) -> Result<Exported, UiMessage> {
    if formats.is_empty() {
        return Err(UiMessage::new("error.export.noFormat", "aucun format choisi"));
    }
    let finish = finish.unwrap_or_default();
    let (source, header, mut snapshot, generation) = with_project(&state, |p| {
        Ok((
            annotation::Source::from_project(p, finish.stars_v2)?,
            p.header.clone(),
            p.clone(),
            *state.generation.acquire(),
        ))
    })?;
    let annotation = finish.annotation.clone().unwrap_or_default();
    let t = Instant::now();
    let mix = serde_json::json!({"jpegQuality":jpeg_quality.clamp(1,100),"wcs":source.wcs,"starsAmount":finish.stars_amount.unwrap_or(100),"starsSize":finish.stars_size.unwrap_or(100),"starsV2":finish.stars_v2,"annotation":annotation});
    let recorded = mix.clone();
    let fmts = formats.clone();
    let (mut paths, export_entry) = tauri::async_runtime::spawn_blocking(move || {
        let amount = finish.stars_amount.unwrap_or(100);
        let size = finish.stars_size.unwrap_or(100);
        let clean_options = annotation::Options::default();
        let painted = finish.primary_image(&source);
        let mut paths =
            hp_io::export(&base, &painted, &header, &fmts, jpeg_quality.clamp(1, 100)).map_err(UiMessage::from)?;
        if !annotation.clean_only && annotation.overlays() && annotation.clean_copy {
            let clean = source.rasterize(&clean_options, amount, size);
            let mut clean_base = base.clone().into_os_string();
            clean_base.push("-sans-annotations");
            paths.extend(
                hp_io::export(
                    &PathBuf::from(clean_base),
                    &clean,
                    &header,
                    &fmts,
                    jpeg_quality.clamp(1, 100),
                )
                .map_err(UiMessage::from)?,
            );
        }
        let duration = t.elapsed().as_millis() as u64;
        snapshot.export_measured(
            &fmts,
            &paths
                .iter()
                .map(|p| p.to_string_lossy().into_owned())
                .collect::<Vec<_>>(),
            duration,
            &painted,
        );
        snapshot.record_finish(recorded);
        if recipe {
            let mut p = base.into_os_string();
            p.push(".recette.json");
            std::fs::write(&p, snapshot.recipe.to_json()).map_err(|e| e.to_string())?;
            paths.push(PathBuf::from(p));
        }
        Ok::<_, UiMessage>((paths, snapshot.recipe.entries().last().expect("export").clone()))
    })
    .await
    .map_err(|e| e.to_string())??;
    let files: Vec<String> = paths.drain(..).map(|p| p.to_string_lossy().into_owned()).collect();
    let mut guard = state.project.write_safe();
    let project = guard
        .as_mut()
        .ok_or(UiMessage::new("error.project.noImage", "aucune image ouverte"))?;
    if generation != *state.generation.acquire() {
        return Err(UiMessage::new(
            "error.export.projectChanged",
            "Projet changé pendant l’export.",
        ));
    }
    project.recipe.push(export_entry);
    Ok(Exported {
        files,
        project: state.record(project),
    })
}

/// Valide l'identification de l'étape 1.
#[tauri::command(rename = "confirm_identification")]
fn confirm_identification_ipc(
    identity: Identity,
    state: State<'_, AppState>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<ProjectView, tauri::ipc::InvokeError> {
    native_messages.reply(confirm_identification(identity, state))
}

fn confirm_identification(identity: Identity, state: State<'_, AppState>) -> Result<ProjectView, UiMessage> {
    if identity.filter_choice.as_ref().is_some_and(|c| {
        !c.valid_snapshot() || c.confirmed && (c.name.chars().count() > 66 || c.name.chars().any(char::is_control))
    }) {
        return Err(UiMessage::new(
            "error.filter.name",
            "Utilise au plus 66 caractères, sans caractère de contrôle.",
        ));
    }

    let mut guard = state.project.write_safe();
    let project = guard
        .as_mut()
        .ok_or(UiMessage::new("error.project.noImage", "aucune image ouverte"))?;
    project.confirm(identity);
    Ok(state.record(project))
}

#[tauri::command]
fn change_color_filter(
    choice: hp_analyze::filter::FilterChoice,
    state: State<'_, AppState>,
) -> Result<ProjectView, UiMessage> {
    let running = state.running.acquire();
    if running.is_some() {
        return Err(UiMessage::new("error.operation.busy", "Un calcul est déjà en cours."));
    }
    let mut guard = state.project.write_safe();
    let project = guard
        .as_mut()
        .ok_or(UiMessage::new("error.project.noImage", "aucune image ouverte"))?;
    project.change_color_filter(choice)?;
    Ok(state.record(project))
}

/// Cherche un objet dans le catalogue intégré (quand l'utilisateur corrige le nom).
#[tauri::command]
fn lookup_object(text: String) -> Option<serde_json::Value> {
    let object = hp_analyze::lookup(&text).map(hp_analyze::ObjectMatch::from)?;
    native_message::object_view(&object).ok()
}

#[tauri::command(rename = "draft_source_key")]
fn draft_source_key_ipc(
    step: u8,
    state: State<'_, AppState>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<String, tauri::ipc::InvokeError> {
    native_messages.reply(draft_source_key(step, state))
}

fn draft_source_key(step: u8, state: State<'_, AppState>) -> Result<String, UiMessage> {
    with_project(&state, |p| {
        Ok(format!(
            "{}:{step}:{:p}",
            *state.generation.acquire(),
            Arc::as_ptr(&p.source(step).pyramid)
        ))
    })
}

/// Réglages par défaut d'une étape (affichés dans les options avancées).
/// `linked` : pour l'étirement, faux = chaque couleur a ses propres réglages (bi-bande).
// Hors du fil principal : l'image témoin de l'étirement peut demander une seconde de calcul.
#[tauri::command(rename = "default_params", async)]
fn default_params_ipc(
    step: u8,
    linked: Option<bool>,
    automatic: Option<bool>,
    recorded: Option<bool>,
    state: State<'_, AppState>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<Params, tauri::ipc::InvokeError> {
    if recorded == Some(true) {
        let history = state.timeline.acquire();
        return native_messages.reply(
            history
                .snapshot(step)
                .ok_or_else(|| {
                    UiMessage::new(
                        "error.history.snapshotUnavailable",
                        "Aucun instantané disponible pour cette action.",
                    )
                })
                .and_then(|p| {
                    if automatic == Some(true) {
                        p.suggested_params(step, linked, &state.registry)
                    } else {
                        p.default_params(step, linked, &state.registry)
                    }
                }),
        );
    }
    native_messages.reply(default_params(step, linked, automatic, state))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RecordedStepSettings {
    project: ProjectView,
    params: Params,
    index: usize,
    dust: Option<dust::View>,
}

/// Ouvrir les réglages historiques ne modifie aucun traitement actif.
#[tauri::command(rename = "recorded_step_settings")]
fn recorded_step_settings_ipc(
    step: u8,
    state: State<'_, AppState>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<RecordedStepSettings, tauri::ipc::InvokeError> {
    native_messages.reply((|| {
        let history = state.timeline.acquire();
        let mut p = history
            .snapshot(step)
            .map(std::borrow::Cow::into_owned)
            .ok_or_else(|| {
                UiMessage::new(
                    "error.history.snapshotUnavailable",
                    "Aucun instantané disponible pour cette action.",
                )
            })?;
        project::file::configure(&mut p, &state);
        let entry = p
            .recipe
            .entries()
            .iter()
            .rev()
            .find(|e| e.step == step && e.action == hp_core::Action::Applied)
            .ok_or_else(|| UiMessage::new("error.step.appliedSettingsMissing", "réglages appliqués introuvables"))?;
        let params = if step == 12 {
            entry.params.clone()
        } else {
            p.default_params(step, None, &state.registry)?
        };
        Ok(RecordedStepSettings {
            project: p.view(&state.registry),
            index: p.recipe.entries().len(),
            dust: (step == 12).then(|| dust::recorded_view(&params)).transpose()?,
            params,
        })
    })())
}

fn default_params(
    step: u8,
    linked: Option<bool>,
    automatic: Option<bool>,
    state: State<'_, AppState>,
) -> Result<Params, UiMessage> {
    if step == 7 {
        // Mesurer l'image témoin sans bloquer le projet. Le résultat reste en mémoire pour la suite.
        let basis = with_project(&state, |p| {
            let proposes = automatic == Some(true) || linked.is_some() || !p.can_adjust(step);
            Ok(proposes.then(|| p.stretch_basis(p.source(step))))
        })?;
        if let Some(basis) = basis {
            basis.prepare(&Job::new()).map_err(UiMessage::from)?;
        }
    }
    with_project(&state, |p| {
        if automatic == Some(true) {
            p.suggested_params(step, linked, &state.registry)
        } else {
            p.default_params(step, linked, &state.registry)
        }
    })
}

/// Ce que l'interface reçoit pour l'aperçu d'un étirement : la courbe et les histogrammes.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CurvePreview {
    /// La courbe moyenne des canaux, sur 256 points de 0 à 1.
    curve: Vec<f32>,
    /// Histogrammes de la luminance, avant et après (256 cases).
    before: Vec<u32>,
    after: Vec<u32>,
    /// Forme de l'histogramme après : sommet, droiture de la pente, second pic.
    shape: hp_analyze::Shape,
    sky_reference: Option<f64>,
    /// Part des pixels de l’échantillon au noir sur tous les canaux, avant quantification.
    black_fraction: Option<f64>,
}

/// Aperçu en direct : la courbe de l'étape est appliquée à l'affichage, sans recalculer l'image.
#[tauri::command(rename = "preview_step")]
async fn preview_step_ipc(
    step: u8,
    params: Params,
    display: Option<bool>,
    state: State<'_, AppState>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<CurvePreview, tauri::ipc::InvokeError> {
    native_messages.reply(preview_step(step, params, display, state).await)
}

async fn preview_step(
    step: u8,
    params: Params,
    display: Option<bool>,
    state: State<'_, AppState>,
) -> Result<CurvePreview, UiMessage> {
    let (shown, generation) = with_project(&state, |p| {
        p.can_run(step)?;
        Ok((p.source(step), *state.generation.acquire()))
    })?;
    let process = state
        .registry
        .for_step(step)
        .ok_or(UiMessage::new("error.step.unavailable", "étape pas encore disponible"))?;
    let source = shown.clone();
    let settings = params.clone();
    let (curves, preview) = tauri::async_runtime::spawn_blocking(move || {
        let img = shown.image();
        let curves = process
            .curves(img, &params)
            .map_err(UiMessage::from)?
            .ok_or(UiMessage::new(
                "error.preview.liveUnavailable",
                "cette étape n'a pas d'aperçu en direct",
            ))?;
        // Les réglages ont déjà été validés par le moteur lors du calcul des courbes.
        let ghs = if step == 7 {
            Some(hp_process::ghs::GhsParams::deserialize(&params).map_err(|e| e.to_string())?)
        } else {
            None
        };
        let mut preview = curve_preview(img, &curves, ghs.as_ref());
        if step == 7 {
            preview.sky_reference = hp_process::ghs::sky_reference(img, &params);
        }
        Ok::<_, UiMessage>((curves, preview))
    })
    .await
    .map_err(|e| e.to_string())??;
    let mut guard = state.project.write_safe();
    if *state.generation.acquire() == generation
        && let Some(p) = guard.as_mut()
        && p.can_run(step).is_ok()
        && Arc::ptr_eq(&source, &p.source(step))
    {
        let curve = hp_preview::DisplayStretch::from_curves(&curves);
        if display.unwrap_or(true) {
            p.preview = Some((step, curve.clone()));
        }
        if step == 7 {
            p.stretch_draft = Some((settings, curve));
        }
    }
    Ok(preview)
}

/// Courbe moyenne et histogrammes avant/après, sur environ 250 000 pixels.
fn curve_preview(img: &hp_core::Image, curves: &[Vec<f32>], ghs: Option<&hp_process::ghs::GhsParams>) -> CurvePreview {
    let n = img.channels();
    let len = img.width() * img.height();
    let stride = len.div_ceil(250_000).max(1);
    let last = (hp_core::CURVE_SAMPLES - 1) as f32;
    let at = |c: usize, v: f32| curves[c][(v.clamp(0.0, 1.0) * last).round() as usize];
    // La première case de l'histogramme contient aussi des tons sombres non coupés.
    // Mesurer sur les valeurs linéaires, sans relire toute l'image à chaque clic.
    let mut valid = 0u32;
    let mut black = 0u32;
    let before = (0..len).step_by(stride).map(|i| {
        let mut sum = 0.0;
        let mut clipped = true;
        for c in 0..n {
            let value = img.plane(c)[i];
            sum += value;
            if let Some(p) = ghs {
                clipped &= f64::from(value) <= p.channels[c.min(p.channels.len() - 1)].black;
            }
        }
        if sum.is_finite() {
            valid += 1;
            black += u32::from(clipped);
        }
        sum / n as f32
    });
    let before = hp_analyze::histogram(before, 256);
    let after = (0..len)
        .step_by(stride)
        .map(|i| (0..n).map(|c| at(c, img.plane(c)[i])).sum::<f32>() / n as f32);
    let after = hp_analyze::histogram(after, 256);
    CurvePreview {
        sky_reference: None,
        black_fraction: ghs.filter(|_| valid > 0).map(|_| f64::from(black) / f64::from(valid)),
        curve: (0..256)
            .map(|i| (0..n).map(|c| at(c, i as f32 / 255.0)).sum::<f32>() / n as f32)
            .collect(),
        before,
        shape: hp_analyze::shape(&after),
        after,
    }
}

#[test]
fn ghs_black_fraction_uses_linear_pixels_and_all_channels() {
    let curves = vec![vec![0.0; hp_core::CURVE_SAMPLES]; 3];
    let mut params: hp_process::ghs::GhsParams = serde_json::from_value(serde_json::json!({
        "linked": true, "b": 6, "lp": 0, "hp": 1, "target": 0.2, "extra": [],
        "channels": ([0.125, 0.25, 0.0].map(|black| serde_json::json!({"black":black,"sp":0,"stretch":1})))
    }))
    .unwrap();
    let rgb = hp_core::Image::from_planes(
        3,
        1,
        3,
        vec![0.125, 0.125, f32::NAN, 0.25, 0.25, 0.0, 0.0, 0.000001, 0.0],
    )
    .unwrap();
    assert_eq!(curve_preview(&rgb, &curves, Some(&params)).black_fraction, Some(0.5));
    params.channels.truncate(1);
    assert_eq!(curve_preview(&rgb, &curves, Some(&params)).black_fraction, Some(0.0));
    let mono = hp_core::Image::from_planes(2, 1, 1, vec![0.125, 0.125001]).unwrap();
    assert_eq!(curve_preview(&mono, &curves, Some(&params)).black_fraction, Some(0.5));
    assert_eq!(curve_preview(&mono, &curves, None).black_fraction, None);
}

/// Retire l'aperçu en direct (on quitte l'étape, ou on revient aux réglages de départ).
#[tauri::command]
fn clear_preview(state: State<'_, AppState>) {
    if let Some(p) = state.project.write_safe().as_mut() {
        p.preview = None;
    }
}

/// Diagnostic et aperçu compact du modèle, sans changer l’image du projet.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GradientView<'a> {
    #[serde(serialize_with = "crate::native_message::serialize_advice")]
    advice: hp_core::Advice,
    analysis: &'a GradientAnalysis,
    preview: Vec<u8>,
    width: usize,
    height: usize,
}

#[tauri::command(rename = "gradient_view")]
async fn gradient_view_ipc(
    params: Params,
    state: State<'_, AppState>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<serde_json::Value, tauri::ipc::InvokeError> {
    native_messages.reply(gradient_view(params, state).await)
}

async fn gradient_view(params: Params, state: State<'_, AppState>) -> Result<serde_json::Value, UiMessage> {
    let (source, applied, stretched) =
        with_project(&state, |p| Ok((p.source(3), p.gradient.clone(), p.ctx.stretched)))?;
    tauri::async_runtime::spawn_blocking(move || {
        let analysis = match applied.filter(|_| params.is_null()) {
            Some(analysis) => analysis,
            None if stretched => {
                return Err(UiMessage::new(
                    "error.gradient.measureLinear",
                    "Le gradient se mesure sur l’image linéaire.",
                ));
            }
            None => {
                let params = GradientParams::parse(&params, source.image()).map_err(UiMessage::from)?;
                Arc::new(gradient::analyze(source.image(), &params, &Job::new()).map_err(UiMessage::from)?)
            }
        };
        // Taille fixe, remise à l’échelle de l’image dans la visionneuse.
        let (width, height) = (96, 96);
        let preview = analysis.preview(width, height).map_or_else(Vec::new, |model| {
            (0..model.plane_len())
                .flat_map(|i| {
                    let value = |c: usize| (model.plane(c.min(model.channels() - 1))[i] * 255.0).round() as u8;
                    [value(0), value(1), value(2), 255]
                })
                .collect()
        });
        serde_json::to_value(GradientView {
            advice: analysis.advice(),
            analysis: &analysis,
            preview,
            width,
            height,
        })
        .map_err(UiMessage::unknown)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Restaure un aperçu existant sans lancer de programme externe ni accéder au catalogue.
#[tauri::command(rename = "alternative_preview")]
fn alternative_preview_ipc(
    step: u8,
    params: Params,
    state: State<'_, AppState>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<Params, tauri::ipc::InvokeError> {
    native_messages.reply(alternative_preview(step, params, state))
}

fn alternative_preview(step: u8, params: Params, state: State<'_, AppState>) -> Result<Params, UiMessage> {
    with_project(&state, |p| {
        let source = p.source(step);
        if step == 4 {
            let settings = p.color_settings(&params).map_err(UiMessage::from)?;
            let cached = source.gaia.acquire();
            Ok(cached
                .as_ref()
                .filter(|(wcs, s, _, _)| Some(*wcs) == p.wcs && s == &settings)
                .map(|(_, _, report, _)| serde_json::json!({"ready":true,"report":report}))
                .unwrap_or(serde_json::json!({"ready":false})))
        } else if step == 3 {
            let cli = state.graxpert_cli(false);
            let settings = (
                params["division"].as_bool().unwrap_or(false),
                params["smoothing"].as_u64().unwrap_or(10).min(100) as u8,
            );
            Ok(source
                .graxpert_gradient
                .acquire()
                .as_ref()
                .map(|preview| preview.status(cli.as_ref(), settings))
                .unwrap_or_else(|| serde_json::json!({"ready":false})))
        } else {
            Err(UiMessage::new(
                "error.preview.externalUnavailable",
                "Étape sans aperçu externe.",
            ))
        }
    })
}

/// Analyse les références couleur de l’étape sur l’image linéaire de départ.
#[tauri::command(rename = "color_view")]
async fn color_view_ipc(
    params: Params,
    state: State<'_, AppState>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<serde_json::Value, tauri::ipc::InvokeError> {
    native_messages.reply(
        color_view(params, state)
            .await
            .and_then(|report| native_message::color_view(&report).map_err(UiMessage::unknown)),
    )
}

async fn color_view(params: Params, state: State<'_, AppState>) -> Result<color::ColorAnalysis, UiMessage> {
    let (input, applied) = with_project(&state, |p| {
        if params.is_null()
            && let Some(report) = &p.color
        {
            return Ok((None, Some(report.clone())));
        }
        if !p.color_available() {
            return Err(UiMessage::new(
                "error.colour.linearRequired",
                "L’équilibrage nécessite une image couleur linéaire.",
            ));
        }
        let settings = p.color_settings(&params).map_err(UiMessage::from)?;
        Ok((Some((p.source(4), settings)), None))
    })?;
    if let Some(report) = applied {
        return Ok(report);
    }
    let (source, settings) = input.ok_or(UiMessage::new(
        "error.project.linearUnavailable",
        "image linéaire indisponible",
    ))?;
    tauri::async_runtime::spawn_blocking(move || {
        color::analyze(source.image(), &settings, &Job::new()).map_err(UiMessage::from)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Lance le traitement d'une étape. À l'étirement, `green` est la réduction du vert à appliquer
/// avec lui (sans valeur, celle déjà appliquée est refaite). La progression arrive dans `on_progress` (de 0 à 1).
/// Si le calcul est annulé, l'erreur renvoyée vaut exactement `"annulé"`.
#[tauri::command(rename = "run_step")]
async fn run_step_ipc(
    step: u8,
    params: Params,
    reduce_green: Option<bool>,
    green: Option<u8>,
    on_progress: Channel<f32>,
    state: State<'_, AppState>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<ProjectView, tauri::ipc::InvokeError> {
    native_messages.reply(run_step(step, params, reduce_green, green, on_progress, state).await)
}

async fn run_step(
    step: u8,
    params: Params,
    reduce_green: Option<bool>,
    green: Option<u8>,
    on_progress: Channel<f32>,
    state: State<'_, AppState>,
) -> Result<ProjectView, UiMessage> {
    let reducing = reduce_green == Some(true);
    if reducing && step != 7 {
        return Err(UiMessage::new(
            "error.green.stretchStep",
            "La réduction du vert appartient à l’étirement.",
        ));
    }
    if step == hp_process::steps::DUST.number {
        return dust::apply(&state).await;
    }
    if step == 6 {
        return noise_apply::apply(&state, params, on_progress).await;
    }
    let (img, ctx, can_suggest_green, colors, boost, guide, green, generation, recipe) = with_project(&state, |p| {
        p.can_run(step)?;
        let source = if reducing {
            p.green_source().ok_or(UiMessage::new(
                "error.green.requiresFreshStretch",
                "La réduction du vert nécessite une image couleur fraîchement étirée.",
            ))?
        } else {
            p.source(step)
        };
        let colors = if step == 4 {
            let mut settings = p.color_settings(&params).map_err(UiMessage::from)?;
            settings.response_profile = None;
            Some(settings)
        } else {
            None
        };
        let boost = (step == 9).then(|| p.boost_settings(&params)).transpose()?;
        Ok((
            source,
            p.ctx.clone(),
            p.can_suggest_green(),
            colors,
            boost,
            p.linear_guide(),
            if step == 7 && !reducing {
                p.green_with_stretch(green)
            } else {
                0
            },
            *state.generation.acquire(),
            p.recipe.clone(),
        ))
    })?;
    let process: Arc<dyn Process> = if reducing {
        Arc::new(Green)
    } else {
        state
            .registry
            .for_step(step)
            .ok_or(UiMessage::new("error.step.unavailable", "étape pas encore disponible"))?
    };
    let params = match boost {
        Some(settings) => serde_json::to_value(settings).map_err(|e| e.to_string())?,
        None => params,
    };
    let label = process.history_label(img.image(), &params);
    let job = Arc::new(Job::with_progress(move |f| {
        let _ = on_progress.send(f);
    }));
    {
        let mut running = state.running.acquire();
        if running.is_some() {
            return Err(UiMessage::new(
                "error.operation.alreadyRunning",
                "un calcul est déjà en cours",
            ));
        }
        *running = Some(job.clone());
    }
    let t = Instant::now();
    let cache = state.finishing.clone();
    let (p, j, pr) = (params.clone(), job.clone(), process.clone());
    let result = tauri::async_runtime::spawn_blocking(move || {
        let compute = || {
            if step == 3 {
                let (corrected, analysis) = gradient::run(img.image(), &p, &j)?;
                Ok((Shown::new(corrected, false), Some(Arc::new(analysis)), None, None))
            } else if step == 5 {
                let settings = hp_process::deconvolution::Settings::parse(&p)?;
                let psf = if settings.strength == 0 { None } else { img.psf(&j)? };
                let area = hp_analyze::Frame {
                    x: 0,
                    y: 0,
                    width: img.image().width(),
                    height: img.image().height(),
                };
                let output = hp_process::deconvolution::apply(img.image(), area, psf, settings, &j)?;
                let shown =
                    Shown::with_pyramid(Arc::new(hp_preview::Pyramid::build(output, 1024)), img.stretch.clone());
                Ok((shown, None, None, None))
            } else if step == 9 {
                let settings = BoostParams::parse(&p)?;
                let basis = cache.basis(&img, guide.as_ref(), &settings, &j)?;
                let out = basis.apply(img.image(), &settings, &j)?;
                Ok((Shown::new(out, true), None, None, None))
            } else if let Some(settings) = colors {
                let (corrected, report) = color::run(img.image(), &settings, &j)?;
                Ok((Shown::new(corrected, false), None, None, Some((settings, report))))
            } else if step == 7 && !reducing {
                let stretched = project::run_stretch(pr.as_ref(), &img, &ctx, &p, green, can_suggest_green, &j)?;
                Ok((stretched.shown, None, Some(stretched.finish), None))
            } else {
                let shown = compute_step(pr.as_ref(), step, img.image(), &ctx, &p, &j)?;
                Ok((shown, None, None, None))
            }
        };
        let result = compute()?;
        // Mesurer ici, pour que l’enregistrement suive de près le dernier contrôle d’annulation.
        result.0.metrics();
        Ok::<_, ProcessError>(result)
    })
    .await;
    let committed = (|| {
        let (shown, gradient, stretch, colors) = match result.map_err(|e| e.to_string())? {
            Ok(s) => s,
            Err(ProcessError::Cancelled) => return Err(UiMessage::cancelled()),
            Err(e) => return Err(UiMessage::from(e)),
        };
        let mut guard = state.project.write_safe();
        if *state.generation.acquire() != generation || guard.as_ref().is_some_and(|p| p.recipe != recipe) {
            return Err(UiMessage::new(
                "error.operation.sourceChanged",
                "L’image de départ a changé pendant le calcul.",
            ));
        }
        // Dernier contrôle : l’image d’affichage se construit après la fin du calcul.
        if job.is_cancelled() {
            return Err(UiMessage::cancelled());
        }
        let project = guard
            .as_mut()
            .ok_or(UiMessage::new("error.project.noImage", "aucune image ouverte"))?;
        project.can_run(step)?;
        let label = if let Some(analysis) = gradient {
            let detail = match analysis.degree {
                Some(1) => "plan incliné",
                Some(2) => "degré 2",
                _ => "degré 3",
            };
            let mode = if analysis.mode == gradient::SkyMode::Manual {
                " · ciel manuel"
            } else {
                ""
            };
            project.gradient = Some(analysis);
            format!("{label} · {detail}{mode}")
        } else {
            label
        };
        let (params, label) = if let Some((settings, report)) = colors {
            let mut settings = serde_json::to_value(settings).map_err(|e| e.to_string())?;
            let method = if report.narrowband {
                "channels"
            } else if report.stars.is_empty() {
                "sky"
            } else {
                "stars"
            };
            settings["method"] = serde_json::json!(method);
            settings["gains"] = serde_json::json!(report.gains);
            settings["sky"] = serde_json::json!(report.sky);
            settings["fwhm"] = serde_json::json!(report.fwhm);
            settings["referenceCount"] = serde_json::json!(report.stars.len());
            let label = report.label();
            project.color = Some(report);
            (settings, label)
        } else {
            (params, label)
        };
        let duration = t.elapsed().as_millis() as u64;
        if reducing {
            project.apply_green(label, params, shown, duration);
        } else if let Some(finish) = stretch {
            project.apply_stretch(process.id(), &label, params, shown, finish);
        } else {
            project.apply(step, process.id(), &label, params, shown, duration);
        }
        Ok(state.record(project))
    })();
    *state.running.acquire() = None;
    committed
}

/// Pour ajuster une étape faite qui change la taille de l'image (recadrage) : l'écran montre
/// l'image de départ de l'étape, telle quelle. Renvoie sa taille (largeur, hauteur).
/// `clear_preview` revient à l'image courante.
#[tauri::command(rename = "show_source")]
fn show_source_ipc(
    step: u8,
    state: State<'_, AppState>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<(usize, usize), tauri::ipc::InvokeError> {
    native_messages.reply(show_source(step, state))
}

fn show_source(step: u8, state: State<'_, AppState>) -> Result<(usize, usize), UiMessage> {
    let mut guard = state.project.write_safe();
    let p = guard
        .as_mut()
        .ok_or(UiMessage::new("error.project.noImage", "aucune image ouverte"))?;
    if !p.can_adjust(step) {
        return Err(UiMessage::new(
            "error.step.noLongerAdjustable",
            "cette étape ne peut plus être ajustée",
        ));
    }
    let src = p.source(step);
    p.preview = Some((step, src.stretch.clone()));
    Ok((src.image().width(), src.image().height()))
}

/// Demande l'arrêt du calcul en cours.
#[tauri::command]
fn cancel_step(state: State<'_, AppState>) -> bool {
    let running = state.running.acquire();
    let Some(job) = running.as_ref() else { return false };
    job.cancel();
    true
}

/// Restaure l’image préparée et retire les traitements appliqués ensuite.
#[tauri::command(rename = "restart_stretch")]
fn restart_stretch_ipc(
    state: State<'_, AppState>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<ProjectView, tauri::ipc::InvokeError> {
    native_messages.reply(restart_stretch(state))
}

fn restart_stretch(state: State<'_, AppState>) -> Result<ProjectView, UiMessage> {
    let running = state.running.acquire();
    if running.is_some() {
        return Err(UiMessage::new(
            "error.operation.processing",
            "Un traitement est en cours.",
        ));
    }
    let mut guard = state.project.write_safe();
    let project = guard
        .as_mut()
        .ok_or(UiMessage::new("error.project.noImage", "aucune image ouverte"))?;
    project.restart_stretch()?;
    *state.generation.acquire() += 1;
    Ok(state.record(project))
}

/// Passe une étape.
#[tauri::command(rename = "skip_step")]
fn skip_step_ipc(
    step: u8,
    state: State<'_, AppState>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<ProjectView, tauri::ipc::InvokeError> {
    native_messages.reply(skip_step(step, state))
}

fn skip_step(step: u8, state: State<'_, AppState>) -> Result<ProjectView, UiMessage> {
    let mut guard = state.project.write_safe();
    let project = guard
        .as_mut()
        .ok_or(UiMessage::new("error.project.noImage", "aucune image ouverte"))?;
    project.skip(step)?;
    Ok(state.record(project))
}

/// La recette en JSON, pour la console technique.
#[tauri::command(rename = "recipe_json")]
fn recipe_json_ipc(
    state: State<'_, AppState>,
    include_previews: Option<bool>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<String, tauri::ipc::InvokeError> {
    native_messages.reply(recipe_json(state, include_previews))
}

fn recipe_json(state: State<'_, AppState>, include_previews: Option<bool>) -> Result<String, UiMessage> {
    let mut recipe = with_project(&state, |p| Ok(p.recipe.clone()))?;
    if include_previews == Some(false) {
        for preview in recipe.previews_mut() {
            *preview = None;
        }
    }
    Ok(recipe.to_json())
}

#[derive(Deserialize)]
struct StretchComparison {
    custom: bool,
    draft: Option<Params>,
}

/// Aperçu d’un étirement pas encore appliqué, avec la réduction du vert qui le suivra.
fn render_stretch_draft(source: &Shown, curve: &hp_preview::DisplayStretch, green: u8, region: Region) -> Vec<u8> {
    if green == 0 || source.image().channels() != 3 {
        return render(&source.pyramid, curve, region);
    }
    let amount = f32::from(green.min(100)) / 100.0;
    hp_preview::render_stretched_with(&source.pyramid, curve, region, |rgb| green::reduce(rgb, amount))
}

async fn render_stretch_comparison(
    state: &AppState,
    comparison: StretchComparison,
    green: u8,
    after: bool,
    region: Region,
) -> Result<Response, UiMessage> {
    let (source, committed, basis, reference, draft_lut) = with_project(state, |p| {
        let source = if p.stretch_result_custom().is_some() {
            p.previous.clone().ok_or(UiMessage::new(
                "error.stretch.beforeUnavailable",
                "image avant étirement indisponible",
            ))?
        } else if !p.ctx.stretched {
            p.current.clone()
        } else {
            return Err(UiMessage::new(
                "error.stretch.beforeUnavailable",
                "image avant étirement indisponible",
            ));
        };
        let draft_lut = p
            .stretch_draft
            .as_ref()
            .filter(|(params, _)| Some(params) == comparison.draft.as_ref())
            .map(|(_, lut)| lut.clone());
        let committed = (p.stretch_result_custom().is_some() && comparison.draft.is_none()).then(|| p.current.clone());
        let basis = p.stretch_basis(source.clone());
        Ok((source, committed, basis, p.stretch_reference.clone(), draft_lut))
    })?;
    let process = state
        .registry
        .for_step(7)
        .ok_or(UiMessage::new("error.stretch.unavailable", "étirement indisponible"))?;
    tauri::async_runtime::spawn_blocking(move || {
        let make_lut = |params: &Params| {
            let curves = process
                .curves(source.image(), params)
                .map_err(UiMessage::from)?
                .ok_or(UiMessage::new(
                    "error.stretch.curvesUnavailable",
                    "courbes d’étirement indisponibles",
                ))?;
            Ok::<_, UiMessage>(hp_preview::DisplayStretch::from_curves(&curves))
        };
        if after {
            if let Some(image) = committed {
                return Ok(Response::new(render(&image.pyramid, &image.raw, region)));
            }
            let draft = comparison.draft.ok_or(UiMessage::new(
                "error.stretch.settingsUnavailable",
                "réglages d’étirement indisponibles",
            ))?;
            let lut = match draft_lut {
                Some(lut) => lut,
                None => make_lut(&draft)?,
            };
            return Ok(Response::new(render_stretch_draft(&source, &lut, green, region)));
        }
        let lut = if comparison.custom {
            if reference.get().is_none() {
                let params = basis.automatic(None, &Job::new()).map_err(UiMessage::from)?;
                let _ = reference.set(make_lut(&params)?);
            }
            reference.get().expect("référence GHS calculée")
        } else {
            &source.raw
        };
        Ok(Response::new(render(&source.pyramid, lut, region)))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Serialize)]
struct BoostPreparation {
    suggested: BoostParams,
    histograms: Vec<Vec<f32>>,
}

#[tauri::command(rename = "prepare_boost")]
async fn prepare_boost_ipc(
    state: State<'_, AppState>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<BoostPreparation, tauri::ipc::InvokeError> {
    native_messages.reply(prepare_boost(state).await)
}

async fn prepare_boost(state: State<'_, AppState>) -> Result<BoostPreparation, UiMessage> {
    let (source, suggested, guide) = with_project(&state, |p| {
        Ok((p.source(9), p.boost_settings(&Params::Null)?, p.linear_guide()))
    })?;
    let cache = state.finishing.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let basis = cache
            .basis(&source, guide.as_ref(), &suggested, &Job::new())
            .map_err(UiMessage::from)?;
        Ok(BoostPreparation {
            suggested,
            histograms: basis.histograms(source.image()),
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Dessine une zone de l'image courante (`after`) ou précédente, et renvoie les pixels RGBA en octets bruts.
/// `raw` : image réelle, sans l'éclaircissement d'écran (une image linéaire paraît alors presque noire).
#[tauri::command(rename = "render_view")]
#[allow(clippy::too_many_arguments)]
async fn render_view_ipc(
    recorded_step: Option<u8>,
    shared_stretch: Option<bool>,
    after: bool,
    raw: bool,
    gradient_sky: Option<bool>,
    integrated_color_preview: Option<Params>,
    color_references: Option<bool>,
    gradient_preview: Option<Params>,
    stretch_comparison: Option<StretchComparison>,
    green_preview: Option<u8>,
    stretch_green: Option<u8>,
    boost_preview: Option<Params>,
    boost_stars: Option<star_layers::Mix>,
    boost_mask: Option<usize>,
    nxt_preview: Option<u8>,
    optics_preview: Option<bool>,
    native_optics: Option<bool>,
    dust_view: Option<dust::Display>,
    sharp_preview: Option<rc_astro::Sharpen>,
    optics_options: Option<rc_astro::BlurOptions>,
    graxpert_gradient_preview: Option<bool>,
    graxpert_noise_preview: Option<bool>,
    graxpert_step: Option<u8>,
    on_display: Option<tauri::ipc::JavaScriptChannelId>,
    webview: tauri::Webview,
    star_layer: Option<String>,
    star_preview: Option<String>,
    gaia_preview: Option<bool>,
    finish_preview: Option<bool>,
    noise_comparison: Option<noise_preview::NoiseComparison>,
    display_preview: Option<bool>,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    out_w: usize,
    out_h: usize,
    state: State<'_, AppState>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<Response, tauri::ipc::InvokeError> {
    native_messages.reply(
        render_view(
            recorded_step,
            shared_stretch,
            after,
            raw,
            gradient_sky,
            integrated_color_preview,
            color_references,
            gradient_preview,
            stretch_comparison,
            green_preview,
            stretch_green,
            boost_preview,
            boost_stars,
            boost_mask,
            nxt_preview,
            optics_preview,
            native_optics,
            dust_view,
            sharp_preview,
            optics_options,
            graxpert_gradient_preview,
            graxpert_noise_preview,
            graxpert_step,
            on_display.map(|id| id.channel_on(webview)),
            star_layer,
            star_preview,
            gaia_preview,
            finish_preview,
            noise_comparison,
            display_preview,
            x,
            y,
            w,
            h,
            out_w,
            out_h,
            state,
        )
        .await,
    )
}

#[allow(clippy::too_many_arguments)]
async fn render_view(
    recorded_step: Option<u8>,
    shared_stretch: Option<bool>,
    after: bool,
    raw: bool,
    gradient_sky: Option<bool>,
    integrated_color_preview: Option<Params>,
    color_references: Option<bool>,
    gradient_preview: Option<Params>,
    stretch_comparison: Option<StretchComparison>,
    green_preview: Option<u8>,
    stretch_green: Option<u8>,
    boost_preview: Option<Params>,
    boost_stars: Option<star_layers::Mix>,
    boost_mask: Option<usize>,
    nxt_preview: Option<u8>,
    optics_preview: Option<bool>,
    native_optics: Option<bool>,
    dust_view: Option<dust::Display>,
    sharp_preview: Option<rc_astro::Sharpen>,
    optics_options: Option<rc_astro::BlurOptions>,
    graxpert_gradient_preview: Option<bool>,
    graxpert_noise_preview: Option<bool>,
    graxpert_step: Option<u8>,
    on_display: Option<Channel<bool>>,
    star_layer: Option<String>,
    star_preview: Option<String>,
    gaia_preview: Option<bool>,
    finish_preview: Option<bool>,
    noise_comparison: Option<noise_preview::NoiseComparison>,
    display_preview: Option<bool>,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    out_w: usize,
    out_h: usize,
    state: State<'_, AppState>,
) -> Result<Response, UiMessage> {
    let region = Region {
        x,
        y,
        w,
        h,
        out_w: out_w.clamp(1, 8192),
        out_h: out_h.clamp(1, 8192),
    };
    if let Some(step) = graxpert_step
        && graxpert_gradient_preview != Some(true)
        && nxt_preview.is_none()
        && gradient_preview.is_none()
        && gradient_sky != Some(true)
        && noise_comparison.as_ref().is_none_or(|c| c.applied)
        && display_preview != Some(true)
    {
        let pair = if let Some(saved) = recorded_step {
            state
                .timeline
                .acquire()
                .snapshot(saved)
                .and_then(|p| graxpert::display::Pair::applied(&p, step))
        } else {
            with_project(&state, |p| Ok(graxpert::display::Pair::applied(p, step)))?
        };
        if let Some(pair) = pair {
            return pair.render(after, raw, region, on_display).await;
        }
    }
    if let Some(step) = recorded_step {
        let (shown, (dx, dy), stretch, automatic) = {
            let history = state.timeline.acquire();
            let p = history.snapshot(step).ok_or(UiMessage::new(
                "error.history.imageUnavailable",
                "Image de cette étape indisponible.",
            ))?;
            let (shown, offset) = if step == 8
                && let Some(layers) = &p.star_layers
            {
                layers.validate_for(p.current.image())?;
                let layer = match (after, star_layer.as_deref()) {
                    (false, _) | (_, Some("original")) => &layers.original,
                    (_, Some("stars")) => &layers.stars,
                    _ => &layers.object,
                };
                (layer.clone(), (0, 0))
            } else if !after && let Some(before) = &p.previous {
                (before.clone(), p.previous_offset.unwrap_or_default())
            } else {
                (p.current.clone(), (0, 0))
            };
            let stretch = if raw || step == 7 {
                shown.raw.clone()
            } else if after && shared_stretch == Some(true) {
                p.previous.as_ref().unwrap_or(&shown).stretch.clone()
            } else {
                shown.stretch.clone()
            };
            let automatic = (!after && step == 7 && p.stretch_result_custom() == Some(true))
                .then(|| (p.stretch_reference.clone(), p.stretch_basis(shown.clone())));
            (shown, offset, stretch, automatic)
        };
        let stretch_process = state.registry.for_step(7);
        let region = Region {
            x: x + dx as f64,
            y: y + dy as f64,
            ..region
        };
        return tauri::async_runtime::spawn_blocking(move || {
            let curve = if let Some((reference, basis)) = automatic {
                if reference.get().is_none() {
                    let process =
                        stretch_process.ok_or(UiMessage::new("error.stretch.unavailable", "étirement indisponible"))?;
                    let params = basis.automatic(None, &Job::new()).map_err(UiMessage::from)?;
                    let curves =
                        process
                            .curves(shown.image(), &params)
                            .map_err(UiMessage::from)?
                            .ok_or(UiMessage::new(
                                "error.stretch.curvesUnavailable",
                                "courbes d’étirement indisponibles",
                            ))?;
                    let _ = reference.set(hp_preview::DisplayStretch::from_curves(&curves));
                }
                reference.get().cloned().unwrap_or(stretch)
            } else {
                stretch
            };
            Ok(Response::new(render(&shown.pyramid, &curve, region)))
        })
        .await
        .map_err(|e| e.to_string())?;
    }
    if finish_preview == Some(true) && after {
        return annotation::preview(&state, region).await;
    }
    if let Some(params) = integrated_color_preview {
        return color_preview::preview(&state, params, after, raw, region).await;
    }
    if gaia_preview == Some(true) {
        return gaia::render_preview(&state, after && color_references != Some(true), raw, region).await;
    }
    if let Some(engine) = star_preview {
        return star_layers::render_preview(
            &state,
            &engine,
            star_layer.as_deref().unwrap_or("object"),
            after,
            region,
        )
        .await;
    }
    if let Some(layer) = star_layer {
        return star_layers::render_stars(&state, if after { &layer } else { "original" }, region).await;
    }
    if graxpert_gradient_preview == Some(true) {
        return graxpert::render_gradient(&state, after, raw, region, on_display).await;
    }
    if let Some(display) = dust_view {
        return dust::render(&state, display, after, raw, region).await;
    }
    if optics_preview == Some(true) {
        return optics::render_preview(
            &state,
            sharp_preview,
            native_optics.unwrap_or(false),
            optics_options.unwrap_or_default(),
            after,
            raw,
            region,
        )
        .await;
    }
    if let Some(intensity) = nxt_preview {
        return noise_preview::render_nxt_preview(
            &state,
            intensity,
            graxpert_noise_preview.unwrap_or(false),
            after,
            raw,
            region,
            on_display,
        )
        .await;
    }
    if let Some(comparison) = noise_comparison {
        return noise_preview::render_comparison(&state, comparison, after, raw, region).await;
    }
    if let Some(intensity) = green_preview {
        let source = with_project(&state, |p| {
            p.green_source().ok_or(UiMessage::new(
                "error.stretch.imageUnavailable",
                "image étirée indisponible",
            ))
        })?;
        let amount = if after {
            f32::from(intensity.min(100)) / 100.0
        } else {
            0.0
        };
        return tauri::async_runtime::spawn_blocking(move || {
            Response::new(hp_preview::render_rgb_with(
                &source.pyramid,
                &source.raw,
                region,
                |_, _, rgb| green::reduce(rgb, amount),
            ))
        })
        .await
        .map_err(UiMessage::unknown);
    }
    if let Some(comparison) = stretch_comparison {
        return render_stretch_comparison(&state, comparison, stretch_green.unwrap_or(0), after, region).await;
    }
    if boost_preview.is_some() || boost_stars.is_some() {
        let (source, settings, guide, layers) = with_project(&state, |p| {
            let settings = boost_preview
                .as_ref()
                .map(|params| p.boost_settings(params))
                .transpose()?;
            let source = if settings.is_some() || !after {
                p.source(9)
            } else {
                p.current.clone()
            };
            if boost_stars.is_some()
                && let Some(layers) = &p.star_layers
            {
                layers.validate_for(source.image())?;
            }
            Ok((source, settings, p.linear_guide(), p.star_layers.clone()))
        })?;
        let cache = state.finishing.clone();
        return tauri::async_runtime::spawn_blocking(move || {
            let active = settings
                .as_ref()
                .filter(|s| after && (!s.neutral() || boost_mask.is_some()));

            let basis = active
                .map(|s| cache.basis(&source, guide.as_ref(), s, &Job::new()))
                .transpose()
                .map_err(UiMessage::from)?;
            let edit = active.map(BoostEdit::new).transpose().map_err(UiMessage::from)?;
            let img = source.image();
            let planes: [_; 3] = std::array::from_fn(|c| img.plane(c.min(img.channels() - 1)));
            let side = 1usize
                << source
                    .pyramid
                    .level_for((region.w / region.out_w as f64).max(region.h / region.out_h as f64));
            let stars = layers.as_ref().zip(boost_stars);
            if active.is_none() && stars.is_none() {
                return Ok(Response::new(render(&source.pyramid, &source.raw, region)));
            }
            if let Some((l, mix)) = stars
                && active.is_none()
                && mix.restores_original()
                && (Arc::ptr_eq(&l.object.pyramid, &source.pyramid) || l.object.image() == img)
            {
                return Ok(Response::new(render(&l.original.pyramid, &source.raw, region)));
            }
            let pixel = |i| {
                let mut rgb = planes.map(|p| p[i]);
                if let (Some(b), Some(e)) = (&basis, &edit) {
                    if let Some(channel) = boost_mask.filter(|&c| c < 3) {
                        return [b.confidence(i)[channel]; 3];
                    }
                    rgb = e.pixel(b, i, rgb);
                }
                stars.map_or(rgb, |(l, mix)| mix.pixel(l.stars.image(), i, rgb))
            };
            Ok(Response::new(hp_preview::render_rgb_with(
                &source.pyramid,
                &source.raw,
                region,
                |x, y, _| {
                    let top = (y as usize / side) * side;
                    let left = (x as usize / side) * side;
                    finishing::average(top * img.width() + left, img.width(), side, &pixel)
                },
            )))
        })
        .await
        .map_err(|e| e.to_string())?;
    }
    let (shown, preview, (dx, dy), gradient_preview, preview_step) = with_project(&state, |p| {
        let gradient_preview = gradient_preview.filter(|_| !p.ctx.stretched);
        let mut preview_step = None;
        let (shown, preview, offset) = if gradient_sky == Some(true) || gradient_preview.is_some() {
            (p.source(3), None, (0, 0))
        } else if color_references == Some(true) && after && !p.ctx.stretched {
            let source = if p.color.is_some() {
                p.previous.clone().unwrap_or_else(|| p.current.clone())
            } else {
                p.current.clone()
            };
            let stretch = source.stretch.clone();
            (source, Some(stretch), (0, 0))
        } else if after {
            match p.preview.as_ref().filter(|_| display_preview.unwrap_or(true)) {
                // Aperçu : la courbe est appliquée à l'image de départ de l'étape.
                Some((step, curve)) => {
                    preview_step = Some(*step);
                    (p.source(*step), Some(curve.clone()), (0, 0))
                }
                None => {
                    let stretch = p
                        .previous
                        .as_ref()
                        .filter(|_| shared_stretch == Some(true))
                        .map(|previous| previous.stretch.clone());
                    (p.current.clone(), stretch, (0, 0))
                }
            }
        } else if finish_preview == Some(true) {
            (p.current.clone(), None, (0, 0))
        } else {
            // Après un recadrage, l'image d'avant est décalée pour tomber pile sous la courante.
            let off = p.previous_offset.unwrap_or((0, 0));
            (p.previous.clone().unwrap_or_else(|| p.current.clone()), None, off)
        };
        Ok((shown, preview, offset, gradient_preview, preview_step))
    })?;
    let region = Region {
        x: x + dx as f64,
        y: y + dy as f64,
        ..region
    };
    let px = tauri::async_runtime::spawn_blocking(move || {
        let stretch = match (&preview, raw) {
            (_, true) => &shown.raw,
            (Some(p), false) => p,
            (None, false) => &shown.stretch,
        };
        let img = shown.image();
        let preview = gradient_preview
            .filter(|_| after)
            .and_then(|params| GradientParams::parse(&params, img).ok())
            .and_then(|params| gradient::analyze(img, &params, &Job::new()).ok())
            .filter(|analysis| analysis.degree.is_some());
        if let Some(analysis) = preview {
            hp_preview::render_with(&shown.pyramid, stretch, region, |c, x, y, value| {
                value - analysis.correction_at(c, x, y, img.width(), img.height())
            })
        } else if preview_step == Some(7) && !raw {
            render_stretch_draft(&shown, stretch, stretch_green.unwrap_or(0), region)
        } else {
            render(&shown.pyramid, stretch, region)
        }
    })
    .await
    .map_err(|e| e.to_string())?;
    Ok(Response::new(px))
}

/// Mémoire utilisée par l'application, en mégaoctets.
#[tauri::command]
fn memory_mb() -> f64 {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, get_current_pid};
    let Ok(pid) = get_current_pid() else { return 0.0 };
    let Ok(mut sys) = System::new() else { return 0.0 };
    sys.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid]),
        true,
        ProcessRefreshKind::nothing().with_memory(),
    );
    sys.process(pid).map(|p| p.memory() as f64 / 1e6).unwrap_or(0.0)
}

/// Réglages du test automatique, lus dans les variables d'environnement :
/// `HP_AUTOTEST=rapport.txt` lance le test au démarrage et écrit le rapport dans ce fichier ;
/// `HP_FILE` utilise une image ou vérifie la réouverture d’un fichier `.hellophotons`.
#[derive(Serialize)]
struct AutotestConfig {
    versions: bool,
    security: bool,
    version_notice: Option<String>,
    association: bool,
    ghs: bool,
    sliders: bool,
    sliders_stop: Option<u8>,
    planetary: bool,
    planetary_stack: bool,
    planetary_live: bool,
    planetary_finish: bool,
    planetary_series: bool,
    planetary_balance: bool,
    file: Option<String>,
    contract: bool,
    walkthrough: bool,
    stars: bool,
    starnet_settings: Option<String>,
    gaia: bool,
    graxpert: bool,
    dust: bool,
    filters: Option<String>,
    reference: bool,
    frames: bool,
    stacking: bool,
    gain: bool,
    review: bool,
    auto: bool,
    separate: bool,
    solve: bool,
    folder: PathBuf,
}

#[tauri::command]
fn autotest_config() -> Option<AutotestConfig> {
    let report = PathBuf::from(std::env::var_os("HP_AUTOTEST")?);
    let mut folder = report.with_extension("test-files");
    let stars = std::env::var_os("HP_UI_STARS").is_some();
    let contract = std::env::var_os("HP_UI_CONTRACT").is_some();
    let walkthrough = std::env::var("HP_UI_CONTRACT").as_deref() == Ok("walkthrough");
    let gaia = std::env::var_os("HP_UI_GAIA").is_some();
    let graxpert = std::env::var_os("HP_UI_GRAXPERT").is_some();
    let dust = std::env::var_os("HP_UI_DUST").is_some();
    let stacking = std::env::var_os("HP_UI_STACK").is_some();
    let filters = std::env::var_os("HP_UI_FILTERS").is_some();
    if stars || contract || gaia || graxpert || dust || stacking || filters {
        // Un dossier neuf par scénario, aucun projet existant ne peut être remplacé.
        let dir = tempfile::Builder::new()
            .prefix("hp-verification-")
            .tempdir_in(report.parent().unwrap_or(std::path::Path::new(".")))
            .expect("dossier de test inaccessible");
        folder = dir.keep();
        eprintln!("Contrôles de finition dans {}", folder.display());
    }
    Some(AutotestConfig {
        versions: std::env::var("HP_UI_CONTRACT").as_deref() == Ok("versions"),
        security: std::env::var_os("HP_UI_SECURITY").is_some(),
        version_notice: (std::env::var("HP_UI_CONTRACT").as_deref() == Ok("version_notice"))
            .then(|| std::env::var("HP_VERSION_NOTICE_SCENARIO").unwrap_or_else(|_| "unavailable".into())),
        association: std::env::var_os("HP_UI_ASSOCIATION").is_some(),
        ghs: std::env::var("HP_UI_CONTRACT").as_deref() == Ok("ghs"),
        planetary_series: std::env::var("HP_UI_CONTRACT").as_deref() == Ok("planetary-p4"),
        planetary_finish: std::env::var("HP_UI_CONTRACT").as_deref() == Ok("planetary-p3"),
        planetary_balance: std::env::var("HP_UI_CONTRACT").as_deref() == Ok("planetary-balance"),
        planetary_live: std::env::var("HP_UI_CONTRACT").as_deref() == Ok("planetary-live"),
        planetary_stack: std::env::var("HP_UI_CONTRACT").as_deref() == Ok("planetary-p2"),
        planetary: std::env::var("HP_UI_CONTRACT").as_deref() == Ok("planetary"),
        sliders: std::env::var("HP_UI_CONTRACT").as_deref() == Ok("sliders"),
        sliders_stop: std::env::var("HP_UI_SLIDERS_STOP").ok().and_then(|v| v.parse().ok()),
        file: std::env::var("HP_FILE").ok(),
        contract,
        walkthrough,
        stars,
        starnet_settings: std::env::var("HP_UI_STARNET").ok(),
        gaia,
        graxpert,
        dust,
        reference: std::env::var("HP_UI_DUST").as_deref() == Ok("reference"),
        stacking,
        filters: std::env::var("HP_UI_FILTERS").ok(),
        gain: std::env::var("HP_UI_STACK").as_deref() == Ok("gain"),
        review: std::env::var("HP_UI_STACK").as_deref() == Ok("review"),
        separate: matches!(
            std::env::var("HP_UI_STACK").as_deref(),
            Ok("separate" | "auto-separate")
        ),
        auto: matches!(std::env::var("HP_UI_STACK").as_deref(), Ok("auto" | "auto-separate")),
        solve: std::env::var("HP_UI_STACK").as_deref() == Ok("solve"),
        frames: std::env::var_os("HP_UI_STEP_FRAMES").is_some(),
        folder,
    })
}

/// Fin du test automatique : écrit le rapport puis ferme l'application.
#[tauri::command]
fn autotest_trace(message: String) {
    if std::env::var_os("HP_AUTOTEST").is_some() {
        eprintln!("Test UI : {message}");
    }
}

#[tauri::command]
fn finish_autotest(report: String, passed: Option<bool>, app: tauri::AppHandle) -> Result<(), String> {
    let path = std::env::var("HP_AUTOTEST").map_err(|e| e.to_string())?;
    std::fs::write(&path, report).map_err(|e| e.to_string())?;
    if passed != Some(false)
        && matches!(
            std::env::var("HP_UI_CONTRACT").as_deref(),
            Ok("versions" | "sliders" | "color-filter")
        )
        && std::env::var_os("HP_AUTOTEST_HOLD").is_some()
    {
        return Ok(());
    }
    app.exit(if passed == Some(false) { 1 } else { 0 });
    Ok(())
}

fn qualification_language() -> Option<&'static str> {
    std::env::var_os("HP_AUTOTEST")?;
    match std::env::var("HP_P5_LANGUAGE").as_deref() {
        Ok("fr") => Some("fr"),
        Ok("en") => Some("en"),
        _ => None,
    }
}

/// Dimensionne la fenêtre avant de l’afficher, en pixels physiques sur l’écran courant.
fn fit_startup_window(window: &WebviewWindow) -> tauri::Result<()> {
    if qualification_language().is_some() {
        return window.set_size(tauri::LogicalSize::new(800, 600));
    }
    let Some(monitor) = window
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| window.primary_monitor().ok().flatten())
    else {
        return Ok(());
    };
    let area = monitor.work_area();
    let outer = window.outer_size()?;
    let inner = window.inner_size()?;
    let width = area.size.width - area.size.width.div_ceil(5);
    let height = area.size.height - area.size.height.div_ceil(5);
    let frame_width = outer.width.saturating_sub(inner.width);
    let frame_height = outer.height.saturating_sub(inner.height);
    if width <= frame_width || height <= frame_height {
        return Ok(());
    }
    window.set_size(PhysicalSize::new(width - frame_width, height - frame_height))?;
    window.set_position(PhysicalPosition::new(
        area.position.x + ((area.size.width - width) / 2) as i32,
        area.position.y + ((area.size.height - height) / 2) as i32,
    ))?;
    Ok(())
}

/// Démarre l'application.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut context = tauri::generate_context!();
    // Les lots de plusieurs nuits et les demandes d’arrêt passent par la vue, même masquée.
    for window in &mut context.config_mut().app.windows {
        window.background_throttling = Some(tauri::utils::config::BackgroundThrottlingPolicy::Disabled);
        // A fresh profile lets the balance contract check an opt-in preference
        // without changing the user's settings or relying on their saved values.
        if std::env::var_os("HP_AUTOTEST").is_some()
            && matches!(
                std::env::var("HP_UI_CONTRACT").as_deref(),
                Ok("versions" | "planetary-balance")
            )
        {
            window.profile_identifier = Some(*uuid::Uuid::new_v4().as_bytes());
        }
    }
    // Le contrat P5 peut exercer les deux langues sans écrire la préférence utilisateur.
    let mut builder = tauri::Builder::default();
    if let Some(language) = qualification_language() {
        builder = builder.append_invoke_initialization_script(format!(";window.__HP_TEST_LANG__='{language}';"));
    }
    builder
        .plugin(diagnostics::plugin())
        .on_menu_event(diagnostics::menu)
        .on_page_load(|window,payload| {
            if std::env::var_os("HP_AUTOTEST").is_some(){
                eprintln!("Test : page {:?} {}",payload.event(),payload.url());
                let _=window.eval("setTimeout(()=>window.__TAURI_INTERNALS__.invoke('autotest_trace',{message:JSON.stringify({ready:document.readyState,body:document.body?.innerText.slice(0,900),scripts:[...document.scripts].map(s=>s.src)})}),2000)");
                let _=window.eval("window.addEventListener('error', e => window.__TAURI_INTERNALS__.invoke('finish_autotest',{report:JSON.stringify({passed:false,error:String(e.message)}),passed:false}));window.addEventListener('unhandledrejection', e => window.__TAURI_INTERNALS__.invoke('finish_autotest',{report:JSON.stringify({passed:false,error:e.reason instanceof Error?String(e.reason.stack):JSON.stringify(e.reason)}),passed:false}));");
            }
        })
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            register_updater(app.handle())?;
            let filter_dir = match std::env::var_os("HP_AUTOTEST") {
                Some(report) => PathBuf::from(report).parent().map(|dir| dir.join("test-filters")),
                None => app.path().app_local_data_dir().ok().map(|dir| dir.join("filters")),
            };
            let starnet_root = match std::env::var_os("HP_AUTOTEST") {
                Some(report) => PathBuf::from(report).parent().map(|dir| dir.join("test-starnet")),
                None => app.path().app_local_data_dir().ok().map(|dir| dir.join("starnet")),
            };
            let stack_cache = match std::env::var_os("HP_AUTOTEST") {
                Some(report) => PathBuf::from(report).parent().map(|dir| dir.join("test-stack")),
                None => app.path().app_cache_dir().ok(),
            };
            app.manage(stacking::StackState::new(stack_cache));
            app.manage(AppState {
                starnet_root,
                filters: filters::Library::open(filter_dir),
                catalog_root: app.path().app_local_data_dir().ok().map(|dir| dir.join("astap")),
                gaia_cache_root: app.path().app_cache_dir().ok().map(|dir| dir.join("gaia-fields-v1")),
                ..AppState::default()
            });
            if std::env::var_os("HP_AUTOTEST").is_some(){eprintln!("Test : fenêtres initialisées {:?}",app.webview_windows().keys().collect::<Vec<_>>());}
            if let Some(window) = app.get_webview_window("main") {
                #[cfg(target_os = "macos")]
                {
                    unsafe extern "C" {
                        fn hp_install_quit_guard(window: *mut std::ffi::c_void) -> bool;
                    }
                    // SAFETY: setup s'exécute sur le fil principal. AppKit ne garde
                    // qu'une référence faible à la NSWindow fournie par Tauri.
                    if !unsafe { hp_install_quit_guard(window.ns_window()?) } {
                        return Err("Impossible de protéger la fermeture de l’application".into());
                    }
                }
                if let Err(error) = fit_startup_window(&window) {
                    eprintln!("Impossible d’ajuster la fenêtre au lancement : {error}");
                }
                window.show()?;
                if std::env::var_os("HP_AUTOTEST").is_some(){let _=window.set_focus();}
            }
            Ok(())
        })
        .manage(project_files::LaunchProjects::from_args())
        .manage(project::file::recovery::Sessions::default())
        .manage(planetary::PlanetaryState::default())
        .manage(planetary::FinishState::default())
        .invoke_handler(diagnostics::logged_handler![
            diagnostics::diagnostic_event,
            filters::filter_library,
            filters::change_filter,
            planetary::planetary_inspect,
            planetary::planetary_frame,
            planetary::planetary_close,
            planetary::planetary_task,
            planetary::planetary_session,
            planetary::planetary_project,
            planetary::planetary_finish_cancel,
            planetary::planetary_finish_open,
            planetary::planetary_finish,
            planetary::planetary_series,
            planetary::planetary_cancel,
            planetary::planetary_pause,
            planetary::planetary_ranking,
            planetary::planetary_stack_preview,
            stacking::stack_task_ipc,
            stacking::stack_cancel,
            stacking::stack_space,
            stacking::stack_cache,
            stacking::stack_folder,
            stacking::stack_recent,
            stacking::stack_tile,
            open_image_ipc,
            updater_configured,
            version_notice::version_notice_enabled,
            version_notice::check_version_notice,
            astrometry::sky_plan_ipc,
            astrometry::solve_sky_ipc,
            gaia::calibrate_gaia_ipc,
            gaia::import_color_profile_ipc,
            gaia::check_color_profile_ipc,
            annotation::prepare_finish_preview_ipc,
            project_files::take_projects,
            project_files::available_name_ipc,
            project::file::save_project_ipc,
            project::file::open_project_ipc,
            project::file::restore_history_ipc,
            project::file::recovery::list_ipc => "list_recoveries",
            project::file::recovery::open_ipc => "open_recovery",
            project::file::recovery::save_ipc => "save_recovery",
            project::file::recovery::finish_ipc => "finish_recovery",
            project::file::history_cache,
            save_image_ipc,
            export_image_ipc,
            confirm_identification_ipc,
            change_color_filter,
            lookup_object,
            default_params_ipc,
            recorded_step_settings_ipc,
            project::file::resume_history_step_ipc,
            draft_source_key_ipc,
            preview_step_ipc,
            prepare_boost_ipc,
            noise_preview::prepare_noise_ipc,
            noise_preview::render_noise_ipc,
            noise_preview::assess_noise_ipc,
            external_tools_ipc,
            executable_consent::choose_external_program,
            graxpert::graxpert_status_ipc,
            starnet::star_engines,
            starnet::cancel_starnet_download,
            star_layers::external_stars_step,
            star_layers::separate_stars_ipc,
            star_layers::star_preview_ready_ipc,
            graxpert::graxpert_gradient_ipc,
            external_optics_step_ipc,
            external_diagnostic,
            noise_preview::preview_noise_ipc,
            noise_preview::noise_preview_ready_ipc,
            optics::correct_optics_ipc,
            dust::dust_search_ipc,
            dust::dust_edit_ipc,
            dust::dust_close,
            dust_share::dust_share_ipc,
            optics::optics_preview_ready_ipc,
            sharp_preview::prepare_sharp_ipc,
            sharp_preview::render_sharp,
            gradient_view_ipc,
            color_view_ipc,
            alternative_preview_ipc,
            clear_preview,
            show_source_ipc,
            run_step_ipc,
            cancel_step,
            skip_step_ipc,
            restart_stretch_ipc,
            recipe_json_ipc,
            render_view_ipc,
            memory_mb,
            autotest_config,
            finish_autotest,
            autotest_trace
        ])
        .build(context)
        .expect("impossible de démarrer HelloPhotons")
        .run(|_app, _event| {
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Opened { urls } = _event {
                project_files::opened(_app, urls);
            }
        });
}
