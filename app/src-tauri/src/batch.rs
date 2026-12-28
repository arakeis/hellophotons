//! Exécution locale d’un parcours proposé, sans modifier le projet de départ.
use crate::{
    project::{
        Identity, Project, Shown,
        file::{self, Timeline},
    },
    rc_astro,
    star_layers::Layers,
};
use hp_core::Job;
use hp_preview::Pyramid;
use hp_process::{Registry, color, deconvolution, denoise, gradient};
use serde_json::json;
use std::{
    fs::{self, File},
    io::{BufReader, BufWriter, Read},
    path::Path,
    sync::Arc,
    time::Instant,
};
type Error = Box<dyn std::error::Error>;
fn job(step: u8) -> Job {
    Job::with_progress(move |value| {
        let percent = (value * 100.).round() as u32;
        if percent.is_multiple_of(10) {
            println!("Étape {step} : {percent} %");
        }
    })
}
fn identity(path: &Path) -> Result<Identity, Error> {
    let mut file = BufReader::new(File::open(path)?);
    let mut b = [0; 8];
    file.read_exact(&mut b)?;
    if &b != b"HPROJ\x01\0\0" {
        return Err("Projet source inconnu".into());
    }
    file.read_exact(&mut b)?;
    let n = u64::from_le_bytes(b);
    if n > 16 * 1024 * 1024 {
        return Err("Manifeste trop volumineux".into());
    }
    let mut bytes = vec![0; n as usize];
    file.read_exact(&mut bytes)?;
    let meta: serde_json::Value = serde_json::from_slice(&bytes)?;
    let cursor = meta["cursor"].as_u64().ok_or("Curseur absent")? as usize;
    Ok(serde_json::from_value(meta["states"][cursor - 1]["identity"].clone())?)
}
/// Les moteurs par défaut sont ceux du parcours guidé : intégrés, sauf correction optique et séparation.
pub fn run_default(source: &Path, reference: &Path, output: &Path) -> Result<serde_json::Value, Error> {
    run_pipeline(source, reference, output, false, 100, false, false)
}
/// Variante RC Astro demandée : NoiseXTerminator et StarXTerminator, aucune passe BXT.
pub fn run_nxt_sxt_no_blur(
    source: &Path,
    reference: &Path,
    output: &Path,
    stars_amount: u8,
) -> Result<serde_json::Value, Error> {
    run_pipeline(source, reference, output, true, stars_amount.min(100), false, false)
}
/// Même variante RC Astro, avec extraction du gradient GraXpert.
pub fn run_graxpert_nxt_sxt(
    source: &Path,
    reference: &Path,
    output: &Path,
    stars_amount: u8,
) -> Result<serde_json::Value, Error> {
    run_pipeline(source, reference, output, true, stars_amount.min(100), true, false)
}
/// Variante sans programme RC Astro : GraXpert gradient/bruit, étoiles conservées.
pub fn run_graxpert_only(source: &Path, reference: &Path, output: &Path) -> Result<serde_json::Value, Error> {
    run_pipeline(source, reference, output, false, 100, true, true)
}
fn run_pipeline(
    source: &Path,
    reference: &Path,
    output: &Path,
    rc_noise: bool,
    stars_amount: u8,
    grax_gradient: bool,
    grax_noise: bool,
) -> Result<serde_json::Value, Error> {
    fs::create_dir(output)?;
    let start = Instant::now();
    let loaded = hp_io::read_fits(source)?;
    println!("Lecture : {} × {}", loaded.image.width(), loaded.image.height());
    let analysis = hp_analyze::analyze(&loaded.image, &loaded.header, &loaded.properties);
    let mut p = Project::open(source.file_name().unwrap().to_string_lossy().into(), loaded.image);
    p.header = loaded.header;
    p.analysis = Some(analysis);
    p.confirm(identity(reference)?);
    if let Some(wcs) = hp_analyze::wcs::Wcs::from_header(&p.header) {
        p.set_wcs(wcs);
    }
    let external = if grax_noise { None } else { Some(rc_astro::probe(None)) };
    if rc_noise
        && external
            .as_ref()
            .is_none_or(|status| !status.noise.available || !status.stars.available)
    {
        return Err("NoiseXTerminator et StarXTerminator doivent être disponibles pour cette variante.".into());
    }
    let cli = if rc_noise || grax_noise {
        None
    } else {
        external.as_ref().and_then(|status| status.cli(rc_astro::Tool::Correct))
    };
    p.optics_cli = cli.clone();
    p.star_engine_available = external.as_ref().is_some_and(|status| status.stars.available);
    let registry = Registry::new();
    let runner = hp_external::Runner::default();
    let mut timeline = Timeline::default();
    timeline.record(&p);
    for step in [2, 11, 3, 4, 5, 6, 7, 8, 9] {
        println!("DÉBUT ÉTAPE {step}");
        let began = Instant::now();
        let work = job(step);
        if step == 11 {
            if let Some(cli) = &cli {
                let input = p.current.clone();
                let options = rc_astro::BlurOptions::default();
                let restored = rc_astro::blur(input.image(), cli, None, &work, &runner)?;
                let warning = hp_process::background_guard::suspect(input.image(), &restored, &Job::new())?;
                p.apply(11,"optics.rc-astro.bxt","Aberrations corrigées (BlurXTerminator · Correct Only)",json!({"correctOnly":true,"version":cli.version,"optics":options,"tileOverlap":0.5,"borderPadding":64,"preserveBackground":true,"backgroundWarning":warning}),Shown::with_pyramid(Arc::new(Pyramid::build(restored,1024)),input.stretch.clone()),began.elapsed().as_millis() as u64);
                println!("Alerte fond BXT : {warning}");
            } else {
                p.skip(11)?;
            }
        } else if step == 8 {
            if let Some(cli) = external.as_ref().and_then(|status| status.cli(rc_astro::Tool::Stars)) {
                let original = p.current.clone();
                let result = rc_astro::remove_stars(original.image(), &cli, &work, &runner)?;
                let object = Arc::new(Shown::new(result, true));
                let layers = Layers::new(original, object.clone());
                p.apply(
                    8,
                    "stars.rc-astro.sxt",
                    "Étoiles séparées (StarXTerminator)",
                    json!({"engine":"sxt","version":cli.version}),
                    Shown::with_pyramid(object.pyramid.clone(), object.raw.clone()),
                    began.elapsed().as_millis() as u64,
                );
                p.set_layers(layers);
            } else {
                p.skip(8)?;
            }
        } else {
            let process = registry.for_step(step).ok_or("Traitement introuvable")?;
            let mut params = p.default_params(step, None, &registry)?;
            if step == 6 {
                params = serde_json::to_value(denoise::Settings::suggested(
                    &p.ctx,
                    p.current.noise_basis()?.references.reliable,
                ))?;
                params["engine"] = json!(if grax_noise {
                    "graxpert"
                } else if rc_noise {
                    "nxt"
                } else {
                    "integrated"
                });
            }
            println!("PARAMÈTRES {step} : {params}");
            let mut label = process.history_label(p.current.image(), &params);
            let mut process_id = process.id().to_owned();
            let output = if step == 6 && grax_noise {
                let cli = rc_astro::Cli {
                    path: "/Applications/GraXpert.app/Contents/MacOS/GraXpert".into(),
                    version: Some("4.0.0".into()),
                };
                let intensity = params["intensity"].as_u64().ok_or("Intensité absente")? as u8;
                params["engine"] = json!("graxpert");
                params["version"] = json!(cli.version);
                process_id = "denoise.graxpert".into();
                label = format!("Bruit réduit (GraXpert, {intensity} %)");
                let image = crate::graxpert::run(
                    p.current.image(),
                    &cli,
                    crate::graxpert::Operation::Noise(intensity),
                    &work,
                    &runner,
                )?;
                Some(Shown::with_pyramid(
                    Arc::new(Pyramid::build(image, 1024)),
                    p.current.stretch.clone(),
                ))
            } else if step == 6 && rc_noise {
                let cli = external
                    .as_ref()
                    .ok_or("RC Astro désactivé")?
                    .cli(rc_astro::Tool::Noise)
                    .ok_or("NoiseXTerminator indisponible")?;
                let intensity = params["intensity"].as_u64().ok_or("Intensité absente")? as u8;
                params["engine"] = json!("nxt");
                params["version"] = json!(cli.version);
                process_id = "noise.rc-astro.nxt".into();
                label = format!("Bruit réduit (NoiseXTerminator, {intensity} %)");
                println!("MOTEUR 6 : NoiseXTerminator, {intensity} %");
                let image = rc_astro::run(p.current.image(), &cli, intensity, &work, &runner)?;
                Some(Shown::with_pyramid(
                    Arc::new(Pyramid::build(image, 1024)),
                    p.current.stretch.clone(),
                ))
            } else if step == 3 && grax_gradient {
                let cli = rc_astro::Cli {
                    path: "/Applications/GraXpert.app/Contents/MacOS/GraXpert".into(),
                    version: Some("4.0.0".into()),
                };
                let division = false;
                let smoothing = 10;
                let image = crate::graxpert::run(
                    p.current.image(),
                    &cli,
                    crate::graxpert::Operation::Gradient { division, smoothing },
                    &work,
                    &runner,
                )?;
                params = json!({"engine":"graxpert","division":division,"smoothing":smoothing,"version":cli.version});
                process_id = crate::graxpert::GRADIENT.into();
                label = "Gradient retiré (GraXpert)".into();
                Some(Shown::with_pyramid(
                    Arc::new(Pyramid::build(image, 1024)),
                    p.current.stretch.clone(),
                ))
            } else if step == 3 {
                match gradient::run(p.current.image(), &params, &work) {
                    Ok((image, report)) => {
                        p.gradient = Some(Arc::new(report));
                        Some(Shown::new(image, false))
                    }
                    Err(error) => {
                        println!("Gradient automatique non applicable : {error}. Image conservée.");
                        p.skip(3)?;
                        None
                    }
                }
            } else if step == 4 && p.color_settings(&params)?.filter.unresolved() {
                println!("Filtre à préciser. Équilibrage automatique passé, image conservée.");
                p.skip(4)?;
                None
            } else if step == 4 {
                let settings = p.color_settings(&params)?;
                let (image, report) = color::run(p.current.image(), &settings, &work)?;
                params = serde_json::to_value(&settings)?;
                params["method"] = json!(if report.narrowband { "channels" } else { "stars" });
                params["gains"] = json!(report.gains);
                params["sky"] = json!(report.sky);
                params["referenceCount"] = json!(report.stars.len());
                label = report.label();
                p.color = Some(report);
                Some(Shown::new(image, false))
            } else if step == 5 {
                let settings = deconvolution::Settings::parse(&params)?;
                let psf = p.current.psf(&work)?;
                if psf.is_none() {
                    println!("PSF insuffisante : netteté passée.");
                    p.skip(5)?;
                    None
                } else {
                    let input = p.current.clone();
                    let area = hp_analyze::Frame {
                        x: 0,
                        y: 0,
                        width: input.image().width(),
                        height: input.image().height(),
                    };
                    Some(Shown::with_pyramid(
                        Arc::new(Pyramid::build(
                            deconvolution::apply(input.image(), area, psf, settings, &work)?,
                            1024,
                        )),
                        input.stretch.clone(),
                    ))
                }
            } else if step == 9 && params["finishV2"].is_object() {
                let settings = hp_process::boost::BoostParams::parse(&params)?;
                let basis = crate::finishing::Cache::default().basis(
                    &p.current,
                    p.linear_guide().as_ref(),
                    &settings,
                    &work,
                )?;
                Some(Shown::new(basis.apply(p.current.image(), &settings, &work)?, true))
            } else {
                Some(crate::project::run_step(
                    process.as_ref(),
                    step,
                    p.current.image(),
                    &p.ctx,
                    &params,
                    &work,
                )?)
            };
            if let Some(output) = output {
                p.apply(
                    step,
                    &process_id,
                    &label,
                    params,
                    output,
                    began.elapsed().as_millis() as u64,
                );
            }
        }
        timeline.record(&p);
        println!("FIN ÉTAPE {step} : {:.1} s", began.elapsed().as_secs_f64());
    }
    finish_pipeline(
        p,
        timeline,
        output,
        stars_amount,
        start,
        PipelineEngines {
            rc_noise,
            grax_gradient,
            grax_noise,
        },
    )
}

/// Reprend les pixels linéaires sauvegardés, pour comparer un nouvel étirement
/// sans faire varier les résultats des moteurs externes déjà appliqués.
pub fn restretch_graxpert(reference: &Path, output: &Path) -> Result<serde_json::Value, Error> {
    let start = Instant::now();
    let (mut timeline, _, workspace) = file::load(reference)?;
    let mut p = timeline.past.pop().ok_or("Projet vide")?;
    let finish = p
        .recipe
        .entries()
        .iter()
        .rev()
        .find(|e| e.step == 9 && e.process == "boost.native")
        .or_else(|| p.recipe.entries().iter().rev().find(|e| e.step == 9))
        .ok_or("Finition absente")?
        .params
        .clone();
    if p.star_layers.is_some()
        || !p.recipe.entries().iter().any(|e| e.process == "denoise.graxpert")
        || !p
            .recipe
            .entries()
            .iter()
            .any(|e| matches!(e.process.as_str(), "gradient.graxpert" | crate::graxpert::GRADIENT))
    {
        return Err("Ce parcours attend le projet GraXpert sans séparation des étoiles.".into());
    }
    let _ = workspace;
    p.restart_stretch()?;
    timeline.clear();
    timeline.record(&p);
    fs::create_dir(output)?;
    let registry = Registry::new();
    for step in [7, 8, 9] {
        println!("DÉBUT ÉTAPE {step} depuis le résultat GraXpert sauvegardé");
        if step == 8 {
            p.skip(8)?;
        } else {
            let process = registry.for_step(step).ok_or("Traitement absent")?;
            let params = if step == 9 {
                finish.clone()
            } else {
                p.default_params(step, None, &registry)?
            };
            println!("PARAMÈTRES {step} : {params}");
            let began = Instant::now();
            let label = process.history_label(p.current.image(), &params);
            let result =
                crate::project::run_step(process.as_ref(), step, p.current.image(), &p.ctx, &params, &job(step))?;
            p.apply(
                step,
                process.id(),
                &label,
                params,
                result,
                began.elapsed().as_millis() as u64,
            );
        }
        timeline.record(&p);
    }
    let mut report = finish_pipeline(
        p,
        timeline,
        output,
        100,
        start,
        PipelineEngines {
            rc_noise: false,
            grax_gradient: true,
            grax_noise: true,
        },
    )?;
    report["reusedLinearCheckpoint"] = json!(reference);
    fs::write(output.join("verification.json"), serde_json::to_vec_pretty(&report)?)?;
    Ok(report)
}

struct PipelineEngines {
    rc_noise: bool,
    grax_gradient: bool,
    grax_noise: bool,
}

fn finish_pipeline(
    mut p: Project,
    mut timeline: Timeline,
    output: &Path,
    stars_amount: u8,
    start: Instant,
    engines: PipelineEngines,
) -> Result<serde_json::Value, Error> {
    let PipelineEngines {
        rc_noise,
        grax_gradient,
        grax_noise,
    } = engines;
    let export_start = Instant::now();
    let image = match &p.star_layers {
        Some(layers) => layers.compose(p.current.image(), stars_amount, 100),
        None => p.current.image().clone(),
    };
    let basename = if grax_noise {
        "dirty-helene-graxpert-sans-rc"
    } else if grax_gradient {
        "dirty-helene-graxpert-nxt-sxt-sans-bxt"
    } else if rc_noise {
        "dirty-helene-nxt-sxt-sans-bxt"
    } else {
        "dirty-helene-defaut"
    };
    let png = output.join(format!("{basename}.png"));
    let project = output.join(format!("{basename}.hellophotons"));
    let recipe = output.join(format!("{basename}.recette.json"));
    hp_io::write_png(BufWriter::new(File::create(&png)?), &image)?;
    let width = image.width();
    let height = image.height();
    let export_ms = export_start.elapsed().as_millis() as u64;
    p.export_measured(
        &[hp_io::ExportFormat::Png],
        &[png.to_string_lossy().into()],
        export_ms,
        &image,
    );
    drop(image);
    let annotation = json!({"catalog":false,"galaxies":true,"clusters":true,"nebulae":true,"namedStars":false,"magnitude":null,"marker":"ellipse","signature":"","corner":"bottom-right","size":100,"opacity":80,"cleanCopy":false,"cleanOnly":false});
    let mut exported = p.recipe.entries().last().ok_or("Export absent")?.clone();
    exported.params["starsAmount"] = json!(stars_amount);
    exported.params["starsSize"] = json!(100);
    exported.params["annotation"] = annotation.clone();
    p.recipe.truncate(p.recipe.entries().len() - 1);
    p.recipe.push(exported);
    let workspace: file::Workspace = serde_json::from_value(
        json!({"fitted":true,"center":[width as f64/2.0,height as f64/2.0],"scale":1.0,"split":null,"raw":false,"starsAmount":stars_amount,"starsSize":100,"export":{"formats":["png"],"jpegQuality":92,"recipe":true,"annotation":annotation,"appendDate":false,"appendEquipment":false}}),
    )?;
    timeline.record(&p);
    fs::write(&recipe, serde_json::to_vec_pretty(&p.recipe)?)?;
    println!("Enregistrement du projet");
    file::save(&project, &timeline.past, &[], 10, Some(workspace))?;
    drop(p);
    drop(timeline);
    println!("Vérification après réouverture");
    let (saved, step, _) = file::load(&project)?;
    if step != 10 {
        return Err("Mauvaise étape sauvegardée".into());
    }
    let saved = saved.past.last().ok_or("Projet vide")?;
    let restored = match &saved.star_layers {
        Some(layers) => layers.compose(saved.current.image(), stars_amount, 100),
        None => saved.current.image().clone(),
    };
    let mut encoded = Vec::new();
    hp_io::write_png(&mut encoded, &restored)?;
    if encoded != fs::read(&png)? {
        return Err("L’image du projet rouvert diffère du PNG".into());
    }
    let report = json!({"png":png,"project":project,"recipe":recipe,"width":width,"height":height,"elapsedSeconds":start.elapsed().as_secs_f64(),"reopenedPngIdentical":true,"starsAmount":stars_amount,"starsSize":100,"blurXTerminator":!rc_noise && !grax_noise,"noiseEngine":if grax_noise{"GraXpert"}else if rc_noise{"NoiseXTerminator"}else{"HelloPhotons"},"starEngine":if grax_noise{"aucun"}else{"StarXTerminator"},"gradientEngine":if grax_gradient{"GraXpert"}else{"HelloPhotons"}});
    fs::write(output.join("verification.json"), serde_json::to_vec_pretty(&report)?)?;
    println!("TERMINÉ {report}");
    Ok(report)
}

#[cfg(test)]
mod sky_validation {
    use super::*;
    use hp_core::{Process, stats::ChannelStats};

    #[test]
    #[ignore = "Projet réel local, validation sur demande"]
    fn sky_brightness_dirty_helene() {
        let source = std::env::var_os("HP_SKY_PROJECT").expect("HP_SKY_PROJECT");
        let (mut timeline, _, _) = file::load(Path::new(&source)).unwrap();
        let mut project = timeline.past.pop().unwrap();
        drop(timeline);
        let old = project
            .recipe
            .entries()
            .iter()
            .rev()
            .find(|e| e.process == "stretch.ghs")
            .unwrap()
            .params
            .clone();
        project.restart_stretch().unwrap();
        let image = project.current.image();
        let params = hp_process::ghs::Ghs.default_params(image, &project.ctx);
        let sky = params["sky"].clone();
        assert!(sky["reference"].as_f64().unwrap() > sky["level"].as_f64().unwrap());
        let directory = Path::new("../../target/diagnostics/sky-brightness");
        fs::create_dir_all(directory).unwrap();
        let mut reports = Vec::new();
        for (name, settings) in [("avant", old), ("apres", params)] {
            let output = hp_process::ghs::Ghs.run(image, &settings, &Job::new()).unwrap();
            hp_io::write_png(
                BufWriter::new(File::create(directory.join(format!("{name}.png"))).unwrap()),
                &output,
            )
            .unwrap();
            let curves = hp_process::ghs::Ghs.curves(image, &settings).unwrap().unwrap();
            let mut max_error = 0.0_f32;
            for (c, curve) in curves.iter().enumerate() {
                for i in (0..image.plane_len()).step_by(101) {
                    let index =
                        (image.plane(c)[i].clamp(0.0, 1.0) * (hp_core::CURVE_SAMPLES - 1) as f32).round() as usize;
                    max_error = max_error.max((curve[index] - output.plane(c)[i]).abs());
                }
            }
            let medians: Vec<_> = ChannelStats::measure(&output, 16).iter().map(|s| s.median).collect();
            reports.push(json!({"version":name,"params":settings,"medians":medians,"previewMaxError":max_error,
                "blackPixels":(0..output.channels()).map(|c|output.plane(c).iter().filter(|v|**v==0.0).count()).collect::<Vec<_>>()}));
        }
        // Les aperçus utilisent la LUT 16 bits existante : mesurer sa quantification
        // sur cette image sombre, sans prétendre à une égalité flottante avec l'application.
        let old_error = reports[0]["previewMaxError"].as_f64().unwrap();
        let new_error = reports[1]["previewMaxError"].as_f64().unwrap();
        assert!(
            new_error <= old_error + 1.0 / 255.0,
            "Précision de l'aperçu dégradée : {new_error} vs {old_error}"
        );
        for c in 0..image.channels() {
            assert!(reports[1]["blackPixels"][c].as_u64().unwrap() <= reports[0]["blackPixels"][c].as_u64().unwrap());
        }
        fs::write(
            directory.join("verification.json"),
            serde_json::to_vec_pretty(&reports).unwrap(),
        )
        .unwrap();
        println!("{}", serde_json::to_string_pretty(&reports).unwrap());
    }
}

#[cfg(test)]
mod finishing_checks {
    use super::*;
    use hp_core::{Image, Process};
    fn save(dir: &Path, name: &str, img: &Image) {
        hp_io::write_png(
            BufWriter::new(File::create(dir.join(format!("{name}.png"))).unwrap()),
            img,
        )
        .unwrap();
    }
    #[test]
    #[ignore = "Comparaison locale avec le CLI SXT et un projet de référence"]
    fn separation_order() {
        let dir = Path::new("../../target/diagnostics/finition").join(std::env::var("HP_CASE").unwrap());
        fs::create_dir_all(&dir).unwrap();
        let (mut timeline, _, _) = file::load(Path::new(&std::env::var("HP_REFERENCE").unwrap())).unwrap();
        let mut p = timeline.past.pop().unwrap();
        drop(timeline);
        let old = p.star_layers.clone().unwrap();
        let params = p
            .recipe
            .entries()
            .iter()
            .find(|e| e.process == "stretch.ghs")
            .unwrap()
            .params
            .clone();
        p.restart_stretch().unwrap();
        let cli = rc_astro::probe(None).cli(rc_astro::Tool::Stars).unwrap();
        let input = p.current.image();
        let job = Job::new();
        let obj = rc_astro::remove_stars(input, &cli, &job, &hp_external::Runner::default()).unwrap();
        let new = hp_process::ghs::Ghs.run(&obj, &params, &job).unwrap();
        save(&dir, "ghs-sxt", old.object.image());
        save(&dir, "sxt-ghs", &new);
        let mut comp = new.clone();
        // Étirement indépendant du résidu signé. Gain choisi sur les étoiles de référence.
        let mut ratios = Vec::new();
        for i in (0..input.data().len()).step_by(13) {
            let v = input.data()[i] - obj.data()[i];
            let target = old.stars.image().data()[i];
            if v > 0.0 && (0.12..0.35).contains(&target) {
                ratios.push(target / v);
            }
        }
        let gain = hp_core::stats::median_in_place(&mut ratios);
        for (i, v) in comp.data_mut().iter_mut().enumerate() {
            let s = ((input.data()[i] - obj.data()[i]) * gain * 3.).asinh() / 3.;
            *v = (*v + 0.5 * s).clamp(0., 1.);
        }
        save(&dir, "lineaire-50", &comp);
        save(&dir, "actuel-50", &old.compose(old.object.image(), 50, 100));
        for (name, img) in [("avant", old.object.image()), ("essai", &new), ("recompose", &comp)] {
            let count = hp_analyze::stars::detect(img, &job).unwrap().len();
            let clipped = img.data().iter().filter(|&&v| v >= 0.99999).count();
            let mut residual = Vec::new();
            for i in (0..img.data().len()).step_by(11) {
                if old.stars.image().data()[i] > 0.15 {
                    residual.push((img.data()[i] - old.object.image().data()[i]).abs());
                }
            }
            println!(
                "{name} sources={count} saturation={clipped} ecart_etoiles={} gain={gain}",
                hp_core::stats::median_in_place(&mut residual)
            );
        }
    }
    #[test]
    #[ignore = "Validation de la finition sur les projets locaux"]
    fn finish_reference() {
        use crate::star_layers::{Mix, StarFinish};
        use hp_process::boost::BoostEdit;
        let dir = Path::new("../../target/diagnostics/finition").join(std::env::var("HP_CASE").unwrap());
        let reference = std::env::var("HP_REFERENCE").unwrap();
        let (mut timeline, _, mut workspace) = file::load(Path::new(&reference)).unwrap();
        let mut p = timeline.past.pop().unwrap();
        drop(timeline);
        let layers = p.star_layers.clone().unwrap();
        let mix = Mix {
            stars_amount: 50,
            stars_size: 100,
            stars_v2: Some(StarFinish {
                brightness: 100,
                saturation: 100,
            }),
        };
        let original = layers.compose(p.current.image(), 50, 100);
        save(&dir, "avant", &original);
        let source = p.source(9);
        assert_eq!(source.image(), layers.object.image());
        let settings = p.boost_settings(&serde_json::Value::Null).unwrap();
        let job = Job::new();
        let t = Instant::now();
        let cache = crate::finishing::Cache::default();
        let basis = cache
            .basis(&source, p.linear_guide().as_ref(), &settings, &job)
            .unwrap();
        let prep = t.elapsed();
        assert!(Arc::ptr_eq(
            &basis,
            &cache
                .basis(&source, p.linear_guide().as_ref(), &settings, &job)
                .unwrap()
        ));
        let t = Instant::now();
        let edit = BoostEdit::new(&settings).unwrap();
        let img = source.image();
        let n = img.plane_len();
        let mut count = 0;
        for i in (0..n).step_by(n.div_ceil(800000)) {
            std::hint::black_box(edit.pixel(&basis, i, std::array::from_fn(|c| img.plane(c)[i])));
            count += 1;
        }
        let slider = t.elapsed();
        let t = Instant::now();
        let out = basis.apply(img, &settings, &job).unwrap();
        let elapsed = t.elapsed();
        for i in (0..n).step_by(107) {
            let pixel = edit.pixel(&basis, i, std::array::from_fn(|c| img.plane(c)[i]));
            assert_eq!(pixel, std::array::from_fn(|c| out.plane(c)[i]));
        }
        drop(basis);
        drop(cache);
        let params = serde_json::to_value(&settings).unwrap();
        let label = hp_process::boost::Boost.history_label(img, &params);
        p.apply(
            9,
            "boost.objet",
            &label,
            params,
            Shown::new(out, true),
            elapsed.as_millis() as u64,
        );
        let result = layers.finish(p.current.image(), mix);
        save(&dir, "apres", &result);
        let mut fit = Vec::new();
        hp_io::write_fits(&mut fit, &result, &[]).unwrap();
        assert!(hp_io::read_fits_bytes(&fit).unwrap().image == result);
        drop(fit);
        let mut stats = Vec::new();
        let w = img.width();
        let h = img.height();
        let zones = if w > 3000 {
            [(0.20, 0.42), (0.37, 0.19), (0.76, 0.17), (0.83, 0.22), (0.809, 0.205)]
        } else {
            [(0.15, 0.15), (0.45, 0.45), (0.51, 0.63), (0.55, 0.80), (0.40, 0.4)]
        };
        for (x, y) in zones {
            let at = |im: &Image| {
                let mut mean = 0.;
                let mut sq = 0.;
                let mut color = 0.;
                for r in 0..128 {
                    for c in 0..128 {
                        let i = ((h as f64 * y) as usize + r - 64) * w + (w as f64 * x) as usize + c - 64;
                        let g = im.plane(1)[i] as f64;
                        mean += g;
                        sq += g * g;
                        color += (im.plane(0)[i] as f64 - g).abs();
                    }
                }
                let k = 16384.;
                [mean / k, (sq / k - (mean / k).powi(2)).max(0.).sqrt(), color / k]
            };
            stats.push(json!({"xy":[x,y],"before":at(&original),"after":at(&result)}));
        }
        drop(original);
        let temp = tempfile::tempdir_in(&dir).unwrap();
        let path = temp.path().join("controle.hellophotons");
        workspace.as_mut().unwrap().stars_v2 = mix.stars_v2;
        p.exported(&[hp_io::ExportFormat::Png], &["apres.png".into()], 0);
        p.record_finish(json!({"starsAmount":50,"starsSize":100,"starsV2":mix.stars_v2}));
        fs::write(dir.join("apres.recette.json"), p.recipe.to_json()).unwrap();
        file::save(&path, &[p], &[], 10, workspace).unwrap();
        drop(layers);
        drop(source);
        let bytes = fs::metadata(&path).unwrap().len();
        let (timeline, _, workspace) = file::load(&path).unwrap();
        assert_eq!(workspace.unwrap().stars_v2, mix.stars_v2);
        let saved = timeline.past.last().unwrap();
        let reopened = saved.star_layers.as_ref().unwrap().finish(saved.current.image(), mix);
        assert!(reopened == result);
        let mut png = Vec::new();
        hp_io::write_png(&mut png, &reopened).unwrap();
        assert!(png == fs::read(dir.join("apres.png")).unwrap());
        let report = json!({"source":reference,"prep":prep.as_secs_f64(),"pixels":count,"slider":slider.as_secs_f64(),"application":elapsed.as_secs_f64(),"bytes":bytes,"settings":settings,"rois":stats,"pngAndFitsExact":true});
        println!("{report}");
        fs::write(dir.join("mesures.json"), serde_json::to_vec_pretty(&report).unwrap()).unwrap();
        fs::remove_file(path).unwrap();
    }
}
