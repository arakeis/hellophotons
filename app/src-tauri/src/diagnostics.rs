//! Journal local borné. Ni les chemins, ni le texte d'une erreur, ni les
//! réglages du projet ne traversent la frontière du journal.
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::panic::Location;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{SyncSender, sync_channel};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::ipc::{Invoke, InvokeBody};
use tauri::{Emitter, Manager};

const MAX_LOG: u64 = 256 * 1024;
const RECENT: usize = 96;
const KEEP_BEFORE_RESTART: usize = 24;
const LOG: &str = "hellophotons.log";
const PREVIOUS: &str = "hellophotons.1.log";
const PANIC: &str = "last-panic.log";
static CHANNEL: OnceLock<SyncSender<Work>> = OnceLock::new();
static DROPPED: AtomicUsize = AtomicUsize::new(0);
static COMMANDS: OnceLock<Vec<&'static str>> = OnceLock::new();

// Même liste que le routeur Tauri. Une requête inconnue ne pourra jamais
// injecter son nom (fourni par la fenêtre) dans le journal.
macro_rules! logged_handler {
    ($($($name:ident)::+ $(=> $alias:literal)?),+ $(,)?) => {
        $crate::diagnostics::trace(
            tauri::generate_handler![$($($name)::+),+],
            &[$($crate::diagnostics::logged_handler!(@name $($name)::+ $(=> $alias)?)),+],
        )
    };
    (@name $($name:ident)::+ => $alias:literal) => { $alias };
    (@name $prefix:ident::$($name:ident)::+) => { $crate::diagnostics::logged_handler!(@name $($name)::+) };
    (@name $name:ident) => { stringify!($name) };
}
pub(crate) use logged_handler;

pub(crate) fn trace<R: tauri::Runtime>(
    handler: impl Fn(Invoke<R>) -> bool,
    names: &'static [&'static str],
) -> impl Fn(Invoke<R>) -> bool {
    COMMANDS.get_or_init(|| {
        names
            .iter()
            .map(|name| name.strip_suffix("_ipc").unwrap_or(name))
            .collect()
    });
    move |invoke| {
        let msg = &invoke.message;
        if msg.command() != "diagnostic_event" {
            let args = match msg.payload() {
                InvokeBody::Json(value) => value,
                InvokeBody::Raw(_) => &serde_json::Value::Null,
            };
            record(Event::command(msg.command(), args));
        }
        handler(invoke)
    }
}

fn command_name(name: &str) -> &'static str {
    COMMANDS
        .get()
        .and_then(|names| names.iter().copied().find(|&n| n == name))
        .unwrap_or("unknown")
}

fn operation(op: &str) -> Option<&'static str> {
    [
        "scan",
        "trail",
        "thumbnail",
        "changes",
        "apply",
        "calibration",
        "prepare",
        "alignment",
        "run",
        "report",
        "save",
        "load",
        "verify",
        "export",
    ]
    .into_iter()
    .find(|&known| known == op)
}

// Certaines commandes exécutent une seule étape et ne reçoivent donc pas
// son numéro dans leurs paramètres.
fn fixed_step(name: &str) -> Option<u8> {
    Some(match name {
        "open_image" | "confirm_identification" => 1,
        "graxpert_gradient" | "gradient_view" => 3,
        "color_view" | "calibrate_gaia" => 4,
        "prepare_sharp" | "render_sharp" => 5,
        "prepare_noise" | "render_noise" | "assess_noise" | "preview_noise" | "noise_preview_ready" => 6,
        "restart_stretch" => 7,
        "separate_stars" | "star_preview_ready" => 8,
        "prepare_boost" => 9,
        "prepare_finish_preview" | "export_image" => 10,
        "correct_optics" | "optics_preview_ready" => 11,
        "dust_search" | "dust_edit" | "dust_close" | "dust_share" => 12,
        _ => return None,
    })
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum Frontend {
    Error { class: ErrorClass, line: u32, column: u32 },
    Rejection { class: ErrorClass },
    Refused { command: String },
}

#[derive(Serialize, Deserialize)]
pub(crate) enum ErrorClass {
    TypeError,
    ReferenceError,
    SyntaxError,
    RangeError,
    URIError,
    Error,
    Other,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
enum Event {
    Start,
    Command {
        command: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        step: Option<u8>,
        #[serde(skip_serializing_if = "Option::is_none")]
        operation: Option<String>,
    },
    Frontend {
        issue: Frontend,
    },
    Panic {
        file: String,
        line: u32,
    },
    LockRecovered {
        file: String,
        line: u32,
    },
}

impl Event {
    fn command(name: &str, args: &serde_json::Value) -> Self {
        let step = args
            .get("step")
            .and_then(|s| s.as_u64())
            .filter(|n| (1..=12).contains(n))
            .map(|n| n as u8)
            .or_else(|| fixed_step(name));
        let op = if name == "stack_task" {
            args.pointer("/request/op").and_then(|v| v.as_str()).and_then(operation)
        } else {
            None
        };
        Self::Command {
            command: command_name(name).into(),
            step,
            operation: op.map(String::from),
        }
    }

    // Revérifier les anciennes lignes avant copie, y compris si un autre
    // programme a modifié le fichier depuis le dernier lancement.
    fn sanitize(&mut self) {
        match self {
            Self::Command {
                command, operation: op, ..
            } => {
                *command = command_name(command).into();
                *op = op.as_deref().and_then(operation).map(String::from);
            }
            Self::Frontend {
                issue: Frontend::Refused { command },
            } => *command = command_name(command).into(),
            Self::Panic { file, .. } | Self::LockRecovered { file, .. } => *file = module_name(file).into(),
            _ => {}
        }
    }
}

fn module_name(path: &str) -> &str {
    path.rsplit(['/', '\\'])
        .next()
        .filter(|s| {
            s.len() <= 48
                && s.strip_suffix(".rs").is_some_and(|stem| {
                    stem.bytes()
                        .all(|b| b.is_ascii_lowercase() || b == b'_' || b.is_ascii_digit())
                })
        })
        .unwrap_or("rust")
}

#[derive(Serialize, Deserialize)]
struct Record {
    ms: u64,
    #[serde(flatten)]
    event: Event,
}

impl Record {
    fn now(event: Event) -> Self {
        let ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        Self { ms, event }
    }

    fn line(&self) -> String {
        let mut line = serde_json::to_string(self).unwrap_or_default();
        line.push('\n');
        line
    }
}

enum Work {
    Record(Record),
    Copy(tauri::AppHandle),
}

fn record(event: Event) {
    if let Some(tx) = CHANNEL.get()
        && tx.try_send(Work::Record(Record::now(event))).is_err()
    {
        DROPPED.fetch_add(1, Ordering::Relaxed);
    }
}

#[track_caller]
pub(crate) fn lock_recovered() {
    let source = Location::caller();
    record(Event::LockRecovered {
        file: module_name(source.file()).into(),
        line: source.line(),
    });
}

#[tauri::command]
pub(crate) fn diagnostic_event(mut issue: Frontend) {
    if let Frontend::Refused { command } = &mut issue {
        if command == "diagnostic_event" {
            return;
        }
        *command = command_name(command).into();
    }
    record(Event::Frontend { issue });
}

fn open(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.append(true).create(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

struct RollingFile {
    dir: PathBuf,
    file: Option<File>,
    bytes: u64,
}

impl RollingFile {
    fn new(dir: PathBuf) -> io::Result<Self> {
        fs::create_dir_all(&dir)?;
        let file = open(&dir.join(LOG))?;
        let bytes = file.metadata()?.len();
        Ok(Self {
            dir,
            file: Some(file),
            bytes,
        })
    }

    fn append(&mut self, line: &str) -> io::Result<()> {
        if self.bytes.saturating_add(line.len() as u64) > MAX_LOG {
            self.file.take();
            fs::rename(self.dir.join(LOG), self.dir.join(PREVIOUS))?;
            self.file = Some(open(&self.dir.join(LOG))?);
            self.bytes = 0;
        }
        self.file
            .as_mut()
            .ok_or_else(|| io::Error::other("journal indisponible"))?
            .write_all(line.as_bytes())?;
        self.bytes += line.len() as u64;
        Ok(())
    }
}

fn previous(path: &Path, max: u64) -> VecDeque<String> {
    let mut lines = VecDeque::new();
    let mut bytes = Vec::new();
    if let Ok(file) = File::open(path)
        && file.take(max).read_to_end(&mut bytes).is_ok()
    {
        for line in bytes.split(|&v| v == b'\n').rev() {
            if let Ok(mut entry) = serde_json::from_slice::<Record>(line) {
                entry.event.sanitize();
                lines.push_front(entry.line());
                if lines.len() == RECENT {
                    break;
                }
            }
        }
    }
    lines
}

struct Journal {
    file: Option<RollingFile>,
    recent: VecDeque<String>,
    kept: usize,
    dir: Option<PathBuf>,
}

impl Journal {
    fn new(dir: Option<PathBuf>) -> Self {
        let mut recent = VecDeque::new();
        if let Some(path) = &dir {
            recent.extend(previous(&path.join(PREVIOUS), MAX_LOG));
            recent.extend(previous(&path.join(LOG), MAX_LOG));
            recent.drain(..recent.len().saturating_sub(KEEP_BEFORE_RESTART));
        }
        let file = dir.clone().and_then(|p| RollingFile::new(p).ok());
        Self {
            file,
            kept: recent.len(),
            recent,
            dir,
        }
    }

    fn push(&mut self, entry: Record) {
        let line = entry.line();
        if let Some(file) = &mut self.file
            && file.append(&line).is_err()
        {
            self.file = None;
        }
        if self.recent.len() == RECENT {
            // Autoriser la copie après relance, même si les premiers rendus
            // de la nouvelle session produisent déjà beaucoup de lignes.
            self.recent.remove(self.kept);
        }
        self.recent.push_back(line);
    }

    fn report(&self) -> String {
        let mut output = format!(
            "HelloPhotons {} / {} {} / log={} / dropped={}\n",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            std::env::consts::ARCH,
            if self.file.is_some() { "disk" } else { "memory" },
            DROPPED.load(Ordering::Relaxed)
        );
        if let Some(dir) = &self.dir
            && let Some(panic) = previous(&dir.join(PANIC), 1024).back()
        {
            output.push_str(panic);
        }
        for line in &self.recent {
            output.push_str(line);
        }
        output
    }
}

// Le crochet n'attend ni le fil de journalisation, ni un verrou du projet.
// Un seul fichier de secours remplacé à chaque panique, même avant un abandon.
fn write_panic(dir: &Path, location: Option<&Location<'_>>) {
    let (file, line) = location
        .map(|p| (module_name(p.file()), p.line()))
        .unwrap_or(("rust", 0));
    let entry = Record::now(Event::Panic {
        file: file.into(),
        line,
    });
    if let Ok(mut tmp) = tempfile::NamedTempFile::new_in(dir)
        && tmp.write_all(entry.line().as_bytes()).is_ok()
    {
        let _ = tmp.persist(dir.join(PANIC));
    }
}

fn install_hook(path: PathBuf) {
    let _ = fs::create_dir_all(&path);
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        write_panic(&path, info.location());
        previous(info);
    }));
}

// Installer le crochet avant la construction de la fenêtre et le chargement de main.ts.
pub(crate) fn plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri::plugin::Builder::new("diagnostics")
        .js_init_script(include_str!("diagnostics.js"))
        .setup(|app, _| {
            install(app);
            Ok(())
        })
        .build()
}

fn install(app: &tauri::AppHandle) {
    let dir = match std::env::var_os("HP_AUTOTEST") {
        Some(report) => Path::new(&report).parent().map(|d| d.join("test-logs")),
        None => app.path().app_log_dir().ok(),
    };
    if let Some(path) = dir.clone() {
        install_hook(path);
    }
    let (tx, rx) = sync_channel(256);
    let _ = CHANNEL.set(tx);
    let _ = std::thread::Builder::new().name("diagnostics".into()).spawn(move || {
        let mut log = Journal::new(dir);
        // Le propriétaire de la sélection doit rester vivant sous Linux.
        let mut clipboard = None;
        log.push(Record::now(Event::Start));
        while let Ok(work) = rx.recv() {
            match work {
                Work::Record(entry) => log.push(entry),
                Work::Copy(app) => {
                    if clipboard.is_none() {
                        clipboard = arboard::Clipboard::new().ok();
                    }
                    let copied = clipboard.as_mut().is_some_and(|cb| cb.set_text(log.report()).is_ok());
                    let _ = app.emit("diagnostics-copied", copied);
                }
            }
        }
    });
}

pub(crate) fn menu(app: &tauri::AppHandle, event: tauri::menu::MenuEvent) {
    if event.id().as_ref() == "copy-diagnostic"
        && !CHANNEL
            .get()
            .is_some_and(|tx| tx.try_send(Work::Copy(app.clone())).is_ok())
    {
        let _ = app.emit("diagnostics-copied", false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn commands() {
        COMMANDS.get_or_init(|| vec!["run_step", "stack_task", "save_project", "separate_stars"]);
    }

    #[test]
    fn only_known_operations_and_step_numbers_reach_disk_and_clipboard() {
        commands();
        let dir = tempfile::tempdir().unwrap();
        let mut log = Journal::new(Some(dir.path().into()));
        let data = json!({
            "step": 7, "path": "/private/secret.fits", "params": {"token": "secret"},
            "request": {"op": "run", "plan": "secret"}
        });
        for name in ["run_step", "stack_task", "secret"] {
            log.push(Record::now(Event::command(name, &data)));
        }
        log.push(Record::now(Event::command(
            "separate_stars",
            &json!({"engine": "secret"}),
        )));
        let malicious = json!({"request": {"op":"secret"}, "step": 1000});
        log.push(Record::now(Event::command("stack_task", &malicious)));
        let disk = fs::read_to_string(dir.path().join(LOG)).unwrap();
        let clip = log.report();
        assert_eq!(disk.lines().count(), 5);
        for text in [disk, clip] {
            assert!(text.contains(r#""command":"run_step","step":7"#));
            assert!(text.contains(r#""command":"separate_stars","step":8"#));
            assert!(text.contains(r#""operation":"run""#));
            assert!(!text.contains("secret") && !text.contains(r#""step":1000"#));
        }
    }

    #[test]
    fn restart_does_not_copy_free_text_or_untrusted_fields() {
        commands();
        let dir = tempfile::tempdir().unwrap();
        let raw = r#"secret
{"ms":11,"event":"command","command":"save_project","args":"secret"}
{"ms":12,"event":"frontend","issue":{"kind":"refused","command":"secret"}}
{"ms":13,"event":"panic","file":"/private/secret/file.rs","line":2}
{"ms":14,"event":"command","command":"secret","operation":"secret"}
{"ms":15,"event":"frontend","issue":{"kind":"error","class":"TypeError","line":3,"column":19,"message":"secret"}}
"#;
        fs::write(dir.path().join(LOG), raw).unwrap();
        let clip = Journal::new(Some(dir.path().into())).report();
        assert!(clip.contains("save_project") && clip.contains("file.rs") && clip.contains("TypeError"));
        assert!(!clip.contains("secret") && !clip.contains("/private/"));
    }

    #[test]
    fn rolling_files_and_clipboard_stay_bounded() {
        let dir = tempfile::tempdir().unwrap();
        let mut log = Journal::new(Some(dir.path().into()));
        for ms in 0..20_000 {
            log.push(Record {
                ms,
                event: Event::Start,
            });
        }
        let size = |name| fs::metadata(dir.path().join(name)).unwrap().len();
        assert!(size(LOG) <= MAX_LOG && size(PREVIOUS) <= MAX_LOG);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
        let mut reopened = Journal::new(Some(dir.path().into()));
        for _ in 0..2 * RECENT {
            reopened.push(Record::now(Event::Start));
        }
        let clip = reopened.report();
        assert_eq!(clip.lines().count(), 1 + RECENT);
        assert!(clip.contains(r#""ms":19999"#));
    }

    #[test]
    fn unavailable_log_directory_keeps_the_memory_report() {
        let not_dir = tempfile::NamedTempFile::new().unwrap();
        let mut log = Journal::new(Some(not_dir.path().into()));
        log.push(Record::now(Event::Start));
        assert!(log.report().contains("log=memory"));
        assert!(log.report().contains("start"));
    }

    #[test]
    fn panic_record_is_independent_of_the_queue_and_survives_restart() {
        // Le crochet est global au processus. L'isoler des autres tests qui
        // provoquent eux aussi des paniques contrôlées.
        const CHILD: &str = "HP_TEST_PANIC_DIR";
        if let Some(path) = std::env::var_os(CHILD) {
            install_hook(path.into());
            let _ = std::panic::catch_unwind(|| panic!("secret /private/object.fits"));
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        write_panic(dir.path(), None);
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "diagnostics::tests::panic_record_is_independent_of_the_queue_and_survives_restart",
            ])
            .env(CHILD, dir.path())
            .output()
            .unwrap();
        assert!(output.status.success());
        let log = Journal::new(Some(dir.path().into()));
        let report = log.report();
        assert_eq!(report.matches(r#""event":"panic""#).count(), 1);
        assert!(report.contains("diagnostics.rs"));
        assert!(!report.contains("src/") && !report.contains("secret"));
        assert!(!fs::read_to_string(dir.path().join(PANIC)).unwrap().contains("secret"));
    }
}
