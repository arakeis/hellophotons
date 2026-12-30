//! Préparation commune à la loupe et au traitement complet de l'étape 6.
use hp_core::UiMessage;
use std::sync::Arc;

use hp_analyze::Frame;
use hp_core::{Advice, Context, Job, ProcessError};
use hp_preview::{Pyramid, Region, render};
use hp_process::denoise::{self, Settings};
use serde::{Deserialize, Serialize};
use tauri::{
    State,
    ipc::{Channel, Response},
};

use crate::{AppState, project::Shown, rc_astro, with_project};

#[derive(Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Engine {
    #[default]
    Integrated,
    Nxt,
    Graxpert,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct NoiseParams {
    pub engine: Engine,
    #[serde(flatten)]
    pub settings: Settings,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preparation {
    sky: Frame,
    reliable: bool,
    snr: Option<f32>,
    #[serde(serialize_with = "crate::native_message::serialize_advice")]
    advice: Advice,
    suggested: Settings,
}

#[tauri::command(rename = "prepare_noise")]
pub async fn prepare_noise_ipc(
    state: State<'_, AppState>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<Preparation, tauri::ipc::InvokeError> {
    native_messages.reply(prepare_noise(state).await)
}

async fn prepare_noise(state: State<'_, AppState>) -> Result<Preparation, UiMessage> {
    let (src, ctx, applied) = with_project(&state, |p| {
        if p.ctx.stretched && !p.noise_replays_later() {
            return Err(UiMessage::new(
                "error.noise.linearRequired",
                "Le débruitage se fait sur l’image linéaire.",
            ));
        }
        Ok((p.source(6), p.ctx.clone(), p.can_adjust(6)))
    })?;
    tauri::async_runtime::spawn_blocking(move || {
        let basis = src.noise_basis()?;
        let sky = basis.references.frames[0];
        let advice = if applied {
            Advice::localized(
                hp_core::Level::Available,
                hp_core::UiMessage::new("advice.noise.applied.title", "Bruit réduit"),
                hp_core::UiMessage::new(
                    "advice.noise.applied.sentence",
                    "La loupe compare le résultat à l’image avant cette étape.",
                ),
            )
        } else {
            denoise::advice(&basis.references)
        };
        Ok(Preparation {
            sky,
            reliable: basis.references.reliable,
            snr: basis.references.snr,
            advice,
            suggested: Settings::suggested(&ctx, basis.references.reliable),
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

pub fn rc_result(
    src: &Shown,
    cli: &rc_astro::Cli,
    runner: &hp_external::Runner,
    intensity: u8,
    job: &Job,
) -> Result<Arc<Pyramid>, ProcessError> {
    let intensity = intensity.min(100);
    job.step(0.0)?;
    if let Some(cached) = src.rc_noise.lock().expect("verrou").get(cli, intensity) {
        job.step(1.0)?;
        return Ok(cached);
    }
    let output = if cli
        .path
        .file_stem()
        .is_some_and(|name| name.eq_ignore_ascii_case("rc-astro"))
    {
        rc_astro::run(src.image(), cli, intensity, job, runner)?
    } else {
        crate::graxpert::run(
            src.image(),
            cli,
            crate::graxpert::Operation::Noise(intensity),
            job,
            runner,
        )?
    };
    let result = Arc::new(Pyramid::build(output, 1024));
    src.rc_noise
        .lock()
        .expect("verrou")
        .insert(cli.clone(), intensity, result.clone());
    Ok(result)
}

pub fn integrated_result(src: &Shown, settings: Settings, job: &Job) -> Result<Arc<Pyramid>, ProcessError> {
    let settings = Settings {
        intensity: settings.intensity.min(100),
        protection: settings.protection.min(100),
    };
    job.step(0.0)?;
    let mut cache = src.integrated_noise.lock().expect("verrou");
    if let Some((saved, preview)) = &*cache
        && *saved == settings
    {
        job.step(1.0)?;
        return Ok(preview.clone());
    }
    let result = if settings.intensity == 0 {
        src.pyramid.clone()
    } else {
        Arc::new(Pyramid::build(
            denoise::apply(
                src.image(),
                src.noise_basis().map_err(ProcessError::Failed)?,
                settings,
                job,
            )?,
            1024,
        ))
    };
    job.step(1.0)?;
    *cache = Some((settings, result.clone()));
    Ok(result)
}

#[tauri::command(rename = "noise_preview_ready")]
pub async fn noise_preview_ready_ipc(
    params: NoiseParams,
    state: State<'_, AppState>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<bool, tauri::ipc::InvokeError> {
    native_messages.reply(noise_preview_ready(params, state).await)
}

async fn noise_preview_ready(params: NoiseParams, state: State<'_, AppState>) -> Result<bool, UiMessage> {
    let src = with_project(&state, |p| Ok(p.source(6)))?;
    let cli = if params.engine == Engine::Graxpert {
        state.graxpert_cli(true)
    } else {
        state.noise_cli()
    };
    tauri::async_runtime::spawn_blocking(move || {
        if params.engine == Engine::Integrated {
            src.integrated_noise
                .lock()
                .expect("verrou")
                .as_ref()
                .is_some_and(|(saved, _)| *saved == params.settings)
        } else {
            cli.is_some_and(|cli| {
                src.rc_noise
                    .lock()
                    .expect("verrou")
                    .get(&cli, params.settings.intensity)
                    .is_some()
            })
        }
    })
    .await
    .map_err(UiMessage::unknown)
}

#[tauri::command(rename = "preview_noise")]
pub async fn preview_noise_ipc(
    params: NoiseParams,
    on_progress: Channel<f32>,
    state: State<'_, AppState>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<(), tauri::ipc::InvokeError> {
    native_messages.reply(preview_noise(params, on_progress, state).await)
}

async fn preview_noise(
    params: NoiseParams,
    on_progress: Channel<f32>,
    state: State<'_, AppState>,
) -> Result<(), UiMessage> {
    let src = with_project(&state, |p| {
        if p.ctx.stretched && !p.noise_replays_later() {
            return Err(UiMessage::new(
                "error.noise.linearRequired",
                "Le débruitage se fait sur l’image linéaire.",
            ));
        }
        Ok(p.source(6))
    })?;
    let cli = || match params.engine {
        Engine::Integrated => None,
        Engine::Nxt => state.noise_cli(),
        Engine::Graxpert => state.graxpert_cli(true),
    };
    let path = cli();
    if params.engine != Engine::Integrated && path.is_none() {
        return Err(UiMessage::new(
            "error.external.unavailable",
            "Le moteur externe n’est pas disponible.",
        ));
    }
    let expected_cli = path.clone();
    let expected_source = src.clone();
    let runner = state.external_runner.clone();
    let job = Arc::new(Job::with_progress(move |progress| {
        let _ = on_progress.send(progress);
    }));
    {
        let mut running = state.running.lock().expect("verrou");
        if running.is_some() {
            return Err(UiMessage::new("error.operation.busy", "Un calcul est déjà en cours."));
        }
        *running = Some(job.clone());
    }
    let settings = params.settings;
    let started = std::time::Instant::now();
    let result = tauri::async_runtime::spawn_blocking(move || match path {
        Some(path) => rc_result(&src, &path, &runner, settings.intensity, &job),
        None => integrated_result(&src, settings, &job),
    })
    .await;
    *state.running.lock().expect("verrou") = None;
    match result.map_err(|e| e.to_string())? {
        Ok(pyramid) => {
            expected_source.remember_preview(&pyramid, started);
            if cli() != expected_cli {
                return Err(UiMessage::new(
                    "error.external.engineChanged",
                    "Le logiciel externe a changé pendant le calcul.",
                ));
            }
            with_project(&state, |p| {
                if Arc::ptr_eq(&p.source(6), &expected_source) {
                    Ok(())
                } else {
                    Err(UiMessage::new(
                        "error.operation.projectChanged",
                        "Le projet a changé pendant le calcul.",
                    ))
                }
            })
        }
        Err(ProcessError::Cancelled) => Err(UiMessage::cancelled()),
        Err(e) => Err(UiMessage::from(e)),
    }
}

#[tauri::command(rename = "render_noise")]
#[allow(clippy::too_many_arguments)] // Une commande Tauri reçoit ses paramètres un par un.
pub async fn render_noise_ipc(
    frame: Frame,
    params: NoiseParams,
    applied: bool,
    raw: bool,
    out_width: Option<usize>,
    out_height: Option<usize>,
    state: State<'_, AppState>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<Response, tauri::ipc::InvokeError> {
    native_messages.reply(render_noise(frame, params, applied, raw, out_width, out_height, state).await)
}

async fn render_noise(
    frame: Frame,
    params: NoiseParams,
    applied: bool,
    raw: bool,
    out_width: Option<usize>,
    out_height: Option<usize>,
    state: State<'_, AppState>,
) -> Result<Response, UiMessage> {
    let (src, result) = with_project(&state, |p| {
        if p.ctx.stretched && !p.noise_replays_later() {
            return Err(UiMessage::new(
                "error.noise.linearRequired",
                "Le débruitage se fait sur l’image linéaire.",
            ));
        }
        Ok((p.source(6), applied.then(|| p.noise_result()).flatten()))
    })?;
    let img = src.image();
    let out_w = out_width.unwrap_or(frame.width);
    let out_h = out_height.unwrap_or(frame.height);
    if frame.width == 0
        || frame.height == 0
        || frame.width > 1536
        || frame.height > 1040
        || out_w == 0
        || out_w > frame.width.min(768)
        || out_h == 0
        || out_h > frame.height.min(520)
        || frame.x.saturating_add(frame.width) > img.width()
        || frame.y.saturating_add(frame.height) > img.height()
    {
        return Err(UiMessage::new(
            "error.preview.invalidLoupeRegion",
            "Zone de loupe invalide.",
        ));
    }
    let path = if params.engine == Engine::Graxpert {
        state.graxpert_cli(true)
    } else {
        state.noise_cli()
    };
    tauri::async_runtime::spawn_blocking(move || {
        let stretch = if raw { &src.raw } else { &src.stretch };
        let area = Region {
            x: frame.x as f64,
            y: frame.y as f64,
            w: frame.width as f64,
            h: frame.height as f64,
            out_w,
            out_h,
        };
        let patch = |image| {
            let cropped = Pyramid::build(image, 384);
            render(&cropped, stretch, Region { x: 0.0, y: 0.0, ..area })
        };
        // Les deux côtés ont la même origine d’échantillonnage, même si le cadre
        // démarre sur une coordonnée impaire à un zoom inférieur à 100 %.
        let shown = |same: &Shown| {
            if out_w == frame.width && out_h == frame.height {
                render(&same.pyramid, stretch, area)
            } else {
                patch(denoise::extract(same.image(), frame))
            }
        };
        let mut pixels = shown(&src);
        let after = if let Some(result) = result {
            shown(&result)
        } else {
            let image = match params.engine {
                Engine::Integrated => {
                    let settings = Settings {
                        intensity: params.settings.intensity.min(100),
                        protection: params.settings.protection.min(100),
                    };
                    let saved = src
                        .integrated_noise
                        .lock()
                        .expect("verrou")
                        .as_ref()
                        .filter(|(key, _)| *key == settings)
                        .map(|(_, image)| image.clone());
                    if let Some(image) = saved {
                        denoise::extract(image.full(), frame)
                    } else {
                        denoise::region(src.image(), src.noise_basis()?, settings, frame)
                    }
                }
                Engine::Nxt | Engine::Graxpert => {
                    if let Some(result) = path
                        .as_ref()
                        .and_then(|cli| src.rc_noise.lock().expect("verrou").get(cli, params.settings.intensity))
                    {
                        denoise::extract(result.full(), frame)
                    } else {
                        return Ok(Response::new(pixels));
                    }
                }
            };
            patch(image)
        };
        pixels.extend(after);
        Ok(Response::new(pixels))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Deserialize)]
pub struct NoiseComparison {
    params: NoiseParams,
    pub(crate) applied: bool,
}

pub async fn render_comparison(
    state: &AppState,
    comparison: NoiseComparison,
    after: bool,
    raw: bool,
    region: Region,
) -> Result<Response, UiMessage> {
    let (source, applied) = with_project(state, |p| {
        Ok((p.source(6), comparison.applied.then(|| p.noise_result()).flatten()))
    })?;
    tauri::async_runtime::spawn_blocking(move || {
        let stretch = if raw { &source.raw } else { &source.stretch };
        if !after {
            return Ok(Response::new(render(&source.pyramid, stretch, region)));
        }
        let pyramid = if let Some(result) = applied {
            result.pyramid.clone()
        } else if comparison.params.engine == Engine::Integrated {
            let started = std::time::Instant::now();
            let pyramid =
                integrated_result(&source, comparison.params.settings, &Job::new()).map_err(UiMessage::from)?;
            source.remember_preview(&pyramid, started);
            pyramid
        } else {
            // Le CLI se lance explicitement depuis le panneau. Le grand comparateur
            // garde entre-temps la même source couleur des deux côtés.
            source.pyramid.clone()
        };
        Ok(Response::new(render(&pyramid, stretch, region)))
    })
    .await
    .map_err(|error| error.to_string())?
}

pub async fn render_nxt_preview(
    state: &AppState,
    intensity: u8,
    graxpert: bool,
    after: bool,
    raw: bool,
    region: Region,
    notify: Option<Channel<bool>>,
) -> Result<Response, UiMessage> {
    let source = with_project(state, |p| Ok(p.source(6)))?;
    let path = if graxpert {
        state.graxpert_cli(true)
    } else {
        state.noise_cli()
    };
    let result = if after || graxpert {
        path.as_ref()
            .and_then(|cli| source.rc_noise.lock().expect("verrou").get(cli, intensity))
    } else {
        None
    };
    if graxpert && let Some(image) = &result {
        return crate::graxpert::display::Pair::new(source, image.clone(), false)
            .render(after, raw, region, notify)
            .await;
    }
    tauri::async_runtime::spawn_blocking(move || {
        let stretch = if raw { &source.raw } else { &source.stretch };
        let pyramid = result.as_deref().unwrap_or(&source.pyramid);
        Response::new(render(pyramid, stretch, region))
    })
    .await
    .map_err(UiMessage::unknown)
}

pub fn defaults(ctx: &Context) -> serde_json::Value {
    serde_json::json!(Settings::suggested(ctx, false))
}

#[tauri::command(rename = "assess_noise")]
pub async fn assess_noise_ipc(
    params: NoiseParams,
    applied: bool,
    state: State<'_, AppState>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<Option<hp_process::noise_quality::Warning>, tauri::ipc::InvokeError> {
    native_messages.reply(assess_noise(params, applied, state).await)
}

async fn assess_noise(
    params: NoiseParams,
    applied: bool,
    state: State<'_, AppState>,
) -> Result<Option<hp_process::noise_quality::Warning>, UiMessage> {
    let (src, result) = with_project(&state, |p| {
        if p.ctx.stretched && !p.noise_replays_later() {
            return Ok((None, None));
        }
        Ok((Some(p.source(6)), applied.then(|| p.noise_result()).flatten()))
    })?;
    let Some(src) = src else {
        return Ok(None);
    };
    let path = if params.engine == Engine::Graxpert {
        state.graxpert_cli(true)
    } else {
        state.noise_cli()
    };
    tauri::async_runtime::spawn_blocking(move || {
        let Settings { intensity, protection } = params.settings;
        let intensity = intensity.min(100);
        if intensity == 0 {
            return Ok(None);
        }
        let external = if params.engine != Engine::Integrated && result.is_none() {
            let Some(image) = path
                .as_ref()
                .and_then(|cli| src.rc_noise.lock().expect("verrou").get(cli, intensity))
            else {
                return Ok(None);
            };
            Some(image)
        } else {
            None
        };
        let img = src.image();
        let basis = src.noise_basis()?;
        let settings = Settings {
            intensity,
            protection: protection.min(100),
        };
        let corrected = result
            .as_ref()
            .map(|shown| shown.image())
            .or(external.as_deref().map(Pyramid::full));
        let checks = basis.quality(img);
        let mut warning = checks.assess(intensity, |frame| match corrected {
            Some(image) => denoise::extract(image, frame),
            None => denoise::region(img, basis, settings, frame),
        });
        if let Some(report) = &mut warning
            && params.engine == Engine::Integrated
        {
            // Le réglage proposé passe le même contrôle avant d’être montré.
            let alternatives = [
                report.intensity,
                (u16::from(intensity) * 3 / 5) as u8,
                intensity / 2,
                intensity / 3,
            ];
            report.intensity = alternatives
                .into_iter()
                .find(|&lighter| {
                    let draft = Settings {
                        intensity: lighter,
                        ..settings
                    };
                    checks
                        .assess(lighter, |frame| denoise::region(img, basis, draft, frame))
                        .is_none()
                })
                .unwrap_or(0);
        }
        Ok(warning)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod cache_tests {
    use super::*;
    use crate::rc_astro::Cli;
    use hp_core::Image;

    fn source() -> Shown {
        Shown::new(Image::from_planes(80, 80, 1, vec![0.1; 80 * 80]).unwrap(), false)
    }

    fn cli(name: &str) -> Cli {
        Cli {
            path: format!("/missing/{name}").into(),
            version: Some("1".into()),
        }
    }

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    #[test]
    fn graxpert_view_at_100_percent_through_apply_and_reopen() {
        for dark in [false, true] {
            check_graxpert_view(dark);
        }
    }

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    fn check_graxpert_view(dark: bool) {
        use crate::graxpert::display::Pair;
        use crate::project::{Project, file};
        use tauri::Manager;
        use tauri::ipc::{InvokeResponseBody, IpcResponse};
        use tauri::test::{mock_builder, mock_context, noop_assets};

        fn pixels(response: Response) -> Vec<u8> {
            let InvokeResponseBody::Raw(data) = response.body().unwrap() else {
                panic!("pixels RGBA attendus");
            };
            data
        }

        let app = mock_builder()
            .manage(AppState::default())
            .build(mock_context(noop_assets()))
            .unwrap();
        let state = app.state::<AppState>();
        let project = Project::open("test.fits".into(), genfits::generate(128, 128));
        let src = project.source(6);
        let mut output = src.image().clone();
        if dark {
            output.data_mut().iter_mut().for_each(|v| *v *= 0.1);
        }
        output.plane_mut(1)[51 * 128 + 42] = 1.019;
        output.plane_mut(0)[51 * 128 + 41] = -0.001;
        let preview = Arc::new(Pyramid::build(output, 1024));
        let engine = cli("GraXpert");
        *state.graxpert_status.write().unwrap() = crate::graxpert::Status {
            path: Some(engine.path.clone()),
            version: engine.version.clone(),
            noise: true,
            gradient: true,
        };
        src.rc_noise.lock().unwrap().insert(engine, 60, preview.clone());
        state.record(&project);
        *state.project.write().unwrap() = Some(project);
        let params = serde_json::json!({"engine":"graxpert","intensity":60});
        let area = Region {
            x: 13.,
            y: 17.,
            w: 80.,
            h: 72.,
            out_w: 80,
            out_h: 72,
        };
        let curve = Pair::new(src.clone(), preview.clone(), false).stretch();
        assert_eq!(curve.transitions() != src.stretch.transitions(), dark);
        let expected = [render(&src.pyramid, &curve, area), render(&preview, &curve, area)];
        assert_ne!(expected[0], expected[1]);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("graxpert.hellophotons");
        tauri::async_runtime::block_on(async {
            for stage in 0..3 {
                let applied = stage != 0;
                for after in [false, true] {
                    let view = if applied {
                        let pair = with_project(&state, |p| Ok(Pair::applied(p, 6).unwrap())).unwrap();
                        pair.render(after, false, area, None).await
                    } else {
                        render_nxt_preview(&state, 60, true, after, false, area, None).await
                    };
                    assert_eq!(pixels(view.unwrap()), expected[usize::from(after)]);
                }
                if stage == 0 {
                    crate::noise_apply::apply(&state, params.clone(), Channel::new(|_| Ok(())))
                        .await
                        .unwrap();
                    let applied = state.project.read().unwrap();
                    let project = applied.as_ref().unwrap();
                    assert!(Arc::ptr_eq(&project.current.pyramid, &preview));
                    assert_eq!(
                        project.recipe.entries().last().unwrap().process,
                        crate::graxpert::DENOISE
                    );
                } else if stage == 1 {
                    file::save(&path, &state.timeline.lock().unwrap().past, &[], 6, None).unwrap();
                    let (mut timeline, _, _) = file::load(&path).unwrap();
                    let reopened = timeline.past.pop().unwrap();
                    assert!(reopened.current.image() == preview.full());
                    assert!(reopened.source(6).image() == src.image());
                    *state.project.write().unwrap() = Some(reopened);
                }
            }
        });
    }

    #[test]
    fn switching_external_engines_reuses_both_previews_without_launching_a_cli() {
        let source = source();
        let nxt = cli("rc-astro");
        let graxpert = cli("GraXpert");
        let a = Arc::new(Pyramid::build(source.image().clone(), 1024));
        let b = Arc::new(Pyramid::build(source.image().clone(), 1024));
        source.rc_noise.lock().unwrap().insert(nxt.clone(), 43, a.clone());
        source.rc_noise.lock().unwrap().insert(graxpert.clone(), 43, b.clone());
        let runner = hp_external::Runner::default();
        for (engine, expected) in [(&nxt, &a), (&graxpert, &b), (&nxt, &a)] {
            let result = rc_result(&source, engine, &runner, 43, &Job::new()).unwrap();
            assert!(Arc::ptr_eq(&result, expected));
        }
        // Aucun calcul/appliquer ne consomme le cache de l'autre moteur.
        assert!(source.rc_noise.lock().unwrap().get(&graxpert, 43).is_some());
    }

    #[test]
    fn caches_require_the_same_source_settings_and_cli_version() {
        let source = source();
        let nxt = cli("rc-astro");
        source
            .rc_noise
            .lock()
            .unwrap()
            .insert(nxt.clone(), 43, source.pyramid.clone());
        let mut updated = nxt.clone();
        updated.version = Some("2".into());
        let cache = source.rc_noise.lock().unwrap();
        assert!(cache.get(&nxt, 44).is_none());
        assert!(cache.get(&updated, 43).is_none());
        drop(cache);
        let other = Shown::new(source.image().clone(), false);
        assert!(other.rc_noise.lock().unwrap().get(&nxt, 43).is_none());
    }

    #[test]
    fn native_preview_is_reused_and_independent_of_external_previews() {
        let source = source();
        let settings = Settings {
            intensity: 30,
            protection: 80,
        };
        let a = integrated_result(&source, settings, &Job::new()).unwrap();
        let nxt = cli("rc-astro");
        source
            .rc_noise
            .lock()
            .unwrap()
            .insert(nxt.clone(), 30, source.pyramid.clone());
        let b = integrated_result(&source, settings, &Job::new()).unwrap();
        assert!(Arc::ptr_eq(&a, &b));
        let c = integrated_result(
            &source,
            Settings {
                protection: 60,
                ..settings
            },
            &Job::new(),
        )
        .unwrap();
        assert!(!Arc::ptr_eq(&a, &c));
        assert!(source.rc_noise.lock().unwrap().get(&nxt, 30).is_some());
    }
}
