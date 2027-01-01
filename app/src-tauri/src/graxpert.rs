//! Appel du CLI GraXpert à partir de sa documentation publique.
pub(crate) mod display;
use crate::locks::{RecoverMutex, RecoverRwLock};
use hp_core::UiMessage;
use std::{
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, Mutex},
    time::Duration,
};

use hp_core::{Image, Job, Params, ProcessError};
use hp_external::{Error, Executable, Format, Runner, Workspace};
use hp_preview::{Pyramid, Region, render};
use rayon::prelude::*;
use serde::Serialize;
use tauri::{
    State,
    ipc::{Channel, Response},
};

use crate::{
    AppState,
    project::{ProjectView, Shown},
    rc_astro::Cli,
    with_project,
};

pub const GRADIENT: &str = "gradient.graxpert.v3";
pub const DENOISE: &str = "denoise.graxpert.v2";

const NAMES: &[&str] = if cfg!(windows) {
    &["GraXpert-win64.exe", "GraXpert.exe"]
} else if cfg!(target_os = "macos") {
    &["GraXpert", "graxpert"]
} else {
    &["GraXpert-linux", "graxpert", "GraXpert", "GraXpert.AppImage"]
};

#[derive(Clone, Default, Serialize)]
pub struct Status {
    pub path: Option<PathBuf>,
    pub version: Option<String>,
    pub gradient: bool,
    pub noise: bool,
    /// Chemin enregistré sans choix dans la fenêtre du système.
    pub unchosen: bool,
}

impl Status {
    pub fn cli(&self, noise: bool) -> Option<Cli> {
        Some(Cli {
            path: self
                .path
                .clone()
                .filter(|_| if noise { self.noise } else { self.gradient })?,
            version: self.version.clone(),
        })
    }
}

pub(crate) fn executable_matches(path: &Path) -> bool {
    NAMES.iter().any(|name| Executable { name }.matches(path))
}

/// Sur Mac, l’utilisateur désigne l’application ; le CLI se trouve à l’intérieur.
pub(crate) fn inside_bundle(path: PathBuf) -> PathBuf {
    if path.extension().is_some_and(|ext| ext == "app") {
        path.join("Contents/MacOS/GraXpert")
    } else {
        path
    }
}

pub(crate) fn candidates() -> Vec<PathBuf> {
    let mut candidates = vec![PathBuf::from("/Applications/GraXpert.app/Contents/MacOS/GraXpert")];
    if let Some(home) = std::env::var_os("HOME") {
        candidates.push(PathBuf::from(home).join("Applications/GraXpert.app/Contents/MacOS/GraXpert"));
    }
    for key in ["ProgramFiles", "LOCALAPPDATA"] {
        if let Some(root) = std::env::var_os(key) {
            candidates.push(PathBuf::from(root).join("GraXpert/GraXpert.exe"));
        }
    }
    NAMES
        .iter()
        .flat_map(|name| Executable { name }.candidates(candidates.clone()))
        .collect()
}

fn locate() -> Option<PathBuf> {
    candidates().into_iter().find(|path| executable_matches(path))
}

pub(crate) fn probe_cli(path: Option<PathBuf>) -> Status {
    let Some(path) = path.or_else(locate) else {
        return Status::default();
    };
    let path = inside_bundle(path);
    let mut status = Status {
        path: Some(path.clone()),
        ..Status::default()
    };
    if !executable_matches(&path) {
        return status;
    }
    let Ok(work) = Workspace::new() else { return status };
    let run = |args: &[&str]| {
        let mut command = Command::new(&path);
        command.args(args);
        work.execute(command, &Job::new(), Duration::from_secs(8), |_| {})
            .ok()
            .map(|output| String::from_utf8_lossy(&[output.stdout, output.stderr].concat()).into_owned())
    };
    if let Some(help) = run(&["-h"]) {
        let gradient_help = if help.contains("-correction") {
            Some(help.clone())
        } else {
            run(&["-cmd", "background-extraction", "-h"])
        };
        status.gradient = gradient_help
            .is_some_and(|text| text.contains("-cli") && text.contains("-correction") && text.contains("-smoothing"));
        status.noise = help.contains("denoising")
            && run(&["-cmd", "denoising", "-h"]).is_some_and(|text| text.contains("-strength"));
        if status.gradient || status.noise {
            status.version = run(&["-v"]).and_then(|value| {
                value
                    .split_once("version:")
                    .map_or(value.as_str(), |(_, version)| version)
                    .split_whitespace()
                    .map(|word| word.trim_start_matches('v'))
                    .find(|word| word.starts_with(|c: char| c.is_ascii_digit()) && word.contains('.'))
                    .map(str::to_owned)
            });
        }
    }
    status
}

#[tauri::command(rename = "graxpert_status")]
pub async fn graxpert_status_ipc(
    path: Option<PathBuf>,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<Status, tauri::ipc::InvokeError> {
    let result = async {
        use crate::executable_consent::{Tool, allowed};
        let path = match path.map(inside_bundle) {
            Some(path) if executable_matches(&path) => match allowed(&app, Tool::Graxpert, &path) {
                Some(path) => Some(path),
                None => {
                    let status = Status {
                        path: Some(path),
                        unchosen: true,
                        ..Status::default()
                    };
                    *state.graxpert_status.write_safe() = status.clone();
                    return Ok(status);
                }
            },
            other => other,
        };
        graxpert_status(path, state).await
    }
    .await;
    native_messages.reply(result)
}

async fn graxpert_status(path: Option<PathBuf>, state: State<'_, AppState>) -> Result<Status, UiMessage> {
    let status = tauri::async_runtime::spawn_blocking(move || probe_cli(path))
        .await
        .map_err(|e| e.to_string())?;
    *state.graxpert_status.write_safe() = status.clone();
    Ok(status)
}

#[derive(Clone, Copy)]
pub enum Operation {
    Gradient { division: bool, smoothing: u8 },
    Noise(u8),
}

// Repli limité à cette session, au programme/version et à l’opération concernés.
// Les préférences du logiciel externe ne sont jamais modifiées.
static CPU_FALLBACK: Mutex<Vec<(Cli, bool)>> = Mutex::new(Vec::new());

fn core_ml_failure(line: &[u8]) -> bool {
    let text = String::from_utf8_lossy(line);
    text.contains("Failed to create MLModel") || text.contains("Failed to build the model execution plan")
}

fn progress(line: &[u8], job: &Job) {
    let text = String::from_utf8_lossy(line);
    if let Some(value) = text
        .split_once("Progress:")
        .and_then(|(_, text)| text.trim().strip_suffix('%'))
        .and_then(|text| text.trim().parse::<f32>().ok())
        .filter(|value| value.is_finite() && (0.0..=100.0).contains(value))
    {
        let _ = job.step(0.1 + 0.8 * value / 100.0);
    }
}

/// Variante locale du modèle 3.0.2 : mêmes poids, seule la dimension batch est fixée.
/// Aucun code GraXpert n’est lu ni modifié ; le fichier ONNX dérivé reste distinct.
pub(crate) fn coreml_model(cli: &Cli) -> Option<String> {
    if !cfg!(target_os = "macos") || cli.path != Path::new("/Applications/GraXpert.app/Contents/MacOS/GraXpert") {
        return None;
    }
    let root = PathBuf::from(std::env::var_os("HOME")?).join("Library/Application Support/GraXpert");
    let preferences: serde_json::Value =
        serde_json::from_slice(&std::fs::read(root.join("preferences.json")).ok()?).ok()?;
    if preferences["denoise_ai_version"] != "3.0.2" || preferences["ai_gpu_acceleration"] != true {
        return None;
    }
    validated_coreml_model(&root.join("denoise-ai-models"))
}
fn validated_coreml_model(root: &Path) -> Option<String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let alias = "0.0.1";
    let metadata: serde_json::Value =
        serde_json::from_slice(&std::fs::read(root.join(alias).join("hellophotons-model.json")).ok()?).ok()?;
    if metadata["baseModel"] != "3.0.2"
        || metadata["localCliAlias"] != alias
        || metadata["batchSize"] != 1
        || metadata["weightsUnchanged"] != true
        || metadata["graphNodesUnchanged"] != true
    {
        return None;
    }
    fn sha(path: &Path) -> Option<String> {
        let mut file = std::fs::File::open(path).ok()?;
        let mut hash = Sha256::new();
        let mut buffer = vec![0; 1024 * 1024];
        loop {
            let n = file.read(&mut buffer).ok()?;
            if n == 0 {
                break;
            }
            hash.update(&buffer[..n]);
        }
        Some(format!("{:x}", hash.finalize()))
    }
    if sha(&root.join("3.0.2/model.onnx"))?.as_str() != metadata["sourceSha256"].as_str()?
        || sha(&root.join(alias).join("model.onnx"))?.as_str() != metadata["fixedSha256"].as_str()?
    {
        return None;
    }
    Some(alias.into())
}
fn execution_command(cli: &Cli, input: &Path, output: &Path, operation: Operation, cpu: bool) -> Command {
    let model = if !cpu && matches!(operation, Operation::Noise(_)) {
        coreml_model(cli)
    } else {
        None
    };
    execution_command_with_model(cli, input, output, operation, cpu, model.as_deref())
}
fn execution_command_with_model(
    cli: &Cli,
    input: &Path,
    output: &Path,
    operation: Operation,
    cpu: bool,
    model: Option<&str>,
) -> Command {
    let mut command = command(cli, input, output, operation);
    if cpu {
        command.args(["-gpu", "false"]);
        if matches!(operation, Operation::Noise(_)) {
            command.args(["-batch_size", "1"]);
        }
    } else if matches!(operation, Operation::Noise(_))
        && let Some(model) = model
    {
        command.args(["-ai_version", model, "-batch_size", "1", "-gpu", "true"]);
    }
    command
}

fn command(cli: &Cli, input: &Path, output: &Path, operation: Operation) -> Command {
    let mut command = Command::new(&cli.path);
    command
        .arg(input)
        .args(["-cli", "-output"])
        .arg(output.with_extension(""));
    match operation {
        Operation::Gradient { division, smoothing } => {
            command
                .args([
                    "-cmd",
                    "background-extraction",
                    "-correction",
                    if division { "Division" } else { "Subtraction" },
                    "-smoothing",
                ])
                .arg(format!("{:.2}", f32::from(smoothing) / 100.0));
        }
        Operation::Noise(strength) => {
            command
                .args(["-cmd", "denoising", "-strength"])
                .arg(format!("{:.2}", f32::from(strength) / 100.0));
        }
    }
    command
}

pub fn run(img: &Image, cli: &Cli, operation: Operation, job: &Job, runner: &Runner) -> Result<Image, ProcessError> {
    run_cli(img, cli, operation, job, runner, ExchangeMode::Linear)
}

/// Les deux premières variantes sont réservées au rejeu des anciennes recettes.
#[derive(Clone, Copy)]
pub(crate) enum ExchangeMode {
    Direct,
    GradientV2,
    Linear,
}

pub(crate) fn run_cli(
    img: &Image,
    cli: &Cli,
    operation: Operation,
    job: &Job,
    runner: &Runner,
    mode: ExchangeMode,
) -> Result<Image, ProcessError> {
    let failed = |error| runner.fail("GraXpert", error);
    if !executable_matches(&cli.path) {
        return Err(failed(Error::Launch(std::io::ErrorKind::NotFound.into())));
    }
    job.step(0.0)?;
    if matches!(operation, Operation::Noise(0)) {
        job.step(1.0)?;
        return Ok(img.clone());
    }
    // Au-delà de 1, GraXpert déplace le fond du ciel dès la lecture, y compris
    // en débruitage. Un seul gain pour tout le champ conserve le zéro et les
    // rapports RVB. Le retour flottant est déjà dans l'unité d'envoi.
    let peak = match mode {
        ExchangeMode::Direct => 1.0,
        _ => img.data().par_iter().copied().reduce(|| 1.0, f32::max),
    };
    let format = Format::LinearFits;
    let work = Workspace::new().map_err(failed)?;
    let exchange = if peak > 1.0 {
        let mut scaled = img.clone();
        scaled.data_mut().par_iter_mut().for_each(|v| *v /= peak);
        work.exchange(&scaled, format)
    } else {
        work.exchange(img, format)
    }
    .map_err(failed)?;
    job.step(0.1)?;
    let key = (cli.clone(), matches!(operation, Operation::Noise(_)));
    let cpu = CPU_FALLBACK.acquire().contains(&key);
    let mut core_ml_failed = false;
    let execution = work.execute(
        execution_command(cli, &exchange.input, &exchange.output, operation, cpu),
        job,
        hp_external::Deadline::image(img),
        |line| {
            core_ml_failed |= core_ml_failure(line);
            progress(line, job);
        },
    );
    let recovered = if matches!(execution, Err(Error::Exit(_) | Error::Reported(..))) && core_ml_failed && !cpu {
        job.step(0.11)?;
        if exchange.output.exists() {
            std::fs::remove_file(&exchange.output).map_err(|error| failed(Error::Workspace(error)))?;
        }
        let retry = job.segment(0.11, 0.9);
        work.execute(
            execution_command(cli, &exchange.input, &exchange.output, operation, true),
            &retry,
            hp_external::Deadline::image(img),
            |line| progress(line, &retry),
        )
        .map_err(failed)?;
        true
    } else {
        execution.map_err(failed)?;
        false
    };
    job.step(0.9)?;
    let mut result = exchange.read_result().map_err(failed)?;
    if !matches!(mode, ExchangeMode::Linear) {
        // Uniquement au rejeu : ces recettes ont enregistré le résultat de
        // l'ancien lecteur FITS, y compris son écrêtage et sa règle du maximum.
        let max = result.data().par_iter().copied().reduce(|| 0., f32::max);
        let gain = if max <= 1. { 1. } else { 1. / max.max(65_535.) };
        result
            .data_mut()
            .par_iter_mut()
            .for_each(|v| *v = (*v * gain).clamp(0., 1.));
    }
    if peak > 1.0 {
        result.data_mut().par_iter_mut().for_each(|v| *v *= peak);
    }
    if recovered {
        let summary = "Core ML indisponible ; calcul repris sur le processeur.";
        runner.record_diagnostic(
            format!("GraXpert · {summary}"),
            UiMessage::new("external.graxpert.cpuFallback", summary),
        );
        let mut fallback = CPU_FALLBACK.acquire();
        if !fallback.contains(&key) {
            fallback.push(key);
        }
    }
    job.step(1.0)?;
    Ok(result)
}

// Une seule pyramide en mémoire. Garder les mesures des deux essais à lissage
// identique ne nécessite ni seconde image ni second lancement automatique.
#[derive(Clone)]
pub(crate) struct GradientPreview {
    cli: Cli,
    settings: (bool, u8),
    image: Arc<Pyramid>,
    corners: CornerGaps,
}

#[derive(Clone, Copy, Default, Serialize)]
struct CornerGaps {
    before: Option<f32>,
    division: Option<f32>,
    subtraction: Option<f32>,
}

impl GradientPreview {
    pub(crate) fn status(&self, cli: Option<&Cli>, settings: (bool, u8)) -> Params {
        let comparable = Some(&self.cli) == cli && self.settings.1 == settings.1;
        serde_json::json!({
            "ready": comparable && self.settings == settings,
            "corners": comparable.then_some(self.corners)
        })
    }
}

/// Écart absolu maximal des quatre médianes au champ entier, en %.
/// Sur le vert linéaire (ou en mono), avant tout stretching d'affichage.
fn corner_gap(image: &Image) -> Option<f32> {
    const SIDE: usize = 128;
    let (w, h) = (image.width(), image.height());
    if w < 2 * SIDE || h < 2 * SIDE {
        return None;
    }
    let plane = image.plane(if image.channels() == 1 { 0 } else { 1 });
    let mut values = Vec::new();
    values.try_reserve_exact(plane.len()).ok()?;
    values.extend_from_slice(plane);
    let field = hp_core::stats::median_in_place(&mut values);
    if !field.is_finite() || field <= 0.0 {
        return None;
    }
    let mut gap = 0.0_f32;
    for y in [0, h - SIDE] {
        for x in [0, w - SIDE] {
            values.clear();
            for row in y..y + SIDE {
                let i = row * w + x;
                values.extend_from_slice(&plane[i..i + SIDE]);
            }
            let median = hp_core::stats::median_in_place(&mut values);
            let delta = 100.0 * (median / field - 1.0).abs();
            if !delta.is_finite() {
                return None;
            }
            gap = gap.max(delta);
        }
    }
    Some(gap)
}

#[tauri::command(rename = "graxpert_gradient")]
pub async fn graxpert_gradient_ipc(
    params: Params,
    apply: bool,
    on_progress: Channel<f32>,
    state: State<'_, AppState>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<ProjectView, tauri::ipc::InvokeError> {
    native_messages.reply(graxpert_gradient(params, apply, on_progress, state).await)
}

async fn graxpert_gradient(
    params: Params,
    apply: bool,
    on_progress: Channel<f32>,
    state: State<'_, AppState>,
) -> Result<ProjectView, UiMessage> {
    let (source, recipe) = with_project(&state, |p| {
        if p.ctx.stretched {
            return Err(UiMessage::new(
                "error.gradient.correctionLinear",
                "La correction du gradient utilise l’image linéaire.",
            ));
        }
        p.can_run(3)?;
        Ok((p.source(3), p.recipe.clone()))
    })?;
    let cli = state.graxpert_cli(false).ok_or(UiMessage::new(
        "error.gradient.graxpertUnavailable",
        "GraXpert n’est pas disponible pour le gradient.",
    ))?;
    let settings = (
        params["division"].as_bool().unwrap_or(false),
        params["smoothing"].as_u64().unwrap_or(10).min(100) as u8,
    );
    let job = Arc::new(Job::with_progress(move |progress| {
        let _ = on_progress.send(progress);
    }));
    {
        let mut running = state.running.acquire();
        if running.is_some() {
            return Err(UiMessage::new("error.operation.busy", "Un calcul est déjà en cours."));
        }
        *running = Some(job.clone());
    }
    let started = std::time::Instant::now();
    let input = source.clone();
    let runner = state.external_runner.clone();
    let work = job.clone();
    let chosen = cli.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let cache = input
            .graxpert_gradient
            .acquire()
            .as_ref()
            .filter(|p| p.cli == chosen && p.settings.1 == settings.1)
            .cloned();
        if let Some(preview) = &cache
            && preview.settings == settings
        {
            return Ok((preview.image.clone(), preview.corners));
        }
        let (division, smoothing) = settings;
        let corrected = run(
            input.image(),
            &chosen,
            Operation::Gradient { division, smoothing },
            &work,
            &runner,
        )?;
        let mut corners = cache.map(|p| p.corners).unwrap_or_else(|| CornerGaps {
            before: corner_gap(input.image()),
            ..Default::default()
        });
        if division {
            corners.division = corner_gap(&corrected);
        } else {
            corners.subtraction = corner_gap(&corrected);
        }
        Ok::<_, ProcessError>((Arc::new(Pyramid::build(corrected, 1024)), corners))
    })
    .await;
    let committed = (|| {
        let (pyramid, corners) = match result.map_err(|e| e.to_string())? {
            Ok(image) => image,
            Err(ProcessError::Cancelled) => return Err(UiMessage::cancelled()),
            Err(e) => return Err(UiMessage::from(e)),
        };
        let mut guard = state.project.write_safe();
        let project = guard
            .as_mut()
            .ok_or(UiMessage::new("error.project.none", "Aucune image ouverte."))?;
        project.can_run(3)?;
        if project.recipe != recipe
            || !Arc::ptr_eq(&project.source(3), &source)
            || state.graxpert_cli(false).as_ref() != Some(&cli)
        {
            return Err(UiMessage::new(
                "error.operation.inputChanged",
                "La source du calcul a changé.",
            ));
        }
        if job.is_cancelled() {
            return Err(UiMessage::cancelled());
        }
        if !apply {
            source.remember_preview(&pyramid, started);
        }
        *source.graxpert_gradient.acquire() = Some(GradientPreview {
            cli: cli.clone(),
            settings,
            image: pyramid.clone(),
            corners,
        });
        if apply {
            project.gradient = None;
            project.apply(3, GRADIENT, "Gradient retiré (GraXpert)",
                serde_json::json!({"engine": "graxpert", "division": settings.0, "smoothing": settings.1, "version": cli.version}),
                Shown::with_pyramid(pyramid, source.stretch.clone()), started.elapsed().as_millis() as u64);
        }
        Ok(state.record(project))
    })();
    *state.running.acquire() = None;
    committed
}

pub async fn render_gradient(
    state: &AppState,
    after: bool,
    raw: bool,
    region: Region,
    notify: Option<Channel<bool>>,
) -> Result<Response, UiMessage> {
    let source = with_project(state, |p| Ok(p.source(3)))?;
    let cli = state.graxpert_cli(false);
    let corrected = source
        .graxpert_gradient
        .acquire()
        .as_ref()
        .filter(|p| Some(&p.cli) == cli.as_ref())
        .map(|p| (p.settings.0, p.image.clone()));
    if let Some((division, image)) = corrected {
        return display::Pair::new(source, image, !division)
            .render(after, raw, region, notify)
            .await;
    }
    tauri::async_runtime::spawn_blocking(move || {
        Response::new(render(
            &source.pyramid,
            if raw { &source.raw } else { &source.stretch },
            region,
        ))
    })
    .await
    .map_err(UiMessage::unknown)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gradient_corners_use_linear_green_or_mono_and_ignore_bright_stars() {
        const W: usize = 512;
        for channels in [1, 3] {
            let mut image = Image::from_planes(W, W, channels, vec![0.0; W * W * channels]).unwrap();
            assert_eq!(corner_gap(&image), None);
            let green = image.plane_mut(channels / 2);
            green.fill(0.5);
            for row in green.as_chunks_mut::<W>().0.iter_mut().take(128) {
                row[..128].fill(0.375);
                row[W - 128..].fill(0.5625);
                row[12] = 1.0;
            }
            assert_eq!(corner_gap(&image), Some(25.0));
        }
        assert_eq!(
            corner_gap(&Image::from_planes(200, 300, 1, vec![1.0; 60000]).unwrap()),
            None
        );
    }

    #[test]
    fn gradient_comparison_requires_same_cli_and_smoothing() {
        let cli = Cli {
            path: "GraXpert".into(),
            version: Some("4".into()),
        };
        let cached = GradientPreview {
            cli: cli.clone(),
            settings: (true, 10),
            image: Arc::new(Pyramid::build(Image::from_planes(2, 2, 1, vec![0.5; 4]).unwrap(), 1024)),
            corners: CornerGaps {
                before: Some(12.0),
                division: Some(1.0),
                subtraction: None,
            },
        };
        assert_eq!(cached.status(Some(&cli), (true, 10))["ready"], true);
        let other_mode = cached.status(Some(&cli), (false, 10));
        assert_eq!(other_mode["ready"], false);
        assert_eq!(other_mode["corners"]["division"], 1.0);
        assert!(other_mode["corners"]["subtraction"].is_null());
        assert!(cached.status(Some(&cli), (true, 20))["corners"].is_null());
        assert!(cached.status(None, (true, 10))["corners"].is_null());
    }

    #[cfg(unix)]
    fn fixture(error: &str, cpu_success: bool) -> (tempfile::TempDir, Cli) {
        use std::os::unix::fs::PermissionsExt;
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("GraXpert");
        let script = format!(
            r#"#!/bin/sh
input="$1"
shift
mode=auto
while [ "$#" -gt 0 ]; do
  case "$1" in
    -gpu) mode="$2"; shift 2 ;;
    -output) output="$2"; shift 2 ;;
    *) shift ;;
  esac
done
printf '%s\n' "$mode" >> "$0.calls"
if [ "$mode" != false ]; then
  printf '%s' '{error}' >&2
  exit 7
fi
{cpu}
"#,
            cpu = if cpu_success {
                "cp \"$input\" \"$0.input.fits\" && cp \"$input\" \"$output.fits\""
            } else {
                "exit 8"
            }
        );
        std::fs::write(&path, script).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        (
            directory,
            Cli {
                path,
                version: Some("test".into()),
            },
        )
    }

    #[cfg(unix)]
    #[test]
    fn linear_round_trip_preserves_rgb_sky_and_overrange_stars() {
        let (_directory, cli) = fixture("Failed to create MLModel", true);
        // Le CLI factice recopie le FITS. Un seul pic hors plage suffisait
        // à déclencher un changement d'échelle pour la totalité du champ.
        let image = Image::from_planes(2, 1, 3, vec![0.012, 0.9, 0.013, 1.019, 0.015, 1.003]).unwrap();
        let runner = Runner::default();
        for operation in [
            Operation::Gradient {
                division: false,
                smoothing: 10,
            },
            Operation::Gradient {
                division: true,
                smoothing: 10,
            },
            Operation::Noise(60),
        ] {
            let result = run(&image, &cli, operation, &Job::new(), &runner).unwrap();
            for (a, b) in image.data().iter().zip(result.data()) {
                assert!((a - b).abs() <= f32::EPSILON * a, "{a} devenu {b}");
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn denoise_bounds_cli_input_and_preserves_legacy_replay() {
        let (_directory, cli) = fixture("Failed to create MLModel", true);
        let image = Image::from_planes(3, 1, 1, vec![0.0, 0.015, 1.25]).unwrap();
        let runner = Runner::default();
        let sent = || {
            hp_io::read_linear_fits(&cli.path.with_extension("input.fits"))
                .unwrap()
                .image
        };
        let noise = Operation::Noise(60);
        let output = run(&image, &cli, noise, &Job::new(), &runner).unwrap();
        assert_eq!(sent().data(), &[0.0, 0.015 / 1.25, 1.0]);
        assert_eq!(output.data()[0], 0.);
        assert!((output.data()[1] - 0.015).abs() <= 0.015 * f32::EPSILON);
        assert_eq!(output.data()[2], 1.25);
        let legacy = run_cli(&image, &cli, noise, &Job::new(), &runner, ExchangeMode::Direct).unwrap();
        assert_eq!(sent(), image);
        assert!(legacy.data()[1] < 0.000001);
    }

    #[test]
    fn gradient_display_tracks_the_cached_mode_and_preserves_the_before_image() {
        let mut pixels = vec![0.012; 4096 * 2];
        pixels.extend(vec![0.015; 4096]);
        for (i, v) in pixels.iter_mut().enumerate() {
            *v += (i % 7) as f32 * 0.0001;
        }
        let mut project =
            crate::project::Project::open("iris.fits".into(), Image::from_planes(64, 64, 3, pixels).unwrap());
        let source = project.current.clone();
        let before = source.stretch.transitions();
        for division in [false, true] {
            let preview = source.graxpert_display(division);
            assert_eq!(preview.apply(1, 0.0123), source.stretch.apply(1, 0.0123));
            assert_eq!(preview.apply(2, 0.0123) == 0, division);
            let params = serde_json::json!({"engine": "graxpert", "division": division, "smoothing": 10});
            project.apply(
                3,
                GRADIENT,
                "Gradient",
                params.clone(),
                Shown::new(source.image().clone(), false),
                0,
            );
            assert_eq!(project.current.stretch.transitions(), preview.transitions());
            assert_eq!(project.source(3).stretch.transitions(), before);
            assert_eq!(
                project.default_params(3, None, &hp_process::Registry::new()).unwrap(),
                params
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn recovers_core_ml_failure_and_reuses_cpu_only_for_the_same_cli_and_operation() {
        let (_directory, cli) = fixture("Failed to create MLModel", true);
        let image = genfits::generate(32, 24);
        let runner = Runner::default();
        for _ in 0..2 {
            let result = run(&image, &cli, Operation::Noise(43), &Job::new(), &runner).unwrap();
            assert_eq!(image, result);
        }
        assert_eq!(
            std::fs::read_to_string(cli.path.with_extension("calls")).unwrap(),
            "auto\nfalse\nfalse\n"
        );
        assert!(runner.diagnostic().unwrap().contains("processeur"));
        run(
            &image,
            &cli,
            Operation::Gradient {
                division: false,
                smoothing: 10,
            },
            &Job::new(),
            &runner,
        )
        .unwrap();
        let changed = Cli {
            version: Some("changed".into()),
            ..cli.clone()
        };
        run(&image, &changed, Operation::Noise(43), &Job::new(), &runner).unwrap();
        assert_eq!(
            std::fs::read_to_string(cli.path.with_extension("calls")).unwrap(),
            "auto\nfalse\nfalse\nauto\nfalse\nauto\nfalse\n"
        );
    }

    #[cfg(unix)]
    #[test]
    fn cancellation_before_cpu_retry_does_not_launch_a_second_process() {
        let (_directory, cli) = fixture("Failed to create MLModel", true);
        let signal = Arc::new(Mutex::new(None::<std::sync::Weak<Job>>));
        let handle = signal.clone();
        let job = Arc::new(Job::with_progress(move |value| {
            if value > 0.105 {
                handle.lock().unwrap().as_ref().unwrap().upgrade().unwrap().cancel();
            }
        }));
        *signal.lock().unwrap() = Some(Arc::downgrade(&job));
        assert!(matches!(
            run(
                &genfits::generate(32, 24),
                &cli,
                Operation::Noise(43),
                &job,
                &Runner::default()
            ),
            Err(ProcessError::Cancelled)
        ));
        assert_eq!(
            std::fs::read_to_string(cli.path.with_extension("calls")).unwrap(),
            "auto\n"
        );
    }

    #[test]
    fn parses_cli_progress_and_ignores_invalid_values() {
        let job = Job::new();
        progress(b"INFO Progress: 50%\n", &job);
        assert!((job.progress() - 0.5).abs() < 0.001);
        for line in [b"Progress: NaN%".as_slice(), b"Progress: 120%", b"unrelated 100%"] {
            progress(line, &job);
        }
        assert!((job.progress() - 0.5).abs() < 0.001);
    }

    #[cfg(unix)]
    #[test]
    fn does_not_retry_unrelated_errors_or_retry_a_failed_cpu_run() {
        let image = genfits::generate(32, 24);
        for (error, cpu_success, expected) in [
            ("Model file missing", true, "auto\n"),
            ("Failed to create MLModel", false, "auto\nfalse\n"),
        ] {
            let (_directory, cli) = fixture(error, cpu_success);
            assert!(run(&image, &cli, Operation::Noise(43), &Job::new(), &Runner::default()).is_err());
            assert_eq!(
                std::fs::read_to_string(cli.path.with_extension("calls")).unwrap(),
                expected
            );
        }
        let (_directory, cli) = fixture("Failed to create MLModel", true);
        let job = Job::new();
        job.cancel();
        assert!(matches!(
            run(&image, &cli, Operation::Noise(43), &job, &Runner::default()),
            Err(ProcessError::Cancelled)
        ));
        assert!(!cli.path.with_extension("calls").exists());
    }
    #[test]
    #[ignore = "nécessite GraXpert installé et ses modèles"]
    fn real_graxpert_detects_both_modes_and_validates_float_images() {
        let path = PathBuf::from(std::env::var_os("HP_REAL_GRAXPERT").expect("HP_REAL_GRAXPERT"));
        let status = probe_cli(Some(path));
        assert!(status.gradient && status.noise);
        let image = genfits::generate(512, 512);
        let runner = Runner::default();
        for (noise, operation) in [
            (
                false,
                Operation::Gradient {
                    division: false,
                    smoothing: 10,
                },
            ),
            (true, Operation::Noise(40)),
        ] {
            let result = run(&image, &status.cli(noise).unwrap(), operation, &Job::new(), &runner).unwrap();
            assert_ne!(result, image);
            assert_eq!(result.channels(), image.channels());
            assert!(result.data().iter().all(|v| v.is_finite()));
        }
    }

    #[test]
    fn cli_arguments_preserve_paths_and_select_the_correct_operation() {
        let cli = Cli {
            path: "/Applications/GraXpert.app/Contents/MacOS/GraXpert".into(),
            version: None,
        };
        let input = Path::new("/tmp/space name/input.fits");
        let output = Path::new("/tmp/space name/output.fits");
        let gradient = command(
            &cli,
            input,
            output,
            Operation::Gradient {
                division: true,
                smoothing: 12,
            },
        );
        assert_eq!(
            gradient.get_args().collect::<Vec<_>>(),
            [
                "/tmp/space name/input.fits",
                "-cli",
                "-output",
                "/tmp/space name/output",
                "-cmd",
                "background-extraction",
                "-correction",
                "Division",
                "-smoothing",
                "0.12"
            ]
        );
        let noise = command(&cli, input, output, Operation::Noise(38));
        assert!(noise.get_args().any(|arg| arg == "0.38"));
    }
}

#[cfg(test)]
mod fixed_batch_tests {
    use super::*;
    use sha2::{Digest, Sha256};
    #[test]
    fn validates_model_fingerprints_and_rejects_replaced_weights() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir(root.path().join("3.0.2")).unwrap();
        std::fs::create_dir(root.path().join("0.0.1")).unwrap();
        std::fs::write(root.path().join("3.0.2/model.onnx"), b"original").unwrap();
        std::fs::write(root.path().join("0.0.1/model.onnx"), b"fixed").unwrap();
        let meta = serde_json::json!({"baseModel":"3.0.2","localCliAlias":"0.0.1","batchSize":1,"weightsUnchanged":true,"graphNodesUnchanged":true,"sourceSha256":format!("{:x}",Sha256::digest(b"original")),"fixedSha256":format!("{:x}",Sha256::digest(b"fixed"))});
        std::fs::write(
            root.path().join("0.0.1/hellophotons-model.json"),
            serde_json::to_vec(&meta).unwrap(),
        )
        .unwrap();
        assert_eq!(validated_coreml_model(root.path()).as_deref(), Some("0.0.1"));
        std::fs::write(root.path().join("0.0.1/model.onnx"), b"changed").unwrap();
        assert!(validated_coreml_model(root.path()).is_none());
    }
    #[test]
    fn fixed_batch_is_used_only_for_noise_and_never_for_cpu_fallback() {
        let cli = Cli {
            path: "GraXpert".into(),
            version: None,
        };
        let args = |operation, cpu| {
            execution_command_with_model(
                &cli,
                Path::new("in.fits"),
                Path::new("out.fits"),
                operation,
                cpu,
                Some("0.0.1"),
            )
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
        };
        let gpu = args(Operation::Noise(60), false);
        assert!(gpu.windows(2).any(|p| p == ["-ai_version", "0.0.1"]));
        assert!(gpu.windows(2).any(|p| p == ["-batch_size", "1"]));
        assert!(gpu.windows(2).any(|p| p == ["-gpu", "true"]));
        let cpu = args(Operation::Noise(60), true);
        assert!(!cpu.contains(&"-ai_version".into()));
        assert!(cpu.windows(2).any(|p| p == ["-gpu", "false"]));
        assert!(
            !args(
                Operation::Gradient {
                    division: false,
                    smoothing: 10
                },
                false
            )
            .contains(&"-ai_version".into())
        );
    }
}

#[cfg(all(test, unix))]
mod version4_probe_tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    #[test]
    fn detects_background_arguments_in_the_command_specific_help() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("GraXpert");
        std::fs::write(&path,"#!/bin/sh\ncase \"$*\" in\n '-h') echo '-cli -cmd background-extraction denoising' ;;\n '-cmd background-extraction -h') echo '-cli -correction -smoothing' ;;\n '-cmd denoising -h') echo '-strength' ;;\n '-v') echo 'GraXpert version: 4.0.0' ;;\nesac\n").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        let status = probe_cli(Some(path));
        assert!(status.gradient);
        assert!(status.noise);
        assert_eq!(status.version.as_deref(), Some("4.0.0"));
    }
}

#[cfg(test)]
mod audit;
