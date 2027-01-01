//! Essai reproductible depuis un groupe homogène de brutes FITS ou XISF, ou une recette JSON.
//! `HP_STACK_VIEWS=dossier` y range les vues montrées pendant le calcul.
use hp_stack::*;
use std::path::PathBuf;
fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let folder = PathBuf::from(args.next().ok_or("Dossier de sortie attendu")?);
    let paths: Vec<_> = args.map(PathBuf::from).collect();
    let progress = |event: ProgressEvent<'_>| {
        let ProgressEvent {
            stage_code,
            n,
            total,
            legacy,
            ..
        } = event;
        if n.is_multiple_of(10) || n == total {
            println!("{} {n}/{total} {legacy}", stage_code.legacy())
        }
        Ok(())
    };
    let mut plan: Plan = if paths.len() == 1 && paths[0].extension().is_some_and(|e| e == "json") {
        serde_json::from_slice(&std::fs::read(&paths[0])?)?
    } else {
        let inventory = scan(&paths, &[], &progress)?;
        for issue in &inventory.issues {
            eprintln!("{} : {}", issue.path.display(), issue.reason);
        }
        let lights: Vec<_> = inventory.frames.into_iter().filter(|x| x.kind == Kind::Light).collect();
        Plan {
            folder: folder.clone(),
            groups: vec![Group {
                lights,
                calibration: Calibrations::default(),
            }],
            settings: Settings::default(),
            economic: true,
            confirmed_filter: false,
            reference: None,
        }
    };
    plan.folder = folder;
    let report = match std::env::var_os("HP_STACK_VIEWS").map(PathBuf::from) {
        Some(views) => {
            let show = |v: View| {
                let name = format!("{:?}-{:03}.json", v.look, v.poses);
                println!("{name} · grain {:?} · {} octets", v.grain, v.image.len());
                let _ = std::fs::write(views.join(name), serde_json::to_vec(&v).unwrap());
            };
            plan.run_with(&progress, Some(&show))?
        }
        None => plan.run(&progress)?,
    };
    let opened = hp_io::read_image(&report.fits)?;
    let b = report.preparation.bounds;
    assert_eq!(
        (opened.image.width(), opened.image.height(), opened.image.channels()),
        (b.width, b.height, b.channels)
    );
    assert!(opened.image.data().iter().all(|v| v.is_finite()));
    println!(
        "{} poses · {} s · {} × {} × {} · {} rejets · {} octets libérés · {}",
        report.preparation.frames.len(),
        report.preparation.seconds,
        b.width,
        b.height,
        b.channels,
        report.rejected,
        report.released,
        report.path.display()
    );
    Ok(())
}
