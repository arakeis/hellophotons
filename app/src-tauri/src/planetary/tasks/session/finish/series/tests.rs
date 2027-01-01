mod recovery;

use super::*;
use animation::Position;

fn input(path: &Path, object: &str) -> Input {
    Input {
        path: path.to_owned(),
        object: object.into(),
        setup: "Montage non documenté".into(),
        filter: "Couleur".into(),
        swap: false,
        suggest_rgb: true,
        corrections: vec![],
        profile: None,
        options: None,
    }
}
fn options(percent: u8) -> Options {
    Options {
        selection: Selection {
            percent,
            include: vec![],
            exclude: vec![],
        },
        local: false,
        weighted: false,
    }
}
fn movie(ids: &[usize]) -> Movie {
    Movie {
        frames: ids
            .iter()
            .map(|&id| Position {
                id,
                clockwise_deg: None,
            })
            .collect(),
        author: "Essai P4".into(),
        annotated: true,
        fps: 3,
        times_verified: true,
        geometry_verified: true,
    }
}
fn synthetic(path: &Path, start: Option<u64>) {
    let mut data = b"LUCAM-RECORDER".to_vec();
    for v in [0u32, 0, 0, 64, 64, 8, 24] {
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
    if let Some(t) = start {
        for i in 0..24 {
            data.extend((t + i * 10000).to_le_bytes())
        }
    }
    fs::write(path, data).unwrap();
}

#[test]
fn cancelling_after_first_capture_keeps_a_reopenable_project() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("mono.ser");
    synthetic(&path, None);
    let pending = Arc::new(Mutex::new(None::<Job>));
    let stop = pending.clone();
    let job = Job::with_progress(move |fraction| {
        if fraction >= 0.5
            && let Some(j) = stop.lock().unwrap().take()
        {
            j.cancel();
        }
    });
    *pending.lock().unwrap() = Some(job.clone());
    let mut first = input(&path, "Mars");
    first.filter = "R".into();
    first.profile = Some(Profile {
        version: engine::Version::V2,
        details: [0.5, 25., 11., 1.],
        denoise: 0.,
        contrast: 0.,
    });
    let common = Profile {
        version: engine::Version::V1,
        details: [1.; 4],
        denoise: 0.1,
        contrast: 0.2,
    };
    let result = batch(
        dir.path(),
        vec![first, input(&path, "Mars")],
        options(50),
        Some(common),
        &job,
    )
    .unwrap();
    let index = Path::new(result["path"].as_str().unwrap());
    let mut doc = load(index).unwrap();
    assert!(doc.cancelled && doc.errors.is_empty());
    assert_eq!(doc.rows.len(), 1);
    let folder = index.parent().unwrap();
    assert!(!project_path(folder, 1).exists());
    let (_, recipe, _) = Root::decode(&fs::read(project_path(folder, 0)).unwrap()).unwrap();
    let Recipe { details, .. } = recipe;
    assert_eq!(recipe.version, engine::Version::V2);
    assert_eq!(details, [0.5, 25., 11., 1.]);
    let previous = fs::read(index).unwrap();
    doc.cancelled = false;
    let err = checkpoint(index, &mut doc, |file, bytes| {
        file.write_all(&bytes[..bytes.len() / 2])?;
        Err(std::io::ErrorKind::StorageFull.into())
    });
    assert_eq!(err.unwrap_err(), FULL);
    assert_eq!(fs::read(index).unwrap(), previous);
    assert!(load(index).unwrap().cancelled);
    assert_eq!(fs::read_dir(folder).unwrap().count(), 2);
    checkpoint(index, &mut doc, Write::write_all).unwrap();
    assert!(!load(index).unwrap().cancelled);
}

#[test]
fn batch_times_errors_offline_animation_and_refusals() {
    let dir = tempfile::tempdir().unwrap();
    let file = |s: &str| dir.path().join(s);
    let epoch = 621_355_968_000_000_000;
    synthetic(&file("a.ser"), Some(epoch));
    synthetic(&file("b.ser"), Some(epoch + 20_000_000));
    synthetic(&file("c.ser"), None);
    let mut a = input(&file("a.ser"), "Mars");
    a.options = Some(options(100));
    a.corrections.push(Correction {
        field: "utcOffsetTicks".into(),
        original: Some("0".into()),
        value: "-10000000".into(),
        reason: "Horloge de test".into(),
    });
    let inputs = vec![
        input(&file("b.ser"), "Mars"),
        input(&file("absent.ser"), "Mars"),
        a,
        input(&file("c.ser"), "Mars"),
        input(&file("a.ser"), "Jupiter"),
    ];
    let report = batch(dir.path(), inputs, options(50), None, &Job::new()).unwrap();
    let path = Path::new(report["path"].as_str().unwrap());
    let doc = load(path).unwrap();
    assert_eq!(doc.errors, vec![(1, CHANGED.to_owned())]);
    assert_eq!(doc.rows.iter().map(|r| r.id).collect::<Vec<_>>(), [4, 2, 0, 3]);
    let row = &doc.rows[1];
    let utc = row.dates.as_ref().unwrap();
    assert_eq!(utc.first, "1969-12-31T23:59:59.0000000Z");
    assert_eq!(utc.mean, "1969-12-31T23:59:59.0115000Z");
    assert_eq!((row.count, doc.rows[2].count), (24, 12));
    assert!(doc.rows[3].dates.is_none());
    for name in ["a.ser", "b.ser", "c.ser"] {
        fs::remove_file(file(name)).unwrap()
    }
    let export = |m: Movie| m.export(path, &file("test.png"), &Job::new());
    for (ids, error) in [
        ([2, 3], "missingSeriesTime"),
        ([2, 2], "duplicateCapture"),
        ([0, 2], "overlappingCaptures"),
        ([4, 0], "differentSeries"),
    ] {
        assert_eq!(export(movie(&ids)).unwrap_err(), error);
    }
    let mut m = movie(&[2, 0]);
    m.times_verified = false;
    assert_eq!(export(m).unwrap_err(), "unconfirmedSeriesTime");
    let mut m = movie(&[2, 0]);
    m.frames[1].clockwise_deg = Some(12.);
    assert_eq!(export(m).unwrap_err(), "invalidSeriesGeometry");
    let job = Job::new();
    job.cancel();
    assert_eq!(
        movie(&[2, 0]).export(path, &file("test.png"), &job).unwrap_err(),
        "cancelled"
    );
    assert!(!file("test.png").exists());
    export(movie(&[2, 0])).unwrap();
    let result = fs::read(file("test.png")).unwrap();
    assert!(export(movie(&[2, 0])).is_err());
    assert_eq!(result, fs::read(file("test.png")).unwrap());
    let mut reader = png::Decoder::new(std::io::Cursor::new(result)).read_info().unwrap();
    assert_eq!(reader.info().animation_control.unwrap().num_frames, 2);
    let mut rgb = vec![0; reader.output_buffer_size().unwrap()];
    reader.next_frame(&mut rgb).unwrap();
    let control = reader.info().frame_control.unwrap();
    assert_eq!((control.delay_num, control.delay_den), (1, 3));
    let before = rgb.clone();
    reader.next_frame(&mut rgb).unwrap();
    assert_ne!(before, rgb);
    let mut plain = movie(&[2, 0]);
    plain.annotated = false;
    plain.fps = 6;
    plain.export(path, &file("plain.png"), &Job::new()).unwrap();
    let data = fs::read(file("plain.png")).unwrap();
    let mut reader = png::Decoder::new(std::io::Cursor::new(data)).read_info().unwrap();
    let side = (2 * doc.rows[1].half.max(doc.rows[2].half)) as u32;
    assert_eq!((reader.info().width, reader.info().height), (side, side));
    for _ in 0..2 {
        reader.next_frame(&mut rgb).unwrap();
        assert_eq!(reader.info().frame_control.unwrap().delay_den, 6);
    }
    reader.finish().unwrap();
    let proof: Value = serde_json::from_str(&reader.info().utf8_text[0].get_text().unwrap()).unwrap();
    assert_eq!(proof["captures"][0]["dates"]["mean"], utc.mean);
    fs::write(project_path(path.parent().unwrap(), 0), b"broken").unwrap();
    assert_eq!(movie(&[2, 0]).preview(path, 0, &Job::new()).unwrap_err(), CHANGED);
    assert!(movie(&[2, 0]).preview(path, 2, &Job::new()).is_ok());
}

// Six extraits consécutifs disjoints. Copie exacte des octets et des ticks
// d'origine. Ne jamais présenter ces extraits comme six vidéos indépendantes.
fn slices(path: &Path, dir: &Path) -> Vec<PathBuf> {
    let mut f = File::open(path).unwrap();
    let mut head = [0u8; 178];
    f.read_exact(&mut head).unwrap();
    let number = |i: usize| u32::from_le_bytes(head[i..i + 4].try_into().unwrap()) as usize;
    assert_eq!((number(18), number(34), number(38)), (8, 8, 1200));
    let stride = number(26) * number(30);
    head[38..42].copy_from_slice(&200u32.to_le_bytes());
    head[162..].fill(0);
    (0..6)
        .map(|i| {
            let p = dir.join(format!("part-{}.ser", i + 1));
            let mut out = File::create_new(&p).unwrap();
            out.write_all(&head).unwrap();
            for (start, n) in [
                (178 + i * 200 * stride, 200 * stride),
                (178 + 1200 * stride + i * 1600, 1600),
            ] {
                f.seek(std::io::SeekFrom::Start(start as u64)).unwrap();
                assert_eq!(std::io::copy(&mut (&mut f).take(n as u64), &mut out).unwrap(), n as u64);
            }
            p
        })
        .collect()
}

#[test]
#[ignore = "Nécessite le corpus P0 et les trois rapports natifs P3"]
fn planetary_p4_review() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/diagnostics");
    let out = base.join("planetary-p4");
    fs::create_dir_all(&out).unwrap();
    let mut cases = Vec::new();
    let mut archived = vec![];
    for (id, object, filename, author) in [
        ("jup", "Jupiter", "jupiter-robin-1200.ser", "Robin Glover"),
        ("sat", "Saturne", "corpus/saturn-borodog-1200.ser", "Borodog"),
        ("mars", "Mars", "corpus/mars-borodog-1200.ser", "Borodog"),
    ] {
        let report: Value =
            serde_json::from_slice(&fs::read(base.join(format!("planetary-p3/native-{id}.json"))).unwrap()).unwrap();
        for v in [&report["session"], &report["writes"]["save"]] {
            archived.push(input(Path::new(v.as_str().unwrap()), object));
        }
        let scratch = tempfile::tempdir_in(&out).unwrap();
        let paths = slices(&base.join("planetary-p0").join(filename), scratch.path());
        let inputs = paths.iter().rev().map(|p| input(p, object)).collect();
        let profile = Profile {
            version: engine::Version::V1,
            details: [1.2, 2.4, 1.35, 0.32],
            denoise: 0.65,
            contrast: 0.12,
        };
        let result = batch(&out, inputs, options(25), Some(profile), &Job::new()).unwrap();
        drop(scratch);
        let path = Path::new(result["path"].as_str().unwrap());
        let doc = load(path).unwrap();
        assert!(doc.errors.is_empty(), "{:?}", doc.errors);
        let ids = doc.rows.iter().map(|r| r.id).collect::<Vec<_>>();
        assert_eq!(ids, [5, 4, 3, 2, 1, 0]);
        let mut m = movie(&ids);
        m.author = author.into();
        let images = ids
            .iter()
            .map(|&i| m.preview(path, i, &Job::new()).unwrap()["preview"].clone())
            .collect::<Vec<_>>();
        let target = path.with_file_name("animation.png");
        m.export(path, &target, &Job::new()).unwrap();
        eprintln!(
            "{object} · {} · {} poses",
            path.display(),
            doc.rows.iter().map(|r| r.count).sum::<usize>()
        );
        cases.push(
            json!({"id":id,"original":filename,"folder":path.parent().unwrap().file_name().unwrap().to_str(),
            "object":object,"author":author,"rows":doc.rows,"images":images}),
        );
    }
    let originals: Vec<_> = archived.iter().map(|item| item.path.clone()).collect();
    let report = batch(&out, archived, options(25), None, &Job::new()).unwrap();
    let index = Path::new(report["path"].as_str().unwrap());
    let doc = load(index).unwrap();
    assert_eq!(doc.rows.len(), 6);
    for row in &doc.rows {
        if originals[row.id].extension().unwrap() == "hellophotons" {
            let (_, recipe, passes) = Root::decode(&fs::read(&originals[row.id]).unwrap()).unwrap();
            let (_, after, n) =
                Root::decode(&fs::read(project_path(index.parent().unwrap(), row.id)).unwrap()).unwrap();
            assert_eq!((recipe, passes), (after, n));
        }
    }
    for pair in doc.rows.as_chunks::<2>().0 {
        assert_eq!(pair[0].dates, pair[1].dates);
        let ids = [pair[0].id, pair[1].id];
        assert_eq!(
            movie(&ids)
                .export(index, &out.join("duplicate.png"), &Job::new())
                .unwrap_err(),
            "duplicateCapture"
        );
    }
    fs::write(out.join("cases.json"), serde_json::to_vec(&cases).unwrap()).unwrap();
}

#[test]
fn compose_mono_series_to_rgb_fits_with_verified_geometry() {
    let dir = tempfile::tempdir().unwrap();
    let job = Job::new();
    let inputs = ["R", "V", "B"]
        .into_iter()
        .enumerate()
        .map(|(i, f)| {
            let path = dir.path().join(format!("{f}.ser"));
            synthetic(&path, Some(638_713_702_242_561_773 + i as u64 * 1_000_000_000));
            let mut v = input(&path, "Jupiter");
            v.filter = f.into();
            v
        })
        .collect();
    let report = batch(dir.path(), inputs, options(50), None, &job).unwrap();
    let path = Path::new(report["path"].as_str().unwrap());
    let mut frames = composition::measure(path, &[0, 1, 2], &job).unwrap();
    assert_eq!(
        composition::measure(path, &[0, 0], &job).unwrap_err(),
        "duplicateCapture"
    );
    for (id, frame) in frames.as_array_mut().unwrap().iter_mut().enumerate() {
        frame["geometry"]["northDeg"] = json!(0.);
        frame["geometry"]["jupiter"] = json!({"westDeg":id,"latitudeDeg":2.});
    }
    let v = json!({"frames":frames,"referenceId":1,"timesVerified":true,"resolutionVerified":true,"geometryVerified":true,"rgb":true,"stableDisk":true,"calibration":"Test synthétique"});
    let run = |cfg: Value, dest: Option<&Path>| {
        serde_json::from_value::<composition::Composition>(cfg)
            .unwrap()
            .run(path, dest, &job)
    };
    let preview = run(v.clone(), None).unwrap();
    let dest = dir.path().join("rgb.fits");
    let export = run(v.clone(), Some(&dest)).unwrap();
    assert_eq!(export["preview"], preview["preview"]);
    assert!(run(v.clone(), Some(&dest)).is_err());
    let bytes = fs::read(dest).unwrap();
    let fits = hp_io::read_sensor_fits(&bytes).unwrap();
    assert_eq!(fits.image.channels(), 3);
    assert!(fits.image.data()[0].is_nan());
    assert!(fits.image.plane(1)[fits.image.plane_len() / 2 + fits.image.width() / 2].is_finite());
    let encoded: String = bytes
        .as_chunks::<80>()
        .0
        .iter()
        .take_while(|line| !line.starts_with(b"END "))
        .filter(|line| line.starts_with(b"HP0"))
        .map(|line| std::str::from_utf8(&line[..]).unwrap().split('\'').nth(1).unwrap())
        .collect();
    assert_eq!(
        serde_json::from_slice::<Value>(&STANDARD.decode(encoded).unwrap()).unwrap(),
        export["proof"]
    );
    for (key, error) in [
        ("timesVerified", "unconfirmedSeriesTime"),
        ("geometryVerified", "invalidSeriesGeometry"),
        ("resolutionVerified", "invalidSeriesGeometry"),
        ("stableDisk", "movingFeatures"),
        ("rgb", "differentSeries"),
    ] {
        let mut bad = v.clone();
        bad[key] = json!(false);
        assert_eq!(run(bad, None).unwrap_err(), error);
    }
    let mut bad = v.clone();
    bad["frames"][0]["meanUtc"] = json!("unrelated");
    assert_eq!(run(bad, None).unwrap_err(), CHANGED);
    let mut rigid = v.clone();
    for frame in rigid["frames"].as_array_mut().unwrap() {
        frame["geometry"]["jupiter"] = Value::Null;
    }
    let out = run(rigid, None).unwrap();
    assert_eq!(out["proof"]["planetaryDerotation"], false);
    assert_ne!(out["preview"], preview["preview"]);
}
