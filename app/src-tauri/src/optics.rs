//! Correction optique native et intégration du CLI BlurXTerminator.
use hp_core::UiMessage;
use std::{sync::Arc, time::Instant};

use hp_core::{Job, ProcessError};
use hp_preview::{Pyramid, Region, render};
use serde::Serialize;
use tauri::{
    State,
    ipc::{Channel, Response},
};

use crate::{
    AppState,
    project::{ProjectView, Shown},
    rc_astro, with_project,
};
use hp_process::steps::OPTICS;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    project: ProjectView,
    background_warning: bool,
    report: Option<hp_process::optics::Report>,
}

#[tauri::command(rename = "correct_optics")]
pub async fn correct_optics_ipc(
    apply: bool,
    native: bool,
    sharpen: Option<rc_astro::Sharpen>,
    options: Option<rc_astro::BlurOptions>,
    on_progress: Channel<f32>,
    state: State<'_, AppState>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<Outcome, tauri::ipc::InvokeError> {
    native_messages.reply(correct_optics(apply, native, sharpen, options, on_progress, state).await)
}

async fn correct_optics(
    apply: bool,
    native: bool,
    sharpen: Option<rc_astro::Sharpen>,
    options: Option<rc_astro::BlurOptions>,
    on_progress: Channel<f32>,
    state: State<'_, AppState>,
) -> Result<Outcome, UiMessage> {
    if native && sharpen.is_some() {
        return Err(UiMessage::new(
            "error.optics.nativeStep",
            "La correction optique native est réservée à l’étape 2 ter.",
        ));
    }
    let options = options.unwrap_or_default();
    options.validate()?;
    let step = if let Some(settings) = sharpen {
        settings.validate()?;
        5
    } else {
        OPTICS.number
    };
    let (source, path, recipe, generation) = with_project(&state, |p| {
        if sharpen.is_some() && (p.ctx.stretched || (p.recipe.last_action(5).is_some() && !p.can_adjust(5))) {
            return Err(UiMessage::new(
                "error.sharp.editableLinearRequired",
                "La netteté nécessite une image linéaire et une étape modifiable.",
            ));
        }
        if sharpen.is_none() && !p.optics_available() {
            return Err(UiMessage::new(
                "error.optics.order",
                "La correction optique se fait après le recadrage et avant le retrait du gradient.",
            ));
        }
        let path = if native {
            None
        } else {
            Some(p.optics_cli.clone().ok_or(UiMessage::new(
                "error.optics.bxtUnavailable",
                "BlurXTerminator indisponible.",
            ))?)
        };
        Ok((
            p.source(step),
            path,
            p.recipe.clone(),
            *state.generation.lock().expect("verrou"),
        ))
    })?;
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
    let started = Instant::now();
    let input = source.clone();
    let work = job.clone();
    let runner = state.external_runner.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        work.step(0.0)?;
        let Some(cli) = path.as_ref() else {
            let (result, report) = native_result(&input, &work.segment(0.0, 0.95))?;
            work.step(1.0)?;
            return Ok((None, result, false, Some(report)));
        };
        let result = optics_result_options(&input, cli, sharpen, options, &work.segment(0.0, 0.95), &runner)?;
        let warning = hp_process::background_guard::suspect(input.image(), result.full(), &work.segment(0.95, 1.0))
            .unwrap_or(false);
        work.step(1.0)?;
        Ok::<_, ProcessError>((path, result, warning, None))
    })
    .await;
    let committed = (|| {
        let (path, result, warning, report) = match result.map_err(|error| error.to_string())? {
            Ok(value) => value,
            Err(ProcessError::Cancelled) => return Err(UiMessage::cancelled()),
            Err(error) => return Err(UiMessage::from(error)),
        };
        let mut guard = state.project.write().expect("verrou");
        let project = guard
            .as_mut()
            .ok_or(UiMessage::new("error.project.none", "Aucune image ouverte."))?;
        if *state.generation.lock().expect("verrou") != generation
            || !Arc::ptr_eq(&source, &project.source(step))
            || (path.is_some() && project.optics_cli != path)
            || project.recipe != recipe
        {
            return Err(UiMessage::new(
                "error.operation.sourceChanged",
                "L’image de départ a changé pendant le calcul.",
            ));
        }
        if job.is_cancelled() {
            return Err(UiMessage::cancelled());
        }
        if !apply {
            source.remember_preview(&result, started);
        }
        if apply {
            let shown = Shown::with_pyramid(result, source.stretch.clone());
            let (process, label, params) = if let Some(stats) = report {
                (
                    hp_process::optics::ID,
                    format!(
                        "Correction optique (HelloPhotons · {} étoiles de référence)",
                        stats.references
                    ),
                    serde_json::json!({"engine":"integrated","correctOnly":true,"version":hp_process::optics::VERSION,"report":stats}),
                )
            } else {
                let (process, label, mut params) = if let Some(settings) = sharpen {
                    (
                        "sharp.rc-astro.bxt",
                        format!(
                            "Netteté améliorée (BlurXTerminator · étoiles {} % · objet {} %)",
                            settings.stars, settings.details
                        ),
                        serde_json::json!({"engine":"bxt","correctOnly":false,"stars":settings.stars,"details":settings.details,"automaticPsf":options.automatic_psf}),
                    )
                } else {
                    (
                        "optics.rc-astro.bxt",
                        "Aberrations corrigées (BlurXTerminator · Correct Only)".to_owned(),
                        serde_json::json!({"correctOnly":true}),
                    )
                };
                params["tileOverlap"] = serde_json::json!(f32::from(options.overlap) / 100.0);
                params["borderPadding"] = serde_json::json!(if options.protect_borders {
                    rc_astro::BLUR_MARGIN
                } else {
                    0
                });
                params["preserveBackground"] = serde_json::json!(options.preserve_background);
                params["optics"] = serde_json::json!(options);
                params["backgroundWarning"] = serde_json::json!(warning);
                if let Some(version) = path.as_ref().and_then(|cli| cli.version.as_ref()) {
                    params["version"] = serde_json::json!(version);
                }
                (process, label, params)
            };
            project.apply(
                step,
                process,
                &label,
                params,
                shown,
                started.elapsed().as_millis() as u64,
            );
        }
        Ok(Outcome {
            project: state.record(project),
            background_warning: warning,
            report,
        })
    })();
    *state.running.lock().expect("verrou") = None;
    committed
}

fn native_result(input: &Shown, job: &Job) -> Result<(Arc<Pyramid>, hp_process::optics::Report), ProcessError> {
    job.step(0.)?;
    if let Some(entry) = input.optics.lock().expect("verrou").native.clone() {
        return Ok(entry);
    }
    let (image, report) = hp_process::optics::apply(input.image(), job)?;
    let result = Arc::new(Pyramid::build(image, 1024));
    job.step(1.)?;
    input.optics.lock().expect("verrou").native = Some((result.clone(), report));
    Ok((result, report))
}

#[cfg(test)]
fn optics_result(
    input: &Shown,
    cli: &rc_astro::Cli,
    sharpen: Option<rc_astro::Sharpen>,
    job: &Job,
    runner: &hp_external::Runner,
) -> Result<Arc<Pyramid>, ProcessError> {
    optics_result_options(input, cli, sharpen, rc_astro::BlurOptions::default(), job, runner)
}
fn optics_result_options(
    input: &Shown,
    cli: &rc_astro::Cli,
    sharpen: Option<rc_astro::Sharpen>,
    options: rc_astro::BlurOptions,
    job: &Job,
    runner: &hp_external::Runner,
) -> Result<Arc<Pyramid>, ProcessError> {
    if let Some(p) = input.optics.lock().expect("verrou").get(cli, sharpen, options) {
        return Ok(p);
    }
    let p = Arc::new(Pyramid::build(
        rc_astro::blur_with_options(input.image(), cli, sharpen, options, job, runner)?,
        1024,
    ));
    input
        .optics
        .lock()
        .expect("verrou")
        .insert(cli.clone(), sharpen, options, p.clone());
    Ok(p)
}
#[tauri::command(rename = "optics_preview_ready")]
pub async fn optics_preview_ready_ipc(
    native: bool,
    sharpen: Option<rc_astro::Sharpen>,
    options: rc_astro::BlurOptions,
    state: State<'_, AppState>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<serde_json::Value, tauri::ipc::InvokeError> {
    native_messages.reply(optics_preview_ready(native, sharpen, options, state).await)
}

async fn optics_preview_ready(
    native: bool,
    sharpen: Option<rc_astro::Sharpen>,
    options: rc_astro::BlurOptions,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, UiMessage> {
    if native && sharpen.is_none() {
        return with_project(&state, |p| {
            let source = p.source(OPTICS.number);
            let cache = source.optics.lock().expect("verrou");
            Ok(
                serde_json::json!({"ready":cache.native.is_some(),"backgroundWarning":false,
                "report":cache.native.as_ref().map(|(_,stats)|stats)}),
            )
        });
    }
    let (source, cached) = with_project(&state, |p| {
        let source = p.source(if sharpen.is_some() { 5 } else { 11 });
        let cached = p
            .optics_cli
            .as_ref()
            .and_then(|cli| source.optics.lock().expect("verrou").get(cli, sharpen, options));
        Ok((source, cached))
    })?;
    tauri::async_runtime::spawn_blocking(move || {
        let warning = cached.as_ref().is_some_and(|result| {
            hp_process::background_guard::suspect(source.image(), result.full(), &Job::new()).unwrap_or(false)
        });
        serde_json::json!({"ready":cached.is_some(),"backgroundWarning":warning})
    })
    .await
    .map_err(UiMessage::unknown)
}

pub async fn render_preview(
    state: &AppState,
    sharpen: Option<rc_astro::Sharpen>,
    native: bool,
    options: rc_astro::BlurOptions,
    after: bool,
    raw: bool,
    region: Region,
) -> Result<Response, UiMessage> {
    let step = if sharpen.is_some() { 5 } else { OPTICS.number };
    let (source, result) = with_project(state, |project| {
        let source = project.source(step);
        if native && sharpen.is_none() {
            let cached = source
                .optics
                .lock()
                .expect("verrou")
                .native
                .as_ref()
                .map(|(p, _)| p.clone());
            return Ok((source, cached));
        }
        let result = project
            .optics_cli
            .as_ref()
            .and_then(|cli| source.optics.lock().expect("verrou").get(cli, sharpen, options));
        Ok((source, result))
    })?;
    let result = result.ok_or(UiMessage::new(
        "error.optics.previewUnavailable",
        "Aperçu optique indisponible pour ces réglages. Relance la prévisualisation.",
    ))?;
    tauri::async_runtime::spawn_blocking(move || {
        let pyramid = if after { &result } else { &source.pyramid };
        Response::new(render(pyramid, if raw { &source.raw } else { &source.stretch }, region))
    })
    .await
    .map_err(UiMessage::unknown)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    #[ignore = "nécessite le master NGC 7023 indiqué dans HP_OPTICS_NGC7023"]
    fn ngc7023_corner_stars_round_out_without_losing_flux() {
        let file = std::env::var_os("HP_OPTICS_NGC7023").expect("HP_OPTICS_NGC7023");
        let original = hp_io::read_fits(Path::new(&file)).unwrap().image;
        let frame = hp_analyze::edges::detect(&original).frame;
        assert_eq!((frame.width, frame.height), (4122, 2793));
        let input = Shown::new(hp_process::denoise::extract(&original, frame), false);
        let (previous, _) = hp_process::optics::apply_v5(input.image(), &Job::new()).unwrap();
        let (preview, report) = native_result(&input, &Job::new()).unwrap();
        assert!(report.shape_corrected_stars > 0);
        // Les deux étoiles isolées de la partie droite de la capture du 21 décembre.
        for (x, y) in [(4004, 2695), (4022, 2723)] {
            let measure = |img: &hp_core::Image| {
                let center = (y - frame.y) * frame.width + x - frame.x;
                let mut flux = [0_f64; 3];
                let mut m = [0_f64; 6];
                let light = |i| (0..3).map(|c| img.plane(c)[i] as f64).sum::<f64>();
                let floor = light(center) * 0.12;
                for dy in -9_isize..=9 {
                    for dx in -9_isize..=9 {
                        let i = center.wrapping_add_signed(dy * frame.width as isize + dx);
                        for (c, f) in flux.iter_mut().enumerate() {
                            *f += img.plane(c)[i] as f64;
                        }
                        let (u, v) = (dx as f64, dy as f64);
                        let signal = (light(i) - floor).max(0.);
                        for (a, b) in m.iter_mut().zip([1., u, v, u * u, v * v, u * v]) {
                            *a += signal * b;
                        }
                    }
                }
                let [f, sx, sy, xx, yy, xy] = m;
                let (a, b, d) = (xx - sx * sx / f, yy - sy * sy / f, xy - sx * sy / f);
                (flux, (a - b).hypot(2. * d) / (a + b))
            };
            let (before, e0) = measure(&previous);
            let (after, e1) = measure(preview.full());
            assert!(e1 < e0 * 0.6, "({x},{y}) : {e0} → {e1}");
            for (a, b) in before.into_iter().zip(after) {
                assert!((a - b).abs() < 1e-5);
            }
        }
    }

    #[test]
    #[ignore = "nécessite le FITS local M_51 indiqué dans HP_OPTICS_TEST_IMAGE"]
    fn sparse_m51_crop_produces_a_cached_native_preview() {
        let file = std::env::var_os("HP_OPTICS_TEST_IMAGE").expect("HP_OPTICS_TEST_IMAGE");
        let original = hp_io::read_fits(Path::new(&file)).unwrap().image;
        let cropped = hp_process::denoise::extract(
            &original,
            hp_analyze::Frame {
                x: 301,
                y: 315,
                width: 2399,
                height: 2363,
            },
        );
        let input = Shown::new(cropped, false);
        let (preview, report) = native_result(&input, &Job::new()).unwrap();
        assert!(report.references >= 8 && report.active_nodes > 0);
        assert!(report.analysis_scale > 1 && report.refined_stars > 0);
        assert_ne!(input.image(), preview.full());
        // Les deux étoiles du retour visuel doivent recevoir une correction
        // significative, pas seulement quelques changements ailleurs dans le champ.
        for (x, y) in [(1208 - 301, 790 - 315), (1249 - 301, 808 - 315)] {
            let i = y * input.image().width() + x;
            assert!(preview.full().plane(1)[i] > 1.05 * input.image().plane(1)[i]);
        }
        let (cached, _) = native_result(&input, &Job::new()).unwrap();
        assert!(Arc::ptr_eq(&preview, &cached));
    }

    #[test]
    #[ignore = "nécessite le FITS local M_51 indiqué dans HP_OPTICS_TEST_IMAGE"]
    fn m51_visible_stars_shrink_with_a_common_display_and_keep_their_flux() {
        let file = std::env::var_os("HP_OPTICS_TEST_IMAGE").expect("HP_OPTICS_TEST_IMAGE");
        let original = hp_io::read_fits(Path::new(&file)).unwrap().image;
        let crop = hp_process::denoise::extract(
            &original,
            hp_analyze::Frame {
                x: 339,
                y: 72,
                width: 2663,
                height: 2721,
            },
        );
        let input = Shown::new(crop, false);
        let (output, report) = native_result(&input, &Job::new()).unwrap();
        assert!(report.refined_stars > 20);
        for (x, y) in [
            (2589usize - 339, 683usize - 72),
            (2714 - 339, 803 - 72),
            (2927 - 339, 798 - 72),
        ] {
            let region = Region {
                x: (x - 20) as f64,
                y: (y - 20) as f64,
                w: 41.,
                h: 41.,
                out_w: 164,
                out_h: 164,
            };
            let diameter = |pixels: Vec<u8>| {
                let values: Vec<_> = pixels
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|p| (f32::from(p[0]) + f32::from(p[1]) + f32::from(p[2])) / 3.)
                    .collect();
                let mut sky = Vec::new();
                let mut peak = 0f32;
                for (i, &v) in values.iter().enumerate() {
                    let dx = i % 164;
                    let dy = i / 164;
                    let r = dx.abs_diff(82).pow(2) + dy.abs_diff(82).pow(2);
                    if r >= 68 * 68 {
                        sky.push(v);
                    }
                    if r < 24 * 24 {
                        peak = peak.max(v);
                    }
                }
                let threshold = (hp_core::stats::median_in_place(&mut sky) + peak) * 0.5;
                let area = values
                    .iter()
                    .enumerate()
                    .filter(|(i, v)| {
                        let r = (i % 164).abs_diff(82).pow(2) + (i / 164).abs_diff(82).pow(2);
                        r < 56 * 56 && **v >= threshold
                    })
                    .count();
                2. * (area as f32 / std::f32::consts::PI).sqrt()
            };
            let before = diameter(render(&input.pyramid, &input.stretch, region));
            let after = diameter(render(&output, &input.stretch, region));
            assert!(after < 0.92 * before, "Étoile {x},{y} : diamètre {before} → {after}");
            let w = input.image().width();
            let i = y * w + x;
            for c in 0..3 {
                let source = input.image().plane(c);
                let result = output.full().plane(c);
                let mut sky = Vec::new();
                for dy in -28isize..=28 {
                    for dx in -28isize..=28 {
                        if dx * dx + dy * dy >= 24 * 24 {
                            sky.push(source[i.wrapping_add_signed(dy * w as isize + dx)]);
                        }
                    }
                }
                let bg = hp_core::stats::median_in_place(&mut sky);
                let (mut flux, mut delta) = (0f64, 0f64);
                for dy in -22isize..=22 {
                    for dx in -22isize..=22 {
                        if dx * dx + dy * dy <= 22 * 22 {
                            let j = i.wrapping_add_signed(dy * w as isize + dx);
                            flux += f64::from(source[j] - bg);
                            delta += f64::from(result[j] - source[j]);
                        }
                    }
                }
                assert!(
                    delta.abs() < 0.02 * flux.abs(),
                    "Étoile {x},{y} canal{c} : variation de flux {}",
                    delta / flux
                );
            }
        }
    }

    #[test]
    #[ignore = "nécessite BlurXTerminator activé et le FITS local indiqué dans HP_RC_TEST_IMAGE"]
    fn real_bxt_pixels_are_visible_and_application_reuses_preview() {
        let file = std::env::var_os("HP_RC_TEST_IMAGE").expect("HP_RC_TEST_IMAGE");
        let original = hp_io::read_fits(Path::new(&file)).unwrap().image;
        let patch = hp_process::denoise::extract(
            &original,
            hp_analyze::Frame {
                x: original.width() / 2 - 256,
                y: original.height() / 2 - 256,
                width: 512,
                height: 512,
            },
        );
        let input = Shown::new(patch, false);
        let cli = rc_astro::probe(None)
            .cli(rc_astro::Tool::Correct)
            .expect("CLI BXT actif");
        let runner = hp_external::Runner::default();
        let region = Region {
            x: 0.,
            y: 0.,
            w: 512.,
            h: 512.,
            out_w: 512,
            out_h: 512,
        };
        for sharp in [None, Some(rc_astro::Sharpen { stars: 21, details: 88 })] {
            let started = Instant::now();
            let result = optics_result(&input, &cli, sharp, &Job::new(), &runner).unwrap();
            let elapsed = started.elapsed();
            let cached = optics_result(&input, &cli, sharp, &Job::new(), &runner).unwrap();
            assert!(Arc::ptr_eq(&result, &cached), "recalcul au lieu de réutiliser l’aperçu");
            let before = render(&input.pyramid, &input.stretch, region);
            let after = render(&result, &input.stretch, region);
            let changed = before
                .as_chunks::<4>()
                .0
                .iter()
                .zip(after.as_chunks::<4>().0.iter())
                .filter(|(a, b)| a != b)
                .count();
            assert!(changed > 0, "traitement invisible même à 100 %");
            eprintln!(
                "BXT netteté={} : {changed}/262144 pixels d’écran modifiés à 100 %, calcul {elapsed:?}, réutilisation {:?}",
                sharp.is_some(),
                started.elapsed() - elapsed
            );
        }
    }

    #[test]
    #[ignore = "nécessite BlurXTerminator activé et un FITS de test local"]
    fn real_bxt_two_passes_and_preview() {
        let path = std::env::var_os("HP_RC_TEST_IMAGE").expect("HP_RC_TEST_IMAGE");
        let status = rc_astro::probe(None);
        assert!(status.optics.available, "{}", status.optics.message);
        let cli = status.cli(rc_astro::Tool::Correct).unwrap();
        assert!(cli.version.is_some());
        let original = hp_io::read_fits(Path::new(&path)).unwrap().image;
        let frame = hp_analyze::Frame {
            x: 30,
            y: 25,
            width: original.width() - 60,
            height: original.height() - 51,
        };
        let input = Shown::new(hp_process::denoise::extract(&original, frame), false);
        let runner = hp_external::Runner::default();
        let preview = optics_result(&input, &cli, None, &Job::new(), &runner).unwrap();
        assert_ne!(input.image(), preview.full());
        input
            .optics
            .lock()
            .unwrap()
            .insert(cli.clone(), None, rc_astro::BlurOptions::default(), preview.clone());
        let applied = optics_result(&input, &cli, None, &Job::new(), &runner).unwrap();
        assert!(Arc::ptr_eq(&preview, &applied));
        let settings = Some(rc_astro::Sharpen { stars: 45, details: 55 });
        let corrected = Shown::with_pyramid(applied, input.stretch.clone());
        let sharp = optics_result(&corrected, &cli, settings, &Job::new(), &runner).unwrap();
        assert_ne!(sharp.full(), corrected.image());
        corrected
            .optics
            .lock()
            .unwrap()
            .insert(cli.clone(), settings, rc_astro::BlurOptions::default(), sharp.clone());
        let cached = optics_result(&corrected, &cli, settings, &Job::new(), &runner).unwrap();
        assert!(Arc::ptr_eq(&sharp, &cached));
        let other = optics_result(
            &corrected,
            &cli,
            Some(rc_astro::Sharpen { stars: 0, details: 55 }),
            &Job::new(),
            &runner,
        )
        .unwrap();
        assert_ne!(other.full(), sharp.full());
        let object = optics_result(
            &corrected,
            &cli,
            Some(rc_astro::Sharpen { stars: 45, details: 0 }),
            &Job::new(),
            &runner,
        )
        .unwrap();
        assert_ne!(object.full(), sharp.full());
    }
}

#[cfg(test)]
mod cache_contract {
    use super::*;
    #[test]
    fn raw_and_protected_previews_are_distinct_and_keep_exact_options() {
        let cli = rc_astro::Cli {
            path: "rc-astro".into(),
            version: Some("test".into()),
        };
        let image = hp_core::Image::from_planes(2, 2, 1, vec![0.1; 4]).unwrap();
        let p = Arc::new(Pyramid::build(image.clone(), 1024));
        let raw = Arc::new(Pyramid::build(image, 1024));
        let options = rc_astro::BlurOptions::default();
        let unguarded = rc_astro::BlurOptions {
            preserve_background: false,
            ..options
        };
        let mut cache = crate::project::OpticsPreviews::default();
        cache.insert(cli.clone(), None, options, p.clone());
        cache.insert(cli.clone(), None, unguarded, raw.clone());
        assert!(Arc::ptr_eq(&cache.get(&cli, None, options).unwrap(), &p));
        assert!(Arc::ptr_eq(&cache.get(&cli, None, unguarded).unwrap(), &raw));
        assert!(
            cache
                .get(&cli, Some(rc_astro::Sharpen { stars: 50, details: 50 }), options)
                .is_none()
        );
        assert!(
            cache
                .get(&cli, None, rc_astro::BlurOptions { overlap: 20, ..options })
                .is_none()
        );
        let changed = rc_astro::Cli {
            version: Some("updated".into()),
            ..cli
        };
        assert!(cache.get(&changed, None, options).is_none());
    }
}
