//! Détection et exécution des programmes externes, avec échanges d'images temporaires.
mod process_tree;
mod workspace;
use std::{
    fs::File,
    io::{self, Read},
    path::{Path, PathBuf},
    process::{Command, ExitStatus, Stdio},
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};
pub use workspace::initialize;

use hp_core::{Image, Job, ProcessError, UiMessage};

const POLL: Duration = Duration::from_millis(40);
const LOG_BYTES: usize = 64 * 1024;

/// Les sondes et le solveur restent bornés. Un traitement peut durer tant qu’il progresse.
#[derive(Clone, Copy)]
pub enum Deadline {
    Total(Duration),
    Idle(Duration),
}

impl From<Duration> for Deadline {
    fn from(limit: Duration) -> Self {
        Self::Total(limit)
    }
}

impl Deadline {
    pub fn image(image: &Image) -> Self {
        // Marge pour un modèle CPU silencieux, sans prétendre prédire sa durée.
        let mp = (image.plane_len() as u64).div_ceil(1_000_000);
        Self::Idle(Duration::from_secs((mp * 120).clamp(1800, 7200)))
    }
}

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
    #[error("arrêt du programme ({0}) · {1}")]
    Reported(ExitStatus, &'static str),
    #[error("absence de progression pendant {0:?}")]
    Idle(Duration),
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
            Self::Exit(_) | Self::Reported(..) => "external.exit",
            Self::Idle(_) => "external.idle",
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
            Self::Exit(_) | Self::Reported(..) => "Le logiciel externe s’est arrêté avant la fin.",
            Self::Idle(_) => "Aucune progression détectée. Vérifie le moteur choisi et les ressources disponibles.",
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
        let (code, reason) = diagnostic(tool, &error).unwrap_or_else(|| (error.code(), error.message()));
        let message = UiMessage::new(code, format!("{tool} · {reason}"))
            .arg("tool", tool)
            .detail(error);
        self.record_diagnostic(legacy, message.clone());
        ProcessError::Failed(message)
    }
}

// N’exposer que des causes reconnues. Les sorties de licence, chemins et identifiants
// ne sont jamais incorporés aux messages, même quand le programme échoue.
fn diagnostic(tool: &str, error: &Error) -> Option<(&'static str, &'static str)> {
    let (status, cause) = match error {
        Error::Exit(s) => (s, None),
        Error::Reported(s, cause) => (s, Some(*cause)),
        _ => return None,
    };
    Some(match (tool, status.code(), cause) {
        ("ASTAP", Some(1), _) => (
            "external.astap.noSolution",
            "Champ non reconnu. Vérifie le pointage et le champ de la photo.",
        ),
        ("ASTAP", Some(2), _) => (
            "external.astap.fewStars",
            "Trop peu d’étoiles détectées. Essaie une pose plus nette ou plus longue.",
        ),
        ("ASTAP", Some(16), _) => (
            "external.astap.input",
            "Lecture de la photo impossible. Vérifie le fichier FITS.",
        ),
        ("ASTAP", Some(32), _) => (
            "external.astap.noCatalog",
            "Catalogue d’étoiles absent. Télécharge le catalogue adapté au champ.",
        ),
        ("ASTAP", Some(33), _) => (
            "external.astap.catalog",
            "Catalogue d’étoiles illisible. Vérifie son accès ou télécharge-le à nouveau.",
        ),
        ("ASTAP", Some(34), _) => (
            "external.astap.write",
            "Écriture impossible. Vérifie les droits et l’espace libre.",
        ),
        (_, _, Some("memory")) => (
            "external.memory",
            "Mémoire insuffisante. Ferme les applications inutilisées ou réduis la taille de l’image.",
        ),
        (_, _, Some("space")) => (
            "external.space",
            "Espace temporaire insuffisant. Libère de l’espace sur le disque système.",
        ),
        (_, _, Some("model")) => (
            "external.model",
            "Modèle introuvable. Vérifie les modèles installés dans le logiciel.",
        ),
        (_, _, Some("permission")) => (
            "external.permission",
            "Accès refusé. Vérifie les autorisations du logiciel et du dossier temporaire.",
        ),
        (_, _, Some("licence")) => (
            "external.licence",
            "Licence inactive. Vérifie l’activation dans le logiciel.",
        ),
        _ => return None,
    })
}

fn failure(status: ExitStatus, output: &Output) -> Error {
    for log in [&output.stderr, &output.stdout] {
        let text = String::from_utf8_lossy(log).to_ascii_lowercase();
        for (cause, patterns) in [
            (
                "memory",
                &["out of memory", "cannot allocate memory", "memoryerror", "bad_alloc"][..],
            ),
            (
                "space",
                &["no space left on device", "disk full", "not enough space on the disk"],
            ),
            (
                "model",
                &[
                    "model file missing",
                    "model not found",
                    "model file not found",
                    "no model found",
                ],
            ),
            ("permission", &["permission denied", "access is denied"]),
            (
                "licence",
                &["license expired", "invalid license", "license not activated"],
            ),
        ] {
            if patterns.iter().any(|s| text.contains(s)) {
                return Error::Reported(status, cause);
            }
        }
    }
    Error::Exit(status)
}

pub struct Workspace(workspace::Directory);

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
        workspace::Directory::new().map(Self).map_err(Error::Workspace)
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
        timeout: impl Into<Deadline>,
        mut on_line: impl FnMut(&[u8]),
    ) -> Result<Output, Error> {
        if job.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let timeout = timeout.into();
        command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut tree = process_tree::Tree::spawn(&mut command).map_err(Error::Launch)?;
        let (tx, rx) = std::sync::mpsc::sync_channel(8);
        // Une sortie très bavarde ne peut remplir ni le disque ni la mémoire.
        for (stream, mut reader) in [
            (0, Box::new(tree.child.stdout.take().unwrap()) as Box<dyn Read + Send>),
            (1, Box::new(tree.child.stderr.take().unwrap()) as Box<dyn Read + Send>),
        ] {
            let tx = tx.clone();
            thread::Builder::new()
                .name("hp-external-log".into())
                .spawn(move || {
                    let mut buf = [0; 8192];
                    loop {
                        match reader.read(&mut buf) {
                            Ok(0) => break,
                            Ok(n) => {
                                if tx.send(Ok((stream, buf[..n].to_vec()))).is_err() {
                                    break;
                                }
                            }
                            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                            Err(e) => {
                                let _ = tx.send(Err(e));
                                break;
                            }
                        }
                    }
                })
                .map_err(Error::Wait)?;
        }
        drop(tx);
        let mut logs = [Log::default(), Log::default()];
        let mut last = Instant::now();
        let mut progress = job.progress();
        let mut closed = false;
        let status = loop {
            if job.is_cancelled() {
                return Err(Error::Cancelled);
            }
            if let Some(status) = tree.child.try_wait().map_err(Error::Wait)? {
                break status;
            }
            if closed {
                thread::sleep(POLL)
            } else {
                match rx.recv_timeout(POLL) {
                    Ok(chunk) => {
                        let (i, bytes) = chunk.map_err(Error::Wait)?;
                        logs[i].push(&bytes, &mut on_line);
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => closed = true,
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                }
            }
            if matches!(timeout, Deadline::Idle(_)) && job.progress() > progress {
                progress = job.progress();
                last = Instant::now();
            }
            match timeout {
                Deadline::Total(limit) if last.elapsed() >= limit => return Err(Error::Timeout(limit)),
                Deadline::Idle(limit) if last.elapsed() >= limit => return Err(Error::Idle(limit)),
                _ => {}
            }
        };
        // Fermer aussi les descendants qui détiendraient les tubes après la fin du lanceur.
        drop(tree);
        let drained = Instant::now();
        while let Some(left) = Duration::from_secs(2).checked_sub(drained.elapsed()) {
            let Ok(chunk) = rx.recv_timeout(left) else { break };
            let (i, bytes) = chunk.map_err(Error::Wait)?;
            logs[i].push(&bytes, &mut on_line);
        }
        for log in &logs {
            if !log.pending.is_empty() {
                on_line(&log.pending)
            }
        }
        if job.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let [stdout, stderr] = logs;
        let output = Output {
            stdout: stdout.tail,
            stderr: stderr.tail,
        };
        if status.success() {
            Ok(output)
        } else {
            Err(failure(status, &output))
        }
    }
}

pub struct Output {
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

#[derive(Default)]
struct Log {
    tail: Vec<u8>,
    pending: Vec<u8>,
}

impl Log {
    fn push(&mut self, bytes: &[u8], on_line: &mut impl FnMut(&[u8])) {
        self.tail.extend_from_slice(bytes);
        self.tail.drain(..self.tail.len().saturating_sub(LOG_BYTES));
        // Des barres de progression réécrivent leur ligne avec un retour chariot seul.
        for part in bytes.split_inclusive(|&b| matches!(b, b'\r' | b'\n')) {
            if self.pending.ends_with(b"\r") && part != b"\n" {
                on_line(&self.pending);
                self.pending.clear();
            }
            self.pending.extend_from_slice(part);
            if part.ends_with(b"\n") {
                on_line(&self.pending);
                self.pending.clear();
            } else if self.pending.len() >= LOG_BYTES {
                self.pending.clear();
            }
        }
    }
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
