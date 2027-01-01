//! Le même exécutable joue l’application, son lanceur et un enfant du lanceur.
//! Sans libtest, l’initialisation reçoit exactement les arguments de production.
use hp_core::Job;
use hp_external::{Error, Workspace};
use std::fs::{self, File};
use std::process::Command;
use std::time::{Duration, Instant};

fn child(role: &str) -> Command {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command.arg(role);
    command
}

fn until(mut ready: impl FnMut() -> bool) {
    let start = Instant::now();
    while !ready() {
        assert!(
            start.elapsed() < Duration::from_secs(8),
            "délai du contrôle de l’arbre de processus"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn main() {
    // Le processus de test principal ne modifie jamais le répertoire temporaire réel.
    let role = std::env::args().nth(1).unwrap_or_default();
    if std::env::var_os("HP_TEST_TREE").is_some() {
        hp_external::initialize();
        match role.as_str() {
            "restart" => return,
            "launcher" => {
                let status = child("worker").status().unwrap();
                panic!("arrêt prématuré du descendant {status}");
            }
            "worker" => {
                let lock = File::create_new("worker.lock").unwrap();
                lock.try_lock().unwrap();
                fs::write("ready", []).unwrap();
                println!("ready");
                std::thread::sleep(Duration::from_secs(15));
            }
            "cancel" | "crash" => {
                let work = Workspace::new().unwrap();
                fs::write(work.directory().join("input.fits"), [1]).unwrap();
                let job = Job::new();
                let result = work.execute(child("launcher"), &job, Duration::from_secs(12), |line| {
                    if role == "cancel" && line.starts_with(b"ready") {
                        job.cancel();
                    }
                });
                assert!(matches!(result, Err(Error::Cancelled)));
            }
            _ => panic!("rôle de test inconnu"),
        }
        return;
    }
    for case in ["cancel", "crash"] {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let host = |role| {
            let mut command = child(role);
            command
                .current_dir(&root)
                .env("HP_TEST_TREE", "1")
                .env("TMPDIR", &root)
                .env("TMP", &root)
                .env("TEMP", &root);
            command
        };
        let mut app = host(case).spawn().unwrap();
        until(|| root.join("ready").exists());
        let workspace = || {
            root.read_dir()
                .unwrap()
                .flatten()
                .any(|entry| entry.path().join("input.fits").exists())
        };
        if case == "crash" {
            assert!(workspace());
            assert!(host("restart").status().unwrap().success());
            assert!(workspace(), "le second lancement a effacé un échange actif");
            app.kill().unwrap();
            app.wait().unwrap();
        } else {
            assert!(app.wait().unwrap().success());
        }
        let lock = File::options().write(true).open(root.join("worker.lock")).unwrap();
        until(|| lock.try_lock().is_ok());
        if case == "crash" {
            assert!(host("restart").status().unwrap().success());
        }
        assert!(!workspace());
    }
}
