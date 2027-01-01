//! Séparation externe et recomposition non destructive de l'image étirée.
use crate::locks::{RecoverMutex, RecoverRwLock};
use hp_core::UiMessage;
use std::{
    path::PathBuf,
    process::Command,
    sync::Arc,
    time::{Duration, Instant},
};

use hp_core::{Image, Job, ProcessError};
use hp_external::{Format, Runner, Workspace};
use hp_preview::{Region, render};
use serde::Serialize;
use tauri::{
    State,
    ipc::{Channel, Response},
};

use crate::{
    AppState,
    project::{ProjectView, Shown, StepView},
    rc_astro::{self, Tool},
    starnet, with_project,
};

#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize, Serialize)]
pub struct StarFinish {
    pub brightness: u8,
    pub saturation: u8,
}

#[derive(Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Mix {
    pub stars_amount: u8,
    pub stars_size: u8,
    pub stars_v2: Option<StarFinish>,
}

impl Mix {
    pub fn restores_original(self) -> bool {
        self.stars_amount == 100
            && self.stars_size == 100
            && self.stars_v2.is_none_or(|f| f.brightness == 100 && f.saturation == 100)
    }

    pub fn pixel(self, layer: &Image, i: usize, base: [f32; 3]) -> [f32; 3] {
        let amount = self.stars_amount.min(100) as f32 / 100.;
        if amount == 0. {
            return base;
        }
        let size = self.stars_size.min(100) as f32 / 100.;
        let planes: [_; 3] = std::array::from_fn(|c| layer.plane(c.min(layer.channels() - 1)));
        let v = planes.map(|p| p[i]);
        let w = layer.width();
        let (x, y) = (i % w, i / w);
        let Some(f) = self.stars_v2 else {
            return std::array::from_fn(|c| {
                let mut narrow = v[c];
                if size < 1. && narrow > 0. {
                    let p = planes[c];
                    narrow = narrow
                        .min(p[y * w + x.saturating_sub(1)])
                        .min(p[y * w + (x + 1).min(w - 1)])
                        .min(p[y.saturating_sub(1) * w + x])
                        .min(p[(y + 1).min(layer.height() - 1) * w + x])
                        .max(0.);
                }
                (base[c] + amount * (size * v[c] + (1. - size) * narrow)).clamp(0., 1.)
            });
        };
        let peak = v.into_iter().fold(0., f32::max);
        let mut scale = 1.;
        if size < 1. && peak > 0. {
            // Le rapport au pic voisin repère les épaules du profil.
            // Le cœur et les ailes très faibles sont préservés, même facteur RVB.
            let mut local = peak;
            for row in y.saturating_sub(1)..=(y + 1).min(layer.height() - 1) {
                for col in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                    for p in planes {
                        local = local.max(p[row * w + col]);
                    }
                }
            }
            let t = peak / local;
            scale -= (1. - size) * 0.90 * (1. - t) * (local / (local + 0.025));
        }
        let light = 0.2126 * v[0].max(0.) + 0.7152 * v[1].max(0.) + 0.0722 * v[2].max(0.);
        let sat = (f.saturation.min(200) as f32 - 100.) / 100.;
        let gain = f.brightness.min(200) as f32 / 100.;
        std::array::from_fn(|c| {
            let star = if v[c] < 0. {
                v[c]
            } else {
                (v[c] + sat * (v[c] - light)).max(0.) * scale * gain
            };
            (base[c] + amount * star).clamp(0., 1.)
        })
    }
}

#[derive(Clone)]
pub struct Layers {
    pub original: Arc<Shown>,
    pub object: Arc<Shown>,
    pub stars: Arc<Shown>,
    /// Faux si un ancien projet ne permet pas de retrouver la géométrie des étoiles.
    pub(crate) aligned: bool,
}

impl Layers {
    /// Une ancienne séparation ne peut pas être plaquée sur une image recadrée.
    pub(crate) fn validate_for(&self, image: &Image) -> Result<(), UiMessage> {
        let shape = |i: &Image| (i.width(), i.height(), i.channels());
        if !self.aligned
            || [&self.original, &self.object, &self.stars]
                .iter()
                .any(|s| shape(s.image()) != shape(image))
        {
            return Err(UiMessage::new(
                "error.stars.layerMismatch",
                "Les étoiles ne sont plus alignées sur l’image. Reviens avant la séparation.",
            ));
        }
        Ok(())
    }

    pub(crate) fn new(original: Arc<Shown>, object: Arc<Shown>) -> Self {
        let mut stars = original.image().clone();
        for (star, background) in stars.data_mut().iter_mut().zip(object.image().data()) {
            *star -= background;
        }
        let stars = Arc::new(Shown::new(stars, true));
        Self {
            original,
            object,
            stars,
            aligned: true,
        }
    }

    pub fn compose(&self, object: &Image, amount: u8, size: u8) -> Image {
        self.finish(
            object,
            Mix {
                stars_amount: amount,
                stars_size: size,
                stars_v2: None,
            },
        )
    }

    pub fn finish(&self, object: &Image, mix: Mix) -> Image {
        if mix.stars_amount == 0 {
            return object.clone();
        }
        if mix.restores_original() && object == self.object.image() {
            return self.original.image().clone();
        }
        let mut output = object.clone();
        let n = object.plane_len();
        let planes: [_; 3] = std::array::from_fn(|c| object.plane(c.min(object.channels() - 1)));
        let data = output.data_mut();
        for i in 0..n {
            let rgb = mix.pixel(self.stars.image(), i, planes.map(|p| p[i]));
            for c in 0..object.channels() {
                data[c * n + i] = rgb[c];
            }
        }
        output
    }
}

#[tauri::command]
pub fn external_stars_step(state: State<'_, AppState>) -> Option<StepView> {
    state
        .project
        .read_safe()
        .as_ref()
        .map(|project| project.stars_step(&state.registry))
}

fn starnet_progress(line: &[u8]) -> Option<f32> {
    let event: serde_json::Value = serde_json::from_slice(line).ok()?;
    if event["schema"].as_str()? != "starnetastro.cli.progress.v1"
        || event["event"].as_str()? != "progress"
        || event["stage"].as_str()? != "inference"
    {
        return None;
    }
    let current = event["current"].as_u64()?;
    let total = event["total"].as_u64()?;
    (total > 0 && current <= total).then_some(current as f32 / total as f32)
}

fn run_starnet(img: &Image, path: &std::path::Path, job: &Job, runner: &Runner) -> Result<Image, ProcessError> {
    let failed = |error| runner.fail("StarNet", error);
    let work = Workspace::new().map_err(failed)?;
    let exchange = work.exchange(img, Format::Fits).map_err(failed)?;
    let mut command = Command::new(path);
    command
        .current_dir(path.parent().expect("chemin absolu du CLI"))
        .arg("--input")
        .arg(&exchange.input)
        .arg("--output")
        .arg(&exchange.output)
        .arg("--machine-progress");
    if img.width().min(img.height()) < 512 {
        command.arg("--upsample");
    }
    work.execute(command, job, Duration::from_secs(30 * 60), |line| {
        if let Some(value) = starnet_progress(line) {
            let _ = job.step(value);
        }
    })
    .map_err(failed)?;
    exchange.read_result().map_err(failed)
}

#[tauri::command(rename = "separate_stars")]
pub async fn separate_stars_ipc(
    engine: String,
    apply: Option<bool>,
    on_progress: Channel<f32>,
    state: State<'_, AppState>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<ProjectView, tauri::ipc::InvokeError> {
    native_messages.reply(separate_stars(engine, apply, on_progress, state).await)
}

async fn separate_stars(
    engine: String,
    apply: Option<bool>,
    on_progress: Channel<f32>,
    state: State<'_, AppState>,
) -> Result<ProjectView, UiMessage> {
    let (source, recipe) = with_project(&state, |p| {
        p.can_run(8)?;
        Ok((p.source(8), p.recipe.clone()))
    })?;
    let (starnet, sxt) = match engine.as_str() {
        "sxt" => {
            let cli = state
                .external_status
                .read_safe()
                .cli(Tool::Stars)
                .ok_or(UiMessage::new(
                    "error.stars.sxtUnavailable",
                    "StarXTerminator indisponible.",
                ))?;
            (None, Some(cli))
        }
        "starnet" => {
            let cli = state.starnet.read_safe().clone().ok_or(UiMessage::new(
                "error.stars.acceptLicence",
                "Consulte et accepte la licence StarNet dans les réglages.",
            ))?;
            if source.image().width().min(source.image().height()) < 256 {
                return Err(UiMessage::new(
                    "error.stars.imageTooSmall",
                    "StarNet exige une image d’au moins 256 pixels de chaque côté.",
                ));
            }
            (Some(cli), None)
        }
        _ => {
            return Err(UiMessage::new(
                "error.stars.unknownEngine",
                "Moteur de séparation inconnu.",
            ));
        }
    };
    let using_sxt = sxt.is_some();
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
    let apply = apply.unwrap_or(true);
    let cache_key = if let Some(cli) = &sxt {
        format!("{}:{:?}", cli.path.display(), cli.version.as_ref())
    } else {
        starnet.as_ref().expect("moteur sélectionné").key()
    };
    let saved_key = cache_key.clone();
    let chosen_engine = engine.clone();
    let started = Instant::now();
    let input = source.clone();
    let work = job.clone();
    let runner = state.external_runner.clone();
    let version = sxt
        .as_ref()
        .and_then(|cli| cli.version.clone())
        .or_else(|| starnet.as_ref().map(starnet::Installation::version));
    let starnet_root = state.starnet_root.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        if starnet
            .as_ref()
            .is_some_and(|cli| !cli.still_valid(starnet_root.as_deref()))
        {
            return Err(ProcessError::Failed(UiMessage::new(
                "error.stars.licenceChanged",
                "L’installation ou la licence StarNet a changé. Consulte les réglages.",
            )));
        }
        let cached = input
            .star_previews
            .acquire()
            .iter()
            .find(|(engine, key, _)| engine == &chosen_engine && key == &cache_key)
            .map(|(_, _, shown)| shown.clone());
        if let Some(object) = cached {
            if work.is_cancelled() {
                return Err(ProcessError::Cancelled);
            }
            return Ok::<_, ProcessError>(Layers::new(input, object));
        }
        let image = if let Some(cli) = sxt {
            rc_astro::remove_stars(input.image(), &cli, &work, &runner)?
        } else {
            run_starnet(
                input.image(),
                &starnet.expect("moteur sélectionné").path,
                &work,
                &runner,
            )?
        };
        let layers = Layers::new(input, Arc::new(Shown::new(image, true)));
        if work.is_cancelled() {
            return Err(ProcessError::Cancelled);
        }
        Ok::<_, ProcessError>(layers)
    })
    .await;
    let committed = (|| {
        let layers = match result.map_err(|e| e.to_string())? {
            Ok(layers) => layers,
            Err(ProcessError::Cancelled) => return Err(UiMessage::cancelled()),
            Err(e) => return Err(UiMessage::from(e)),
        };
        let mut guard = state.project.write_safe();
        let project = guard
            .as_mut()
            .ok_or(UiMessage::new("error.project.none", "Aucune image ouverte."))?;
        if project.recipe != recipe || !Arc::ptr_eq(&source, &project.source(8)) {
            return Err(UiMessage::new(
                "error.stars.sourceChanged",
                "L’image a changé pendant la séparation.",
            ));
        }
        if job.is_cancelled() {
            return Err(UiMessage::cancelled());
        }
        let (id, label) = if using_sxt {
            ("stars.rc-astro.sxt", "Étoiles séparées (StarXTerminator)")
        } else {
            ("stars.starnet", "Étoiles séparées (StarNet)")
        };
        {
            let mut previews = source.star_previews.acquire();
            previews.retain(|(saved, _, _)| saved != &engine);
            previews.push((engine.clone(), saved_key, layers.object.clone()));
        }
        if !apply {
            source.remember_preview(&layers.object.pyramid, started);
            return Ok(state.record(project));
        }
        let shown = Shown::with_pyramid(layers.object.pyramid.clone(), layers.object.raw.clone());
        project.apply(
            8,
            id,
            label,
            serde_json::json!({"engine": engine, "version": version}),
            shown,
            started.elapsed().as_millis() as u64,
        );
        project.set_layers(layers);
        Ok(state.record(project))
    })();
    *state.running.acquire() = None;
    committed
}

fn current_cache_key(state: &AppState, engine: &str) -> Option<String> {
    if engine == "sxt" {
        let cli = state.external_status.read_safe().cli(Tool::Stars)?;
        Some(format!("{}:{:?}", cli.path.display(), cli.version.as_ref()))
    } else if engine == "starnet" {
        Some(state.starnet.read_safe().as_ref()?.key())
    } else {
        None
    }
}

#[tauri::command(rename = "star_preview_ready")]
pub fn star_preview_ready_ipc(
    engine: String,
    state: State<'_, AppState>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<bool, tauri::ipc::InvokeError> {
    native_messages.reply(star_preview_ready(engine, state))
}

fn star_preview_ready(engine: String, state: State<'_, AppState>) -> Result<bool, UiMessage> {
    let key = current_cache_key(&state, &engine);
    with_project(&state, |p| {
        Ok(p.source(8)
            .star_previews
            .acquire()
            .iter()
            .any(|(saved, saved_key, _)| saved == &engine && Some(saved_key) == key.as_ref()))
    })
}

pub async fn render_preview(
    state: &AppState,
    engine: &str,
    layer: &str,
    after: bool,
    region: Region,
) -> Result<Response, UiMessage> {
    let key = current_cache_key(state, engine);
    let (source, object) = with_project(state, |p| {
        let source = p.source(8);
        let object = source
            .star_previews
            .acquire()
            .iter()
            .find(|(saved, saved_key, _)| saved == engine && Some(saved_key) == key.as_ref())
            .map(|(_, _, shown)| shown.clone())
            .ok_or(UiMessage::new(
                "error.stars.previewUnavailable",
                "Aperçu de séparation indisponible.",
            ))?;
        Ok((source, object))
    })?;
    let layer = layer.to_owned();
    tauri::async_runtime::spawn_blocking(move || {
        let shown = if !after || layer == "original" {
            source
        } else if layer == "stars" {
            Layers::new(source, object).stars
        } else {
            object
        };
        Response::new(render(&shown.pyramid, &shown.raw, region))
    })
    .await
    .map_err(UiMessage::unknown)
}

pub async fn render_stars(state: &AppState, layer: &str, region: Region) -> Result<Response, UiMessage> {
    let shown = with_project(state, |p| {
        let layers = p.star_layers.as_ref().ok_or(UiMessage::new(
            "error.stars.layersUnavailable",
            "Aucune séparation d’étoiles.",
        ))?;
        layers.validate_for(p.current.image())?;
        Ok(match layer {
            "stars" => layers.stars.clone(),
            "original" => layers.original.clone(),
            _ => layers.object.clone(),
        })
    })?;
    tauri::async_runtime::spawn_blocking(move || Response::new(render(&shown.pyramid, &shown.raw, region)))
        .await
        .map_err(UiMessage::unknown)
}

// Le laboratoire n'accepte jamais la licence à la place de l'utilisateur.
// Le chemin et l'empreinte acceptée sont fournis hors de la recette.
pub(crate) fn laboratory_run(img: &Image, job: &Job, runner: &Runner) -> Result<Image, Box<dyn std::error::Error>> {
    let path = PathBuf::from(std::env::var_os("HP_STARNET_PATH").ok_or("HP_STARNET_PATH absent")?);
    let cli = starnet::laboratory_installation(&path, std::env::var("HP_STARNET_LICENSE").ok())
        .ok_or("Licence StarNet non validée ou installation incompatible")?;
    if img.width().min(img.height()) < 256 {
        return Err("StarNet exige une image d’au moins 256 pixels de chaque côté".into());
    }
    Ok(run_starnet(img, &cli.path, job, runner)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starnet_progress_counts_only_valid_inference_tiles() {
        let line = |event: &str, current: u64, total: u64| {
            serde_json::to_vec(&serde_json::json!({
                "schema": "starnetastro.cli.progress.v1", "event": event, "stage": "inference",
                "current": current, "total": total,
            }))
            .unwrap()
        };
        assert_eq!(starnet_progress(&line("progress", 3, 12)), Some(0.25));
        assert_eq!(starnet_progress(&line("progress", 12, 12)), Some(1.0));
        assert_eq!(starnet_progress(&line("start", 0, 12)), None);
        assert_eq!(starnet_progress(&line("progress", 1, 0)), None);
        assert_eq!(starnet_progress(&line("progress", 13, 12)), None);
        assert_eq!(starnet_progress(b"Processing... 25%"), None);
    }

    #[test]
    #[ignore = "nécessite StarXTerminator activé"]
    fn real_starxterminator_separates_and_recomposes() {
        let status = rc_astro::probe(None);
        let cli = status.cli(Tool::Stars).unwrap();
        let original = Arc::new(Shown::new(genfits::generate(512, 512), true));
        let starless = rc_astro::remove_stars(original.image(), &cli, &Job::new(), &Runner::default()).unwrap();
        assert_ne!(&starless, original.image());
        let layers = Layers::new(original.clone(), Arc::new(Shown::new(starless, true)));
        assert_eq!(&layers.compose(layers.object.image(), 100, 100), original.image());
    }

    #[test]
    fn restores_original_or_keeps_starless() {
        let original = Arc::new(Shown::new(Image::from_planes(2, 1, 1, vec![0.9, 0.2]).unwrap(), true));
        let object = Arc::new(Shown::new(Image::from_planes(2, 1, 1, vec![0.2, 0.25]).unwrap(), true));
        let layers = Layers::new(original.clone(), object.clone());
        assert_eq!(&layers.compose(object.image(), 100, 100), original.image());
        assert_eq!(&layers.compose(object.image(), 0, 100), object.image());
    }
    #[test]
    fn smooth_profile_preserves_center_symmetry_color_and_signed_residual() {
        let mut data = vec![0.1; 3 * 81];
        for i in 0..81 {
            let d = (i % 9) as f32 - 4.;
            let e = (i / 9) as f32 - 4.;
            for c in 0..3 {
                data[c * 81 + i] += [0.6, 0.4, 0.2][c] * (-(d * d + e * e) / 4.).exp();
            }
        }
        data[0] = 0.08;
        let orig = Arc::new(Shown::new(Image::from_planes(9, 9, 3, data).unwrap(), true));
        let obj = Arc::new(Shown::new(Image::from_planes(9, 9, 3, vec![0.1; 243]).unwrap(), true));
        let layers = Layers::new(orig.clone(), obj.clone());
        let mut mix = Mix {
            stars_amount: 100,
            stars_size: 100,
            stars_v2: Some(StarFinish {
                brightness: 100,
                saturation: 100,
            }),
        };
        assert_eq!(layers.finish(obj.image(), mix), *orig.image());
        mix.stars_size = 15;
        let small = layers.finish(obj.image(), mix);
        assert_eq!(small.plane(0)[0], 0.08);
        assert_eq!(small.plane(0)[40], orig.image().plane(0)[40]);
        assert!(small.plane(0)[41] < orig.image().plane(0)[41]);
        assert_eq!(small.plane(0)[41], small.plane(0)[49]);
        assert!(small.plane(0)[40..45].windows(2).all(|p| p[0] >= p[1]));
        assert!(((small.plane(0)[41] - 0.1) / (small.plane(2)[41] - 0.1) - 3.).abs() < 1e-5);
        mix.stars_v2 = Some(StarFinish {
            brightness: 70,
            saturation: 0,
        });
        let gray = layers.finish(obj.image(), mix);
        assert!((gray.plane(0)[40] - gray.plane(2)[40]).abs() < 1e-6);
        mix.stars_amount = 0;
        assert_eq!(layers.finish(obj.image(), mix), *obj.image());
    }
}
