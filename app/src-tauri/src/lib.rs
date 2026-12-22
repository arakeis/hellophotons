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
mod dust;
mod finishing;
mod gaia;
mod graxpert;
pub mod laboratory;
mod noise_apply;
mod noise_preview;
mod optics;
mod project;
mod project_files;
mod quality;
mod rc_astro;
mod recipe_sd;
mod sharp_preview;
mod sky_catalog;
mod stacking;
mod star_layers;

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
    catalog_root: Option<PathBuf>,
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
    starnet: RwLock<Option<(PathBuf, String)>>,
    finishing: Arc<finishing::Cache>,
    finish_revision: std::sync::atomic::AtomicU64,
    external_revision: std::sync::atomic::AtomicU64,
    external_runner: Arc<hp_external::Runner>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            catalog_root: None,
            registry: Registry::new(),
            timeline: Mutex::default(),
            project: RwLock::default(),
            generation: Mutex::default(),
            running: Mutex::default(),
            external_status: RwLock::default(),
            graxpert_status: RwLock::default(),
            starnet: RwLock::default(),
            finishing: Arc::default(),
            finish_revision: Default::default(),
            external_revision: Default::default(),
            external_runner: Arc::default(),
        }
    }
}

impl AppState {
    fn record(&self, project: &Project) -> ProjectView {
        let mut timeline = self.timeline.lock().expect("verrou");
        timeline.record(project);
        timeline.view(project, &self.registry)
    }

    fn graxpert_cli(&self, noise: bool) -> Option<rc_astro::Cli> {
        self.graxpert_status.read().expect("verrou").cli(noise)
    }
    fn noise_cli(&self) -> Option<rc_astro::Cli> {
        self.external_status.read().expect("verrou").cli(rc_astro::Tool::Noise)
    }
}

#[tauri::command]
async fn external_tools(path: Option<PathBuf>, state: State<'_, AppState>) -> Result<rc_astro::Status, String> {
    use std::sync::atomic::Ordering;
    let revision = state.external_revision.fetch_add(1, Ordering::SeqCst) + 1;
    let status = tauri::async_runtime::spawn_blocking(move || rc_astro::probe(path))
        .await
        .map_err(|error| error.to_string())?;
    let mut project = state.project.write().expect("verrou");
    if state.external_revision.load(Ordering::SeqCst) != revision {
        return Err("Une vérification plus récente a été lancée.".into());
    }
    if let Some(project) = project.as_mut() {
        project.optics_cli = status.cli(rc_astro::Tool::Correct);
        project.star_engine_available = status.stars.available || state.starnet.read().expect("verrou").is_some();
    }
    *state.external_status.write().expect("verrou") = status.clone();
    Ok(status)
}

#[tauri::command]
fn external_optics_step(state: State<'_, AppState>) -> Result<Option<project::StepView>, String> {
    with_project(&state, |p| Ok(p.optics_step(&state.registry)))
}

#[tauri::command]
fn external_diagnostic(state: State<'_, AppState>) -> Option<String> {
    state.external_runner.diagnostic()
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
    load: impl FnOnce() -> Result<hp_io::ImageFile, String> + Send + 'static,
) -> Result<Opened, String> {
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
        Ok::<_, String>((p, read_ms, ms(t), analyze_ms))
    })
    .await
    .map_err(|e| e.to_string())??;
    let solve_on_open =
        try_astrometry && project.wcs.is_none() && (astrometry::bundled().is_some() || astrometry::locate().is_some());
    let mut guard = state.project.write().expect("verrou");
    let external = state.external_status.read().expect("verrou");
    project.optics_cli = external.cli(rc_astro::Tool::Correct);
    project.star_engine_available = external.stars.available || state.starnet.read().expect("verrou").is_some();
    state.timeline.lock().expect("verrou").clear();
    let view = state.record(&project);
    *guard = Some(project);
    *state.generation.lock().expect("verrou") += 1;
    Ok(Opened {
        project: view,
        read_ms,
        prepare_ms,
        analyze_ms,
        solve_on_open,
    })
}

/// Ouvre un fichier FITS, XISF ou TIFF (le format est choisi d'après l'extension).
#[tauri::command]
async fn open_image(
    path: PathBuf,
    stack_input: Option<stacking::StackInput>,
    state: State<'_, AppState>,
) -> Result<Opened, String> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let solve = stack_input.is_none()
        || std::env::var_os("HP_AUTOTEST").is_none()
        || std::env::var("HP_UI_STACK").as_deref() == Ok("solve");
    open_with(name, &state, solve, move || {
        if let Some(input) = stack_input {
            return input.read(&path);
        }
        hp_io::read_image(&path).map_err(|e| e.to_string())
    })
    .await
}

/// Lit le projet ouvert, ou renvoie une erreur s'il n'y en a pas.
fn with_project<T>(state: &AppState, f: impl FnOnce(&Project) -> Result<T, String>) -> Result<T, String> {
    let guard = state.project.read().expect("verrou");
    f(guard.as_ref().ok_or("aucune image ouverte")?)
}

/// Enregistre l'image courante en XISF ou en FITS (d'après l'extension), avec ses mots-clés.
#[tauri::command]
async fn save_image(path: PathBuf, state: State<'_, AppState>) -> Result<(), String> {
    let (shown, header) = with_project(&state, |p| Ok((p.current.clone(), p.header.clone())))?;
    tauri::async_runtime::spawn_blocking(move || hp_io::save_image(&path, shown.image(), &header))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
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

/// Étape 10 : exporte l'image courante dans les formats choisis.
/// `base` : dossier + nom choisis par l'utilisateur, sans extension. `recipe` : écrit aussi
/// `base.recette.json`, la liste des étapes et de leurs réglages.
#[tauri::command]
async fn export_image(
    base: PathBuf,
    formats: Vec<ExportFormat>,
    jpeg_quality: u8,
    recipe: bool,
    finish: Option<FinishExport>,
    state: State<'_, AppState>,
) -> Result<Exported, String> {
    if formats.is_empty() {
        return Err("aucun format choisi".into());
    }
    let finish = finish.unwrap_or_default();
    let (source, header, mut snapshot, generation) = with_project(&state, |p| {
        Ok((
            annotation::Source {
                image: p.current.clone(),
                layers: p.star_layers.clone(),
                stars_v2: finish.stars_v2,
                wcs: p.wcs,
            },
            p.header.clone(),
            p.clone(),
            *state.generation.lock().expect("verrou"),
        ))
    })?;
    let annotation = finish.annotation.unwrap_or_default();
    let t = Instant::now();
    let mix = serde_json::json!({"jpegQuality":jpeg_quality.clamp(1,100),"wcs":source.wcs,"starsAmount":finish.stars_amount.unwrap_or(100),"starsSize":finish.stars_size.unwrap_or(100),"starsV2":finish.stars_v2,"annotation":annotation});
    let recorded = mix.clone();
    let fmts = formats.clone();
    let (mut paths, export_entry) = tauri::async_runtime::spawn_blocking(move || {
        let amount = finish.stars_amount.unwrap_or(100);
        let size = finish.stars_size.unwrap_or(100);
        let clean_options = annotation::Options::default();
        let output = if annotation.clean_only {
            &clean_options
        } else {
            &annotation
        };
        let painted = source.rasterize(output, amount, size);
        let mut paths =
            hp_io::export(&base, &painted, &header, &fmts, jpeg_quality.clamp(1, 100)).map_err(|e| e.to_string())?;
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
                .map_err(|e| e.to_string())?,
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
        Ok::<_, String>((paths, snapshot.recipe.entries().last().expect("export").clone()))
    })
    .await
    .map_err(|e| e.to_string())??;
    let files: Vec<String> = paths.drain(..).map(|p| p.to_string_lossy().into_owned()).collect();
    let mut guard = state.project.write().expect("verrou");
    let project = guard.as_mut().ok_or("aucune image ouverte")?;
    if generation != *state.generation.lock().expect("verrou") {
        return Err("Projet changé pendant l’export.".into());
    }
    project.recipe.push(export_entry);
    Ok(Exported {
        files,
        project: state.record(project),
    })
}

/// Valide l'identification de l'étape 1.
#[tauri::command]
fn confirm_identification(identity: Identity, state: State<'_, AppState>) -> Result<ProjectView, String> {
    let mut guard = state.project.write().expect("verrou");
    let project = guard.as_mut().ok_or("aucune image ouverte")?;
    project.confirm(identity);
    Ok(state.record(project))
}

/// Cherche un objet dans le catalogue intégré (quand l'utilisateur corrige le nom).
#[tauri::command]
fn lookup_object(text: String) -> Option<hp_analyze::ObjectMatch> {
    hp_analyze::lookup(&text).map(hp_analyze::ObjectMatch::from)
}

#[tauri::command]
fn draft_source_key(step: u8, state: State<'_, AppState>) -> Result<String, String> {
    with_project(&state, |p| {
        Ok(format!(
            "{}:{step}:{:p}",
            *state.generation.lock().expect("verrou"),
            Arc::as_ptr(&p.source(step).pyramid)
        ))
    })
}

/// Réglages par défaut d'une étape (affichés dans les options avancées).
/// `linked` : pour l'étirement, faux = chaque couleur a ses propres réglages (bi-bande).
#[tauri::command]
fn default_params(
    step: u8,
    linked: Option<bool>,
    automatic: Option<bool>,
    state: State<'_, AppState>,
) -> Result<Params, String> {
    with_project(&state, |p| {
        if step == 7 && automatic == Some(true) {
            let process = state.registry.for_step(step).ok_or("étape pas encore disponible")?;
            return Ok(process.default_params(p.source(step).image(), &p.ctx));
        }
        p.default_params(step, linked, &state.registry)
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
}

/// Aperçu en direct : la courbe de l'étape est appliquée à l'affichage, sans recalculer l'image.
#[tauri::command]
async fn preview_step(
    step: u8,
    params: Params,
    display: Option<bool>,
    state: State<'_, AppState>,
) -> Result<CurvePreview, String> {
    let shown = with_project(&state, |p| Ok(p.source(step)))?;
    let process = state.registry.for_step(step).ok_or("étape pas encore disponible")?;
    let generation = *state.generation.lock().expect("verrou");
    let source = shown.clone();
    let settings = params.clone();
    let (curves, preview) = tauri::async_runtime::spawn_blocking(move || {
        let img = shown.image();
        let curves = process
            .curves(img, &params)
            .map_err(|e| e.to_string())?
            .ok_or("cette étape n'a pas d'aperçu en direct")?;
        let mut preview = curve_preview(img, &curves);
        if step == 7 {
            preview.sky_reference = hp_process::ghs::sky_reference(img, &params);
        }
        Ok::<_, String>((curves, preview))
    })
    .await
    .map_err(|e| e.to_string())??;
    let mut guard = state.project.write().expect("verrou");
    if *state.generation.lock().expect("verrou") == generation
        && let Some(p) = guard.as_mut()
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
fn curve_preview(img: &hp_core::Image, curves: &[Vec<f32>]) -> CurvePreview {
    let n = img.channels();
    let len = img.width() * img.height();
    let stride = len.div_ceil(250_000).max(1);
    let last = (hp_core::CURVE_SAMPLES - 1) as f32;
    let at = |c: usize, v: f32| curves[c][(v.clamp(0.0, 1.0) * last).round() as usize];
    let before = (0..len)
        .step_by(stride)
        .map(|i| (0..n).map(|c| img.plane(c)[i]).sum::<f32>() / n as f32);
    let after = (0..len)
        .step_by(stride)
        .map(|i| (0..n).map(|c| at(c, img.plane(c)[i])).sum::<f32>() / n as f32);
    let after = hp_analyze::histogram(after, 256);
    CurvePreview {
        sky_reference: None,
        curve: (0..256)
            .map(|i| (0..n).map(|c| at(c, i as f32 / 255.0)).sum::<f32>() / n as f32)
            .collect(),
        before: hp_analyze::histogram(before, 256),
        shape: hp_analyze::shape(&after),
        after,
    }
}

/// Retire l'aperçu en direct (on quitte l'étape, ou on revient aux réglages de départ).
#[tauri::command]
fn clear_preview(state: State<'_, AppState>) {
    if let Some(p) = state.project.write().expect("verrou").as_mut() {
        p.preview = None;
    }
}

/// Diagnostic et aperçu compact du modèle, sans changer l’image du projet.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GradientView<'a> {
    advice: hp_core::Advice,
    analysis: &'a GradientAnalysis,
    preview: Vec<u8>,
    width: usize,
    height: usize,
}

#[tauri::command]
async fn gradient_view(params: Params, state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    let (source, applied, stretched) =
        with_project(&state, |p| Ok((p.source(3), p.gradient.clone(), p.ctx.stretched)))?;
    tauri::async_runtime::spawn_blocking(move || {
        let analysis = match applied.filter(|_| params.is_null()) {
            Some(analysis) => analysis,
            None if stretched => return Err("Le gradient se mesure sur l’image linéaire.".into()),
            None => {
                let params = GradientParams::parse(&params, source.image()).map_err(|e| e.to_string())?;
                Arc::new(gradient::analyze(source.image(), &params, &Job::new()).map_err(|e| e.to_string())?)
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
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Restaure un aperçu existant sans lancer de programme externe ni accéder au catalogue.
#[tauri::command]
fn alternative_preview(step: u8, params: Params, state: State<'_, AppState>) -> Result<Params, String> {
    with_project(&state, |p| {
        let source = p.source(step);
        if step == 4 {
            let settings = p.color_settings(&params).map_err(|e| e.to_string())?;
            let cached = source.gaia.lock().expect("verrou");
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
                .lock()
                .expect("verrou")
                .as_ref()
                .map(|preview| preview.status(cli.as_ref(), settings))
                .unwrap_or_else(|| serde_json::json!({"ready":false})))
        } else {
            Err("Étape sans aperçu externe.".into())
        }
    })
}

/// Analyse les références couleur de l’étape sur l’image linéaire de départ.
#[tauri::command]
async fn color_view(params: Params, state: State<'_, AppState>) -> Result<color::ColorAnalysis, String> {
    let (input, applied) = with_project(&state, |p| {
        if params.is_null()
            && let Some(report) = &p.color
        {
            return Ok((None, Some(report.clone())));
        }
        if !p.color_available() {
            return Err("L’équilibrage nécessite une image couleur linéaire.".into());
        }
        let settings = p.color_settings(&params).map_err(|e| e.to_string())?;
        Ok((Some((p.source(4), settings)), None))
    })?;
    if let Some(report) = applied {
        return Ok(report);
    }
    let (source, settings) = input.ok_or("image linéaire indisponible")?;
    tauri::async_runtime::spawn_blocking(move || {
        color::analyze(source.image(), &settings, &Job::new()).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Lance le traitement d'une étape. La progression arrive dans `on_progress` (de 0 à 1).
/// Si le calcul est annulé, l'erreur renvoyée vaut exactement `"annulé"`.
#[tauri::command]
async fn run_step(
    step: u8,
    params: Params,
    reduce_green: Option<bool>,
    on_progress: Channel<f32>,
    state: State<'_, AppState>,
) -> Result<ProjectView, String> {
    let reducing = reduce_green == Some(true);
    if reducing && step != 7 {
        return Err("La réduction du vert appartient à l’étirement.".into());
    }
    if step == hp_process::steps::DUST.number {
        return dust::review(&state, on_progress).await;
    }
    if step == 6 {
        return noise_apply::apply(&state, params, on_progress).await;
    }
    let (img, ctx, can_suggest_green, colors, boost, guide) = with_project(&state, |p| {
        let source = if reducing {
            p.green_source()
                .ok_or("La réduction du vert nécessite une image couleur fraîchement étirée.")?
        } else {
            p.source(step)
        };
        let colors = if step == 4 {
            if !p.color_available() {
                return Err("L’équilibrage nécessite une image couleur linéaire.".into());
            }
            let mut settings = p.color_settings(&params).map_err(|e| e.to_string())?;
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
        ))
    })?;
    let process: Arc<dyn Process> = if reducing {
        Arc::new(Green)
    } else {
        state.registry.for_step(step).ok_or("étape pas encore disponible")?
    };
    if step == 5 && ctx.stretched {
        return Err("La déconvolution utilise l’image linéaire.".into());
    }
    if step == 3 && ctx.stretched {
        return Err("Le gradient se retire sur l’image linéaire.".into());
    }
    let params = match boost {
        Some(settings) => serde_json::to_value(settings).map_err(|e| e.to_string())?,
        None => params,
    };
    let label = process.history_label(img.image(), &params);
    let generation = *state.generation.lock().expect("verrou");
    let job = Arc::new(Job::with_progress(move |f| {
        let _ = on_progress.send(f);
    }));
    {
        let mut running = state.running.lock().expect("verrou");
        if running.is_some() {
            return Err("un calcul est déjà en cours".into());
        }
        *running = Some(job.clone());
    }
    let t = Instant::now();
    let cache = state.finishing.clone();
    let (p, j, pr) = (params.clone(), job.clone(), process.clone());
    let result = tauri::async_runtime::spawn_blocking(move || {
        if step == 3 {
            let (corrected, analysis) = gradient::run(img.image(), &p, &j)?;
            Ok((Shown::new(corrected, false), Some(Arc::new(analysis)), false, None))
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
            let shown = Shown::with_pyramid(Arc::new(hp_preview::Pyramid::build(output, 1024)), img.stretch.clone());
            Ok((shown, None, false, None))
        } else if step == 9 {
            let settings = BoostParams::parse(&p)?;
            let basis = cache.basis(&img, guide.as_ref(), &settings, &j)?;
            let out = basis.apply(img.image(), &settings, &j)?;
            Ok((Shown::new(out, true), None, false, None))
        } else if let Some(settings) = colors {
            let (corrected, report) = color::run(img.image(), &settings, &j)?;
            Ok((Shown::new(corrected, false), None, false, Some((settings, report))))
        } else {
            let shown = compute_step(pr.as_ref(), step, img.image(), &ctx, &p, &j)?;
            let green = step == 7 && !reducing && can_suggest_green && green::detect(shown.image(), &j)?;
            Ok((shown, None, green, None))
        }
    })
    .await;
    *state.running.lock().expect("verrou") = None;
    let (shown, gradient, green_suggested, colors) = match result.map_err(|e| e.to_string())? {
        Ok(s) => s,
        Err(ProcessError::Cancelled) => return Err("annulé".into()),
        Err(e) => return Err(e.to_string()),
    };
    let mut guard = state.project.write().expect("verrou");
    if *state.generation.lock().expect("verrou") != generation {
        return Err("L’image de départ a changé pendant le calcul.".into());
    }
    let project = guard.as_mut().ok_or("aucune image ouverte")?;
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
    } else {
        project.apply(step, process.id(), &label, params, shown, duration);
        project.green_suggested = green_suggested;
    }
    Ok(state.record(project))
}

/// Pour ajuster une étape faite qui change la taille de l'image (recadrage) : l'écran montre
/// l'image de départ de l'étape, telle quelle. Renvoie sa taille (largeur, hauteur).
/// `clear_preview` revient à l'image courante.
#[tauri::command]
fn show_source(step: u8, state: State<'_, AppState>) -> Result<(usize, usize), String> {
    let mut guard = state.project.write().expect("verrou");
    let p = guard.as_mut().ok_or("aucune image ouverte")?;
    if !p.can_adjust(step) {
        return Err("cette étape ne peut plus être ajustée".into());
    }
    let src = p.source(step);
    p.preview = Some((step, src.stretch.clone()));
    Ok((src.image().width(), src.image().height()))
}

/// Demande l'arrêt du calcul en cours.
#[tauri::command]
fn cancel_step(state: State<'_, AppState>) {
    if let Some(job) = state.running.lock().expect("verrou").as_ref() {
        job.cancel();
    }
}

/// Restaure l’image préparée et retire les traitements appliqués ensuite.
#[tauri::command]
fn restart_stretch(state: State<'_, AppState>) -> Result<ProjectView, String> {
    let running = state.running.lock().expect("verrou");
    if running.is_some() {
        return Err("Un traitement est en cours.".into());
    }
    let mut guard = state.project.write().expect("verrou");
    let project = guard.as_mut().ok_or("aucune image ouverte")?;
    project.restart_stretch()?;
    *state.generation.lock().expect("verrou") += 1;
    Ok(state.record(project))
}

/// Passe une étape.
#[tauri::command]
fn skip_step(step: u8, state: State<'_, AppState>) -> Result<ProjectView, String> {
    let mut guard = state.project.write().expect("verrou");
    let project = guard.as_mut().ok_or("aucune image ouverte")?;
    project.skip(step)?;
    Ok(state.record(project))
}

/// La recette en JSON, pour la console technique.
#[tauri::command]
fn recipe_json(state: State<'_, AppState>, include_previews: Option<bool>) -> Result<String, String> {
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

async fn render_stretch_comparison(
    state: &AppState,
    comparison: StretchComparison,
    after: bool,
    region: Region,
) -> Result<Response, String> {
    let (source, committed, ctx, reference, draft_lut) = with_project(state, |p| {
        let source = if p.stretch_result_custom().is_some() {
            p.previous.clone().ok_or("image avant étirement indisponible")?
        } else if !p.ctx.stretched {
            p.current.clone()
        } else {
            return Err("image avant étirement indisponible".into());
        };
        let draft_lut = p
            .stretch_draft
            .as_ref()
            .filter(|(params, _)| Some(params) == comparison.draft.as_ref())
            .map(|(_, lut)| lut.clone());
        let committed = (p.stretch_result_custom().is_some() && comparison.draft.is_none()).then(|| p.current.clone());
        Ok((source, committed, p.ctx.clone(), p.stretch_reference.clone(), draft_lut))
    })?;
    let process = state.registry.for_step(7).ok_or("étirement indisponible")?;
    tauri::async_runtime::spawn_blocking(move || {
        let make_lut = |params: &Params| {
            let curves = process
                .curves(source.image(), params)
                .map_err(|e| e.to_string())?
                .ok_or("courbes d’étirement indisponibles")?;
            Ok::<_, String>(hp_preview::DisplayStretch::from_curves(&curves))
        };
        if after {
            if let Some(image) = committed {
                return Ok(Response::new(render(&image.pyramid, &image.raw, region)));
            }
            let draft = comparison.draft.ok_or("réglages d’étirement indisponibles")?;
            let lut = match draft_lut {
                Some(lut) => lut,
                None => make_lut(&draft)?,
            };
            return Ok(Response::new(render(&source.pyramid, &lut, region)));
        }
        let lut = if comparison.custom {
            if reference.get().is_none() {
                let params = process.default_params(source.image(), &ctx);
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

#[tauri::command]
async fn prepare_boost(state: State<'_, AppState>) -> Result<BoostPreparation, String> {
    let (source, suggested, guide) = with_project(&state, |p| {
        Ok((p.source(9), p.boost_settings(&Params::Null)?, p.linear_guide()))
    })?;
    let cache = state.finishing.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let basis = cache
            .basis(&source, guide.as_ref(), &suggested, &Job::new())
            .map_err(|e| e.to_string())?;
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
#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn render_view(
    recorded_step: Option<u8>,
    after: bool,
    raw: bool,
    gradient_sky: Option<bool>,
    integrated_color_preview: Option<Params>,
    color_references: Option<bool>,
    gradient_preview: Option<Params>,
    stretch_comparison: Option<StretchComparison>,
    green_preview: Option<u8>,
    boost_preview: Option<Params>,
    boost_stars: Option<star_layers::Mix>,
    boost_mask: Option<usize>,
    nxt_preview: Option<u8>,
    optics_preview: Option<bool>,
    native_optics: Option<bool>,
    sharp_preview: Option<rc_astro::Sharpen>,
    optics_options: Option<rc_astro::BlurOptions>,
    graxpert_gradient_preview: Option<bool>,
    graxpert_noise_preview: Option<bool>,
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
) -> Result<Response, String> {
    let region = Region {
        x,
        y,
        w,
        h,
        out_w: out_w.clamp(1, 8192),
        out_h: out_h.clamp(1, 8192),
    };
    if let Some(step) = recorded_step {
        let (shown, (dx, dy)) = {
            let history = state.timeline.lock().expect("verrou");
            let p = history.snapshot(step).ok_or("Image de cette étape indisponible.")?;
            if step == 8
                && let Some(layers) = &p.star_layers
            {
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
            }
        };
        let region = Region {
            x: x + dx as f64,
            y: y + dy as f64,
            ..region
        };
        return tauri::async_runtime::spawn_blocking(move || {
            let curve = if raw { &shown.raw } else { &shown.stretch };
            Response::new(render(&shown.pyramid, curve, region))
        })
        .await
        .map_err(|e| e.to_string());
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
        return graxpert::render_gradient(&state, after, raw, region).await;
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
        )
        .await;
    }
    if let Some(comparison) = noise_comparison {
        return noise_preview::render_comparison(&state, comparison, after, raw, region).await;
    }
    if let Some(intensity) = green_preview {
        let source = with_project(&state, |p| p.green_source().ok_or("image étirée indisponible".into()))?;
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
        .map_err(|e| e.to_string());
    }
    if let Some(comparison) = stretch_comparison {
        return render_stretch_comparison(&state, comparison, after, region).await;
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
                .map_err(|e| e.to_string())?;
            let edit = active.map(BoostEdit::new).transpose().map_err(|e| e.to_string())?;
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
    let (shown, preview, (dx, dy), gradient_preview) = with_project(&state, |p| {
        let gradient_preview = gradient_preview.filter(|_| !p.ctx.stretched);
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
                Some((step, curve)) => (p.source(*step), Some(curve.clone()), (0, 0)),
                None => (p.current.clone(), None, (0, 0)),
            }
        } else {
            // Après un recadrage, l'image d'avant est décalée pour tomber pile sous la courante.
            let off = p.previous_offset.unwrap_or((0, 0));
            (p.previous.clone().unwrap_or_else(|| p.current.clone()), None, off)
        };
        Ok((shown, preview, offset, gradient_preview))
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
    association: bool,
    file: Option<String>,
    contract: bool,
    stars: bool,
    gaia: bool,
    graxpert: bool,
    dust: bool,
    frames: bool,
    stacking: bool,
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
    let gaia = std::env::var_os("HP_UI_GAIA").is_some();
    let graxpert = std::env::var_os("HP_UI_GRAXPERT").is_some();
    let dust = std::env::var_os("HP_UI_DUST").is_some();
    let stacking = std::env::var_os("HP_UI_STACK").is_some();
    if stars || contract || gaia || graxpert || dust || stacking {
        // Un dossier neuf par scénario, aucun projet existant ne peut être remplacé.
        let dir = tempfile::Builder::new()
            .prefix("hp-verification-")
            .tempdir_in(report.parent().unwrap_or(std::path::Path::new(".")))
            .expect("dossier de test inaccessible");
        folder = dir.keep();
        eprintln!("Contrôles de finition dans {}", folder.display());
    }
    Some(AutotestConfig {
        association: std::env::var_os("HP_UI_ASSOCIATION").is_some(),
        file: std::env::var("HP_FILE").ok(),
        contract,
        stars,
        gaia,
        graxpert,
        dust,
        stacking,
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
    app.exit(if passed == Some(false) { 1 } else { 0 });
    Ok(())
}

/// Dimensionne la fenêtre avant de l’afficher, en pixels physiques sur l’écran courant.
fn fit_startup_window(window: &WebviewWindow) -> tauri::Result<()> {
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
    // L’autotest doit pouvoir recevoir les réponses IPC même si la session est verrouillée.
    if std::env::var_os("HP_AUTOTEST").is_some() {
        for window in &mut context.config_mut().app.windows {
            window.background_throttling = Some(tauri::utils::config::BackgroundThrottlingPolicy::Disabled);
        }
    }
    tauri::Builder::default()
        .on_page_load(|window,payload| {
            if std::env::var_os("HP_AUTOTEST").is_some(){
                eprintln!("Test : page {:?} {}",payload.event(),payload.url());
                let _=window.eval("setTimeout(()=>window.__TAURI_INTERNALS__.invoke('autotest_trace',{message:JSON.stringify({ready:document.readyState,body:document.body?.innerText.slice(0,900),scripts:[...document.scripts].map(s=>s.src)})}),2000)");
                let _=window.eval("window.addEventListener('error', e => window.__TAURI_INTERNALS__.invoke('finish_autotest',{report:JSON.stringify({passed:false,error:String(e.message)}),passed:false}));window.addEventListener('unhandledrejection', e => window.__TAURI_INTERNALS__.invoke('finish_autotest',{report:JSON.stringify({passed:false,error:String(e.reason)}),passed:false}));");
            }
        })
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            register_updater(app.handle())?;
            #[cfg(target_os = "linux")]
            if let Ok(dir) = app.path().resource_dir() {
                let _ = dust::RESOURCES.set(dir);
            }
            app.manage(AppState {
                catalog_root: app.path().app_local_data_dir().ok().map(|dir| dir.join("astap")),
                ..AppState::default()
            });
            if std::env::var_os("HP_AUTOTEST").is_some(){eprintln!("Test : fenêtres initialisées {:?}",app.webview_windows().keys().collect::<Vec<_>>());}
            if let Some(window) = app.get_webview_window("main") {
                if let Err(error) = fit_startup_window(&window) {
                    eprintln!("Impossible d’ajuster la fenêtre au lancement : {error}");
                }
                window.show()?;
                if std::env::var_os("HP_AUTOTEST").is_some(){let _=window.set_focus();}
            }
            Ok(())
        })
        .manage(project_files::LaunchProjects::from_args())
        .manage(stacking::StackState::default())
        .invoke_handler(tauri::generate_handler![
            stacking::stack_task,
            stacking::stack_cancel,
            stacking::stack_space,
            stacking::stack_folder,
            stacking::stack_recent,
            stacking::stack_tile,
            open_image,
            updater_configured,
            astrometry::sky_plan,
            astrometry::solve_sky,
            gaia::calibrate_gaia,
            gaia::import_color_profile,
            annotation::prepare_finish_preview,
            project_files::take_projects,
            project_files::available_name,
            project::file::save_project,
            project::file::open_project,
            project::file::restore_history,
            project::file::recovery_path,
            project::file::history_cache,
            save_image,
            export_image,
            confirm_identification,
            lookup_object,
            default_params,
            draft_source_key,
            preview_step,
            prepare_boost,
            noise_preview::prepare_noise,
            noise_preview::render_noise,
            noise_preview::assess_noise,
            external_tools,
            graxpert::graxpert_status,
            star_layers::star_engines,
            star_layers::separate_stars,
            star_layers::star_preview_ready,
            graxpert::graxpert_gradient,
            external_optics_step,
            external_diagnostic,
            noise_preview::preview_noise,
            noise_preview::noise_preview_ready,
            optics::correct_optics,
            optics::optics_preview_ready,
            sharp_preview::prepare_sharp,
            sharp_preview::render_sharp,
            gradient_view,
            color_view,
            alternative_preview,
            clear_preview,
            show_source,
            run_step,
            cancel_step,
            skip_step,
            restart_stretch,
            recipe_json,
            render_view,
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
