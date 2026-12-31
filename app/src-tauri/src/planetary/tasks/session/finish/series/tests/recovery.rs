//! Qualification de la reprise réelle en complément des erreurs injectées.
use super::*;
use std::process::Command;

const EPOCH: u64 = 621_355_968_000_000_000;

#[test]
fn reopen_after_process_exit() {
    const CHILD: &str = "HP_P5_EXIT_AFTER_CAPTURE";
    if let Some(path) = std::env::var_os(CHILD) {
        let out = PathBuf::from(path);
        let inputs = ["a.ser", "b.ser"].map(|name| input(&out.join(name), "Mars"));
        let job = Job::with_progress(|p| {
            if p >= 0.5 {
                // Sans annulation, retour de batch() ni exécution des destructeurs.
                std::process::exit(87);
            }
        });
        batch(&out, inputs.into(), options(50), None, &job).unwrap();
        panic!("le processus aurait dû quitter après la première prise");
    }

    let dir = tempfile::tempdir().unwrap();
    let out = dir.path();
    let first = out.join("a.ser");
    let second = out.join("b.ser");
    synthetic(&first, Some(EPOCH));
    synthetic(&second, Some(EPOCH + 20_000_000));
    let name = concat!(module_path!(), "::reopen_after_process_exit");
    let status = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", name.split_once("::").unwrap().1])
        .env(CHILD, out)
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(87));
    let folder = fs::read_dir(out)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.is_dir())
        .unwrap();
    let index = folder.join(INDEX);
    let doc = load(&index).unwrap();
    assert!(doc.cancelled && doc.errors.is_empty());
    assert_eq!(doc.rows.len(), 1);
    assert!(!project_path(&folder, 1).exists());
    fs::remove_file(first).unwrap();
    let before = movie(&[0]).preview(&index, 0, &Job::new()).unwrap();

    // Recomposer avec le premier projet autonome et uniquement le SER restant.
    let inputs = vec![input(&project_path(&folder, 0), "Mars"), input(&second, "Mars")];
    let report = batch(out, inputs, options(50), None, &Job::new()).unwrap();
    let new_index = Path::new(report["path"].as_str().unwrap());
    let resumed = load(new_index).unwrap();
    assert!(!resumed.cancelled && resumed.errors.is_empty());
    assert_eq!(resumed.rows.len(), 2);
    assert_eq!(movie(&[0, 1]).preview(new_index, 0, &Job::new()).unwrap(), before);
    assert!(load(&index).unwrap().cancelled);
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "Crée, remplit et éjecte une image disque temporaire de 64 Mio avec hdiutil"]
fn full_then_missing_volume() {
    use std::os::unix::fs::MetadataExt;

    struct Mount(PathBuf);
    impl Drop for Mount {
        fn drop(&mut self) {
            let status = Command::new("hdiutil")
                .args(["detach", "-quiet"])
                .arg(&self.0)
                .status()
                .unwrap();
            assert!(status.success());
        }
    }

    let dir = tempfile::tempdir().unwrap();
    let out = dir.path();
    let disk = out.join("scratch.dmg");
    let volume = out.join("mount");
    fs::create_dir(&volume).unwrap();
    assert!(
        Command::new("hdiutil")
            .args(["create", "-quiet", "-size", "64m", "-fs", "HFS+", "-volname", "HP-P5"])
            .arg(&disk)
            .status()
            .unwrap()
            .success()
    );
    assert!(
        Command::new("hdiutil")
            .args(["attach", "-quiet", "-nobrowse", "-mountpoint"])
            .arg(&volume)
            .arg(&disk)
            .status()
            .unwrap()
            .success()
    );
    let mount = Mount(volume.clone());
    assert_ne!(volume.metadata().unwrap().dev(), out.metadata().unwrap().dev());

    let source = volume.join("capture.ser");
    synthetic(&source, Some(EPOCH));
    let inputs = || vec![input(&source, "Mars")];
    let run = |dest| batch(dest, inputs(), options(50), None, &Job::new()).unwrap();
    let local = run(out);
    let offline = Path::new(local["path"].as_str().unwrap());
    let expected = movie(&[0]).preview(offline, 0, &Job::new()).unwrap();
    let remote = run(&volume);
    let index = Path::new(remote["path"].as_str().unwrap());
    let saved = fs::read(index).unwrap();
    let mut doc = load(index).unwrap();
    let folder = index.parent().unwrap();
    let project = fs::read(project_path(folder, 0)).unwrap();

    // L'écriture reste bornée même si le montage ne correspond pas au volume attendu.
    let filler = volume.join("fill");
    let mut file = File::create_new(&filler).unwrap();
    let result = (0..=16384).try_for_each(|_| file.write_all(&[0x5a; 4096]));
    assert_eq!(result.unwrap_err().kind(), std::io::ErrorKind::StorageFull);
    drop(file);
    let copy = project_path(folder, 1);
    assert_eq!(publish(&copy, "hellophotons", project.clone()).unwrap_err(), FULL);
    assert!(!copy.exists());
    assert_eq!(checkpoint(index, &mut doc, Write::write_all).unwrap_err(), FULL);
    assert_eq!(fs::read(index).unwrap(), saved);
    assert_eq!(fs::read_dir(folder).unwrap().count(), 2);
    fs::remove_file(filler).unwrap();
    publish(&copy, "hellophotons", project).unwrap();
    checkpoint(index, &mut doc, Write::write_all).unwrap();
    assert_eq!(movie(&[0]).preview(index, 0, &Job::new()).unwrap(), expected);

    drop(mount);
    assert!(!source.exists());
    let unavailable = run(out);
    assert_eq!(unavailable["series"]["errors"], json!([[0, CHANGED]]));
    assert_eq!(movie(&[0]).preview(offline, 0, &Job::new()).unwrap(), expected);
}
