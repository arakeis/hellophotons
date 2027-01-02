//! Réapplique le débruitage depuis l'image linéaire et recalcule la suite de la recette.
use crate::locks::{RecoverMutex, RecoverRwLock};
use hp_core::UiMessage;
use std::sync::Arc;
use std::time::Instant;

use hp_core::{Action, Entry, Job, Params, Process, ProcessError};
use hp_process::{
    Registry,
    denoise::{Denoise, Settings},
    green::{self, Green},
};
use tauri::ipc::Channel;

use crate::{
    AppState, noise_preview,
    project::{self, Project, ProjectView, Shown},
    rc_astro::Cli,
    with_project,
};

pub async fn apply(state: &AppState, params: Params, on_progress: Channel<f32>) -> Result<ProjectView, UiMessage> {
    let (mut draft, generation) = with_project(state, |p| {
        p.can_run(6)?;
        Ok((p.clone(), *state.generation.acquire()))
    })?;
    let old_recipe = draft.recipe.clone();
    let old_image = draft.current.clone();
    let engine = params["engine"].as_str();
    let cli = match engine {
        Some("nxt") => Some(state.noise_cli().ok_or(UiMessage::new(
            "error.noise.nxtUnavailable",
            "NoiseXTerminator n’est pas disponible.",
        ))?),
        Some("graxpert") => Some(state.graxpert_cli(true).ok_or(UiMessage::new(
            "error.noise.graxpertUnavailable",
            "GraXpert n’est pas disponible.",
        ))?),
        _ => None,
    };
    let graxpert = engine == Some("graxpert");
    let requested_cli = cli.clone();
    let runner = state.external_runner.clone();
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
    let registry = state.registry.clone();
    let work_job = job.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        apply_in_project(
            &mut draft,
            &registry,
            &params,
            cli.as_ref().map(|cli| (cli, runner.as_ref())),
            &work_job,
        )?;
        Ok::<_, ProcessError>(draft)
    })
    .await;
    let committed = (|| {
        let mut draft = match result.map_err(|error| error.to_string())? {
            Ok(draft) => draft,
            Err(ProcessError::Cancelled) => return Err(UiMessage::cancelled()),
            Err(error) => return Err(UiMessage::from(error)),
        };
        let mut guard = state.project.write_safe();
        let p = guard
            .as_mut()
            .ok_or(UiMessage::new("error.project.none", "Aucune image ouverte."))?;
        if *state.generation.acquire() != generation
            || !Arc::ptr_eq(&p.current, &old_image)
            || p.recipe != old_recipe
            || requested_cli.as_ref().is_some_and(|cli| {
                (if graxpert {
                    state.graxpert_cli(true)
                } else {
                    state.noise_cli()
                })
                .as_ref()
                    != Some(cli)
            })
        {
            return Err(UiMessage::new(
                "error.operation.projectChangedDuringReplay",
                "Le projet a changé pendant le recalcul.",
            ));
        }
        if job.is_cancelled() {
            return Err(UiMessage::cancelled());
        }
        draft.optics_cli = p.optics_cli.clone();
        draft.star_engine_available = p.star_engine_available;
        *p = draft;
        Ok(state.record(p))
    })();
    *state.running.acquire() = None;
    committed
}

fn apply_in_project(
    project: &mut Project,
    registry: &Registry,
    params: &Params,
    external: Option<(&Cli, &hp_external::Runner)>,
    job: &Arc<Job>,
) -> Result<(), ProcessError> {
    let revising = project.noise_replays_later();
    let later = if revising {
        project.rewind_noise_for_replay()?
    } else {
        Vec::new()
    };
    let count = later.iter().filter(|entry| is_image(entry)).count() + 1;
    let interval = 1.0 / count as f32;
    let source = project.source(6);
    let settings = Settings::parse(params)?;
    let t = Instant::now();
    // Sans étape à refaire ensuite, la fin du calcul prépare la courbe proposée à l'étirement.
    let prepares_stretch = external.is_none() && later.is_empty();
    let segment = job.segment(0.0, interval * if prepares_stretch { 0.8 } else { 1.0 });
    let (shown, id, label) = if let Some((cli, runner)) = external {
        let pyramid = noise_preview::rc_result(&source, cli, runner, settings.intensity, &segment)?;
        let (id, name) = if params["engine"] == "graxpert" {
            (crate::graxpert::DENOISE, "GraXpert")
        } else {
            ("noise.rc-astro.nxt", "NoiseXTerminator")
        };
        (
            Shown::with_pyramid(pyramid, source.stretch.clone()),
            id,
            format!("Bruit réduit ({name}, {} %)", settings.intensity),
        )
    } else {
        let pyramid = noise_preview::integrated_result(&source, settings, &segment)?;
        let shown = Shown::with_pyramid(pyramid, source.stretch.clone());
        (shown, Denoise.id(), Denoise.history_label(source.image(), params))
    };
    let label = if revising {
        format!("{label} · réglages ajustés")
    } else {
        label
    };
    let mut saved = params.clone();
    if let Some(object) = saved.as_object_mut() {
        object.remove("version");
    }
    if let Some(version) = external.and_then(|(cli, _)| cli.version.as_ref()) {
        saved["version"] = serde_json::json!(version);
    }
    project.apply(6, id, &label, saved, shown, t.elapsed().as_millis() as u64);
    if prepares_stretch {
        project
            .stretch_basis(project.current.clone())
            .prepare(&job.segment(0.8, 1.0))?;
    }
    let mut stage = 1;
    for entry in later {
        job.step(interval * stage as f32)?;
        if is_image(&entry) {
            let segment = job.segment(interval * stage as f32, interval * (stage + 1) as f32);
            replay_image(project, registry, entry, &segment)?;
            stage += 1;
        } else {
            if entry.step == 1 && entry.process == "identify" {
                project.use_saved_identity(&entry)?;
            }
            if entry.step == 7 && entry.action == Action::Skipped {
                project.accept_existing_stretch();
            }
            // Une ancienne sortie sur disque n’a pas été réexportée.
            if entry.step != 10 {
                let mut entry = entry;
                let frame = project.current.metrics();
                entry.quality = Some(crate::quality::record(
                    &entry.process,
                    &entry.params,
                    Some(frame),
                    frame,
                    0,
                    None,
                ));
                project.recipe.push(entry);
            }
        }
    }
    job.step(1.0)?;
    Ok(())
}

fn is_image(entry: &Entry) -> bool {
    entry.action == Action::Applied && matches!(entry.step, 7 | 9)
}

fn replay_image(project: &mut Project, registry: &Registry, entry: Entry, job: &Job) -> Result<(), ProcessError> {
    let t = Instant::now();
    if entry.process == "stretch.green" {
        let source = project.green_source().ok_or_else(|| {
            ProcessError::Failed(UiMessage::new(
                "error.green.replayRequiresStretch",
                "Image étirée nécessaire pour recalculer la réduction du vert.",
            ))
        })?;
        let image = project::run_step(&Green, 7, source.image(), &project.ctx, &entry.params, job)?;
        project.apply_green(entry.label, entry.params, image, t.elapsed().as_millis() as u64);
        return Ok(());
    }

    let process = registry.for_step(entry.step).ok_or_else(|| {
        ProcessError::Failed(
            UiMessage::new(
                "error.step.replayUnavailable",
                format!("L’étape {} ne peut pas être recalculée.", entry.step),
            )
            .arg("step", entry.step),
        )
    })?;
    let source = project.source(entry.step);
    let image = if entry.step == 9 && entry.params["finishV2"].is_object() {
        let settings = hp_process::boost::BoostParams::parse(&entry.params)?;
        let basis =
            crate::finishing::Cache::default().basis(&source, project.linear_guide().as_ref(), &settings, job)?;
        project::Shown::new(basis.apply(source.image(), &settings, job)?, true)
    } else {
        project::run_step(
            process.as_ref(),
            entry.step,
            source.image(),
            &project.ctx,
            &entry.params,
            job,
        )?
    };
    let suggest_green = entry.step == 7 && project.can_suggest_green() && green::detect(image.image(), job)?;
    project.apply(
        entry.step,
        &entry.process,
        entry.label.strip_suffix(" · réglages ajustés").unwrap_or(&entry.label),
        entry.params,
        image,
        t.elapsed().as_millis() as u64,
    );
    project.green_suggested = suggest_green;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::Identity;
    use hp_core::ObjectKind;
    use hp_process::denoise;
    use serde_json::json;

    fn start() -> Project {
        let mut p = Project::open("Essai".to_owned(), genfits::generate(128, 128));
        p.confirm(Identity {
            filter_choice: None,
            object: "M51".into(),
            object_kind: ObjectKind::Galaxy,
            image_type: hp_analyze::ImageType::Osc,
        });
        p
    }

    #[test]
    fn applying_native_preview_reuses_pixels_and_preserves_external_choices() {
        let mut project = start();
        let source = project.source(6);
        let params = json!({"engine":"integrated", "intensity":30, "protection":80});
        let job = Arc::new(Job::new());
        let preview = noise_preview::integrated_result(&source, Settings::parse(&params).unwrap(), &job).unwrap();
        let cli = Cli {
            path: "/missing/rc-astro".into(),
            version: None,
        };
        source
            .rc_noise
            .lock()
            .unwrap()
            .insert(cli.clone(), 30, source.pyramid.clone());
        apply_in_project(&mut project, &Registry::new(), &params, None, &job).unwrap();
        assert!(Arc::ptr_eq(&project.current.pyramid, &preview));
        assert!(project.source(6).rc_noise.lock().unwrap().get(&cli, 30).is_some());
    }

    fn image_entry(step: u8, process: &str, params: Params) -> Entry {
        Entry {
            quality: None,
            preview_sd: None,
            step,
            action: Action::Applied,
            process: process.into(),
            label: format!("Étape {step}"),
            params,
            at: 0,
            duration_ms: 0,
        }
    }

    #[test]
    #[ignore = "nécessite NoiseXTerminator activé et un FITS de test local"]
    fn real_nxt_preview_is_reused_by_application() {
        let path = std::env::var_os("HP_RC_TEST_IMAGE").expect("HP_RC_TEST_IMAGE");
        let status = crate::rc_astro::probe(None);
        assert!(status.noise.available, "{}", status.noise.message);
        let cli = status.cli(crate::rc_astro::Tool::Noise).unwrap();
        let image = hp_io::read_fits(std::path::Path::new(&path)).unwrap().image;
        let area = hp_analyze::Frame {
            x: 30,
            y: 25,
            width: image.width() - 60,
            height: image.height() - 51,
        };
        let mut project = Project::open("NGC 7000".into(), denoise::extract(&image, area));
        let source = project.source(6);
        let runner = hp_external::Runner::default();
        let job = Arc::new(Job::new());
        let preview = noise_preview::rc_result(&source, &cli, &runner, 40, &job).unwrap();
        assert_ne!(preview.full(), source.image());
        apply_in_project(
            &mut project,
            &Registry::new(),
            &json!({"engine": "nxt", "intensity": 40}),
            Some((&cli, &runner)),
            &job,
        )
        .unwrap();
        assert!(Arc::ptr_eq(&preview, &project.current.pyramid));
        assert_eq!(
            project.recipe.entries().last().unwrap().params["version"],
            json!(cli.version)
        );
    }

    #[test]
    fn revising_noise_preserves_the_decision_to_skip_stretch() {
        let registry = Registry::new();
        let job = Arc::new(Job::new());
        let mut p = start();
        apply_in_project(&mut p, &registry, &json!({"intensity": 70}), None, &job).unwrap();
        p.skip(7).unwrap();
        assert!(p.can_run(6).is_ok() && p.noise_replays_later());
        apply_in_project(&mut p, &registry, &json!({"intensity": 20}), None, &job).unwrap();
        assert_eq!(p.recipe.last_action(7), Some(Action::Skipped));
        assert_eq!(p.current.image(), p.noise_result().unwrap().image());
        assert_eq!(p.current.stretch.transitions(), p.current.raw.transitions());
        assert!(p.can_run(8).is_ok() && p.can_run(9).is_ok());
        assert!(p.linear_guide().is_none());
    }

    #[test]
    fn revising_noise_replays_following_steps_from_the_linear_input() {
        let registry = Registry::new();
        let job = Arc::new(Job::new());
        let plan = [
            image_entry(7, "stretch.ghs", start().default_params(7, None, &registry).unwrap()),
            image_entry(7, "stretch.green", json!({ "intensity": 25 })),
        ];
        let revised = json!({ "engine": "integrated", "intensity": 24, "protection": 80 });
        let mut direct = start();
        let mut revisited = start();
        let source = revisited.current.clone();
        let mut boost = None;
        for (project, settings) in [(&mut direct, &revised), (&mut revisited, &json!({ "intensity": 76 }))] {
            apply_in_project(project, &registry, settings, None, &job).unwrap();
            for entry in &plan {
                replay_image(project, &registry, entry.clone(), &job).unwrap();
            }
            project.skip(8).unwrap();
            let entry = boost.get_or_insert_with(|| {
                image_entry(9, "boost.objet", project.default_params(9, None, &registry).unwrap())
            });
            replay_image(project, &registry, entry.clone(), &job).unwrap();
        }
        let old_finished = revisited.current.clone();
        assert_ne!(direct.current.image(), old_finished.image());
        assert!(revisited.ctx.stretched && revisited.noise_replays_later());
        assert!(Arc::ptr_eq(&source, &revisited.source(6)));
        assert_eq!(revisited.default_params(6, None, &registry).unwrap()["intensity"], 76);
        apply_in_project(&mut revisited, &registry, &revised, None, &job).unwrap();
        assert_eq!(direct.current.image(), revisited.current.image());
        assert_eq!(
            direct.noise_result().unwrap().image(),
            revisited.noise_result().unwrap().image()
        );
        assert_eq!(revisited.default_params(6, None, &registry).unwrap(), revised);
        assert!(revisited.ctx.stretched && revisited.noise_replays_later());
        assert_eq!(revisited.recipe.last_action(8), Some(Action::Skipped));
        assert_eq!(revisited.recipe.entries().last().unwrap().params, boost.unwrap().params);
        revisited.restart_stretch().unwrap();
        assert!(revisited.can_adjust(6) && Arc::ptr_eq(&source, &revisited.source(6)));
        assert!(!revisited.ctx.stretched);
    }

    /// Ciel bruité où le débruitage change nettement la courbe proposée.
    fn grainy() -> Project {
        let mut rng = 3u32;
        let data = (0..3 * 256 * 256)
            .map(|i| {
                let noise = (0..6)
                    .map(|_| {
                        rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
                        (rng >> 8) as f32 / 16777216.0
                    })
                    .sum::<f32>()
                    - 3.0;
                let (x, y) = ((i % 256) as f32 - 140.0, (i / 256 % 256) as f32 - 120.0);
                0.02 + 0.0015 * noise + 0.02 * (-(x * x + y * y) / 900.0).exp()
            })
            .collect();
        Project::open("Ciel".into(), hp_core::Image::from_planes(256, 256, 3, data).unwrap())
    }

    #[test]
    fn stretch_is_measured_on_a_witness_only_after_the_new_integrated_noise() {
        let registry = Registry::new();
        let job = Arc::new(Job::new());
        let stretch = |p: &Project| p.default_params(7, None, &registry).unwrap();
        let measured =
            |p: &Project, image: &hp_core::Image| registry.for_step(7).unwrap().default_params(image, &p.ctx);

        let untouched = grainy();
        assert_eq!(stretch(&untouched), measured(&untouched, untouched.current.image()));

        let denoised = |intensity: u8| {
            let mut p = grainy();
            apply_in_project(&mut p, &registry, &json!({ "intensity": intensity }), None, &job).unwrap();
            p
        };
        for (intensity, used) in [(30, 30), (60, 60), (95, 60)] {
            let p = denoised(intensity);
            let witness = denoise::legacy::witness(p.source(6).image(), &p.ctx, used, &Job::new()).unwrap();
            assert_eq!(stretch(&p), measured(&p, &witness), "{intensity} %");
            assert_ne!(stretch(&p), measured(&p, p.current.image()), "{intensity} %");
        }
        // Une courbe par couleur : même image témoin.
        let p = denoised(60);
        let separate = p.default_params(7, Some(false), &registry).unwrap();
        assert_ne!(separate, stretch(&p));

        // Ancien débruitage et moteurs externes : la courbe se mesure sur leur résultat, comme avant.
        for id in [denoise::legacy::ID, "noise.rc-astro.nxt", crate::graxpert::DENOISE] {
            let mut p = grainy();
            let result = denoise::legacy::run(p.current.image(), &json!({ "intensity": 60 }), &Job::new()).unwrap();
            p.apply(
                6,
                id,
                "Bruit",
                json!({ "intensity": 60 }),
                crate::project::Shown::new(result, false),
                0,
            );
            assert_eq!(stretch(&p), measured(&p, p.current.image()), "{id}");
            assert_eq!(p.default_params(6, None, &registry).unwrap()["intensity"], 60, "{id}");
        }
    }
}
