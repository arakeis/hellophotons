use super::*;
use std::io::{Seek, SeekFrom, Write};
use std::sync::Mutex;

fn write(path: &Path, kind: &str, w: usize, seconds: u32, camera: &str, gain: u32) {
    let mut image = Image::black(w, 96, 1).unwrap();
    image.data_mut().fill(0.2);
    save_fits(
        path,
        &image,
        &[
            ("IMAGETYP", quoted(kind)),
            ("INSTRUME", quoted(camera)),
            ("EXPTIME", seconds.to_string()),
            ("GAIN", gain.to_string()),
        ],
    )
    .unwrap();
}

fn run(project: &[PathBuf], lib: &Path, index: &Path) -> Inventory {
    scan_indexed(project, &[lib.to_owned()], Some(index), &|_| Ok(()), &|_, _| {}).unwrap()
}

#[test]
fn rejects_by_header_but_keeps_all_sensors_unknowns_and_dark_flat_candidates() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let lib = dir.join("library");
    fs::create_dir(&lib).unwrap();
    let index = dir.join("cache/catalog.json");
    let a = dir.join("light_a.fit");
    let b = dir.join("light_b.fit");
    write(&a, "Light", 128, 120, "A", 40);
    write(&b, "Light", 160, 60, "B", 40);
    for (name, kind, width, time, camera, gain) in [
        ("other-layout", "Dark", 210, 120, "A", 40),
        ("other-camera", "Dark", 128, 120, "C", 40),
        ("wrong-time", "Dark", 128, 300, "A", 40),
        ("gain-override", "Dark", 128, 120, "A", 41),
        ("unnamed", "Dark", 128, 120, "", 40),
        ("second-camera", "Master Dark", 160, 60, "B", 40),
        ("short", "Dark", 128, 2, "A", 40),
        ("short-2", "Dark Flat", 128, 2, "A", 40),
        ("z-flat", "Flat", 128, 2, "A", 40),
        ("offset", "Bias", 128, 0, "A", 40),
    ] {
        write(&lib.join(format!("{name}.fts")), kind, width, time, camera, gain);
    }
    let truncated = lib.join("broken.fit");
    write(&truncated, "Dark", 210, 120, "C", 40);
    fs::OpenOptions::new()
        .write(true)
        .open(&truncated)
        .unwrap()
        .set_len(3000)
        .unwrap();
    let trace = Mutex::new(vec![]);
    let progress = |e: ProgressEvent<'_>| -> Result<()> {
        if let ProgressData::Inventory { source, elapsed_ms, .. } = e.data {
            trace.lock().unwrap().push((e.n, e.total, source, elapsed_ms));
        }
        Ok(())
    };
    let inv = scan_indexed(&[a, b], std::slice::from_ref(&lib), Some(&index), &progress, &|_, _| {}).unwrap();
    let mut names: Vec<_> = inv.frames.iter().filter(|f| f.library).map(Frame::name).collect();
    names.sort();
    assert_eq!(
        names,
        [
            "gain-override.fts",
            "offset.fts",
            "second-camera.fts",
            "short-2.fts",
            "short.fts",
            "unnamed.fts",
            "z-flat.fts"
        ]
    );
    assert_eq!(inv.issues.len(), 1);
    assert_eq!(inv.issues[0].path, truncated);
    for name in ["other-layout", "other-camera", "wrong-time"] {
        let path = lib.join(format!("{name}.fts"));
        assert!(cache::lookup(&path).is_none());
    }
    let events = trace.into_inner().unwrap();
    assert_eq!(events[0].0, 0);
    assert_ne!(events[0].2, events[2].2);
    assert!(events.windows(2).all(|p| p[0].0 <= p[1].0 && p[0].3 <= p[1].3));
    assert_eq!((events.last().unwrap().0, events.last().unwrap().1), (13, 13));
    // Un autre projet et une inspection sans brutes doivent retrouver les images écartées.
    let c = dir.join("light_c.fit");
    write(&c, "Light", 210, 120, "A", 40);
    let next = run(&[c], &lib, &index);
    assert!(
        next.frames
            .iter()
            .any(|f| f.name() == "other-layout.fts" && f.metrics.is_some())
    );
    assert_eq!(run(&[], &lib, &index).frames.len(), 10);
}

#[test]
fn persistent_index_rechecks_measurements_after_restart_and_recovers_from_damage() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let file = dir.join("dark.fit");
    let index = dir.join("index.json");
    write(&file, "Dark", 128, 30, "A", 40);
    let first = run(&[], &file, &index).frames.remove(0);
    let original = fs::read(&index).unwrap();
    let measured = serde_json::from_slice::<serde_json::Value>(&original).unwrap();
    assert_eq!(measured["entries"][file.to_str().unwrap()]["frame"]["hash"], first.hash);
    cache::forget(&file);
    assert_eq!(run(&[], &file, &index).frames, std::slice::from_ref(&first));
    assert_eq!(fs::read(&index).unwrap(), original);
    assert!(cache::tile(&first).is_some());
    cache::forget(&file);
    let mut f = fs::OpenOptions::new().write(true).open(&file).unwrap();
    let modified = f.metadata().unwrap().modified().unwrap();
    f.seek(SeekFrom::Start(first.bytes / 2)).unwrap();
    f.write_all(&[0x01]).unwrap();
    f.set_modified(modified).unwrap();
    drop(f);
    let changed = run(&[], &file, &index).frames.remove(0);
    assert_ne!(first.hash, changed.hash);
    assert!(first.load().is_err());
    assert_eq!(changed.hash, file_hash(&file).unwrap());
    cache::forget(&file);
    fs::write(&index, b"{").unwrap();
    assert_eq!(run(&[], &file, &index).frames, std::slice::from_ref(&changed));
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&fs::read(&index).unwrap()).unwrap()["version"],
        1
    );
    // L’index est facultatif, même si sa destination n’est pas un dossier.
    assert_eq!(run(&[], &file, &index.join("cache")).frames, [changed]);
}

#[test]
fn index_never_restores_removed_files_or_commits_an_interrupted_scan() {
    let temp = tempfile::tempdir().unwrap();
    let lib = temp.path().join("library");
    fs::create_dir(&lib).unwrap();
    let index = temp.path().join("index.json");
    let old = lib.join("old.fit");
    write(&old, "Dark", 128, 120, "A", 40);
    let inv = run(&[], &lib, &index);
    let before = fs::read(&index).unwrap();
    fs::remove_file(&old).unwrap();
    let new = lib.join("new.fit");
    write(&new, "Dark", 128, 30, "B", 40);
    let stop = |e: ProgressEvent<'_>| -> Result<()> {
        if e.n == 1 {
            return Err("interrompu".into());
        }
        Ok(())
    };
    assert!(scan_indexed(&[], std::slice::from_ref(&lib), Some(&index), &stop, &|_, _| {}).is_err());
    assert_eq!(fs::read(&index).unwrap(), before);
    let next = run(&[], &lib, &index);
    assert_eq!(next.frames.len(), 1);
    assert_ne!(next.frames[0].hash, inv.frames[0].hash);
    assert!(!fs::read_to_string(&index).unwrap().contains("old.fit"));
}
