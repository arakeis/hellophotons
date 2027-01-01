//! Détection et exécution des programmes externes, avec échanges d'images temporaires.
use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio},
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};

use hp_core::{Image, Job, ProcessError, UiMessage};

const POLL: Duration = Duration::from_millis(40);
const LOG_BYTES: u64 = 64 * 1024;

#[derive(Clone, Copy)]
pub struct Executable {
    pub name: &'static str,
}

impl Executable {
    pub fn matches(self, path: &Path) -> bool {
        path.is_absolute()
            && path.file_name().and_then(|name| name.to_str()).is_some_and(|name| {
                if cfg!(windows) {
                    name.eq_ignore_ascii_case(self.name)
                } else {
                    name == self.name
                }
            })
            && path.is_file()
    }

    /// Emplacements examinés par la détection automatique, dans l'ordre.
    pub fn candidates(self, known_locations: impl IntoIterator<Item = PathBuf>) -> Vec<PathBuf> {
        std::env::var_os("PATH")
            .iter()
            .flat_map(|path| std::env::split_paths(path))
            .map(|dir| dir.join(self.name))
            .chain(known_locations)
            .collect()
    }

    pub fn locate(self, known_locations: impl IntoIterator<Item = PathBuf>) -> Option<PathBuf> {
        self.candidates(known_locations)
            .into_iter()
            .find(|path| self.matches(path))
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("préparation des fichiers temporaires : {0}")]
    Workspace(io::Error),
    #[error("impossible de lancer le programme : {0}")]
    Launch(io::Error),
    #[error("arrêt du programme ({0})")]
    Exit(ExitStatus),
    #[error("délai de calcul dépassé après {0:?}")]
    Timeout(Duration),
    #[error("suivi du programme interrompu : {0}")]
    Wait(io::Error),
    #[error("calcul annulé")]
    Cancelled,
    #[error("image temporaire : {0}")]
    Image(String),
}

impl Error {
    fn code(&self) -> &'static str {
        match self {
            Self::Workspace(_) => "external.workspace",
            Self::Launch(_) => "external.launch",
            Self::Exit(_) => "external.exit",
            Self::Timeout(_) => "external.timeout",
            Self::Wait(_) => "external.wait",
            Self::Cancelled => "operation.cancelled",
            Self::Image(_) => "external.image",
        }
    }

    fn message(&self) -> &'static str {
        match self {
            Self::Workspace(_) => "Impossible de préparer les fichiers temporaires.",
            Self::Launch(_) => "Impossible de lancer le logiciel externe.",
            Self::Exit(_) => "Le logiciel externe s’est arrêté avant la fin.",
            Self::Timeout(_) => "Le logiciel externe n’a pas terminé dans le délai prévu.",
            Self::Wait(_) => "Le suivi du logiciel externe a été interrompu.",
            Self::Cancelled => "Calcul annulé.",
            Self::Image(_) => "L’échange d’image avec le logiciel externe a échoué.",
        }
    }
}

#[derive(Default)]
pub struct Runner {
    diagnostic: Mutex<Option<(String, UiMessage)>>,
}

impl Runner {
    pub fn diagnostic(&self) -> Option<String> {
        self.diagnostic
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
            .map(|(legacy, _)| legacy.clone())
    }

    pub fn diagnostic_message(&self) -> Option<UiMessage> {
        self.diagnostic
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
            .map(|(_, message)| message.clone())
    }

    /// Conserve un diagnostic préparé par l’appelant, sans recopier la sortie brute.
    pub fn record_diagnostic(&self, legacy: String, message: UiMessage) {
        *self
            .diagnostic
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some((legacy, message));
    }

    pub fn fail(&self, tool: &str, error: Error) -> ProcessError {
        if matches!(error, Error::Cancelled) {
            return ProcessError::Cancelled;
        }
        // Le détail local reste limité à la phase d'échec et au code système.
        // La sortie des licences peut contenir des identifiants de compte.
        let legacy = format!("{tool} · {error}");
        let message = UiMessage::new(error.code(), format!("{tool} · {}", error.message()))
            .arg("tool", tool)
            .detail(error);
        self.record_diagnostic(legacy, message.clone());
        ProcessError::Failed(message)
    }
}

pub struct Workspace(tempfile::TempDir);

#[derive(Clone, Copy)]
pub enum Format {
    Fits,
    /// Le logiciel renvoie les flottants dans la même unité que l'entrée.
    LinearFits,
    Xisf,
}

impl Format {
    fn extension(self) -> &'static str {
        match self {
            Self::Fits | Self::LinearFits => "fits",
            Self::Xisf => "xisf",
        }
    }
}

impl Workspace {
    pub fn new() -> Result<Self, Error> {
        tempfile::Builder::new()
            .prefix("hellophotons-external-")
            .tempdir()
            .map(Self)
            .map_err(Error::Workspace)
    }

    pub fn directory(&self) -> &Path {
        self.0.path()
    }

    pub fn exchange(&self, image: &Image, format: Format) -> Result<Exchange, Error> {
        let input = self.directory().join(format!("input.{}", format.extension()));
        let mut file = File::create(&input).map_err(Error::Workspace)?;
        match format {
            Format::Fits | Format::LinearFits => {
                hp_io::write_fits(&mut file, image, &[]).map_err(|error| Error::Image(error.to_string()))?
            }
            Format::Xisf => hp_io::write_xisf(&mut file, image, &[], hp_io::XisfOptions::default())
                .map_err(|error| Error::Image(error.to_string()))?,
        }
        Ok(Exchange {
            input,
            output: self.directory().join(format!("output.{}", format.extension())),
            dimensions: (image.width(), image.height(), image.channels()),
            format,
        })
    }

    /// Exécute sans shell et collecte des sorties bornées dans le dossier du calcul.
    /// Le rappel reçoit les lignes de sortie complètes au fur et à mesure.
    pub fn execute(
        &self,
        mut command: Command,
        job: &Job,
        timeout: Duration,
        mut on_line: impl FnMut(&[u8]),
    ) -> Result<Output, Error> {
        if job.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let stdout = self.directory().join("stdout.log");
        let stderr = self.directory().join("stderr.log");
        command
            .stdin(Stdio::null())
            .stdout(File::create(&stdout).map_err(Error::Workspace)?)
            .stderr(File::create(&stderr).map_err(Error::Workspace)?);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            command.process_group(0);
        }

        let mut log = File::open(&stdout).map_err(Error::Workspace)?;
        let mut errors = File::open(&stderr).map_err(Error::Workspace)?;
        let mut child = command.spawn().map_err(Error::Launch)?;
        let started = Instant::now();
        let mut pending = Vec::new();
        let mut pending_errors = Vec::new();
        loop {
            if job.is_cancelled() {
                stop(&mut child);
                return Err(Error::Cancelled);
            }
            if let Err(error) = read_progress(&mut log, &mut pending, &mut on_line)
                .and_then(|_| read_progress(&mut errors, &mut pending_errors, &mut on_line))
            {
                stop(&mut child);
                return Err(Error::Wait(error));
            }
            match child.try_wait() {
                Ok(Some(status)) => {
                    // Un arrêt rapide peut écrire son diagnostic entre la
                    // lecture précédente et try_wait. Livrer aussi sa dernière
                    // ligne, même sans retour à la ligne, avant de rendre l’erreur.
                    read_progress(&mut log, &mut pending, &mut on_line).map_err(Error::Wait)?;
                    read_progress(&mut errors, &mut pending_errors, &mut on_line).map_err(Error::Wait)?;
                    for remaining in [&pending, &pending_errors] {
                        if !remaining.is_empty() {
                            on_line(remaining);
                        }
                    }
                    return if status.success() {
                        Ok(Output {
                            stdout: tail(&stdout)?,
                            stderr: tail(&stderr)?,
                        })
                    } else {
                        Err(Error::Exit(status))
                    };
                }
                Ok(None) if started.elapsed() < timeout => thread::sleep(POLL),
                Ok(None) => {
                    stop(&mut child);
                    return Err(Error::Timeout(timeout));
                }
                Err(error) => {
                    stop(&mut child);
                    return Err(Error::Wait(error));
                }
            }
        }
    }
}

pub struct Output {
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

fn tail(path: &Path) -> Result<Vec<u8>, Error> {
    let mut file = File::open(path).map_err(Error::Workspace)?;
    let start = file
        .metadata()
        .map_err(Error::Workspace)?
        .len()
        .saturating_sub(LOG_BYTES);
    file.seek(SeekFrom::Start(start)).map_err(Error::Workspace)?;
    let mut bytes = Vec::new();
    file.take(LOG_BYTES).read_to_end(&mut bytes).map_err(Error::Workspace)?;
    Ok(bytes)
}

fn read_progress(file: &mut File, pending: &mut Vec<u8>, mut on_line: impl FnMut(&[u8])) -> io::Result<()> {
    file.take(LOG_BYTES).read_to_end(pending)?;
    let mut consumed = 0;
    for line in pending.split_inclusive(|&byte| byte == b'\n') {
        if !line.ends_with(b"\n") {
            break;
        }
        on_line(line);
        consumed += line.len();
    }
    pending.drain(..consumed);
    if pending.len() >= LOG_BYTES as usize {
        pending.clear();
    }
    Ok(())
}

fn stop(child: &mut Child) {
    #[cfg(unix)]
    {
        if let Ok(pid) = i32::try_from(child.id()) {
            // Le processus appartient à son propre groupe, créé ci-dessus.
            unsafe {
                libc::kill(-pid, libc::SIGKILL);
            }
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}

pub struct Exchange {
    pub input: PathBuf,
    pub output: PathBuf,
    dimensions: (usize, usize, usize),
    format: Format,
}

impl Exchange {
    pub fn read_result(&self) -> Result<Image, Error> {
        let file = match self.format {
            Format::LinearFits => {
                hp_io::read_linear_fits(&self.output).map_err(|error| Error::Image(error.to_string()))?
            }
            Format::Fits => hp_io::read_fits(&self.output).map_err(|error| Error::Image(error.to_string()))?,
            Format::Xisf => hp_io::read_xisf(&self.output).map_err(|error| Error::Image(error.to_string()))?,
        };
        let image = file.image;
        if (image.width(), image.height(), image.channels()) != self.dimensions {
            return Err(Error::Image("dimensions ou canaux modifiés par le logiciel".into()));
        }
        if file.scale.replaced_non_finite != 0 || image.data().iter().any(|value| !value.is_finite()) {
            return Err(Error::Image("pixels non finis dans le résultat".into()));
        }
        Ok(image)
    }
}
