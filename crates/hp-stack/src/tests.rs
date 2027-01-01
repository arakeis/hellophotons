use super::*;
use std::io::Write;
fn no_progress(_: ProgressEvent<'_>) -> Result<()> {
    Ok(())
}
fn synthetic(folder: &Path, i: usize, dx: isize, flip: bool) -> Frame {
    let mut img = Image::black(192, 148, 1).unwrap();
    let stars = [
        (25, 26),
        (45, 60),
        (76, 78),
        (105, 103),
        (158, 92),
        (90, 33),
        (140, 40),
        (60, 110),
        (164, 65),
        (120, 80),
        (89, 121),
        (28, 91),
    ];
    for y in 0..148 {
        for x in 0..192 {
            let (a, b) = if flip { (191 - x, 147 - y) } else { (x, y) };
            let mut v = 0.1 + (i as f32) * 0.00001;
            for (j, &(u, w)) in stars.iter().enumerate() {
                let d = (a as isize - u - dx).pow(2) + (b as isize - w).pow(2);
                v += (0.6 - j as f32 * 0.026) * (-(d as f32) / 4.).exp()
            }
            img.data_mut()[y * 192 + x] = v;
        }
    }
    let path = folder.join(format!("Light_{i}.fits"));
    save_fits(
        &path,
        &img,
        &[
            ("OBJECT", quoted("NGC 7023")),
            ("FILTER", quoted("L")),
            ("IMAGETYP", quoted("Light Frame")),
            ("EXPTIME", "180".into()),
            ("DATE-OBS", quoted("2026-09-13T03:11:20.0")),
        ],
    )
    .unwrap();
    inspect(&path, false).unwrap()
}
fn recipe(folder: &Path) -> Plan {
    let frames = vec![
        synthetic(folder, 0, 0, false),
        synthetic(folder, 1, 7, false),
        synthetic(folder, 2, -4, true),
    ];
    Plan {
        folder: folder.into(),
        settings: Settings::default(),
        confirmed_filter: false,
        economic: true,
        reference: Some(frames[0].hash.clone()),
        groups: vec![Group {
            lights: frames,
            calibration: Calibrations::default(),
        }],
    }
}
#[test]
fn bayer_uses_physical_sensor_rows_without_moving_pixels() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("mosaic.fits");
    for h in [20, 21] {
        for (order, dx, dy) in [
            ("BOTTOM-UP", 0, 0),
            ("bottom-up", 1, 0),
            ("BOTTOM-UP", 1, 1),
            ("BOTTOM-UP", 0, 1),
            ("TOP-DOWN", 0, 0),
            ("", 1, 1),
        ] {
            let mut raw = Image::black(24, h, 1).unwrap();
            for y in 0..h {
                let row = if order.eq_ignore_ascii_case("BOTTOM-UP") {
                    h - 1 - y
                } else {
                    y
                };
                for x in 0..24 {
                    raw.data_mut()[24 * y + x] = [[0.75, 0.5], [0.5, 0.125]][(row + dy) % 2][(x + dx) % 2];
                }
            }
            let mut bytes = vec![];
            hp_io::write_fits(
                &mut bytes,
                &raw,
                &[
                    ("BAYERPAT", "'RGGB'"),
                    ("ROWORDER", &quoted(order)),
                    ("XBAYROFF", &dx.to_string()),
                    ("YBAYROFF", &dy.to_string()),
                ],
            )
            .unwrap();
            fs::write(&path, bytes).unwrap();
            let f = inspect(&path, false).unwrap();
            let stored = f.load().unwrap();
            assert_eq!(stored, raw);
            let rgb = develop(stored, &f.bayer).unwrap();
            for (plane, level) in rgb.data().chunks_exact(24 * h).zip([0.75, 0.5, 0.125]) {
                assert!(
                    (plane[10 * 24 + 10] - level).abs() < 1e-6,
                    "{h} {order} {dx} {dy} {}",
                    f.bayer
                );
            }
        }
    }
}

#[test]
#[ignore = "HP_BAYER_V6 : répertoire des neuf mires FITS de Han Kleijn"]
fn public_bayer_v6_colour_patches() {
    let mut count = 0;
    for entry in fs::read_dir(std::env::var_os("HP_BAYER_V6").unwrap()).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|x| x != "fits") {
            continue;
        }
        let f = inspect(&path, false).unwrap();
        let rgb = develop(f.load().unwrap(), &f.bayer).unwrap();
        let bottom = f.name().contains("bottom-up");
        // Pastilles RVB puis B, V, R (ordre inversé), à distance des lettres blanches.
        for (x, row, expected) in [
            (23, 70, 0),
            (67, 70, 1),
            (106, 70, 2),
            (20, 104, 2),
            (60, 106, 1),
            (101, 110, 0),
        ] {
            let y = if bottom { 197 - row } else { row };
            assert_eq!((rgb.width(), rgb.height(), rgb.channels()), (216, 198, 3));
            let samples = [0, 1, 2].map(|i| rgb.plane(i)[rgb.width() * y + x]);
            for (i, &sample) in samples.iter().enumerate() {
                assert_eq!(sample > 100., i == expected, "{} {samples:?}", f.name());
            }
        }
        count += 1;
    }
    assert_eq!(count, 9);
}

#[test]
fn free_space_matches_the_temporary_volume_with_both_path_forms() {
    let dir = tempfile::tempdir().unwrap();
    let canonical = dir.path().canonicalize().unwrap();
    assert!(free_space(&canonical).is_some());
    assert!(free_space(dir.path()).is_some());
    assert!(free_space(&dir.path().join("missing")).is_none());
}

#[test]
fn first_exposure_date_is_independent_of_alignment_reference() {
    let dir = tempfile::tempdir().unwrap();
    let mut plan = recipe(dir.path());
    plan.groups[0].lights[0].date = "2026-09-14T01:00:00".into();
    plan.groups[0].lights[1].date = String::new();
    let r = plan.run(&no_progress).unwrap();
    let file = hp_io::read_image(&r.fits).unwrap();
    let date = file.header.iter().find(|(k, _)| k == "DATE-OBS").unwrap();
    assert!(date.1.contains("2026-09-13T03:11:20"));
}

#[test]
fn report_rejects_hostile_frame_hashes_even_when_both_copies_agree() {
    let dir = tempfile::tempdir().unwrap();
    let report = recipe(dir.path()).run(&no_progress).unwrap();
    load_report(&report.path).unwrap();
    let mut doc = serde_json::to_value(&report).unwrap();
    let hostile = serde_json::json!("\" autofocus onfocus=window.__hpSecurityInjection=1 x=\"");
    doc["plan"]["groups"][0]["lights"][0]["hash"] = hostile.clone();
    doc["preparation"]["frames"][0]["hash"] = hostile;
    let path = dir.path().join("hostile.json");
    fs::write(&path, serde_json::to_vec(&doc).unwrap()).unwrap();
    assert!(load_report(&path).is_err());
    // L'archive d'origine reste lisible et inchangée.
    assert_eq!(load_report(&report.path).unwrap().hash, report.hash);
}

#[test]
fn registration_union_reopen_and_resume() {
    let dir = tempfile::tempdir().unwrap();
    let plan = recipe(dir.path());
    let prep = plan.prepare(&no_progress).unwrap();
    assert_eq!(prep.frames.len(), 3);
    assert!((203..=205).contains(&prep.bounds.width), "{:?}", prep.bounds);
    assert!(prep.frames[2].registration.transform.a < -0.999);
    assert_eq!(plan.groups[0].lights[0].night, "2026-09-12");
    assert!(
        plan.run(&|event| if matches!(event.stage_code, Stage::Project) && event.n == 1 {
            Err("annulé".into())
        } else {
            Ok(())
        })
        .is_err()
    );
    let cache = dir.path().join(".hp-stack").join(&prep.key).join("0.raw");
    assert!(cache.exists());
    fs::write(&cache, b"incomplet").unwrap();
    let r = plan.run(&no_progress).unwrap();
    assert!(!cache.exists() && r.released > 0);
    let file = hp_io::read_image(&r.fits).unwrap();
    assert!(
        file.header
            .iter()
            .any(|(k, v)| k == "LIVETIME" && v.parse::<f64>() == Ok(540.))
    );
    let edge = file.image.data()[file.image.width() * 70 + 1];
    assert!((edge - 0.1).abs() < 0.01, "bord assombri {edge}");
    assert_eq!(load_report(&r.path).unwrap().hash, r.hash);
    let mut bytes = fs::read(&r.fits).unwrap();
    bytes.truncate(3100);
    assert!(hp_io::read_sensor_fits(&bytes).is_err());
}
#[test]
fn views_follow_the_calculation_without_changing_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut plan = recipe(dir.path());
    // Du grain propre à chaque pose, que l'empilement doit réduire.
    plan.groups[0].lights = (0..5)
        .map(|i| {
            altered(dir.path(), i, i as isize, |im| {
                let mut g = gauss(40 + i as u64);
                im.data_mut().iter_mut().for_each(|v| *v += 0.004 * g());
            })
        })
        .collect();
    plan.reference = None;
    let seen = std::sync::Mutex::new(vec![]);
    let show = |v: View| seen.lock().unwrap().push(v);
    let watched = plan.run_with(&no_progress, Some(&show)).unwrap();
    let plain = plan.run(&no_progress).unwrap();
    assert_eq!(
        hp_io::read_image(&watched.fits).unwrap().image,
        hp_io::read_image(&plain.fits).unwrap().image
    );
    let views = seen.into_inner().unwrap();
    let looks: Vec<_> = views.iter().map(|v| v.look).collect();
    assert_eq!(looks.first(), Some(&Look::Pose));
    assert_eq!(looks.last(), Some(&Look::Result));
    assert!(!views[0].stars.is_empty() && views[0].stars.iter().flatten().all(|v| (0.0..1.).contains(v)));
    let last = views.iter().rev().find(|v| v.look == Look::Stack).unwrap();
    assert_eq!(last.poses, 5);
    // Cinq poses au bruit indépendant : √5, sans que les étoiles ne comptent.
    assert!((1.8..2.8).contains(&last.grain.unwrap()), "{:?}", last.grain);
    assert!(
        views
            .iter()
            .all(|v| v.image.starts_with("data:image/jpeg;base64,") && v.size == [192, 148])
    );
    // Une reprise montre les mêmes poses sans les aligner à nouveau.
    plan.economic = false;
    plan.run(&no_progress).unwrap();
    let count = std::sync::atomic::AtomicUsize::new(0);
    let again = |v: View| {
        count.fetch_max(v.poses, std::sync::atomic::Ordering::Relaxed);
    };
    plan.run_with(&no_progress, Some(&again)).unwrap();
    assert_eq!(count.into_inner(), 5);
}
#[test]
fn tiles_are_small_and_refuse_a_changed_file() {
    let dir = tempfile::tempdir().unwrap();
    let f = synthetic(dir.path(), 0, 0, false);
    assert!(tile(&f).unwrap().len() < 40_000);
    // Un flat reste clair, un ciel reste sombre.
    let level = |f: &Frame| {
        let im = live::small(f).unwrap();
        im.data().iter().sum::<f32>() / im.data().len() as f32
    };
    let flat = Frame {
        kind: Kind::Flat,
        ..f.clone()
    };
    assert!(level(&flat) > 1.5 * level(&f), "{} {}", level(&flat), level(&f));
    fs::write(&f.path, b"autre").unwrap();
    assert!(tile(&f).is_err());
}
#[test]
fn physical_header_requires_unchanged_files_and_preserves_pixels() {
    let d = tempfile::tempdir().unwrap();
    let mut f = synthetic(d.path(), 0, 0, false);
    let data = f.load().unwrap();
    f.filter = "L-Extreme".into();
    let list = headers::preview(&[f.clone()]).unwrap();
    assert_eq!(list[0].cards.len(), 1);
    let res = headers::apply(&list);
    assert!(res.failure.is_none(), "{:?}", res.failure);
    assert_eq!(res.updated[0].filter, f.filter);
    assert_eq!(res.updated[0].load().unwrap(), data);
    assert!(headers::apply(&list).failure.is_some());
}
#[test]
fn dark_flat_bias_and_master_reuse() {
    let d = tempfile::tempdir().unwrap();
    let out = d.path();
    let make = |kind: &str, i: usize, v: f32| {
        let p = out.join(format!("{kind}{i}.fits"));
        let mut img = Image::black(192, 148, 1).unwrap();
        img.data_mut().fill(v);
        if kind == "Flat" {
            img.data_mut()[0] = (v - 0.01) / 2. + 0.01;
        }
        save_fits(
            &p,
            &img,
            &[
                ("IMAGETYP", quoted(kind)),
                ("EXPTIME", if kind == "Dark" { "180" } else { "2" }.into()),
                ("FILTER", quoted("L")),
            ],
        )
        .unwrap();
        inspect(&p, false).unwrap()
    };
    let light = synthetic(out, 0, 0, false);
    let mut cal = Calibrations {
        dark: vec![make("Dark", 0, 0.02), make("Dark", 1, 0.04)],
        flat: vec![make("Flat", 0, 0.41)],
        dark_flat: vec![make("Dark Flat", 0, 0.01)],
        bias: vec![],
        confirm_setup: true,
        dark_gain_override: None,
        filter_spectra: Default::default(),
    };
    let root = out.join("masters");
    let mut pool = Default::default();
    let corr = cal.build(&light, &root, &mut pool, &no_progress).unwrap();
    let mut im = light.load().unwrap();
    corr.apply(&mut im).unwrap();
    assert!((im.data()[0] - 0.14).abs() < 1e-5);
    assert!((im.data()[1] - 0.07).abs() < 1e-5);
    assert_eq!(pool.len(), 3);
    cal.build(&light, &root, &mut Default::default(), &no_progress).unwrap();
    for m in pool.values() {
        assert!(m.0.frame.master)
    }
    let mut telescope = light.clone();
    telescope.focal = Some(800.);
    cal.flat[0].focal = Some(120.);
    assert!(cal.validate(&telescope).is_err());
    cal.flat[0].focal = Some(808.);
    assert!(cal.validate(&telescope).is_ok());
    cal.flat[0].focal = None;
    assert!(cal.validate(&telescope).is_ok());
    let preview = calibration_preview(&light, &cal, out, &no_progress).unwrap();
    assert_ne!(preview.field.before, preview.field.after);
    cal.dark[0].exposure = 120.;
    assert!(cal.validate(&light).is_err());
    cal.dark.clear();
    cal.dark_flat.clear();
    cal.bias = vec![make("Bias", 0, 0.01)];
    let mut im = light.load().unwrap();
    cal.build(&light, &root, &mut Default::default(), &no_progress)
        .unwrap()
        .apply(&mut im)
        .unwrap();
    assert!((im.data()[0] - 0.18).abs() < 1e-5);
}
#[test]
fn scan_truncation_duplicate_and_project_filter() {
    let d = tempfile::tempdir().unwrap();
    let p = recipe(d.path());
    let f = &p.groups[0].lights[0];
    fs::copy(&f.path, d.path().join("copy.fit")).unwrap();
    fs::File::create(d.path().join("broken.fit"))
        .unwrap()
        .write_all(b"SIMPLE")
        .unwrap();
    let seen = std::sync::Mutex::new(vec![]);
    let track = |event: ProgressEvent<'_>| -> Result<()> {
        let serialized = serde_json::to_value(&event)?;
        seen.lock()
            .unwrap()
            .push((event.n, event.total, event.legacy, serialized));
        Ok(())
    };
    let inv = scan(&[d.path().to_owned()], &[], &track).unwrap();
    assert_eq!(inv.frames.len(), 3);
    let end = seen.lock().unwrap().pop().unwrap();
    assert_eq!((end.0, end.1), (5, 5));
    let counts = |k| inv.frames.iter().filter(|f| f.kind == k).count();
    assert_eq!(end.3["stageCode"], "inventory");
    assert_eq!(end.3["messageKind"], "inventory");
    assert_eq!(
        end.3["counts"],
        serde_json::json!([counts(Kind::Light), counts(Kind::Dark), 0, 0, 0, 0, 0])
    );
    assert_eq!(
        end.2,
        format!(
            "Analyse terminée\t{},{},0,0,0,0,0",
            counts(Kind::Light),
            counts(Kind::Dark)
        )
    );
    assert_eq!(inv.issues.len(), 2);
    let mut bad = p.clone();
    bad.groups[0].lights[1].filter = "Ha".into();
    assert!(bad.prepare(&no_progress).is_err());
    bad = p;
    bad.groups[0].lights[1].night = "2026-09-11".into();
    assert!(bad.prepare(&no_progress).is_err());
}
#[test]
fn packed_filter_spectra_must_match_across_groups() {
    use hp_analyze::filter::{FilterChoice, Resolver};
    let dir = tempfile::tempdir().unwrap();
    let mut p = recipe(dir.path());
    let res = Resolver::builtins().resolve(Some("ZWO UV IR Cut"));
    let mut choice = FilterChoice::from_metadata("Roue 3", &res, &[]);
    let definition = choice.snapshot.as_mut().unwrap().definition.as_mut().unwrap();
    definition.record.origin = hp_analyze::filter::Origin::User;
    definition.properties.clear();
    let key = format!("{}:{}", definition.record.id, definition.record.revision);
    assert!(choice.valid_snapshot());
    for light in &mut p.groups[0].lights {
        light.filter_choice = Some(choice.clone());
    }
    let source = serde_json::json!({"quality":"measured", "source":"test", "conditions":"f/4"});
    let spectrum = |peak: f64| {
        serde_json::from_value(serde_json::json!({
            "bands": [], "provenance":source,
            "curve":{"file":"a.csv","unit":"fraction","points":[[400,0],[500,peak]],"provenance":source}
        }))
        .unwrap()
    };
    p.groups[0]
        .calibration
        .filter_spectra
        .insert(key.clone(), spectrum(0.9));
    let lights = p.groups[0].lights.split_off(1);
    p.groups.push(Group {
        lights,
        calibration: p.groups[0].calibration.clone(),
    });
    assert!(p.validate().is_ok());
    for peak in [0.2, 1.2] {
        p.groups[1]
            .calibration
            .filter_spectra
            .insert(key.clone(), spectrum(peak));
        assert!(p.validate().is_err());
        p.groups.reverse();
        assert!(p.validate().is_err());
        p.groups.reverse();
    }
    p.groups[1].calibration.filter_spectra.clear();
    assert!(p.validate().is_err());
    p.groups[0].calibration.filter_spectra.clear();
    assert!(p.validate().is_ok());

    // Un master doit rester autonome hors du plan compact. Même lot de flats,
    // mais deux fiches divergentes : vérifier aussi la séparation du cache.
    let path = dir.path().join("Flat.fits");
    let mut image = Image::black(192, 148, 1).unwrap();
    image.data_mut().fill(0.4);
    save_fits(
        &path,
        &image,
        &[
            ("IMAGETYP", quoted("Flat")),
            ("EXPTIME", "2".into()),
            ("FILTER", quoted("L")),
        ],
    )
    .unwrap();
    let mut flat = inspect(&path, false).unwrap();
    flat.filter_choice = Some(choice);
    let mut cal = Calibrations {
        flat: vec![flat],
        confirm_setup: true,
        ..Default::default()
    };
    let mut pool = Default::default();
    for (i, peak) in [0.9, 0.2, 0.9].into_iter().enumerate() {
        cal.filter_spectra.insert(key.clone(), spectrum(peak));
        cal.build(
            &p.groups[0].lights[0],
            &dir.path().join("masters"),
            &mut pool,
            &no_progress,
        )
        .unwrap();
        assert_eq!(pool.len(), (i + 1).min(2));
        assert!(pool.values().any(|(master, _)| {
            let c = master.frame.filter_choice.as_ref().unwrap();
            let r = &c.snapshot.as_ref().unwrap().definition.as_ref().unwrap().record;
            r.spectrum.as_deref() == Some(&spectrum(peak))
        }));
    }
}

#[test]
fn filter_identity_restricts_lights_flats_and_survives_reports() {
    use hp_analyze::filter::{FilterChoice, Resolver};
    let dir = tempfile::tempdir().unwrap();
    let mut p = recipe(dir.path());
    let selected = |model: &str| {
        let res = Resolver::builtins().resolve(Some(model));
        FilterChoice::from_metadata("SV220", &res, &[])
    };
    let a = selected("SVBONY SV220 3nm Ha OIII");
    let b = selected("SVBONY SV220 7nm Ha OIII");
    assert_ne!(a.record, b.record);
    assert_eq!(a.kind, b.kind);
    for f in &mut p.groups[0].lights {
        f.filter = "SV220".into();
        f.filter_choice = Some(selected("SV220"));
    }
    assert!(p.prepare(&no_progress).is_err());
    for f in &mut p.groups[0].lights {
        f.filter_choice = Some(a.clone());
    }
    p.groups[0].lights[1].filter_choice = Some(b.clone());
    p.confirmed_filter = true;
    assert!(p.prepare(&no_progress).is_err());
    p.groups[0].lights[1].filter_choice = Some(a.clone());
    let light = &p.groups[0].lights[0];
    let mut flat = light.clone();
    flat.kind = Kind::Flat;
    flat.metrics = None;
    let mut cal = Calibrations {
        flat: vec![flat],
        confirm_setup: true,
        ..Default::default()
    };
    assert!(cal.validate(light).is_ok());
    cal.flat[0].filter_choice = Some(b);
    assert!(cal.validate(light).is_err());
    cal.flat[0].filter_choice = None;
    assert!(cal.validate(light).is_err());
    cal.flat[0].filter_choice = Some(a.clone());
    cal.flat[0].gain = Some(20.);
    let mut changed = light.clone();
    changed.gain = Some(21.);
    assert!(cal.validate(&changed).is_err());
    let report = p.run(&no_progress).unwrap();
    let loaded = load_report(&report.path).unwrap();
    assert!(loaded.plan.frames().all(|f| f.filter_choice.as_ref() == Some(&a)));
}

#[test]
fn recent_cards_describe_reports_and_waiting_projects() {
    let dir = tempfile::tempdir().unwrap();
    let p = recipe(dir.path());
    let report = p.run(&no_progress).unwrap();
    let c = card(&report.path).unwrap();
    assert_eq!((c.poses, c.stacked), (report.preparation.frames.len(), true));
    assert!((c.seconds - report.preparation.seconds).abs() < 1e-6);
    assert_eq!(c.results, std::slice::from_ref(&report.hash));
    assert!(c.image.starts_with("data:image/jpeg"));

    let f = &report.plan.groups[0].lights[0];
    let target = serde_json::to_string(&(
        &f.object, &f.filter, &f.camera, f.width, f.height, f.channels, f.bin, &f.bayer, f.bits,
    ))
    .unwrap();
    let mut other = f.clone();
    other.filter = "autre".into();
    let mut out = f.clone();
    out.hash = "ecartee".into();
    let project = |reports: Vec<&Report>| {
        let doc = serde_json::json!({"format":"HelloPhotons.Stack/1","project":{
            "frames":[f, &other, &out],"excluded":["ecartee"],"target":target,"reports":reports,"activeReport":0}});
        let path = dir.path().join("p.hpstack");
        fs::write(&path, doc.to_string()).unwrap();
        card(&path).unwrap()
    };
    let c = project(vec![]);
    assert_eq!(
        (c.poses, c.nights, c.stacked, c.filter),
        (1, 1, false, f.filter.clone())
    );
    assert_eq!(project(vec![&report]).results, std::slice::from_ref(&report.hash));
    // Des images à identifier seulement : aucune pose, mais un projet valide.
    let path = dir.path().join("darks.hpstack");
    fs::write(&path, r#"{"project":{"frames":[{"kind":"unknown"}],"target":""}}"#).unwrap();
    assert_eq!(card(&path).unwrap().poses, 0);
    assert!(
        load_report(&path)
            .unwrap_err()
            .to_string()
            .contains("n’est pas un bilan")
    );
    let lost = load_report(&dir.path().join("absent.json")).unwrap_err().to_string();
    assert!(lost.contains("absent.json") && lost.contains("disque"));
    #[cfg(unix)]
    {
        let link = dir.path().join("lien");
        std::os::unix::fs::symlink(dir.path(), &link).unwrap();
        let inv = scan(&[link.clone(), dir.path().to_owned()], &[], &no_progress).unwrap();
        assert!(!inv.frames.is_empty() && inv.frames.iter().all(|f| f.path.starts_with(&link)));
    }
    let inv = scan(&[dir.path().join("debranche")], &[], &no_progress).unwrap();
    assert!(inv.issues[0].reason.starts_with("Introuvable"));
    fs::write(dir.path().join("vide.hpstack"), "{}").unwrap();
    assert!(card(&dir.path().join("vide.hpstack")).is_err());
    assert!(card(&dir.path().join("absent.hpstack")).is_err());
}
#[test]
fn bayer_and_drizzle() {
    let im = Image::from_planes(4, 4, 1, [1., 2., 1., 2., 2., 3., 2., 3.].repeat(2)).unwrap();
    let rgb = integrate::develop(im, "RGGB").unwrap();
    for c in 0..3 {
        assert!(rgb.plane(c).iter().all(|v| *v == c as f32 + 1.))
    }
    let tmp = tempfile::tempdir().unwrap();
    let mut p = recipe(tmp.path());
    p.settings.drizzle = true;
    p.settings.normalize = Normalize::Local;
    let result = p.run(&no_progress).unwrap();
    assert_eq!(result.preparation.bounds.scale, 2);
}

#[test]
fn changing_rejection_reuses_checked_projections_and_manual_cleanup_preserves_outputs() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = recipe(dir.path());
    p.economic = false;
    let first = p.run(&no_progress).unwrap();
    let root = dir.path().join(".hp-stack");
    let cache = root.join(&first.preparation.key);
    let path = cache.join("0.raw");
    let stamp = path.metadata().unwrap().modified().unwrap();
    p.settings.low = 4.;
    p.settings.priority = Priority::Sharp;
    let second = p.run(&no_progress).unwrap();
    assert_eq!(first.preparation.key, second.preparation.key);
    assert_eq!(stamp, path.metadata().unwrap().modified().unwrap());
    let info = stack_cache(dir.path(), None).unwrap();
    assert!(info.bytes > path.metadata().unwrap().len());
    fs::write(cache.join("keep.raw"), b"keep").unwrap();
    fs::write(cache.join("unknown.fits"), b"keep").unwrap();
    let lock = fs::File::options().write(true).open(cache.join("calcul.lock")).unwrap();
    lock.try_lock().unwrap();
    assert!(stack_cache(dir.path(), Some(&info.token)).is_err());
    assert!(path.exists());
    drop(lock);
    let released = stack_cache(dir.path(), Some(&info.token)).unwrap();
    assert_eq!(info.bytes, released.released);
    assert!(!path.exists());
    assert_eq!(stack_cache(dir.path(), None).unwrap().bytes, 0);
    assert_eq!(fs::read(cache.join("keep.raw")).unwrap(), b"keep");
    assert_eq!(fs::read(cache.join("unknown.fits")).unwrap(), b"keep");
    assert_eq!(load_report(&first.path).unwrap().hash, file_hash(&first.fits).unwrap());
    assert_eq!(
        file_hash(&p.groups[0].lights[0].path).unwrap(),
        p.groups[0].lights[0].hash
    );
}

#[test]
fn old_economic_cache_expires_except_the_current_resume_and_explicit_keep() {
    use std::time::{Duration, SystemTime};
    let temp = tempfile::tempdir().unwrap();
    let mut p = recipe(temp.path());
    let interrupt = |event: ProgressEvent<'_>| {
        if matches!(event.stage_code, Stage::Project) && event.n == 1 {
            Err("stop".into())
        } else {
            Ok(())
        }
    };
    let key = p.prepare(&no_progress).unwrap().key;
    assert!(
        p.run(&|event| {
            assert!(
                stack_cache(temp.path(), None).is_err(),
                "cache accessible en cours de calcul"
            );
            interrupt(event)
        })
        .is_err()
    );
    let dir = temp.path().join(".hp-stack").join(&key);
    let raw = dir.join("0.raw");
    let age = || {
        for entry in dir.read_dir().unwrap() {
            fs::File::options()
                .write(true)
                .open(entry.unwrap().path())
                .unwrap()
                .set_modified(SystemTime::now() - Duration::from_secs(31 * 86400))
                .unwrap();
        }
    };
    age();
    assert_eq!(p.prepare(&no_progress).unwrap().key, key);
    assert!(raw.exists());
    p.settings.normalize = Normalize::None;
    assert_ne!(p.prepare(&no_progress).unwrap().key, key);
    assert!(!raw.exists());
    p.settings.normalize = Normalize::Global;
    p.economic = false;
    p.run(&no_progress).unwrap();
    age();
    p.settings.normalize = Normalize::None;
    p.economic = true;
    p.prepare(&no_progress).unwrap();
    assert!(raw.exists());
}

#[test]
#[cfg(unix)]
fn cache_never_follows_a_linked_root() {
    let temp = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink(outside.path(), temp.path().join(".hp-stack")).unwrap();
    assert!(stack_cache(temp.path(), None).is_err());
    assert!(outside.path().read_dir().unwrap().next().is_none());
}

#[test]
fn truncated_output_preserves_cache_and_prior_results() {
    let dir = tempfile::tempdir().unwrap();
    let p = recipe(dir.path());
    let first = p.run(&no_progress).unwrap();
    let corrupt = |event: ProgressEvent<'_>| -> Result<()> {
        if matches!(event.stage_code, Stage::Verify) && event.n == 0 {
            for entry in dir.path().read_dir()? {
                let folder = entry?.path();
                if folder.join("bilan.hpstack.json").exists() && folder != first.path.parent().unwrap() {
                    let output = load_report(&folder.join("bilan.hpstack.json"))?;
                    fs::OpenOptions::new().write(true).open(output.fits)?.set_len(3100)?;
                }
            }
        }
        Ok(())
    };
    assert!(p.run(&corrupt).is_err());
    assert_eq!(file_hash(&first.fits).unwrap(), first.hash);
    let cache = dir.path().join(".hp-stack").join(&first.preparation.key).join("0.raw");
    assert!(cache.exists());
    let next = p.run(&no_progress).unwrap();
    assert_ne!(first.path, next.path);
    assert_eq!(first.hash, next.hash);
    assert!(!cache.exists());
}
#[test]
fn multiple_nights_reject_outlier_and_keep_the_same_background() {
    let d = tempfile::tempdir().unwrap();
    let mut p = recipe(d.path());
    p.confirmed_filter = true;
    let mut lights = vec![];
    for i in 3..13 {
        let mut f = synthetic(d.path(), i, 0, false);
        if i == 12 {
            let mut im = f.load().unwrap();
            im.data_mut()[80 * 192 + 40] = 0.95;
            let file = d.path().join("satellite.fits");
            save_fits(
                &file,
                &im,
                &[
                    ("OBJECT", quoted("NGC 7023")),
                    ("FILTER", quoted("L")),
                    ("IMAGETYP", quoted("Light Frame")),
                    ("EXPTIME", "180".into()),
                    ("XPIXSZ", "4.63".into()),
                    ("DATE-OBS", quoted("2026-09-14T03:11:20.0")),
                ],
            )
            .unwrap();
            f = inspect(&file, false).unwrap();
        }
        f.night = "2026-09-13".into();
        lights.push(f);
    }
    p.groups.push(Group {
        lights,
        calibration: Calibrations::default(),
    });
    let r = p.run(&no_progress).unwrap();
    assert!(r.rejected > 0);
    let im = hp_io::read_image(&r.fits).unwrap().image;
    let b = r.preparation.bounds;
    let pixel = (80 - b.y) as usize * b.width + (40 - b.x) as usize;
    assert!((im.data()[pixel] - 0.1).abs() < 0.005);
    assert_eq!(r.preparation.seconds, 2340.);
    p.settings.reject = Reject::None;
    let raw = p.run(&no_progress).unwrap();
    assert_eq!(raw.rejected, 0);
    assert!(hp_io::read_image(&raw.fits).unwrap().image.data()[pixel] > 0.14);
}

#[test]
fn exclusive_publication_on_work_volume() {
    let dir = if let Some(volume) = std::env::var_os("HP_STACK_TEST_VOLUME") {
        tempfile::tempdir_in(volume).unwrap()
    } else {
        tempfile::tempdir().unwrap()
    };
    let probe = tempfile::NamedTempFile::new_in(dir.path()).unwrap();
    fs::write(probe.path(), b"synchronisation avant publication").unwrap();
    sync_file(probe.as_file()).unwrap();
    assert_eq!(fs::read(probe.path()).unwrap(), b"synchronisation avant publication");
    drop(probe);
    let path = dir.path().join("test.hpstack");
    atomic_write(&path, b"version initiale", false).unwrap();
    assert!(atomic_write(&path, b"collision", false).is_err());
    assert_eq!(fs::read(&path).unwrap(), b"version initiale");
    atomic_write(&path, b"enregistrement", true).unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"enregistrement");
    let p = recipe(dir.path());
    let report = p.run(&no_progress).unwrap();
    assert_eq!(report.hash, file_hash(&report.fits).unwrap());
    assert_eq!(load_report(&report.path).unwrap().hash, report.hash);
}

fn write_int(path: &Path, w: usize, h: usize, cards: &[(&str, &str)], px: impl Fn(usize, usize) -> u16) -> Frame {
    let mut head = String::new();
    let base = [
        ("SIMPLE", "T".to_string()),
        ("BITPIX", "16".into()),
        ("NAXIS", "2".into()),
        ("NAXIS1", w.to_string()),
        ("NAXIS2", h.to_string()),
        ("BZERO", "32768".into()),
        ("BSCALE", "1".into()),
    ];
    for (k, v) in base.into_iter().chain(cards.iter().map(|(k, v)| (*k, v.to_string()))) {
        head += &format!("{:<80}", format!("{k:<8}= {v:>20}"));
    }
    head += &format!("{:<80}", "END");
    let mut bytes = head.into_bytes();
    bytes.resize(bytes.len().div_ceil(2880) * 2880, b' ');
    for y in 0..h {
        for x in 0..w {
            bytes.extend(((px(x, y) as i32 - 32768) as i16).to_be_bytes());
        }
    }
    bytes.resize(bytes.len().div_ceil(2880) * 2880, 0);
    fs::write(path, bytes).unwrap();
    inspect(path, false).unwrap()
}
fn float_master(folder: &Path, name: &str, value: f32, cards: &[(&str, String)]) -> Frame {
    let mut im = Image::black(64, 48, 1).unwrap();
    im.data_mut().fill(value);
    let path = folder.join(name);
    // Producteur tiers sans mot-clé d'échelle.
    save_fits(&path, &im, cards).unwrap();
    let mut bytes = fs::read(&path).unwrap();
    bytes[..2880]
        .as_chunks_mut::<80>()
        .0
        .iter_mut()
        .find(|c| c.starts_with(b"HPWHITE "))
        .unwrap()
        .fill(b' ');
    fs::write(&path, bytes).unwrap();
    inspect(&path, false).unwrap()
}
#[test]
fn unit_masters_follow_the_scale_of_integer_frames() {
    let d = tempfile::tempdir().unwrap();
    let exposure = ("EXPTIME", "60".to_string());
    let light = write_int(
        &d.path().join("l.fits"),
        64,
        48,
        &[("IMAGETYP", "'Light   '"), ("FILTER", "'L       '"), ("EXPTIME", "60")],
        |_, _| 1100,
    );
    let flat = write_int(
        &d.path().join("f.fits"),
        64,
        48,
        &[("IMAGETYP", "'Flat    '"), ("FILTER", "'L       '"), ("EXPTIME", "1")],
        |x, _| if x < 32 { 20500 } else { 10500 },
    );
    let apply = |cal: Calibrations| {
        let mut im = light.load().unwrap();
        cal.build(&light, &d.path().join("m"), &mut Default::default(), &no_progress)
            .unwrap()
            .apply(&mut im)
            .unwrap();
        im
    };
    for (name, value) in [("unit.fits", 500. / 65535.), ("adu.fits", 500.)] {
        let dark = float_master(
            d.path(),
            name,
            value,
            &[("IMAGETYP", quoted("Master Dark")), exposure.clone()],
        );
        let im = apply(Calibrations {
            dark: vec![dark],
            ..Default::default()
        });
        assert!((im.data()[0] - 600.).abs() < 0.01, "{name} {}", im.data()[0]);
    }
    // Même un dark presque noir garde ses unités de capteur si elles sont déclarées.
    let path = d.path().join("faint.fits");
    let dark = Image::from_planes(64, 48, 1, vec![0.5; 64 * 48]).unwrap();
    save_fits_with_white(
        &path,
        &dark,
        &[("IMAGETYP", quoted("Master Dark")), exposure.clone()],
        65535.,
    )
    .unwrap();
    let frame = inspect(&path, false).unwrap();
    assert_eq!(frame.load().unwrap(), dark);
    let im = apply(Calibrations {
        dark: vec![frame],
        ..Default::default()
    });
    assert_eq!(im.data()[0], 1099.5);

    // Le bias entre 0 et 1 corrige aussi le flat brut.
    let bias = float_master(
        d.path(),
        "b.fits",
        500. / 65535.,
        &[("IMAGETYP", quoted("Master Bias"))],
    );
    let im = apply(Calibrations {
        bias: vec![bias],
        flat: vec![flat],
        confirm_setup: true,
        ..Default::default()
    });
    assert!((im.data()[40] / im.data()[0] - 2.).abs() < 1e-3);
}
#[test]
fn counted_calibrations_are_masters_and_counted_lights_are_results() {
    let d = tempfile::tempdir().unwrap();
    for (kind, card, expected) in [
        ("Dark", "STACKCNT", (Kind::Dark, true)),
        ("Flat", "NCOMBINE", (Kind::Flat, true)),
        ("Light", "STACKCNT", (Kind::Result, false)),
    ] {
        let f = float_master(
            d.path(),
            &format!("{kind}.fits"),
            0.1,
            &[("IMAGETYP", quoted(kind)), (card, "30".into())],
        );
        assert_eq!((f.kind, f.master), expected);
    }
}
#[test]
fn unalignable_poses_are_set_aside_and_reported() {
    let d = tempfile::tempdir().unwrap();
    let mut plan = recipe(d.path());
    plan.reference = None;
    let mut im = Image::black(192, 148, 1).unwrap();
    im.data_mut().fill(0.1);
    let path = d.path().join("nuage.fits");
    let cards: Vec<_> = [
        ("OBJECT", quoted("NGC 7023")),
        ("FILTER", quoted("L")),
        ("IMAGETYP", quoted("Light Frame")),
        ("EXPTIME", "180".into()),
        ("DATE-OBS", quoted("2026-09-13T03:11:20.0")),
    ]
    .into();
    save_fits(&path, &im, &cards).unwrap();
    let cloud = inspect(&path, false).unwrap();
    // En tête du groupe, pour vérifier le décalage des indices.
    plan.groups[0].lights.insert(0, cloud.clone());
    let prep = plan.prepare(&no_progress).unwrap();
    assert_eq!((prep.frames.len(), prep.asides.len(), prep.seconds), (3, 1, 540.));
    let r = plan.run(&no_progress).unwrap();
    let r = load_report(&r.path).unwrap();
    assert_eq!(r.preparation.asides[0].hash, cloud.hash);
    assert!(r.plan.frames().all(|f| f.hash != cloud.hash));
    assert_eq!(file_hash(&path).unwrap(), cloud.hash);
    // Une référence choisie à la main reste un choix explicite.
    plan.reference = Some(cloud.hash);
    assert!(plan.prepare(&no_progress).is_err());
    plan.reference = None;
    plan.groups[0].lights.truncate(2);
    assert!(plan.prepare(&no_progress).is_err());
}

/// Bruit gaussien reproductible, sans dépendance.
pub(crate) fn gauss(seed: u64) -> impl FnMut() -> f32 {
    let mut s = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    move || {
        let mut sum = 0.;
        for _ in 0..12 {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            sum += (s >> 40) as f32 / (1u64 << 24) as f32;
        }
        sum - 6.
    }
}
/// Réécrit une pose synthétique après modification de ses pixels.
fn altered(folder: &Path, i: usize, dx: isize, change: impl FnOnce(&mut Image)) -> Frame {
    let folder = tempfile::tempdir_in(folder).unwrap().keep();
    let mut im = synthetic(&folder, i, dx, false).load().unwrap();
    change(&mut im);
    let path = folder.join(format!("Pose_{i}.fits"));
    let cards = [
        ("OBJECT", quoted("NGC 7023")),
        ("FILTER", quoted("L")),
        ("IMAGETYP", quoted("Light Frame")),
        ("EXPTIME", "180".into()),
        ("DATE-OBS", quoted("2026-09-13T03:11:20.0")),
    ];
    save_fits(&path, &im, &cards).unwrap();
    inspect(&path, false).unwrap()
}
fn stack(folder: &Path, lights: Vec<Frame>) -> Plan {
    let mut p = recipe(&tempfile::tempdir_in(folder).unwrap().keep());
    p.folder = folder.into();
    p.reference = Some(lights[0].hash.clone());
    p.groups[0].lights = lights;
    p
}
fn value(r: &Report, x: usize, y: usize) -> f32 {
    let b = r.preparation.bounds;
    let im = hp_io::read_image(&r.fits).unwrap().image;
    im.data()[(y as i32 - b.y) as usize * b.width + (x as i32 - b.x) as usize]
}
#[test]
fn five_poses_reject_a_trail_but_not_ordinary_noise() {
    let d = tempfile::tempdir().unwrap();
    let make = |n: usize, trail: bool| {
        (0..n)
            .map(|i| {
                altered(d.path(), i, 0, |im| {
                    let mut g = gauss(i as u64 + 1);
                    im.data_mut().iter_mut().for_each(|v| *v += 0.002 * g());
                    if trail && i == 2 {
                        im.data_mut()[50 * 192..51 * 192].iter_mut().for_each(|v| *v += 0.1);
                    }
                })
            })
            .collect::<Vec<_>>()
    };
    let clean = stack(d.path(), make(5, false)).run(&no_progress).unwrap();
    let share = clean.rejected as f64 / clean.available as f64;
    assert!(share < 0.005, "rejets sans anomalie {share}");
    let r = stack(d.path(), make(5, true)).run(&no_progress).unwrap();
    let mean = (10..180).map(|x| value(&r, x, 50) - value(&r, x, 47)).sum::<f32>() / 170.;
    let base = (10..180)
        .map(|x| value(&clean, x, 50) - value(&clean, x, 47))
        .sum::<f32>()
        / 170.;
    assert!((mean - base).abs() < 0.001, "traînée résiduelle {}", mean - base);
    let four = stack(d.path(), make(4, true)).run(&no_progress).unwrap();
    assert_eq!(four.rejected, 0);
}
#[test]
fn noisier_poses_keep_their_contribution() {
    let d = tempfile::tempdir().unwrap();
    let lights = (0..16)
        .map(|i| {
            altered(d.path(), i, 0, |im| {
                let mut g = gauss(i as u64 + 1);
                let s = if i % 4 == 3 { 0.01 } else { 0.001 };
                im.data_mut().iter_mut().for_each(|v| *v += s * g());
            })
        })
        .collect();
    let mut p = stack(d.path(), lights);
    let share = |r: Report| r.rejected as f64 / r.available as f64;
    let auto = share(p.run(&no_progress).unwrap());
    p.settings.reject = Reject::Winsor;
    let fixed = share(p.run(&no_progress).unwrap());
    assert!(auto < 0.005 && fixed > 0.05, "{auto} {fixed}");
}
#[test]
fn defective_pixels_are_repaired_and_stars_are_kept() {
    let d = tempfile::tempdir().unwrap();
    let shifts = [0isize, 7, -4];
    let hot = [(60usize, 45usize), (61, 45), (130, 70), (100, 130)];
    let lights: Vec<_> = shifts
        .iter()
        .enumerate()
        .map(|(i, &dx)| {
            altered(d.path(), i, dx, |im| {
                for (k, (x, y)) in hot.into_iter().enumerate() {
                    im.data_mut()[y * 192 + x] = if k == 3 { 0. } else { 0.8 };
                }
            })
        })
        .collect();
    let mut p = stack(d.path(), lights);
    let r = p.run(&no_progress).unwrap();
    assert_eq!(r.defects, Some(vec![4]));
    for (x, y) in hot {
        for dx in shifts {
            let v = value(&r, (x as isize - dx) as usize, y);
            assert!((v - 0.1).abs() < 0.01, "{x} {y} {dx} {v}");
        }
    }
    let star = value(&r, 76, 78);
    p.settings.cosmetic = false;
    let raw = p.run(&no_progress).unwrap();
    assert_eq!(raw.defects, None);
    assert!((value(&raw, 60, 45) - 0.1).abs() > 0.1);
    assert!((value(&raw, 76, 78) - star).abs() < 1e-3);
}
/// Déplacements horizontaux entre poses.
fn moved(shifts: &[f64]) -> Vec<Transform> {
    shifts.iter().map(|&tx| Transform { tx, ..Transform::ID }).collect()
}
#[test]
fn bayer_stars_are_not_defects() {
    // Étoiles fines, blanche puis rouge, sur une mosaïque RGGB.
    let shifts = [0., 6., -4., 10.];
    let pose = |shift: f64, red: bool| {
        let mut im = Image::black(64, 48, 1).unwrap();
        for y in 0..48usize {
            for x in 0..64usize {
                let r2 = (x as f64 + shift - 30.).powi(2) + (y as f64 - 20.).powi(2);
                let site = if red && (x % 2, y % 2) != (0, 0) { 0. } else { 1. };
                let star = 5000. * site * (-r2 / 1.3).exp();
                im.data_mut()[y * 64 + x] = 100. + ((x + y) % 2) as f32 * 80. + star as f32;
            }
        }
        im.data_mut()[30 * 64 + 41] = 4000.;
        im
    };
    let search = |shifts: &[f64], red| {
        cosmetic::defects(&moved(shifts), true, 1., 2.23, (64, 48), |k| Ok(pose(shifts[k], red))).unwrap()
    };
    for red in [false, true] {
        assert_eq!(search(&shifts, red), Some(vec![vec![30 * 64 + 41]]), "rouge {red}");
    }
    // Une moitié des poses au même endroit du ciel ne suffit pas à accuser l'étoile.
    assert_eq!(search(&[0., 0., 0., 10.], true), Some(vec![vec![30 * 64 + 41]]));
    // Sans décalage, une étoile rouge ressemble à un défaut : ne rien corriger.
    assert_eq!(search(&[0., 0.3, -0.4, 1.], true), None);
    let mut im = pose(0., false);
    cosmetic::repair(&mut im, &[vec![30 * 64 + 41]], true);
    assert_eq!(im.data()[30 * 64 + 41], 180.);
}
#[test]
fn a_trail_over_a_smooth_nebula_is_rejected() {
    let d = tempfile::tempdir().unwrap();
    let make = |trail: Option<usize>| {
        let lights = (0..8)
            .map(|i| {
                altered(d.path(), i, 0, |im| {
                    let mut g = gauss(i as u64 + 1);
                    for (k, v) in im.data_mut().iter_mut().enumerate() {
                        let (x, y) = ((k % 192) as f32 - 96., (k / 192) as f32 - 74.);
                        *v += 0.3 * (-(x * x + y * y) / 5000.).exp() + 0.002 * g();
                        // Bien au-dessus du bruit, mais sous 10 % du signal.
                        if trail == Some(i) && k / 192 == 70 {
                            *v += 0.02;
                        }
                    }
                })
            })
            .collect();
        stack(d.path(), lights).run(&no_progress).unwrap()
    };
    let clean = make(None);
    // La pose 0 est la référence, d'où vient aussi le relief.
    for pose in [3, 0] {
        let r = make(Some(pose));
        let left = (70..120).map(|x| value(&r, x, 70) - value(&clean, x, 70)).sum::<f32>() / 50.;
        assert!(left.abs() < 0.0005, "pose {pose}, traînée résiduelle {left}");
    }
}
#[test]
fn grain_ignores_crowded_fields_and_flat_poses() {
    // Champ couvert d'étoiles faibles, identique d'une pose à l'autre.
    let b = Bounds {
        x: 0,
        y: 0,
        width: 400,
        height: 24,
        channels: 1,
        scale: 1,
    };
    let mut field = gauss(99);
    let stars: Vec<f32> = (0..400 * 12).map(|_| 0.05 * field().abs()).collect();
    let sigma = [0.002f32, 0.002, 0.004, 0.002, 0.008];
    let rows: Vec<Vec<Vec<f32>>> = sigma
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let mut g = gauss(i as u64 + 1);
            vec![stars.iter().map(|v| v + s * g()).collect()]
        })
        .collect();
    let noise = integrate::grain(&rows, 0, &[0.; 5], b);
    for (found, expected) in noise[0].iter().zip(sigma) {
        assert!((found / expected - 1.).abs() < 0.25, "{:?}", noise[0]);
    }
    let floored = integrate::grain(&vec![vec![vec![1.; 4800]]; 3], 0, &[0.3; 3], b);
    assert_eq!(floored, vec![vec![0.3; 3]]);
}
#[test]
fn a_pose_without_noise_does_not_take_all_the_weight() {
    let d = tempfile::tempdir().unwrap();
    let lights = (0..4)
        .map(|i| {
            altered(d.path(), i, 0, |im| {
                let mut g = gauss(i as u64 + 1);
                if i != 2 {
                    im.data_mut().iter_mut().for_each(|v| *v += 0.003 * g());
                }
            })
        })
        .collect();
    let prep = stack(d.path(), lights).prepare(&no_progress).unwrap();
    assert!(prep.frames[2].weight < 1.5, "{}", prep.frames[2].weight);
}
#[test]
fn a_short_night_uses_the_defects_of_the_others() {
    let d = tempfile::tempdir().unwrap();
    let lights: Vec<_> = [0isize, 7, -4, 12]
        .into_iter()
        .enumerate()
        .map(|(i, dx)| altered(d.path(), i, dx, |im| im.data_mut()[45 * 192 + 60] = 0.8))
        .collect();
    let mut p = stack(d.path(), lights);
    let mut alone = p.groups[0].clone();
    alone.lights = vec![p.groups[0].lights.pop().unwrap()];
    p.groups.push(alone);
    let r = p.run(&no_progress).unwrap();
    assert_eq!(r.defects, Some(vec![1, 1]));
}
#[test]
fn wide_stars_reveal_defects_without_any_shift() {
    // Étoile rouge de 3,5 px sur une mosaïque, poses au même endroit du ciel.
    let mut im = Image::black(64, 48, 1).unwrap();
    for y in 0..48usize {
        for x in 0..64usize {
            let r2 = (x as f32 - 30.).powi(2) + (y as f32 - 20.).powi(2);
            let red = (x % 2, y % 2) == (0, 0);
            im.data_mut()[y * 64 + x] = 100. + if red { 5000. * (-2.77 * r2 / 12.25).exp() } else { 0. };
        }
    }
    im.data_mut()[30 * 64 + 40] = 900.;
    let found = cosmetic::defects(&moved(&[0., 0.4, -0.2]), true, 1., 3.7, (64, 48), |_| Ok(im.clone())).unwrap();
    assert_eq!(found, Some(vec![vec![30 * 64 + 40]]));
}
#[test]
fn a_focus_change_does_not_hollow_the_stars() {
    // Quatre poses nettes sur seize, comme avant et après un retournement au méridien.
    let d = tempfile::tempdir().unwrap();
    let lights = || -> Vec<_> {
        (0..16)
            .map(|i| {
                altered(d.path(), i, 0, |im| {
                    let mut g = gauss(i as u64 + 1);
                    if i >= 4 {
                        // Étaler les étoiles par une moyenne 5 × 5.
                        let v = im.data().to_vec();
                        for y in 2..146 {
                            for x in 2..190 {
                                let mut sum = 0.;
                                for j in y - 2..=y + 2 {
                                    sum += v[j * 192 + x - 2..=j * 192 + x + 2].iter().sum::<f32>();
                                }
                                im.data_mut()[y * 192 + x] = sum / 25.;
                            }
                        }
                    }
                    im.data_mut().iter_mut().for_each(|v| *v += 0.002 * g());
                })
            })
            .collect()
    };
    let mut p = stack(d.path(), lights());
    p.settings.normalize = Normalize::None;
    let r = p.run(&no_progress).unwrap();
    p.settings.reject = Reject::None;
    let raw = p.run(&no_progress).unwrap();
    for (x, y) in [(76, 78), (45, 60), (90, 33)] {
        let (a, b) = (value(&r, x, y), value(&raw, x, y));
        assert!((a / b - 1.).abs() < 0.03, "{x} {y} : {a} au lieu de {b}");
    }
}
#[test]
fn trails_crossing_at_the_same_place_are_rejected() {
    // Deux poses portent la même traînée, sur une nébuleuse pentue et sur le ciel.
    let d = tempfile::tempdir().unwrap();
    let lights = || -> Vec<_> {
        (0..8)
            .map(|i| {
                altered(d.path(), i, 0, |im| {
                    let mut g = gauss(i as u64 + 1);
                    for (k, v) in im.data_mut().iter_mut().enumerate() {
                        let (x, y) = ((k % 192) as f32, (k / 192) as f32);
                        *v += 0.4 * (-((x - 60.).powi(2) + (y - 130.).powi(2)) / 800.).exp() + 0.002 * g();
                        if (i == 2 || i == 5) && (y - 136.).abs() < 2. {
                            *v += 0.6;
                        }
                    }
                })
            })
            .collect()
    };
    let mut p = stack(d.path(), lights());
    p.settings.normalize = Normalize::None;
    let r = p.run(&no_progress).unwrap();
    p.settings.reject = Reject::None;
    let raw = p.run(&no_progress).unwrap();
    for x in [40, 50, 75, 150] {
        let level = (value(&r, x, 132) + value(&r, x, 140)) / 2.;
        let rest = value(&r, x, 136) - level;
        assert!(rest.abs() < 0.03 && value(&raw, x, 136) - level > 0.1, "{x} : {rest}");
    }
}
#[test]
fn large_red_stars_with_small_shifts_are_not_defects() {
    // Filtre à bande étroite sur une mosaïque RGGB : 5 % de fuite hors du rouge.
    let shifts = [0., 3., -3., 4., -4., 1., -2., 2.];
    let pose = |shift: f64| {
        let mut im = Image::black(64, 48, 1).unwrap();
        for y in 0..48usize {
            for x in 0..64usize {
                let r2 = (x as f64 + shift - 30.).powi(2) + (y as f64 - 20.).powi(2);
                let site = if (x % 2, y % 2) == (0, 0) { 1. } else { 0.05 };
                let star = 5000. * site * (-2.7726 * r2 / 25.).exp();
                im.data_mut()[y * 64 + x] = 100. + ((x + y) % 2) as f32 * 80. + star as f32;
            }
        }
        Ok(im)
    };
    let found = cosmetic::defects(&moved(&shifts), true, 1., 5., (64, 48), |k| pose(shifts[k])).unwrap();
    assert!(found.is_none_or(|v| v[0].is_empty()));
}
#[test]
fn clipped_poses_do_not_dominate() {
    // Une pose écrêtée à zéro parmi neuf, puis une majorité sans bruit mesurable.
    let light = |folder: &Path, i: usize, sky: f32, sigma: f32| {
        let mut g = gauss(i as u64 + 1);
        let noise: Vec<f32> = (0..192 * 148).map(|_| g()).collect();
        let name = folder.join(format!("Light_{i}.fits"));
        let cards = [
            ("IMAGETYP", "'Light Frame'"),
            ("EXPTIME", "180"),
            ("DATE-OBS", "'2026-09-13T03:11:20'"),
        ];
        write_int(&name, 192, 148, &cards, |x, y| {
            let star = |u: f32, w: f32| (-((x as f32 - u).powi(2) + (y as f32 - w).powi(2)) / 4.).exp();
            let at = [
                (25., 26.),
                (45., 60.),
                (76., 78.),
                (105., 103.),
                (158., 92.),
                (90., 33.),
                (140., 40.),
                (60., 110.),
            ];
            let signal: f32 = at
                .iter()
                .enumerate()
                .map(|(j, &(u, w))| (9000. - 700. * j as f32) * star(u, w))
                .sum();
            (sky + signal + sigma * noise[y * 192 + x]).round().max(0.) as u16
        })
    };
    for (odd, sky, sigma, count) in [(1, -3., 5., 9), (6, 20., 0.25, 10)] {
        let d = tempfile::tempdir().unwrap();
        let lights = (0..count)
            .map(|i| match (i < odd, odd) {
                (true, _) => light(d.path(), i, sky, sigma),
                (_, 1) => light(d.path(), i, 500., 5.),
                _ => light(d.path(), i, 20., 0.45),
            })
            .collect();
        let prep = stack(d.path(), lights).prepare(&no_progress).unwrap();
        let weights: Vec<_> = prep.frames.iter().map(|f| f.weight).collect();
        assert!(weights.iter().all(|w| (0.3..2.).contains(w)), "{weights:?}");
    }
}
#[test]
fn hot_pixels_are_found_under_small_shifts() {
    // Étoiles rouges de 3 px, décalages de quatre pixels au plus.
    let shifts = [0., 3., -3., 4., -4., 1., -2., 2., -1., 3.];
    let hot = 31 * 64 + 40;
    let pose = |shift: f64| {
        let mut im = Image::black(64, 48, 1).unwrap();
        for y in 0..48usize {
            for x in 0..64usize {
                let r2 = (x as f64 + shift - 30.).powi(2) + (y as f64 - 20.).powi(2);
                let site = if (x % 2, y % 2) == (0, 0) { 1. } else { 0.05 };
                im.data_mut()[y * 64 + x] =
                    100. + (((x * 7 + y * 13) % 5) as f64 + 5000. * site * (-2.7726 * r2 / 9.).exp()) as f32;
            }
        }
        im.data_mut()[hot] += 1500.;
        Ok(im)
    };
    let found = cosmetic::defects(&moved(&shifts), true, 1., 3., (64, 48), |k| pose(shifts[k])).unwrap();
    assert_eq!(found, Some(vec![vec![hot]]));
}
#[test]
fn one_sharper_pose_is_kept_and_equal_poses_still_reject() {
    // Une seule pose nette sur huit, puis des poses égales dont deux portent une traînée.
    let d = tempfile::tempdir().unwrap();
    let lights = |blur: bool, trail: bool| -> Vec<_> {
        (0..8)
            .map(|i| {
                altered(d.path(), i, 0, |im| {
                    let mut g = gauss(i as u64 + 1);
                    if blur && i > 0 {
                        let v = im.data().to_vec();
                        for y in 1..147 {
                            for x in 1..191 {
                                let sum: f32 = (y - 1..=y + 1)
                                    .map(|j| v[j * 192 + x - 1..=j * 192 + x + 1].iter().sum::<f32>())
                                    .sum();
                                im.data_mut()[y * 192 + x] = sum / 9.;
                            }
                        }
                    }
                    for (k, v) in im.data_mut().iter_mut().enumerate() {
                        *v += 0.002 * g()
                            + if trail && (i == 2 || i == 5) && k / 192 == 78 {
                                0.5
                            } else {
                                0.
                            };
                    }
                })
            })
            .collect()
    };
    for trail in [false, true] {
        let mut p = stack(d.path(), lights(!trail, trail));
        p.settings.normalize = Normalize::None;
        let r = p.run(&no_progress).unwrap();
        p.settings.reject = Reject::None;
        let raw = p.run(&no_progress).unwrap();
        let (a, b) = (value(&r, 76, 78), value(&raw, 76, 78));
        if trail {
            assert!(b - a > 0.1, "{a} {b}");
        } else {
            assert!((a / b - 1.).abs() < 0.03, "{a} {b}");
        }
    }
}
#[test]
fn debayering_is_announced_before_each_alignment() {
    let dir = tempfile::tempdir().unwrap();
    let seen = |plan: &Plan| {
        let log = std::sync::Mutex::new(vec![]);
        let r = plan
            .run(&|event| {
                if event.n < event.total && matches!(event.stage_code, Stage::Debayer | Stage::Project) {
                    log.lock()
                        .unwrap()
                        .push(format!("{} {}", event.stage_code.legacy(), event.n));
                }
                Ok(())
            })
            .unwrap();
        (log.into_inner().unwrap(), r.preparation.bounds.channels)
    };
    let mut plan = recipe(dir.path());
    assert_eq!(
        seen(&plan),
        (
            vec!["Projection 0".into(), "Projection 1".into(), "Projection 2".into()],
            1
        )
    );
    for f in &mut plan.groups[0].lights {
        let path = dir.path().join(format!("Couleur_{}", f.name()));
        let cards = [
            ("OBJECT", quoted("NGC 7023")),
            ("IMAGETYP", quoted("Light Frame")),
            ("EXPTIME", "180".into()),
            ("BAYERPAT", quoted("RGGB")),
        ];
        save_fits(&path, &f.load().unwrap(), &cards).unwrap();
        *f = inspect(&path, false).unwrap();
    }
    plan.reference = None;
    let (log, channels) = seen(&plan);
    assert_eq!(channels, 3);
    let expected: Vec<_> = (0..3)
        .flat_map(|i| [format!("Debayering {i}"), format!("Projection {i}")])
        .collect();
    assert_eq!(log, expected);
}

#[test]
fn dark_gain_override_is_bound_to_both_sets_and_only_changes_dark_gain_matching() {
    let dir = tempfile::tempdir().unwrap();
    let mut plan = recipe(dir.path());
    let g = &mut plan.groups[0];
    for light in &mut g.lights {
        light.gain = Some(304.);
        light.offset = Some(50.);
        light.camera = "ASI533MC Pro".into();
    }
    let mut dark = g.lights[0].clone();
    dark.kind = Kind::Dark;
    dark.hash = "dark302".into();
    dark.gain = Some(302.);
    g.calibration.dark.push(dark.clone());
    assert!(plan.validate().is_err());
    let g = &mut plan.groups[0];
    g.calibration.dark_gain_override = Some(DarkGainOverride {
        light_gain: 304.,
        dark_gain: 302.,
        lights: g.lights.iter().map(|f| f.hash.clone()).collect(),
        darks: [dark.hash.clone()].into(),
    });
    let plan: Plan = serde_json::from_slice(&serde_json::to_vec(&plan).unwrap()).unwrap();
    plan.validate().unwrap();
    let reject = |change: fn(&mut Group)| {
        let mut p = plan.clone();
        change(&mut p.groups[0]);
        assert!(p.validate().is_err());
    };
    reject(|g| g.lights[0].hash.push('x'));
    reject(|g| {
        g.lights.pop();
    });
    reject(|g| g.calibration.dark[0].hash.push('x'));
    reject(|g| g.calibration.dark[0].gain = Some(301.));
    reject(|g| g.calibration.dark[0].gain = None);
    reject(|g| g.calibration.dark[0].offset = Some(40.));
    reject(|g| g.calibration.dark[0].camera = "Other".into());
    reject(|g| g.calibration.dark[0].exposure += 1.);
    reject(|g| g.calibration.dark[0].bin = [2, 2]);
    reject(|g| g.calibration.dark[0].width += 1);
    reject(|g| {
        let mut other = g.calibration.dark[0].clone();
        other.hash = "other".into();
        other.gain = Some(303.);
        g.calibration
            .dark_gain_override
            .as_mut()
            .unwrap()
            .darks
            .insert(other.hash.clone());
        g.calibration.dark.push(other);
    });
    reject(|g| {
        let mut flat = g.calibration.dark[0].clone();
        flat.kind = Kind::Flat;
        flat.hash = "flat".into();
        g.calibration.confirm_setup = true;
        g.calibration.flat.push(flat);
    });
}

fn xisf_copy(path: &Path, image: &Image, keys: &[(&str, &str)]) {
    let keys = keys
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect::<Vec<_>>();
    let mut file = fs::File::create(path).unwrap();
    hp_io::write_xisf(
        &mut file,
        image,
        &keys,
        hp_io::XisfOptions {
            compression: Some(hp_io::Codec::Zstd),
            shuffle: true,
        },
    )
    .unwrap();
}

#[test]
fn xisf_scan_library_and_stacking_keep_sensor_and_originals() {
    let dir = tempfile::tempdir().unwrap();
    let calibration_dir = tempfile::tempdir().unwrap();
    let mut p = recipe(dir.path());
    let keys = [
        ("IMAGETYP", "Light Frame"),
        ("EXPTIME", "180"),
        ("FILTER", "L"),
        ("INSTRUME", "Cam"),
        ("OBJECT", "NGC 7023"),
        ("DATE-OBS", "2026-09-13T03:11:20.0"),
        ("RA", "314.12"),
        ("DEC", "68.17"),
    ];
    // Conversion des trois poses. Garder la première en FITS pour tester un inventaire mixte.
    for light in p.groups[0].lights.iter_mut().skip(1) {
        let path = light.path.with_extension("XISF");
        let image = light.load().unwrap();
        xisf_copy(&path, &image, &keys);
        fs::remove_file(&light.path).unwrap();
        *light = inspect(&path, false).unwrap();
        assert_eq!(light.load().unwrap(), image);
        assert_eq!(light.bits, -32);
        assert_eq!(light.white, Some(1.));
    }
    let lights = &mut p.groups[0].lights;
    let original = lights[1].clone();
    assert_eq!(original.kind, Kind::Light);
    let mut corrected = original.clone();
    corrected.object = "Iris".into();
    assert!(headers::preview(&[corrected]).unwrap().is_empty());
    let forbidden = headers::Change {
        path: original.path.clone(),
        hash: original.hash.clone(),
        cards: vec![("OBJECT".into(), original.object.clone(), "Iris".into())],
    };
    assert!(headers::apply(&[forbidden]).failure.is_some());
    let lib = calibration_dir.path();
    let mut image = Image::black(192, 148, 1).unwrap();
    for (name, kind, value) in [
        ("masterDark.xisf", "Master Dark", 0.001),
        ("masterFlat.xisf", "Master Flat", 0.5),
    ] {
        image.data_mut().fill(value);
        xisf_copy(
            &lib.join(name),
            &image,
            &[("IMAGETYP", kind), ("EXPTIME", "180"), ("FILTER", "L")],
        );
    }
    fs::write(dir.path().join("broken.xisf"), b"XISF").unwrap();
    let scan_once = || scan(&[dir.path().to_owned()], &[lib.to_owned()], &no_progress).unwrap();
    let inv = scan_once();
    assert_eq!(inv.frames.len(), 5);
    assert_eq!(inv.issues.len(), 1);
    assert!(
        inv.issues[0]
            .reason_message
            .as_ref()
            .unwrap()
            .code
            .starts_with("error.xisf.")
    );
    assert_eq!(inv.frames, scan_once().frames);
    let masters: Vec<_> = inv.frames.into_iter().filter(|x| x.library && x.master).collect();
    assert_eq!(masters.len(), 2);
    let cal = &mut p.groups[0].calibration;
    cal.dark = vec![masters.iter().find(|x| x.kind == Kind::Dark).unwrap().clone()];
    cal.flat = vec![masters.iter().find(|x| x.kind == Kind::Flat).unwrap().clone()];
    cal.confirm_setup = true;
    p.reference = Some(original.hash.clone());
    let r = p.run(&no_progress).unwrap();
    assert_eq!(r.preparation.frames.len(), 3);
    assert_eq!(r.preparation.masters.len(), 2);
    assert_eq!(load_report(&r.path).unwrap().hash, file_hash(&r.fits).unwrap());
    assert_eq!(inspect(&r.fits, false).unwrap().kind, Kind::Result);
    let meta = hp_io::read_fits(&r.fits).unwrap().header;
    assert!(meta.iter().any(|(k, v)| k == "RA" && v.parse::<f64>() == Ok(314.12)));
    assert_eq!(file_hash(&original.path).unwrap(), original.hash);
    fs::write(&original.path, b"XISF0100").unwrap();
    assert!(original.load().is_err());
    assert!(!inventory::cache::unchanged(&original).unwrap());
}

#[test]
fn pixinsight_versions_need_a_matching_original_and_masters_keep_their_role() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let raw = synthetic(root, 0, 0, false).load().unwrap();
    fs::remove_file(root.join("Light_0.fits")).unwrap();
    let image = Image::black(192, 148, 3).unwrap();
    let source = root.join("pose.xisf");
    let debayered = root.join("pose_d.xisf");
    let aligned = root.join("pose_d_r.xisf");
    let mut keys = [
        ("IMAGETYP", "Light Frame"),
        ("DATE-OBS", "2024-06-05T07:35:48.710"),
        ("EXPTIME", "30"),
        ("INSTRUME", "Cam"),
        ("BAYERPAT", "RGGB"),
    ];
    xisf_copy(&source, &raw, &keys);
    for path in [&debayered, &aligned] {
        xisf_copy(path, &image, &keys);
    }
    keys[0].1 = "Master Light";
    xisf_copy(&root.join("masterLight_test.xisf"), &image, &keys);
    keys[0].1 = "Master Dark";
    xisf_copy(&root.join("masterDark_test.xisf"), &raw, &keys);
    let inv = scan(&[root.to_owned()], &[], &no_progress).unwrap();
    assert_eq!(inv.frames.len(), 2);
    assert!(inv.frames.iter().any(|f| f.kind == Kind::Dark && f.master));
    assert!(inv.frames.iter().any(|f| f.path == source && f.bayer == "RGGB"));
    assert_eq!(inv.issues.len(), 3);
    let rgb = scan(std::slice::from_ref(&debayered), &[], &no_progress)
        .unwrap()
        .frames
        .remove(0);
    assert_eq!((rgb.kind, rgb.channels, rgb.bayer.as_str()), (Kind::Light, 3, ""));
    keys[0].1 = "Light Frame";
    keys[1].1 = "2024-06-05T09:30:01.111";
    xisf_copy(&debayered, &image, &keys);
    let updated = scan(&[root.to_owned()], &[], &no_progress).unwrap();
    assert!(
        updated
            .frames
            .iter()
            .any(|f| f.path == debayered && f.hash != rgb.hash && f.date == keys[1].1)
    );
}

#[test]
fn xisf_camera_properties_and_image_type_do_not_require_fits_keywords() {
    let xml = r#"<xisf><Image geometry="4:4:1" location="attachment:2048:32" sampleFormat="UInt16" imageType="Light">
       <FITSKeyword name="HISTORY" value="" comment="ImageCalibration.masterDark.enabled: true" />
       <FITSKeyword name="HISTORY" value="" comment="ImageCalibration.masterFlat.enabled: true" />
       <FITSKeyword name="HISTORY" value="" comment="ImageCalibration.masterBias.enabled: false" />
       <Property id="Instrument:Camera:Name" value="Cam" />
       <Property id="Instrument:ExposureTime" value="30" />
       <Property id="Instrument:Camera:Gain" value="121" />
       <Property id="Instrument:Camera:Offset" value="4" />
       <Property id="Instrument:Filter:Name" value="Ha" />
       <Property id="Instrument:Telescope:FocalLength" value="0.8" />
       <Property id="Observation:Time:Start" value="2024-06-05T07:35:48" />
       <Property id="Observation:Object:Name" value="M 81" />
       <ColorFilterArray pattern="RGGB" width="2" height="2" />
    </Image><Image geometry="4:4:1" sampleFormat="Float32">
       <Property id="Instrument:ExposureTime" value="314" />
       <FITSKeyword name="IMAGETYP" value="Master Flat" />
    </Image><Metadata><Property id="XISF:CreatorApplication" type="String">PixInsight</Property></Metadata></xisf>"#;
    let mut bytes = b"XISF0100".to_vec();
    bytes.extend_from_slice(&(xml.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&[0; 4]);
    bytes.extend_from_slice(xml.as_bytes());
    bytes.resize(2048, 0);
    bytes.extend_from_slice(&[255; 32]);
    let f = inspect_bytes(Path::new("M81.xisf"), &bytes, false).unwrap();
    assert_eq!(
        (f.kind, f.exposure, f.gain, f.offset, f.focal),
        (Kind::Light, 30., Some(121.), Some(4.), Some(800.))
    );
    assert_eq!((f.bits, f.scale()), (16, 65535.));
    assert_eq!(f.applied, [Kind::Dark, Kind::Flat]);
    let cal = Calibrations {
        dark: vec![f.clone()],
        ..Default::default()
    };
    assert_eq!(
        ui_error(cal.validate(&f).unwrap_err().as_ref()).code,
        "error.stack.calibration.applied"
    );
    assert_eq!(
        [f.object, f.camera, f.filter, f.bayer, f.night, f.creator],
        ["M 81", "Cam", "Ha", "RGGB", "2024-06-04", "PixInsight"]
    );
}

#[test]
fn unchanged_sources_reuse_measurements_but_changed_samples_force_a_fresh_scan() {
    use std::io::{Seek, SeekFrom};
    let tmp = tempfile::tempdir().unwrap();
    let original = synthetic(tmp.path(), 0, 0, false);
    let read = || {
        scan(std::slice::from_ref(&original.path), &[], &no_progress)
            .unwrap()
            .frames
            .remove(0)
    };
    let first = read();
    assert_eq!(first, original);
    assert!(inventory::cache::unchanged(&first).unwrap());
    assert_eq!(tile(&first).unwrap(), tile(&read()).unwrap());
    // Simuler un partage qui conserve l’heure de modification malgré une réécriture.
    let mut file = fs::OpenOptions::new().write(true).open(&first.path).unwrap();
    let stamp = file.metadata().unwrap().modified().unwrap();
    let middle = first.bytes / 2;
    let mut data = fs::read(&first.path).unwrap();
    data[middle as usize] ^= 1;
    file.seek(SeekFrom::Start(middle)).unwrap();
    file.write_all(&[data[middle as usize]]).unwrap();
    file.set_modified(stamp).unwrap();
    drop(file);
    assert!(!inventory::cache::unchanged(&first).unwrap());
    let latest = read();
    assert_ne!(latest.hash, first.hash);
    assert_eq!(latest.hash, digest(&data));
    assert!(first.load().is_err());
    assert!(latest.load().is_ok());
}

#[test]
fn master_flat_requires_explicit_filter_when_source_card_is_absent() {
    use hp_analyze::filter::{FilterChoice, Resolver};
    let d = tempfile::tempdir().unwrap();
    let mut light = synthetic(d.path(), 0, 0, false);
    let choice = |raw: &str| FilterChoice::from_metadata(raw, &Resolver::builtins().resolve(Some(raw)), &[]);
    light.filter = String::new();
    light.filter_choice = Some(choice(""));
    let mut flat = light.clone();
    flat.kind = Kind::Flat;
    flat.master = true;
    flat.filter = "NoFilter".into();
    flat.filter_choice = Some(choice("NoFilter"));
    assert!(!flat.same_filter(&light));
    light.filter = flat.filter.clone();
    assert!(flat.same_filter(&light));
    light.filter_choice = Some(choice("R"));
    assert!(!flat.same_filter(&light));
}

#[test]
fn scan_preview_is_real_bounded_and_keeps_inventory_and_sources_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let plan = recipe(dir.path());
    let before: Vec<_> = plan.groups[0]
        .lights
        .iter()
        .map(|f| file_hash(&f.path).unwrap())
        .collect();
    let seen = std::sync::Mutex::new(vec![]);
    let preview = |frame: &Frame, image: &str| {
        seen.lock().unwrap().push((frame.hash.clone(), image.to_owned()));
    };
    for _ in 0..2 {
        seen.lock().unwrap().clear();
        let with = scan_with_preview(&[dir.path().to_owned()], &[], &no_progress, &preview).unwrap();
        let without = scan(&[dir.path().to_owned()], &[], &no_progress).unwrap();
        assert_eq!(
            serde_json::to_value(&with).unwrap(),
            serde_json::to_value(&without).unwrap()
        );
        let views = seen.lock().unwrap();
        assert_eq!(views.len(), 1);
        let (hash, image) = &views[0];
        let frame = with.frames.iter().find(|f| &f.hash == hash).unwrap();
        assert_eq!(frame.kind, Kind::Light);
        assert!(image.starts_with("data:image/jpeg;base64,"));
        assert_eq!(*image, live::tile(frame).unwrap());
    }
    let after: Vec<_> = plan.groups[0]
        .lights
        .iter()
        .map(|f| file_hash(&f.path).unwrap())
        .collect();
    assert_eq!(before, after);
    let broken = dir.path().join("broken.fits");
    fs::write(&broken, b"SIMPLE").unwrap();
    seen.lock().unwrap().clear();
    let inv = scan_with_preview(&[broken], &[], &no_progress, &preview).unwrap();
    assert!(inv.frames.is_empty());
    assert_eq!(inv.issues.len(), 1);
    assert!(seen.lock().unwrap().is_empty());
}
