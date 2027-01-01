//! Adaptateur du CLI RC Astro installé par l'utilisateur.
use hp_core::UiMessage;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use hp_core::{Image, Job, ProcessError};
use hp_external::{Executable, Format, Runner, Workspace};
use serde::{Deserialize, Serialize};

const CLI: Executable = Executable {
    name: if cfg!(windows) { "rc-astro.exe" } else { "rc-astro" },
};

pub(crate) fn executable_matches(path: &Path) -> bool {
    CLI.matches(path)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cli {
    pub path: PathBuf,
    pub version: Option<String>,
}

#[derive(Clone, Serialize)]
pub struct ToolStatus {
    pub available: bool,
    pub message: String,
    #[serde(rename = "messageInfo")]
    pub message_info: UiMessage,
}

#[derive(Clone, Serialize)]
pub struct Status {
    pub path: Option<PathBuf>,
    pub version: Option<String>,
    pub noise: ToolStatus,
    pub optics: ToolStatus,
    pub stars: ToolStatus,
}

impl Default for Status {
    fn default() -> Self {
        Self::unavailable(
            None,
            UiMessage::new("external.rcAstro.checking", "Recherche du CLI RC Astro…"),
        )
    }
}

impl Status {
    fn unavailable(path: Option<PathBuf>, message: UiMessage) -> Self {
        let tool = ToolStatus {
            available: false,
            message: message.to_string(),
            message_info: message,
        };
        Self {
            path,
            version: None,
            noise: tool.clone(),
            optics: tool.clone(),
            stars: tool,
        }
    }

    pub fn cli(&self, tool: Tool) -> Option<Cli> {
        let available = match tool {
            Tool::Noise => self.noise.available,
            Tool::Correct | Tool::Sharpen(_) => self.optics.available,
            Tool::Stars => self.stars.available,
        };
        let path = self.path.clone().filter(|_| available)?;
        Some(Cli {
            path,
            version: self.version.clone(),
        })
    }
}

pub(crate) fn candidates() -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if cfg!(target_os = "macos") {
        candidates.extend(
            [
                "/Applications/RC-Astro/CLI/rc-astro",
                "/usr/local/bin/rc-astro",
                "/opt/homebrew/bin/rc-astro",
            ]
            .map(PathBuf::from),
        );
    } else if cfg!(windows) {
        for var in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
            if let Some(base) = std::env::var_os(var) {
                candidates.push(PathBuf::from(&base).join("RC-Astro").join("CLI").join(CLI.name));
                candidates.push(
                    PathBuf::from(base)
                        .join("Programs")
                        .join("RC-Astro")
                        .join("CLI")
                        .join(CLI.name),
                );
            }
        }
    } else {
        candidates.extend(["/usr/local/bin/rc-astro", "/usr/bin/rc-astro"].map(PathBuf::from));
        if let Some(home) = std::env::var_os("HOME") {
            candidates.push(PathBuf::from(home).join(".local/bin/rc-astro"));
        }
    }
    CLI.candidates(candidates)
}

fn locate() -> Option<PathBuf> {
    candidates().into_iter().find(|path| CLI.matches(path))
}

/// Chemin enregistré avant que le choix dans la fenêtre du système ne vaille accord.
pub(crate) fn unchosen(path: PathBuf) -> Status {
    Status::unavailable(
        Some(path),
        UiMessage::new(
            "external.rcAstro.chooseAgain",
            "Choisis à nouveau ce programme pour l’utiliser.",
        ),
    )
}

#[derive(Clone, Copy, PartialEq, Eq, serde::Deserialize, Serialize)]
pub struct Sharpen {
    pub stars: u8,
    pub details: u8,
}

impl Sharpen {
    pub fn validate(self) -> Result<(), UiMessage> {
        if self.stars > 70 || self.details > 100 {
            return Err(UiMessage::new(
                "error.optics.sharpnessRange",
                "Netteté hors plage (étoiles 0 à 70 %, objet 0 à 100 %).",
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
pub enum Tool {
    Noise,
    Correct,
    Sharpen(Sharpen),
    Stars,
}

impl Tool {
    fn command(self) -> &'static str {
        match self {
            Self::Noise => "nxt",
            Self::Correct | Self::Sharpen(_) => "bxt",
            Self::Stars => "sxt",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Noise => "NoiseXTerminator",
            Self::Correct | Self::Sharpen(_) => "BlurXTerminator",
            Self::Stars => "StarXTerminator",
        }
    }
}

pub fn probe(path: Option<PathBuf>) -> Status {
    let Some(path) = path.or_else(locate) else {
        return Status::unavailable(
            None,
            UiMessage::new("external.rcAstro.missing", "CLI RC Astro introuvable."),
        );
    };
    if !CLI.matches(&path) {
        return Status::unavailable(
            Some(path),
            UiMessage::new(
                "external.rcAstro.pathMissing",
                "Exécutable rc-astro introuvable à cet emplacement.",
            ),
        );
    }
    let (noise, noise_version) = probe_tool(&path, Tool::Noise);
    let (optics, optics_version) = probe_tool(&path, Tool::Correct);
    let (stars, stars_version) = probe_tool(&path, Tool::Stars);
    Status {
        path: Some(path),
        version: noise_version.or(optics_version).or(stars_version),
        noise,
        optics,
        stars,
    }
}

fn probe_tool(path: &Path, tool: Tool) -> (ToolStatus, Option<String>) {
    let response = (|| {
        let work = Workspace::new().ok()?;
        let mut command = Command::new(path);
        command.args(["--no-banner", "--json", tool.command(), "--license"]);
        let result = work
            .execute(command, &Job::new(), Duration::from_secs(8), |_| {})
            .ok()?;
        let value: serde_json::Value = serde_json::from_slice(&result.stdout).ok()?;
        let version = value["cliVersion"].as_str().map(str::to_owned);
        Some((value["license"]["valid"].as_bool(), version))
    })();
    let (valid, version) = response.unwrap_or_default();
    let message = match valid {
        Some(true) => UiMessage::new("external.rcAstro.licenceActive", "Disponible · licence active."),
        Some(false) => UiMessage::new("external.rcAstro.licenceInactive", "Licence à activer dans RC Astro."),
        None => UiMessage::new(
            "external.rcAstro.checkFailed",
            "Vérification impossible. Vérifie l’installation ou la version du CLI.",
        ),
    };
    (
        ToolStatus {
            available: valid == Some(true),
            message: message.to_string(),
            message_info: message,
        },
        version,
    )
}

pub fn run(img: &Image, cli: &Cli, intensity: u8, job: &Job, runner: &Runner) -> Result<Image, ProcessError> {
    run_tool(img, cli, Tool::Noise, intensity, job, runner, BlurOptions::default())
}

#[derive(Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct BlurOptions {
    pub preserve_background: bool,
    pub protect_borders: bool,
    pub overlap: u8,
    pub automatic_psf: bool,
    pub psf_diameter: f32,
}
impl Default for BlurOptions {
    fn default() -> Self {
        Self {
            preserve_background: true,
            protect_borders: true,
            overlap: (BLUR_OVERLAP * 100.0) as u8,
            automatic_psf: true,
            psf_diameter: 3.0,
        }
    }
}
impl BlurOptions {
    pub fn validate(self) -> Result<(), UiMessage> {
        if self.overlap > 50 || !self.psf_diameter.is_finite() || !(0.1..=8.0).contains(&self.psf_diameter) {
            Err(UiMessage::new(
                "error.optics.overlapPsfRange",
                "Recouvrement entre 0 et 50 %, PSF entre 0,1 et 8 pixels.",
            ))
        } else {
            Ok(())
        }
    }
}

/// Paramètres de raccord et de protection communs aux deux modes BXT.
pub const BLUR_OVERLAP: f32 = 0.5;
pub const BLUR_MARGIN: usize = 64;

fn mirror_margin(img: &Image, pad: usize, job: &Job) -> Result<Image, ProcessError> {
    let (w, h) = (img.width(), img.height());
    let (pw, ph) = (w + 2 * pad, h + 2 * pad);
    let mirror = |v: usize, n: usize| {
        let period = 2 * n as isize;
        let q = (v as isize - pad as isize).rem_euclid(period);
        if q < n as isize {
            q as usize
        } else {
            (period - 1 - q) as usize
        }
    };
    let mut out = Image::black(pw, ph, img.channels()).map_err(|e| ProcessError::Failed(e.to_string().into()))?;
    for c in 0..img.channels() {
        for y in 0..ph {
            job.step(0.0)?;
            let iy = mirror(y, h) * w;
            for x in 0..pw {
                out.plane_mut(c)[y * pw + x] = img.plane(c)[iy + mirror(x, w)];
            }
        }
    }
    Ok(out)
}

fn without_margin(img: &Image, w: usize, h: usize, pad: usize) -> Result<Image, ProcessError> {
    let mut out = Image::black(w, h, img.channels()).map_err(|e| ProcessError::Failed(e.to_string().into()))?;
    for c in 0..img.channels() {
        for y in 0..h {
            out.plane_mut(c)[y * w..(y + 1) * w]
                .copy_from_slice(&img.plane(c)[(y + pad) * img.width() + pad..(y + pad) * img.width() + pad + w]);
        }
    }
    Ok(out)
}

pub fn blur(img: &Image, cli: &Cli, sharp: Option<Sharpen>, job: &Job, runner: &Runner) -> Result<Image, ProcessError> {
    blur_with_options(img, cli, sharp, BlurOptions::default(), job, runner)
}
pub fn blur_with_options(
    img: &Image,
    cli: &Cli,
    sharp: Option<Sharpen>,
    options: BlurOptions,
    job: &Job,
    runner: &Runner,
) -> Result<Image, ProcessError> {
    options.validate().map_err(ProcessError::BadParams)?;
    if let Some(settings) = sharp {
        settings.validate().map_err(ProcessError::BadParams)?;
    }
    run_tool(
        img,
        cli,
        sharp.map_or(Tool::Correct, Tool::Sharpen),
        0,
        job,
        runner,
        options,
    )
}

pub fn remove_stars(img: &Image, cli: &Cli, job: &Job, runner: &Runner) -> Result<Image, ProcessError> {
    run_tool(img, cli, Tool::Stars, 0, job, runner, BlurOptions::default())
}

fn run_tool(
    img: &Image,
    cli: &Cli,
    tool: Tool,
    intensity: u8,
    job: &Job,
    runner: &Runner,
    options: BlurOptions,
) -> Result<Image, ProcessError> {
    let failed = |error| runner.fail(tool.name(), error);
    if !CLI.matches(&cli.path) {
        return Err(failed(hp_external::Error::Launch(std::io::ErrorKind::NotFound.into())));
    }
    job.step(0.0)?;
    if matches!(tool, Tool::Noise) && intensity == 0 {
        job.step(1.0)?;
        return Ok(img.clone());
    }
    let blur = matches!(tool, Tool::Correct | Tool::Sharpen(_));
    let extended = if blur && options.protect_borders {
        Some(mirror_margin(img, BLUR_MARGIN, job)?)
    } else {
        None
    };
    let work = Workspace::new().map_err(failed)?;
    let exchange = work
        .exchange(extended.as_ref().unwrap_or(img), Format::Xisf)
        .map_err(failed)?;
    job.step(0.1)?;
    let mut command = Command::new(&cli.path);
    command
        .args(["--no-banner", "--json", "--host", "HelloPhotons", tool.command()])
        .arg(&exchange.input);
    if matches!(tool, Tool::Noise) {
        let strength = format!("{:.2}", f32::from(intensity) / 100.0);
        command.args(["--denoise", &strength]);
    } else if matches!(tool, Tool::Correct) {
        command.arg("--correct-only");
    } else if let Tool::Sharpen(settings) = tool {
        command.args([
            "--sharpen-stars",
            &format!("{:.2}", f32::from(settings.stars) / 100.),
            "--sharpen-nonstellar",
            &format!("{:.2}", f32::from(settings.details) / 100.),
        ]);
    }
    if blur {
        command.args(["--overlap", &format!("{:.2}", f32::from(options.overlap) / 100.0)]);
        if matches!(tool, Tool::Sharpen(_)) {
            if options.automatic_psf {
                command.arg("--auto-nonstellar-psf");
            } else {
                command.args([
                    "--no-auto-nonstellar-psf",
                    "--nonstellar-diameter",
                    &options.psf_diameter.to_string(),
                ]);
            }
        }
    }
    command.args(["--depth", "32F", "--output"]).arg(&exchange.output);
    work.execute(command, job, hp_external::Deadline::image(img), |line| {
        if let Ok(value) = serde_json::from_slice::<serde_json::Value>(line)
            && value["event"] == "progress"
            && let Some(percent) = value["done"].as_f64()
        {
            let _ = job.step(0.10 + 0.80 * (percent as f32 / 100.0).clamp(0.0, 1.0));
        }
    })
    .map_err(failed)?;
    job.step(0.90)?;
    let result = exchange.read_result().map_err(failed)?;
    let result = if blur {
        let cropped = if options.protect_borders {
            without_margin(&result, img.width(), img.height(), BLUR_MARGIN)?
        } else {
            result
        };
        if options.preserve_background {
            hp_process::background_guard::preserve(img, &cropped, job)?
        } else {
            cropped
        }
    } else {
        result
    };
    job.step(1.0)?;
    Ok(result)
}

#[cfg(test)]
mod edge_tests {
    use super::*;
    #[test]
    fn mirrored_margin_repeats_safely_even_on_small_odd_images() {
        let input = Image::from_planes(3, 2, 1, vec![0.1, 0.2, 0.3, 0.4, 0.5, 0.6]).unwrap();
        let extended = mirror_margin(&input, 4, &Job::new()).unwrap();
        assert_eq!((extended.width(), extended.height()), (11, 10));
        assert_eq!(
            &extended.plane(0)[4 * 11..5 * 11],
            &[0.3, 0.3, 0.2, 0.1, 0.1, 0.2, 0.3, 0.3, 0.2, 0.1, 0.1]
        );
        assert_eq!(without_margin(&extended, 3, 2, 4).unwrap(), input);
    }

    #[test]
    #[cfg(unix)]
    fn bxt_cli_receives_safe_overlap_and_margin_without_changing_cropped_pixels() {
        use std::{fs, os::unix::fs::PermissionsExt};
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("rc-astro");
        let log = dir.path().join("args.json");
        let script = format!(
            r##"#!/usr/bin/env python3
import json,shutil,struct,sys,xml.etree.ElementTree as ET
args=sys.argv[1:]
src=args[args.index('bxt')+1]
with open(src,'rb') as f:
 f.read(8);n=struct.unpack('<I',f.read(4))[0];f.read(4);root=ET.fromstring(f.read(n))
 geometry=next(e.attrib['geometry'] for e in root.iter() if e.tag.endswith('Image'))
with open({:?},'w') as f:json.dump({{'args':args,'geometry':geometry}},f)
shutil.copyfile(src,args[args.index('--output')+1])
"##,
            log.to_string_lossy()
        );
        fs::write(&path, script).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        let image = Image::from_planes(33, 31, 1, vec![0.1; 33 * 31]).unwrap();
        let cli = Cli { path, version: None };
        let output = blur(&image, &cli, None, &Job::new(), &Runner::default()).unwrap();
        assert_eq!(output, image);
        let info: serde_json::Value = serde_json::from_slice(&fs::read(&log).unwrap()).unwrap();
        assert_eq!(info["geometry"], "161:159:1");
        let args: Vec<String> = serde_json::from_value(info["args"].clone()).unwrap();
        let index = args.iter().position(|v| v == "--overlap").unwrap();
        assert_eq!(args[index + 1].parse::<f32>().unwrap(), 0.5);
        assert!(args.contains(&"--correct-only".into()));
        let options = BlurOptions {
            preserve_background: false,
            protect_borders: false,
            overlap: 20,
            automatic_psf: false,
            psf_diameter: 2.4,
        };
        let raw = blur_with_options(
            &image,
            &cli,
            Some(Sharpen { stars: 30, details: 40 }),
            options,
            &Job::new(),
            &Runner::default(),
        )
        .unwrap();
        assert_eq!(raw, image);
        let info: serde_json::Value = serde_json::from_slice(&fs::read(&log).unwrap()).unwrap();
        assert_eq!(info["geometry"], "33:31:1");
        let args: Vec<String> = serde_json::from_value(info["args"].clone()).unwrap();
        assert!(args.contains(&"--no-auto-nonstellar-psf".to_owned()));
        let position = args.iter().position(|v| v == "--nonstellar-diameter").unwrap();
        assert_eq!(args[position + 1].parse::<f32>().unwrap(), 2.4);
        assert!(!args.contains(&"--correct-only".to_owned()));
        let position = args.iter().position(|v| v == "--overlap").unwrap();
        assert_eq!(args[position + 1].parse::<f32>().unwrap(), 0.2);
    }
}
