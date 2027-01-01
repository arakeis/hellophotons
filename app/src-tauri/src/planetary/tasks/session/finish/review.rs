use super::*;
use crate::planetary::Capture;
use hp_planetary::{
    quality::{Disk, analyze},
    selection::Selection,
    stack::stack,
};

fn equal(a: &Image, b: &Image) {
    assert_eq!(
        (a.width(), a.height(), a.channels()),
        (b.width(), b.height(), b.channels())
    );
    assert!(a.data().iter().zip(b.data()).all(|(x, y)| x.to_bits() == y.to_bits()));
}

#[test]
fn exclusive_copy_verifies_the_last_block_and_never_replaces_a_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Mars.fits");
    let mut bytes = vec![42; 1024 * 1024 + 17];
    *bytes.last_mut().unwrap() = 99;
    publish_exclusive(&path, &bytes).unwrap();
    let error = publish_exclusive(&path, b"other").unwrap_err();
    assert_eq!(export_error(error), "finishExists");
    assert_eq!(fs::read(path).unwrap(), bytes);
}

#[cfg(unix)]
#[test]
fn exclusive_copy_refuses_symlinks() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("original");
    let link = dir.path().join("Mars.fits");
    fs::write(&target, b"keep").unwrap();
    std::os::unix::fs::symlink(&target, &link).unwrap();
    assert!(publish_exclusive(&link, b"other").is_err());
    assert_eq!(fs::read(target).unwrap(), b"keep");
}

#[test]
fn confirmed_export_replaces_only_after_verifying_the_new_image() {
    let dir = tempfile::tempdir().unwrap();
    let image = Image::from_planes(8, 8, 1, vec![0.25; 64]).unwrap();
    let mut fits = Vec::new();
    hp_io::write_fits(&mut fits, &image, &[]).unwrap();
    let mut tiff = std::io::Cursor::new(Vec::new());
    hp_io::write_tiff16(&mut tiff, &image).unwrap();
    let png = social::encode(&image, None, &Job::new()).unwrap();
    for (extension, bytes) in [("fits", fits), ("tif", tiff.into_inner()), ("png", png)] {
        let path = dir.path().join(format!("Mars.{extension}"));
        fs::write(&path, b"previous export").unwrap();
        assert_eq!(publish(&path, extension, bytes.clone()).unwrap_err(), "finishExists");
        assert_eq!(fs::read(&path).unwrap(), b"previous export");
        assert!(publish_selected(&path, extension, b"broken image".to_vec(), true).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"previous export");
        publish_selected(&path, extension, bytes.clone(), true).unwrap();
        assert_eq!(fs::read(&path).unwrap(), bytes);
        assert!(publish_selected(&path, extension, b"broken image".to_vec(), true).is_err());
        assert_eq!(fs::read(&path).unwrap(), bytes);
    }
}

#[test]
fn finish_actions_keep_replacement_opt_in() {
    for kind in ["raw", "save", "export"] {
        let mut value = json!({"kind":kind,"path":"Mars.fits"});
        if kind != "raw" {
            value["recipe"] = serde_json::to_value(Recipe::default()).unwrap();
        }
        for replace in [false, true] {
            if replace {
                value["replace"] = json!(true);
            }
            let action: FinishAction = serde_json::from_value(value.clone()).unwrap();
            let (FinishAction::Raw { replace: actual, .. }
            | FinishAction::Save { replace: actual, .. }
            | FinishAction::Export { replace: actual, .. }) = action
            else {
                panic!()
            };
            assert_eq!(actual, replace);
        }
    }
}

fn roundtrip(root: &Root, recipe: Recipe, dir: &Path, name: &str) {
    let path = dir.join(format!("{name}.hellophotons"));
    let bytes = root.project(recipe, 0).unwrap();
    publish(&path, "hellophotons", bytes.clone()).unwrap();
    assert!(publish(&path, "hellophotons", bytes.clone()).is_err());
    publish_selected(&path, "hellophotons", bytes.clone(), true).unwrap();
    let (loaded, stored, _) = Root::decode(&fs::read(path).unwrap()).unwrap();
    assert_eq!(stored, recipe);
    equal(&loaded.image, &root.image);
    assert_eq!(loaded.mask, root.mask);
    assert_eq!(loaded.raw().unwrap(), root.raw().unwrap());
    let result = engine::render(&root.image, &recipe, &Job::new()).unwrap();
    let recalculated = engine::render(&loaded.image, &stored, &Job::new()).unwrap();
    equal(&result, &recalculated);
    let path = dir.join(format!("{name}.fits"));
    publish(&path, "fits", loaded.export(stored, 0, false, &Job::new()).unwrap()).unwrap();
    let fits = hp_io::read_sensor_fits(&fs::read(path).unwrap()).unwrap();
    equal(&fits.image, &result);
    let Origin::Video(e) = &root.origin else { panic!() };
    let revision = serde_json::to_value(stored.version).unwrap();
    for (key, value) in [
        ("HPFINISH", "T"),
        ("HPFREV", revision.as_str().unwrap()),
        ("HPSHA256", &e.sha256),
        ("HPRAW", &digest(&root.raw().unwrap())),
        ("BITPIX", "-32"),
    ] {
        assert!(
            fits.header.iter().any(|(k, v)| k == key && v == value),
            "{key} {:?}",
            fits.header
        );
    }
    let mut broken = bytes;
    broken[16] ^= 1;
    assert!(Root::decode(&broken).is_err());
    broken[5] = 4;
    assert!(Root::decode(&broken).is_err());
}

#[test]
fn direct_stack_then_reopen_without_ser() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("capture.ser");
    let mut data = b"LUCAM-RECORDER".to_vec();
    for v in [0u32, 8, 0, 64, 64, 8, 24] {
        data.extend(v.to_le_bytes());
    }
    data.resize(178, 0);
    for n in 0..24 {
        for y in 0i32..64 {
            for x in 0i32..64 {
                let r = (x - 32 - n % 3).pow(2) + (y - 32).pow(2);
                data.push(if r < 225 { 110 + (r / 4) as u8 } else { 4 });
            }
        }
    }
    fs::write(&path, &data).unwrap();
    let file = File::open(&path).unwrap();
    let tasks = Tasks::new(&file, &path).unwrap();
    let mut reader = SerReader::open(file).unwrap();
    let a = analyze(&mut reader, false, &Job::new()).unwrap();
    let options = Options {
        selection: Selection {
            percent: 50,
            exclude: vec![],
            include: vec![],
        },
        local: false,
        weighted: false,
    };
    let mut s = stack(&mut reader, &a, options, &Job::new()).unwrap();
    s.coverage[0] = 0;
    for k in 0..3 {
        s.image.plane_mut(k)[0] = f32::NAN
    }
    {
        let mut cache = tasks.cache.lock().unwrap();
        cache.analysis = Some(("a".into(), Arc::new(a)));
        cache.sha256 = Some(tasks.fingerprint(&Job::new()).unwrap());
        cache.stacks.push_back(("s".into(), Arc::new(s)));
    }
    let capture = Capture {
        id: "id".into(),
        tasks,
        reader: Mutex::new(reader),
    };
    assert!(Root::from_stack(&capture, "other", vec![], &Job::new()).is_err());
    let root = Root::from_stack(&capture, "s", vec![], &Job::new()).unwrap();
    drop(capture);
    let pair = root.halves(&path, &Job::new()).unwrap();
    let mut ids = std::collections::BTreeSet::new();
    for (group, _) in pair {
        for c in group.contributions {
            assert!(ids.insert(c.index));
        }
    }
    let Origin::Video(e) = &root.origin else { panic!() };
    assert_eq!(ids, e.contributions.iter().map(|c| c.index).collect());
    data[200] ^= 1;
    fs::write(&path, &data).unwrap();
    assert!(matches!(root.halves(&path,&Job::new()),Err(e) if e==CHANGED));
    fs::remove_file(path).unwrap();
    let recipe = Recipe {
        version: engine::Version::V1,
        alignment: Default::default(),
        gains: [1.1, 1., 1.2],
        details: [0.5, 1., 0.4, 0.],
        denoise: 0.6,
        contrast: 0.1,
        saturation: 1.2,
    };
    roundtrip(&root, recipe, dir.path(), "offline");
    let strong = Recipe {
        version: engine::Version::V2,
        details: [6., 25., 11., 1.15],
        ..recipe
    };
    roundtrip(&root, strong, dir.path(), "strong");
}

// Recadrage de consultation uniquement, après le calcul sur l'image entière.
fn crop(image: &Image, disk: Disk) -> String {
    let r = disk.preview_half;
    let x = disk.x.round() as usize - r;
    let y = disk.y.round() as usize - r;
    let mut data = Vec::new();
    for c in 0..3 {
        for row in y..y + 2 * r {
            let start = row * image.width() + x;
            data.extend_from_slice(&image.plane(c)[start..start + 2 * r]);
        }
    }
    let png = preview(&Image::from_planes(2 * r, 2 * r, 3, data).unwrap()).unwrap();
    format!("data:image/png;base64,{}", STANDARD.encode(png))
}

#[test]
#[ignore = "Nécessite le corpus P0 et les trois séances locales de vérification P2"]
fn planetary_p3_review() {
    let diag = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/diagnostics");
    let out = diag.join("planetary-p3");
    fs::create_dir_all(&out).unwrap();
    let working = tempfile::tempdir_in(&out).unwrap();
    let presets: [Profile; 4] = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../src/ui/planetary/finish-presets.json"
    )))
    .unwrap();
    let mut cases = Vec::new();
    for (key, name, author, source, gains) in [
        (
            "jup",
            "Jupiter",
            "Robin Glover",
            "jupiter-robin-1200.ser",
            [1.54, 1., 1.9],
        ),
        (
            "sat",
            "Saturne",
            "Borodog",
            "corpus/saturn-borodog-1200.ser",
            [1., 1.04, 1.08],
        ),
        (
            "mars",
            "Mars",
            "Borodog",
            "corpus/mars-borodog-1200.ser",
            [1., 1.03, 1.1],
        ),
    ] {
        let report: Value =
            serde_json::from_slice(&fs::read(diag.join(format!("planetary-p2/session-{key}.json"))).unwrap()).unwrap();
        let root = Root::from_session(Path::new(report["manifest"].as_str().unwrap())).unwrap();
        let Origin::Video(e) = &root.origin else { panic!() };
        let disk = e
            .analysis
            .ranked()
            .iter()
            .find(|m| m.index == e.reference)
            .unwrap()
            .disk;
        let raw = &root.image;
        let alignment = engine::suggest(raw, &Job::new()).unwrap();
        let mut variants = Vec::new();
        let mut recipes = Vec::new();
        let mut chosen = Recipe::default();
        for align in [false, true] {
            for color in [false, true] {
                for (i, preset) in presets.into_iter().enumerate() {
                    let mut recipe = Recipe {
                        version: engine::Version::V1,
                        alignment: if align {
                            alignment.unwrap_or_default()
                        } else {
                            Default::default()
                        },
                        gains: if color { gains } else { [1.; 3] },
                        details: [0.; 4],
                        denoise: 0.,
                        contrast: 0.,
                        saturation: if color { 1.15 } else { 1. },
                    };
                    preset.apply_to(&mut recipe);
                    if align && color && i == 2 {
                        chosen = recipe
                    }
                    let image = engine::render(raw, &recipe, &Job::new()).unwrap();
                    recipes.push(recipe);
                    variants.push(json!({"recipe":recipe,"src":crop(&image,disk)}));
                }
            }
        }
        roundtrip(&root, chosen, working.path(), name);
        for ext in ["fits", "hellophotons"] {
            let f = format!("{name}.{ext}");
            fs::rename(working.path().join(&f), out.join(&f)).unwrap();
        }
        let source = diag.join("planetary-p0").join(source);
        let selected = e.options.selection.resolve(&e.analysis).unwrap();
        let mut halves = Vec::new();
        for (half, anchor) in root.halves(&source, &Job::new()).unwrap() {
            let crops: Vec<_> = recipes
                .iter()
                .map(|recipe| {
                    let image = engine::render(&half.image, recipe, &Job::new()).unwrap();
                    crop(
                        &image,
                        Disk {
                            preview_half: disk.preview_half,
                            ..anchor
                        },
                    )
                })
                .collect();
            halves.push(json!({"variants":crops,"count":half.contributions.len()}));
        }
        println!(
            "{name} · {} · {:?} · projet et FITS vérifiés",
            selected.len(),
            alignment
        );
        cases.push(
            json!({"name":name,"author":author,"variants":variants,"halves":halves,"count":selected.len(),
            "width":raw.width(),"height":raw.height(),"alignment":alignment,"percent":e.options.selection.percent}),
        );
    }
    fs::write(out.join("cases.json"), serde_json::to_vec(&cases).unwrap()).unwrap();
}

fn psf_fixture() -> Vec<u8> {
    let samples = (0..81)
        .map(|i: i32| 0.75 * (-((i % 9 - 4).pow(2) + (i / 9 - 4).pow(2)) as f32 / 2.).exp())
        .collect();
    Root::fits_with(&Image::from_planes(9, 9, 1, samples).unwrap(), vec![]).unwrap()
}

#[test]
#[ignore = "Prépare une étoile synthétique pour le contrat de fenêtre P3"]
fn write_psf_fixture() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/diagnostics/planetary-p3");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("psf-test.fits"), psf_fixture()).unwrap();
}

#[test]
fn external_float_tiff_and_psf_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("stack.fit");
    let star = dir.path().join("star.fits");
    let img = Image::from_planes(
        32,
        32,
        3,
        (0..3072)
            .map(|i| {
                if i % 1024 == 0 {
                    f32::NAN
                } else {
                    0.1 + 0.12 * (i % 5) as f32
                }
            })
            .collect(),
    )
    .unwrap();
    fs::write(
        &path,
        Root::fits_with(&img, vec![("OBJECT".into(), "'Jupiter'".into())]).unwrap(),
    )
    .unwrap();
    fs::write(&star, psf_fixture()).unwrap();
    let measurement = |compatible| {
        serde_json::from_value(
            json!({"path":star,"setup":"Test synthétique","imageScale":0.12,"psfScale":0.12,"compatible":compatible}),
        )
        .unwrap()
    };
    assert!(Psf::open(measurement(false)).is_err());
    assert!(External::open(&path, String::new(), Stage::Raw).is_err());
    let mut root = External::open(&path, "Test".into(), Stage::Raw).unwrap();
    equal(&root.image, &img);
    assert!(root.halves(&path, &Job::new()).is_err());
    root.psf = Some(Psf::open(measurement(true)).unwrap());
    let r = Recipe::default();
    let restored = root.render(&img, &r, 3, &Job::new()).unwrap();
    assert_ne!(restored.data()[1], img.data()[1]);
    let project = root.project(r, 3).unwrap();
    fs::remove_file(&star).unwrap();
    fs::remove_file(&path).unwrap();
    let (loaded, stored, passes) = Root::decode(&project).unwrap();
    assert_eq!(passes, 3);
    equal(&loaded.image, &img);
    let export = loaded.export(stored, passes, false, &Job::new()).unwrap();
    let file = hp_io::read_sensor_fits(&export).unwrap();
    equal(&restored, &file.image);
    assert!(file.header.iter().any(|(k, v)| k == "OBJECT" && v == "Jupiter"));
    assert!(file.header.iter().any(|(k, v)| k == "HPRLITER" && v == "3"));
    let tif = loaded.export(r, passes, true, &Job::new()).unwrap();
    let path = dir.path().join("stack.tiff");
    fs::write(&path, tif).unwrap();
    let mut imported = External::open(&path, "Test TIFF".into(), Stage::Processed).unwrap();
    assert_eq!(hp_io::to_u16(&restored), hp_io::to_u16(&imported.image));
    imported.psf = loaded.psf;
    assert!(imported.project(r, 1).is_err());
    assert!(Root::decode(&imported.project(r, 0).unwrap()).unwrap().0.psf.is_none());
}
