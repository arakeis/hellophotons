//! ASTAP indépendant, via le format de sortie WCS documenté par son auteur.
use crate::locks::{RecoverMutex, RecoverRwLock};
use hp_core::UiMessage;
use std::{
    fs::File,
    path::PathBuf,
    process::Command,
    sync::Arc,
    time::{Duration, Instant},
};

use hp_analyze::wcs::Wcs;
use hp_core::{Image, Job, ProcessError};
use hp_external::{Error, Executable, Runner, Workspace};
use tauri::{State, ipc::Channel};

use crate::{
    AppState,
    project::{Project, ProjectView},
    sky_catalog::{self, Catalog},
    with_project,
};

pub(crate) fn bundled() -> Option<PathBuf> {
    let path = std::env::current_exe()
        .ok()?
        .with_file_name(if cfg!(windows) { "hp-astap.exe" } else { "hp-astap" });
    path.is_file().then_some(path)
}

#[derive(serde::Serialize)]
pub struct Plan {
    field: Option<f64>,
    download: Option<Catalog>,
    #[serde(skip)]
    solver: PathBuf,
    #[serde(skip)]
    database: Option<(PathBuf, Catalog)>,
}

fn plan(p: &Project, state: &AppState, height: Option<f64>, managed: bool) -> Result<Plan, UiMessage> {
    if height.is_some_and(|h| !(0.01..=180.).contains(&h)) {
        return Err(UiMessage::new(
            "error.astrometry.invalidFieldHeight",
            "Hauteur du champ incorrecte.",
        ));
    }
    let field = height.or_else(|| {
        let scale = p.analysis.as_ref()?.scale_arcsec?;
        let half = (scale * p.current.image().height() as f64 / 7200.).to_radians();
        (half.is_finite() && half > 0.).then(|| 2. * half.atan().to_degrees())
    });
    let local = locate();
    if let Some(root) = &state.catalog_root {
        let cat = sky_catalog::choose(field, root);
        let ready = cat.ready(root);
        if (managed || ready || local.is_none())
            && let Some(solver) = bundled().or_else(|| local.clone())
        {
            return Ok(Plan {
                field,
                download: (!ready).then_some(cat),
                solver,
                database: Some((root.clone(), cat)),
            });
        }
    }
    let solver = local.ok_or(UiMessage::new(
        "error.astrometry.astapUnavailable",
        "ASTAP ou le dossier des catalogues est indisponible.",
    ))?;
    Ok(Plan {
        field,
        download: None,
        solver,
        database: None,
    })
}

#[tauri::command(rename = "sky_plan")]
pub fn sky_plan_ipc(
    state: State<'_, AppState>,
    height: Option<f64>,
    managed: bool,
    native_messages: crate::native_message::NativeMessages,
) -> Result<Plan, tauri::ipc::InvokeError> {
    native_messages.reply(sky_plan(state, height, managed))
}

fn sky_plan(state: State<'_, AppState>, height: Option<f64>, managed: bool) -> Result<Plan, UiMessage> {
    with_project(&state, |p| plan(p, &state, height, managed))
}

pub(crate) fn locate() -> Option<PathBuf> {
    let names = if cfg!(windows) {
        &["astap_cli.exe", "astap.exe"][..]
    } else {
        &["astap_cli", "astap"][..]
    };
    names.iter().find_map(|name| {
        Executable { name }.locate([
            PathBuf::from("/Applications/ASTAP.app/Contents/MacOS/astap"),
            PathBuf::from("/opt/astap/astap"),
            PathBuf::from("/usr/local/bin/astap"),
            PathBuf::from(r"C:\Program Files\astap\astap.exe"),
        ])
    })
}

pub(crate) fn read_solution(text: &str) -> Option<Wcs> {
    let parse = |card: &str| {
        let (k, v) = card.split_once('=')?;
        let raw = v.trim();
        let value = if let Some(quoted) = raw.strip_prefix('\'') {
            // ASTAP CLI complète les chaînes FITS à huit caractères, notamment « ICRS    ».
            format!("'{}'", quoted.split_once('\'')?.0.trim_end())
        } else {
            raw.split('/').next()?.trim().to_owned()
        };
        Some((k.trim().to_owned(), value))
    };
    let cards = if text.contains('\n') {
        text.lines().filter_map(parse).collect::<Vec<_>>()
    } else {
        text.as_bytes()
            .chunks(80)
            .filter_map(|line| parse(std::str::from_utf8(line).ok()?))
            .collect()
    };
    Wcs::from_header(&cards)
}

fn solve(
    img: &Image,
    header: &[(String, String)],
    field: Option<f64>,
    solver: (PathBuf, Option<(PathBuf, Catalog)>),
    runner: &Runner,
    job: &Job,
) -> Result<Wcs, ProcessError> {
    let started = Instant::now();
    let fail = |error| runner.fail("ASTAP", error);
    let work = Workspace::new().map_err(fail)?;
    let input = work.directory().join("field.fits");
    let mut output = File::create(&input).map_err(|e| fail(Error::Workspace(e)))?;
    let number = |name| {
        header
            .iter()
            .find(|(k, _)| k == name)
            .and_then(|(_, v)| v.parse::<f64>().ok())
            .filter(|v| v.is_finite())
    };
    let mut command = Command::new(solver.0);
    if let Some((root, cat)) = solver.1 {
        command.arg("-d").arg(cat.path(&root)).arg("-D").arg(cat.id);
    }
    command.arg("-f").arg(&input);
    if let Some((ra, dec)) = number("RA").zip(number("DEC")).filter(|(_, dec)| dec.abs() <= 90.0) {
        command.args([
            "-ra",
            &(ra.rem_euclid(360.0) / 15.0).to_string(),
            "-spd",
            &(90.0 + dec).to_string(),
            "-r",
            "20",
        ]);
    } else {
        command.args(["-ra", "0", "-spd", "90", "-r", "180"]);
    }
    command.args([
        "-fov",
        &field
            .filter(|&deg| (0.01..=180.0).contains(&deg))
            .unwrap_or(0.0)
            .to_string(),
    ]);
    hp_io::write_fits(&mut output, img, &[]).map_err(|e| fail(Error::Image(e.to_string())))?;
    drop(output);
    // ASTAP ne donne pas d’avancement : aucun pourcentage n’est envoyé.
    let output = work
        .execute(command, job, Duration::from_secs(120), |_| {})
        .map_err(fail)?;
    let solution =
        std::fs::read_to_string(input.with_extension("wcs")).map_err(|e| fail(Error::Image(e.to_string())))?;
    let wcs = read_solution(&solution)
        .ok_or_else(|| fail(Error::Image("solution TAN absente ou non prise en charge".into())))?;
    let diagnostic = solution_diagnostic(wcs, started.elapsed(), &output.stdout);
    runner.record_diagnostic(format!("ASTAP · {diagnostic}"), diagnostic);
    Ok(wcs)
}

fn solution_diagnostic(wcs: Wcs, elapsed: Duration, stdout: &[u8]) -> UiMessage {
    let log = String::from_utf8_lossy(stdout);
    let stars = log.lines().find_map(|line| {
        let (count, _) = line.trim_start().split_once(" stars, ")?;
        count.parse::<u32>().ok()
    });
    let quads = log.lines().find_map(|line| {
        let (matched, rest) = line.trim_start().split_once(" of ")?;
        let (total, _) = rest.split_once(" quads selected matching")?;
        Some((matched.parse::<u32>().ok()?, total.parse::<u32>().ok()?))
    });
    let mut fields = vec![
        format!("champ résolu en {:.2} s", elapsed.as_secs_f64()).replace('.', ","),
        format!("{:.3}″/px", wcs.scale()).replace('.', ","),
    ];
    if let Some(count) = stars {
        fields.push(format!("{count} étoiles détectées"));
    }
    if let Some((matched, total)) = quads {
        fields.push(format!("{matched}/{total} motifs concordants"));
    }
    let code = match (stars, quads) {
        (Some(_), Some(_)) => "external.astap.solvedWithMatches",
        (Some(_), None) => "external.astap.solvedWithStars",
        (None, Some(_)) => "external.astap.solvedWithQuads",
        (None, None) => "external.astap.solved",
    };
    let mut message = UiMessage::new(code, fields.join(" · "))
        .arg("seconds", (elapsed.as_secs_f64() * 100.0).round() / 100.0)
        .arg("scale", (wcs.scale() * 1000.0).round() / 1000.0);
    if let Some(count) = stars {
        message = message.arg("stars", count);
    }
    if let Some((matched, total)) = quads {
        message = message.arg("matched", matched).arg("total", total);
    }
    message
}

/// `on_progress` donne la part téléchargée du catalogue, puis `null` pendant la résolution.
#[tauri::command(rename = "solve_sky")]
pub async fn solve_sky_ipc(
    on_progress: Channel<Option<f32>>,
    state: State<'_, AppState>,
    height: Option<f64>,
    managed: bool,
    approved: Option<String>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<ProjectView, tauri::ipc::InvokeError> {
    native_messages.reply(solve_sky(on_progress, state, height, managed, approved).await)
}

async fn solve_sky(
    on_progress: Channel<Option<f32>>,
    state: State<'_, AppState>,
    height: Option<f64>,
    managed: bool,
    approved: Option<String>,
) -> Result<ProjectView, UiMessage> {
    let (source, header, plan) = with_project(&state, |p| {
        Ok((p.current.clone(), p.header.clone(), plan(p, &state, height, managed)?))
    })?;
    if let Some(cat) = plan.download
        && approved.as_deref() != Some(cat.id)
    {
        return Err(UiMessage::new(
            "error.astrometry.confirmCatalogue",
            "Téléchargement du catalogue à confirmer.",
        ));
    }
    let unmeasured = on_progress.clone();
    let job = Arc::new(Job::with_progress(move |progress| {
        let _ = on_progress.send(Some(progress));
    }));
    {
        let mut running = state.running.acquire();
        if running.is_some() {
            return Err(UiMessage::new("error.operation.busy", "Un calcul est déjà en cours."));
        }
        *running = Some(job.clone());
    }
    let input = source.clone();
    let runner = state.external_runner.clone();
    let work = job.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        if let Some(cat) = plan.download {
            let (root, _) = plan
                .database
                .as_ref()
                .ok_or(UiMessage::new("error.astrometry.catalogueMissing", "Catalogue absent"))?;
            cat.download(root, &work)?;
            let _ = unmeasured.send(None);
        }
        if work.is_cancelled() {
            return Err(UiMessage::cancelled());
        }
        solve(
            input.image(),
            &header,
            plan.field,
            (plan.solver, plan.database),
            &runner,
            &work,
        )
        .map_err(|e| {
            if matches!(e, ProcessError::Cancelled) {
                UiMessage::cancelled()
            } else {
                UiMessage::from(e)
            }
        })
    })
    .await;
    let committed = (|| {
        if job.is_cancelled() {
            return Err(UiMessage::cancelled());
        }
        let wcs = result.map_err(|e| e.to_string())??;
        let mut guard = state.project.write_safe();
        let p = guard
            .as_mut()
            .ok_or(UiMessage::new("error.project.none", "Aucune image ouverte."))?;
        if !Arc::ptr_eq(&p.current, &source) {
            return Err(UiMessage::new(
                "error.astrometry.sourceChanged",
                "L’image a changé pendant la résolution.",
            ));
        }
        if job.is_cancelled() {
            return Err(UiMessage::cancelled());
        }
        p.set_wcs(wcs);
        Ok(state.record(p))
    })();
    *state.running.acquire() = None;
    committed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(target_os = "macos")]
    #[ignore = "nécessite ASTAP et le FITS public NGC 7023"]
    fn real_opening_schedules_solution_and_proposes_the_object() {
        use tauri::Manager;
        use tauri::test::{mock_builder, mock_context, noop_assets};
        let app = mock_builder()
            .manage(AppState::default())
            .build(mock_context(noop_assets()))
            .unwrap();
        let state = app.state::<AppState>();
        let path = PathBuf::from(std::env::var_os("HP_ASTAP_NGC7023").expect("HP_ASTAP_NGC7023"));
        let mut file = hp_io::read_fits(&path).unwrap();
        // La brute de test part sans nom d'objet ni WCS, avec le pointage nominal du télescope.
        file.header = [
            ("RA", "315.40375"),
            ("DEC", "68.16333"),
            ("FOCALLEN", "1000"),
            ("XPIXSZ", "4.85"),
        ]
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value.to_owned()))
        .collect();
        file.properties.clear();
        let pixels = file.image.clone();
        let opened =
            tauri::async_runtime::block_on(crate::open_with("iris.fits".into(), &state, true, None, move || {
                Ok(file)
            }))
            .unwrap();
        assert!(opened.solve_on_open);
        assert!(opened.project.sky.is_none());
        let resolved =
            tauri::async_runtime::block_on(solve_sky(Channel::new(|_| Ok(())), state.clone(), None, false, None))
                .unwrap();
        let analysis = resolved.analysis.as_ref().unwrap();
        assert!(analysis.object_from_sky);
        eprintln!("Objet proposé : {}", resolved.proposed.as_ref().unwrap().object);
        assert_eq!(resolved.proposed.unwrap().object, "NGC 7023");
        assert!(resolved.identity.is_none());
        let guard = state.project.read().unwrap();
        let project = guard.as_ref().unwrap();
        assert_eq!(project.current.image(), &pixels);
        let solved = hp_io::ImageFile {
            image: pixels,
            scale: hp_io::ScaleReport::identity(hp_io::ScaleSource::Linear),
            header: project.header.clone(),
            properties: Vec::new(),
        };
        drop(guard);
        let reopened = tauri::async_runtime::block_on(crate::open_with(
            "iris-fichier-resolu.fits".into(),
            &state,
            true,
            None,
            move || Ok(solved),
        ))
        .unwrap();
        assert!(!reopened.solve_on_open);
        assert!(reopened.project.sky.is_some());
        assert_eq!(reopened.project.proposed.unwrap().object, "NGC 7023");
    }

    #[test]
    fn padded_astap_cli_coordinates() {
        let header = "CTYPE1  = 'RA---TAN'\nCTYPE2  = 'DEC--TAN'\nRADESYS = 'ICRS    ' / system\nCUNIT1  = 'deg     '\nCRPIX1 = 1\nCRPIX2 = 1\nCRVAL1 = 120\nCRVAL2 = 45\nCD1_1 = -0.001\nCD2_2 = 0.001";
        assert_eq!(read_solution(header).unwrap().sky, [120., 45.]);
        assert!(read_solution(&header.replace("ICRS", "FK4")).is_none());
    }

    #[test]
    fn technical_diagnostic_keeps_only_solution_metrics() {
        let wcs = Wcs {
            reference: [0.0, 0.0],
            sky: [0.0, 0.0],
            cd: [[0.0005, 0.0], [0.0, 0.0005]],
        };
        let log = b"/private/work.fits\n518 stars, 400 quads selected\n21 of 23 quads selected matching within 0.007.";
        assert_eq!(
            solution_diagnostic(wcs, Duration::from_millis(310), log).to_string(),
            "champ résolu en 0,31 s · 1,800″/px · 518 étoiles détectées · 21/23 motifs concordants"
        );
        assert_eq!(
            solution_diagnostic(wcs, Duration::from_secs(1), b"Solution found").to_string(),
            "champ résolu en 1,00 s · 1,800″/px"
        );
    }

    #[test]
    #[ignore = "télécharge D05 et résout NGC 7000 avec le binaire empaqueté"]
    fn managed_astap_blind_and_offline() {
        let path = PathBuf::from(std::env::var_os("HP_REAL_ASTAP").unwrap());
        let file = hp_io::read_fits(&path).unwrap();
        let solver = PathBuf::from(std::env::var_os("HP_SIDECAR").unwrap());
        let root = tempfile::tempdir().unwrap();
        let field = Some(3.986);
        let cat = sky_catalog::choose(field, root.path());
        assert_eq!(cat.id, "d05");
        assert!(!cat.ready(root.path()));
        cat.download(root.path(), &Job::new()).unwrap();
        assert!(cat.ready(root.path()));
        assert_eq!(std::fs::read_dir(cat.path(root.path())).unwrap().count(), 1477);
        let wcs = solve(
            &file.image,
            &[],
            field,
            (solver, Some((root.path().into(), cat))),
            &Runner::default(),
            &Job::new(),
        )
        .unwrap();
        let [ra, dec] = wcs.pixel_to_sky(file.image.width() as f64 / 2., file.image.height() as f64 / 2.);
        assert!((ra - 313.79).abs() < 0.1 && (dec - 43.87).abs() < 0.1, "{ra} {dec}");
        assert!((wcs.scale() - 3.74).abs() < 0.2);
    }

    #[test]
    #[ignore = "nécessite ASTAP, le catalogue local et une image FITS réelle"]
    fn real_astap_uses_temporary_fits() {
        let path = PathBuf::from(std::env::var_os("HP_REAL_ASTAP").expect("HP_REAL_ASTAP"));
        let file = hp_io::read_fits(&path).unwrap();
        let info = hp_analyze::HeaderInfo::read(&file.header, &file.properties);
        let height = info
            .scale_arcsec()
            .map(|scale| scale * file.image.height() as f64 / 3600.0);
        let wcs = solve(
            &file.image,
            &file.header,
            height,
            (locate().unwrap(), None),
            &Runner::default(),
            &Job::new(),
        )
        .unwrap();
        let [ra, dec] = wcs.pixel_to_sky(file.image.width() as f64 / 2.0, file.image.height() as f64 / 2.0);
        assert!((ra - 313.79).abs() < 0.1 && (dec - 43.87).abs() < 0.1, "{ra} {dec}");
        assert!((wcs.scale() - 3.74).abs() < 0.2);
    }

    #[test]
    #[ignore = "nécessite ASTAP et les FITS de validation IC 5070 et NGC 7023"]
    fn real_astap_resolves_fields_with_and_without_pointing() {
        let fields = [
            ("IC 5070", "HP_ASTAP_IC5070", [312.753, 44.4015], 1.194),
            ("NGC 7023", "HP_ASTAP_NGC7023", [315.40375, 68.16333], 1.0),
        ];
        let solver = locate().unwrap();
        let runner = Runner::default();
        for (name, env, target, expected_scale) in fields {
            let path = PathBuf::from(std::env::var_os(env).unwrap_or_else(|| panic!("{env} absent")));
            let file = hp_io::read_fits(&path).unwrap();
            let img = &file.image;
            let pointing = [
                ("RA".into(), target[0].to_string()),
                ("DEC".into(), target[1].to_string()),
            ];
            let field = Some(expected_scale * img.height() as f64 / 3600.0);
            let mut outcomes = Vec::new();
            for header in [&pointing[..], &[]] {
                let start = Instant::now();
                let mode = if header.is_empty() {
                    "sans position"
                } else {
                    "avec position"
                };
                let wcs = solve(img, header, field, (solver.clone(), None), &runner, &Job::new())
                    .unwrap_or_else(|error| panic!("{name} · {mode} · {error}"));
                let diagnostic = runner.diagnostic().unwrap();
                assert!(diagnostic.starts_with("ASTAP · champ résolu"));
                let scale = wcs.scale();
                let [x, y] = wcs.sky_to_pixel(target[0], target[1]).unwrap();
                let (width, height) = (img.width() as f64, img.height() as f64);
                assert!(
                    (0.2 * width..0.8 * width).contains(&x),
                    "{name} · abscisse du champ {x}"
                );
                assert!(
                    (0.2 * height..0.8 * height).contains(&y),
                    "{name} · ordonnée du champ {y}"
                );
                assert!((scale / expected_scale - 1.0).abs() < 0.12, "{name} · échelle {scale}");
                eprintln!(
                    "{name} · {mode} · {diagnostic} · {:.2} s au total",
                    start.elapsed().as_secs_f64(),
                );
                outcomes.push(wcs);
            }
            for (px, py) in [(0.25, 0.25), (0.5, 0.5), (0.75, 0.75)] {
                let (x, y) = (px * img.width() as f64, py * img.height() as f64);
                let [ra, dec] = outcomes[0].pixel_to_sky(x, y);
                let [bx, by] = outcomes[1].sky_to_pixel(ra, dec).unwrap();
                let difference = (bx - x).hypot(by - y);
                assert!(
                    difference < 2.0,
                    "{name} · projections distantes de {difference:.2} pixels"
                );
            }
        }
    }
}
