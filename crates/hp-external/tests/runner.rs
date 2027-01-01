use std::{io::Write, path::Path, process::Command, sync::Arc, thread, time::Duration};

use hp_core::{Image, Job};
use hp_external::{Error, Format, Workspace};

const FIXTURE: &str = "HP_EXTERNAL_TEST_FIXTURE";
const WAIT: Duration = Duration::from_secs(5);

#[test]
fn fixture() {
    let Ok(case) = std::env::var(FIXTURE) else { return };
    let input = std::env::var_os("HP_EXTERNAL_TEST_INPUT");
    let output = std::env::var_os("HP_EXTERNAL_TEST_OUTPUT");
    match case.as_str() {
        "invert" => {
            let input = input.unwrap();
            let output = output.unwrap();
            let mut image = hp_io::read_image(Path::new(&input)).unwrap().image;
            image.data_mut().iter_mut().for_each(|value| *value = 1.0 - *value);
            hp_io::save_image(Path::new(&output), &image, &[]).unwrap();
            println!("progress=100");
        }
        "slow" => {
            println!("started");
            std::io::stdout().flush().unwrap();
            thread::sleep(Duration::from_secs(20));
        }
        "progress" | "stuck" => {
            for i in 1..=12 {
                print!("step {}\r", if case == "progress" { i } else { 1 });
                std::io::stdout().flush().unwrap();
                thread::sleep(Duration::from_millis(70));
            }
        }
        "flood" => {
            eprintln!("{}", "x".repeat(500_000));
            println!("done");
        }
        "licence" => {
            eprint!("invalid license user=private@example.net");
            std::process::exit(7)
        }
        "missing-catalog" => std::process::exit(32),
        "fail" => std::process::exit(7),
        "fast-fail" => {
            eprint!("Failed to create MLModel");
            std::io::stderr().flush().unwrap();
            std::process::exit(7);
        }
        _ => panic!("cas de test inconnu"),
    }
}

#[test]
fn delivers_the_final_diagnostic_of_a_fast_failure_without_a_newline() {
    let work = Workspace::new().unwrap();
    let mut diagnostic = Vec::new();
    let result = work.execute(command("fast-fail"), &Job::new(), WAIT, |line| {
        diagnostic.extend_from_slice(line)
    });
    assert!(matches!(result, Err(Error::Exit(_))));
    assert!(String::from_utf8_lossy(&diagnostic).contains("Failed to create MLModel"));
}

fn command(case: &str) -> Command {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command.args(["--exact", "fixture", "--nocapture"]).env(FIXTURE, case);
    command
}

#[test]
fn exchanges_keep_the_sky_and_outliers_and_reject_nonfinite_pixels() {
    for format in [Format::LinearFits, Format::Fits, Format::Xisf] {
        let work = Workspace::new().unwrap();
        let mut image = Image::from_planes(2, 1, 3, vec![-0.001, 0.01, 0.013, 1.02, 0.015, 0.8]).unwrap();
        let exchange = work.exchange(&image, format).unwrap();
        std::fs::copy(&exchange.input, &exchange.output).unwrap();
        assert_eq!(exchange.read_result().unwrap(), image);
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            image.data_mut()[1] = bad;
            hp_io::save_image(&exchange.output, &image, &[]).unwrap();
            assert!(matches!(exchange.read_result(), Err(Error::Image(_))));
        }
    }
}

#[test]
fn exchanges_fits_and_xisf_and_reads_progress() {
    let image = Image::from_planes(2, 1, 1, vec![0.25, 0.75]).unwrap();
    for format in [Format::Fits, Format::Xisf] {
        let work = Workspace::new().unwrap();
        let directory = work.directory().to_owned();
        let exchange = work.exchange(&image, format).unwrap();
        let mut cli = command("invert");
        cli.env("HP_EXTERNAL_TEST_INPUT", &exchange.input)
            .env("HP_EXTERNAL_TEST_OUTPUT", &exchange.output);
        let mut progress = false;
        work.execute(cli, &Job::new(), WAIT, |line| {
            progress |= line == b"progress=100\n" || line == b"progress=100\r\n";
        })
        .unwrap();
        assert!(progress);
        assert_eq!(exchange.read_result().unwrap().data(), &[0.75, 0.25]);
        drop(work);
        assert!(!directory.exists());
    }
}

#[test]
fn distinguishes_missing_program_crash_and_timeout() {
    let work = Workspace::new().unwrap();
    let missing = Command::new(work.directory().join("missing-executable"));
    assert!(matches!(
        work.execute(missing, &Job::new(), WAIT, |_| {}),
        Err(Error::Launch(_))
    ));
    assert!(
        matches!(work.execute(command("fail"), &Job::new(), WAIT, |_| {}), Err(Error::Exit(status)) if status.code() == Some(7))
    );
    assert!(matches!(
        work.execute(command("slow"), &Job::new(), Duration::from_millis(100), |_| {}),
        Err(Error::Timeout(_))
    ));
}

#[test]
fn cancels_live_program_and_cleans_workspace() {
    let work = Workspace::new().unwrap();
    let directory = work.directory().to_owned();
    let job = Arc::new(Job::new());
    let signal = job.clone();
    let mut started = false;
    let result = work.execute(command("slow"), &job, WAIT, |line| {
        if line == b"started\n" || line == b"started\r\n" {
            started = true;
            signal.cancel();
        }
    });
    assert!(started);
    assert!(matches!(result, Err(Error::Cancelled)));
    drop(work);
    assert!(!directory.exists());
}

#[test]
fn inactivity_depends_on_new_progress_not_log_volume() {
    let work = Workspace::new().unwrap();
    let run = |case| {
        let job = Job::new();
        work.execute(
            command(case),
            &job,
            hp_external::Deadline::Idle(Duration::from_millis(500)),
            |line| {
                if let Some(step) = String::from_utf8_lossy(line).trim().strip_prefix("step ") {
                    job.step(step.parse::<f32>().unwrap() / 12.).unwrap();
                }
            },
        )
    };
    run("progress").unwrap();
    assert!(matches!(run("stuck"), Err(Error::Idle(_))));
    let output = work.execute(command("flood"), &Job::new(), WAIT, |_| {}).unwrap();
    assert_eq!(output.stderr.len(), 65536);
}

#[test]
fn failure_advice_is_specific_and_private() {
    let work = Workspace::new().unwrap();
    for (case, tool, code) in [
        ("licence", "RC Astro", "external.licence"),
        ("missing-catalog", "ASTAP", "external.astap.noCatalog"),
    ] {
        let error = work.execute(command(case), &Job::new(), WAIT, |_| {}).err().unwrap();
        let runner = hp_external::Runner::default();
        let _ = runner.fail(tool, error);
        let message = runner.diagnostic_message().unwrap();
        assert_eq!(message.code, code);
        assert!(!format!("{message:?} {:?}", runner.diagnostic()).contains("private@"));
    }
}
