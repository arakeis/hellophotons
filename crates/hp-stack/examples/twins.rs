//! Banc d'essai des poussières (`tools/dust-bench`). Empile les mêmes poses avec
//! puis sans master flat, avec la même référence. Le rapport des deux images
//! donne la transmission réelle dans la géométrie de l'empilement.
//!
//! Le montage est déclaré par la recette : le filtre et la focale du flat
//! reprennent ceux des brutes, car les en-têtes des flats sont souvent faux.
use hp_stack::*;
use serde::Deserialize;
use std::path::PathBuf;

#[derive(Deserialize)]
struct Request {
    lights: Vec<PathBuf>,
    dark: PathBuf,
    flat: PathBuf,
    folder: PathBuf,
}

fn main() -> Result<()> {
    let path = std::env::args_os().nth(1).ok_or("Recette JSON attendue")?;
    let request: Request = serde_json::from_slice(&std::fs::read(path)?)?;
    let quiet = |_: ProgressEvent<'_>| Ok(());
    let inventory = scan(&request.lights, &[], &quiet)?;
    let lights = inventory.frames;
    let first = lights.first().ok_or("Aucune brute lisible")?;
    let master = |path: &PathBuf, kind| -> Result<Frame> {
        let mut frame = inspect(path, false)?;
        frame.kind = kind;
        frame.master = true;
        frame.filter = first.filter.clone();
        frame.focal = first.focal;
        frame.camera = first.camera.clone();
        frame.gain = first.gain;
        frame.offset = first.offset;
        frame.bayer = first.bayer.clone();
        if kind == Kind::Dark {
            frame.exposure = first.exposure;
        }
        Ok(frame)
    };
    let dark = master(&request.dark, Kind::Dark)?;
    let flat = master(&request.flat, Kind::Flat)?;
    let mut reference = Some(lights[lights.len() / 2].hash.clone());
    for (name, flat) in [("sans", vec![]), ("avec", vec![flat])] {
        let folder = request.folder.join(name);
        std::fs::create_dir_all(&folder)?;
        let plan = Plan {
            groups: vec![Group {
                lights: lights.clone(),
                calibration: Calibrations {
                    dark: vec![dark.clone()],
                    confirm_setup: !flat.is_empty(),
                    flat,
                    ..Calibrations::default()
                },
            }],
            folder,
            reference: reference.clone(),
            settings: Settings::default(),
            confirmed_filter: true,
            economic: true,
        };
        let report = plan.run(&quiet)?;
        let kept = &report.preparation;
        reference = Some(kept.frames[kept.reference].hash.clone());
        println!(
            "{}",
            serde_json::json!({"name": name, "fits": report.fits, "poses": kept.frames.len(),
                "aside": kept.asides.len(), "bounds": kept.bounds, "ms": report.elapsed_ms})
        );
    }
    Ok(())
}
