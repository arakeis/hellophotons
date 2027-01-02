//! Rejeu sans interface. Ne jamais utiliser un chemin de sortie ou de programme
//! provenant d'une recette.
use super::Result;
use crate::{
    FinishExport, annotation, finishing, graxpert,
    project::{Project, Shown},
    rc_astro,
    star_layers::Layers,
};
use hp_core::{Entry, Image, Job, Process};
use hp_process::{Registry, boost::BoostParams, color, green::Green};
use std::sync::Arc;

pub fn input(p: &Project, e: &Entry) -> Result<Arc<Shown>> {
    p.can_run(e.step)?;
    if e.process == "stretch.green" {
        return p
            .green_source()
            .ok_or_else(|| "Source de réduction du vert absente".into());
    }
    Ok(p.source(e.step))
}

pub fn calculate(p: &Project, e: &Entry, source: &Arc<Shown>, external: bool) -> Result<Image> {
    let img = source.image();
    let job = &Job::new();
    let params = &e.params;
    let id = e.process.as_str();
    let out = match (e.step, id) {
        (
            11,
            "optics.integrated.v1"
            | "optics.integrated.v2"
            | "optics.integrated.v3"
            | "optics.integrated.v4"
            | "optics.integrated.v5",
        ) => hp_process::optics::apply_v5(img, job)?.0,
        (11, "optics.integrated.v6") => hp_process::optics::apply_v6(img, job)?.0,
        (11, hp_process::optics::ID) => hp_process::optics::apply(img, job)?.0,
        (5, hp_process::deconvolution::LEGACY_ID) => hp_process::deconvolution::run_v1(img, params, job)?,
        (6, hp_process::denoise::legacy::ID) => hp_process::denoise::legacy::run(img, params, job)?,
        (7, "stretch.green") => Green.run(img, params, job)?,
        (4, "color.gaia") => {
            // Geler la calibration validée. Pas de nouvelle requête catalogue.
            let settings = color::ColorParams::parse(params)?;
            let mut analysis = color::analyze(img, &settings, job)?;
            analysis.gains = serde_json::from_value(params["gains"].clone())?;
            analysis.sky = serde_json::from_value(params["sky"].clone())?;
            analysis.can_apply = true;
            color::apply(img, &settings, &analysis, job)?
        }
        (9, "boost.objet") if params["finishV2"].is_object() => {
            let settings = BoostParams::parse(params)?;
            let basis = finishing::Cache::default().basis(source, p.linear_guide().as_ref(), &settings, job)?;
            basis.apply(img, &settings, job)?
        }
        (10, "export") => {
            let finish: FinishExport = serde_json::from_value(params.clone())?;
            let options = finish.annotation.unwrap_or_default();
            let wcs = if params.get("wcs").is_some() {
                serde_json::from_value(params["wcs"].clone())?
            } else {
                p.wcs
            };
            let source = annotation::Source {
                image: source.clone(),
                layers: p.star_layers.clone(),
                stars_v2: finish.stars_v2,
                wcs,
            };
            let options = if options.clean_only {
                annotation::Options::default()
            } else {
                options
            };
            source.rasterize(
                &options,
                finish.stars_amount.unwrap_or(100),
                finish.stars_size.unwrap_or(100),
            )
        }
        (11, "optics.rc-astro.bxt")
        | (5, "sharp.rc-astro.bxt")
        | (6, "noise.rc-astro.nxt")
        | (8, "stars.rc-astro.sxt")
        | (6, "denoise.graxpert" | graxpert::DENOISE)
        | (3, "gradient.graxpert" | "gradient.graxpert.v2" | graxpert::GRADIENT)
        | (8, "stars.starnet") => {
            if !external {
                return Err(format!("{id} nécessite --externes ou un instantané de référence").into());
            }
            let runner = &hp_external::Runner::default();
            let intensity = || -> Result<u8> {
                let n: u8 = serde_json::from_value(params["intensity"].clone())?;
                if n > 100 {
                    return Err("Intensité invalide".into());
                }
                Ok(n)
            };
            if id == "stars.starnet" {
                return crate::star_layers::laboratory_run(img, job, runner);
            }
            let exchange = match id {
                "gradient.graxpert" | "denoise.graxpert" => Some(graxpert::ExchangeMode::Direct),
                "gradient.graxpert.v2" => Some(graxpert::ExchangeMode::GradientV2),
                graxpert::GRADIENT | graxpert::DENOISE => Some(graxpert::ExchangeMode::Linear),
                _ => None,
            };
            if let Some(mode) = exchange {
                let cli = graxpert::probe_cli(None)
                    .cli(e.step == 6)
                    .ok_or("GraXpert indisponible")?;
                check_version(e, &cli)?;
                let op = if e.step == 6 {
                    graxpert::Operation::Noise(intensity()?)
                } else {
                    graxpert::Operation::Gradient {
                        division: serde_json::from_value(params["division"].clone())?,
                        smoothing: serde_json::from_value(params["smoothing"].clone())?,
                    }
                };
                return Ok(graxpert::run_cli(img, &cli, op, job, runner, mode)?);
            }
            use rc_astro::Tool;
            let tool = match e.step {
                5 => {
                    let sharp: rc_astro::Sharpen = serde_json::from_value(params.clone())?;
                    sharp.validate()?;
                    Tool::Sharpen(sharp)
                }
                6 => Tool::Noise,
                8 => Tool::Stars,
                _ => Tool::Correct,
            };
            let cli = rc_astro::probe(None).cli(tool).ok_or("RC Astro indisponible")?;
            check_version(e, &cli)?;
            match tool {
                Tool::Noise => rc_astro::run(img, &cli, intensity()?, job, runner)?,
                Tool::Stars => rc_astro::remove_stars(img, &cli, job, runner)?,
                _ => {
                    let options: rc_astro::BlurOptions = if let Some(value) = params.get("optics") {
                        serde_json::from_value(value.clone())?
                    } else {
                        rc_astro::BlurOptions {
                            preserve_background: params["preserveBackground"].as_bool().unwrap_or(true),
                            protect_borders: params["borderPadding"].as_u64().unwrap_or(64) > 0,
                            overlap: (100. * params["tileOverlap"].as_f64().unwrap_or(0.5)).round() as u8,
                            automatic_psf: params["automaticPsf"].as_bool().unwrap_or(true),
                            ..Default::default()
                        }
                    };
                    options.validate()?;
                    let sharp = if let Tool::Sharpen(s) = tool { Some(s) } else { None };
                    rc_astro::blur_with_options(img, &cli, sharp, options, job, runner)?
                }
            }
        }
        _ => {
            let proc = Registry::new()
                .for_step(e.step)
                .filter(|x| x.id() == id)
                .ok_or_else(|| format!("Traitement inconnu {} / {id}", e.step))?;
            proc.run(img, params, job)?
        }
    };
    Ok(out)
}

fn check_version(e: &Entry, cli: &rc_astro::Cli) -> Result<()> {
    if let Some(expected) = e.params["version"].as_str()
        && Some(expected) != cli.version.as_deref()
    {
        return Err(format!(
            "Version externe différente pour {}. Version attendue {expected}, trouvée {:?}",
            e.process, cli.version
        )
        .into());
    }
    Ok(())
}

pub fn commit(p: &mut Project, e: &Entry, source: Arc<Shown>, img: Image, ms: u64) -> Result<()> {
    let shown = Shown::new(img, p.ctx.stretched || matches!(e.step, 7..=9));
    if e.process == "stretch.green" {
        p.apply_green(e.label.clone(), e.params.clone(), shown, ms);
    } else {
        let id = if matches!(
            e.process.as_str(),
            "optics.integrated.v1" | "optics.integrated.v2" | "optics.integrated.v3" | "optics.integrated.v4"
        ) {
            "optics.integrated.v5"
        } else {
            &e.process
        };
        let mut params = e.params.clone();
        if matches!(
            id,
            "optics.integrated.v5" | "optics.integrated.v6" | hp_process::optics::ID
        ) {
            if params.is_null() {
                params = serde_json::json!({});
            }
            let map = params.as_object_mut().ok_or("Paramètres optiques invalides")?;
            map.remove("report");
            map.insert("version".into(), crate::quality::algorithm(id).1.into());
        }
        if id == "color.balance"
            && let Some(map) = params.as_object_mut()
        {
            for name in ["sky", "gains", "method", "referenceCount", "fwhm"] {
                map.remove(name);
            }
        }
        p.apply(
            e.step,
            id,
            e.label.trim_end_matches(" · réglages ajustés"),
            params,
            shown,
            ms,
        );
        if e.step == 8 {
            p.set_layers(Layers::new(source, p.current.clone()));
        }
    }
    Ok(())
}
