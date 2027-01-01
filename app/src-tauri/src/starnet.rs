//! Détection du CLI autonome, provenance de ses conditions et accord local.
use crate::locks::{RecoverMutex, RecoverRwLock};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use hp_core::Job;
use hp_external::{Executable, Workspace};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Manager, State};

use crate::AppState;

const EXE: Executable = Executable {
    name: if cfg!(windows) { "starnet2.exe" } else { "starnet2" },
};
const VERSION: &str = "2.6.2";
const BUILD: &str = "0242";
const REVISION: &str = "2026-09-07";
const TERMS_SHA: &str = "0c94b892390f7a24c3717ed2169537443009ce5ea9e4727c20ab8060b36dbb6b";
const TERMS_LIMIT: u64 = 120_000;

// Archives contrôlées contre latest.json de l’éditeur. Épingler la copie applicable,
// car le flux ne fournit que la dernière version, pas l’historique des conditions.
struct Archive {
    stem: &'static str,
    bytes: u64,
    sha: &'static str,
}

const MAC_ARM: Archive = Archive {
    stem: "starnet2_macos-arm64_2.6.2-0242_COREML_arm64_cli",
    bytes: 127_977_753,
    sha: "dfeb471e983a9de1233b439a8c56d3e373ed26e37c85aababe737187d164d20f",
};
const MAC_X64: Archive = Archive {
    stem: "starnet2_macos-x64_2.6.2-0242_ORT_x64_cli",
    bytes: 151_943_354,
    sha: "e0af667ae9d1a0e6d869d5fdef1738aa2c9077dc62bcbada706a88d9cc6a524a",
};
const WINDOWS: Archive = Archive {
    stem: "starnet2_win_2.6.2-0242_ORT_x64_cli",
    bytes: 192_822_891,
    sha: "fbd5c7bdbbbee0cdbabf101b2c7ac2af3d33e3c477f9585f38f98b882f1551a0",
};
const LINUX: Archive = Archive {
    stem: "starnet2_linux_2.6.2-0242_ORT_x64_cli",
    bytes: 151_481_786,
    sha: "066a7683f0321ae8400d3bc1023a48747ac228e1d14e76b5d39c4e48cbce4920",
};

#[derive(Clone)]
pub(crate) struct Installation {
    pub path: PathBuf,
    model: &'static str,
    version: String,
    build: String,
    archive: Option<&'static Archive>,
    binary_sha: String,
}

impl Installation {
    pub fn version(&self) -> String {
        format!("{} ({})", self.version, self.build)
    }

    pub fn key(&self) -> String {
        format!(
            "{}:{}:{}:{}:{TERMS_SHA}",
            self.path.display(),
            self.version,
            self.build,
            self.binary_sha
        )
    }

    fn models_present(&self) -> bool {
        let bin = self.path.parent().expect("chemin absolu");
        let found = |dir: &Path| {
            let path = dir.join(self.model);
            let file = if self.model.ends_with(".mlpackage") {
                path.join("Manifest.json")
            } else {
                path
            };
            file.metadata().is_ok_and(|meta| meta.is_file() && meta.len() > 0)
        };
        found(bin) || found(&bin.join("lib")) || install_library(bin).is_some_and(|lib| found(&lib))
    }

    fn terms(&self, root: Option<&Path>) -> Result<String, TermsError> {
        // La copie locale et le téléchargement sont propres au paquet identifié.
        resolve_terms(&self.path, self.archive.and(root))
    }

    pub fn still_valid(&self, root: Option<&Path>) -> bool {
        self.models_present()
            && sha_file(&self.path).is_ok_and(|sha| sha == self.binary_sha)
            && self.terms(root).is_ok()
    }
}

fn install_library(bin: &Path) -> Option<PathBuf> {
    if cfg!(windows) {
        (bin.file_name()?.eq_ignore_ascii_case("bin") && bin.parent()?.file_name()?.eq_ignore_ascii_case("StarNet2"))
            .then(|| bin.parent().unwrap().join("lib/starnet2"))
    } else if bin == Path::new("/usr/local/bin") || bin == Path::new("/usr/bin") {
        Some(bin.parent()?.join("lib/starnet2"))
    } else {
        None
    }
}

fn sha_file(path: &Path) -> io::Result<String> {
    let mut sha = Sha256::new();
    io::copy(&mut File::open(path)?, &mut sha)?;
    Ok(format!("{:x}", sha.finalize()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
enum Condition {
    Missing,
    Unchosen,
    Unsupported,
    Incomplete,
    Unverified,
    Pending,
    Changed,
    Ready,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    condition: Condition,
    path: Option<PathBuf>,
    version: Option<String>,
    sxt: bool,
    terms: Option<Terms>,
    accepted_at: Option<u64>,
    download_bytes: Option<u64>,
    issue: Option<&'static str>,
}

impl Status {
    fn new(condition: Condition, path: Option<PathBuf>) -> Self {
        Self {
            condition,
            path,
            version: None,
            sxt: false,
            terms: None,
            accepted_at: None,
            download_bytes: None,
            issue: None,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Terms {
    text: String,
    token: String,
    revision: &'static str,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Receipt {
    schema: u8,
    product: String,
    checksum: String,
    revision: String,
    version: String,
    build: String,
    accepted_at: u64,
}

impl Receipt {
    fn current(&self) -> bool {
        self.schema == 1 && self.product == "starnet2" && self.checksum == TERMS_SHA
    }
}

pub(crate) fn executable_matches(path: &Path) -> bool {
    EXE.matches(path)
}

pub(crate) fn candidates() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if cfg!(windows) {
        for name in ["ProgramW6432", "ProgramFiles", "LOCALAPPDATA"] {
            if let Some(base) = std::env::var_os(name) {
                let base = PathBuf::from(base);
                let base = if name == "LOCALAPPDATA" {
                    base.join("Programs")
                } else {
                    base
                };
                paths.push(base.join("StarNet2/bin").join(EXE.name));
            }
        }
    } else {
        paths.extend(
            [
                "/usr/local/bin/starnet2",
                "/usr/bin/starnet2",
                "/opt/homebrew/bin/starnet2",
            ]
            .map(PathBuf::from),
        );
    }
    if let Some(path) = std::env::var_os("PATH") {
        paths.extend(std::env::split_paths(&path).map(|dir| dir.join(EXE.name)));
    }
    paths
}

struct CompatibleCli<'a> {
    version: &'a str,
    build: &'a str,
    model: &'static str,
    archive: Option<&'static Archive>,
}

fn compatible_cli(info: &serde_json::Value) -> Option<CompatibleCli<'_>> {
    let version = info["version"].as_str()?;
    let build = info["build"].as_str()?;
    if info["schema"] != "starnetastro.cli.machine-info.v1"
        || info["product"] != "starnet2"
        || version.len() > 20
        || !(1..=12).contains(&build.len())
        || !build.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let parsed = semver::Version::parse(version).ok()?;
    if parsed.major != 2 || parsed < semver::Version::new(2, 6, 2) || !parsed.pre.is_empty() || !parsed.build.is_empty()
    {
        return None;
    }
    let flags = info["options"].as_array()?;
    if !["--input", "--output", "--machine-progress", "--upsample"]
        .iter()
        .all(|wanted| {
            flags.iter().any(|option| {
                option["flags"]
                    .as_array()
                    .is_some_and(|flags| flags.iter().any(|flag| flag == *wanted))
            })
        })
    {
        return None;
    }
    let images = &info["io"]["images"];
    for direction in ["inputs", "outputs"] {
        if !images[direction].as_array()?.iter().any(|entry| {
            entry["formats"]
                .as_array()
                .is_some_and(|values| values.iter().any(|value| value == "fits"))
                && entry["sample_types"]
                    .as_array()
                    .is_some_and(|values| values.iter().any(|value| value == "float32"))
        }) {
            return None;
        }
    }
    let model = info["models"]
        .as_array()?
        .iter()
        .find(|model| model["default"] == true)?;
    let (model, archive) = match (std::env::consts::OS, model["default_weights"].as_str()?) {
        ("macos", "StarNet2_weights.mlpackage") => ("StarNet2_weights.mlpackage", &MAC_ARM),
        ("macos", "StarNet2_weights.onnx") => ("StarNet2_weights.onnx", &MAC_X64),
        ("windows", "StarNet2_weights.onnx") => ("StarNet2_weights.onnx", &WINDOWS),
        ("linux", "StarNet2_weights.onnx") => ("StarNet2_weights.onnx", &LINUX),
        _ => return None,
    };
    Some(CompatibleCli {
        version,
        build,
        model,
        archive: (version == VERSION && build == BUILD).then_some(archive),
    })
}

type DetectionError = (Condition, Option<String>);

fn probe(path: &Path) -> Result<Installation, DetectionError> {
    if !path.is_absolute() || !path.is_file() {
        return Err((Condition::Missing, None));
    }
    if !EXE.matches(path) {
        return Err((Condition::Unsupported, None));
    }
    let path = fs::canonicalize(path).map_err(|_| (Condition::Incomplete, None))?;
    if !EXE.matches(&path) {
        return Err((Condition::Unsupported, None));
    }
    let workspace = Workspace::new().map_err(|_| (Condition::Incomplete, None))?;
    let run = |arg| {
        let mut command = Command::new(&path);
        command.arg(arg).current_dir(path.parent().unwrap());
        workspace.execute(command, &Job::new(), Duration::from_secs(5), |_| {})
    };
    let output = run("--machine-info");
    let info: Option<serde_json::Value> = output
        .as_ref()
        .ok()
        .and_then(|output| serde_json::from_slice(&output.stdout).ok());
    let cli = match info.as_ref().and_then(compatible_cli) {
        Some(found) => found,
        None => {
            let version = info
                .as_ref()
                .and_then(|i| i["version"].as_str())
                .and_then(dotted_version)
                .or_else(|| {
                    run("--version").ok().and_then(|out| {
                        std::str::from_utf8(&out.stdout)
                            .ok()?
                            .split_whitespace()
                            .find_map(dotted_version)
                    })
                });
            let condition = if matches!(
                output,
                Err(hp_external::Error::Launch(_) | hp_external::Error::Timeout(_))
            ) || (output.is_err() && version.is_none())
            {
                Condition::Incomplete
            } else {
                Condition::Unsupported
            };
            return Err((condition, version));
        }
    };
    let failure = || (Condition::Incomplete, Some(cli.version.to_owned()));
    let binary_sha = sha_file(&path).map_err(|_| failure())?;
    let installation = Installation {
        path,
        model: cli.model,
        version: cli.version.into(),
        build: cli.build.into(),
        archive: cli.archive,
        binary_sha,
    };
    if installation.models_present() {
        Ok(installation)
    } else {
        Err(failure())
    }
}

fn dotted_version(token: &str) -> Option<String> {
    let token = token.trim_start_matches('v');
    let parts: Vec<_> = token.split('.').collect();
    (token.len() <= 20
        && parts.len() >= 2
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit())))
    .then(|| token.to_owned())
}

fn licence_locations(path: &Path) -> Vec<PathBuf> {
    let bin = path.parent().expect("chemin absolu");
    let mut dirs = vec![bin.to_owned()];
    if let Some(lib) = install_library(bin) {
        if cfg!(windows) {
            let root = bin.parent().unwrap();
            dirs.extend([root.to_owned(), root.join("doc"), root.join("share/doc/starnet2"), lib]);
        } else {
            dirs.push(bin.parent().unwrap().join("share/doc/starnet2"));
        }
    }
    dirs.into_iter()
        .flat_map(|dir| [dir.join("LICENSE.txt"), dir.join("LICENSE")])
        .collect()
}

#[derive(Debug, PartialEq, Eq)]
enum TermsError {
    Missing,
    Conflict,
}

fn read_verified(reader: impl Read) -> Option<String> {
    let mut bytes = Vec::new();
    reader.take(TERMS_LIMIT + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > TERMS_LIMIT || format!("{:x}", Sha256::digest(&bytes)) != TERMS_SHA {
        return None;
    }
    String::from_utf8(bytes).ok()
}

fn verified_file(path: &Path) -> Option<String> {
    path.is_file().then(|| read_verified(File::open(path).ok()?)).flatten()
}

fn cache_path(root: &Path) -> PathBuf {
    root.join(format!("{TERMS_SHA}.txt"))
}

fn resolve_terms(path: &Path, root: Option<&Path>) -> Result<String, TermsError> {
    let mut first = None;
    for candidate in licence_locations(path) {
        match fs::symlink_metadata(&candidate) {
            Err(err) if err.kind() == io::ErrorKind::NotFound => continue,
            _ => {}
        }
        let text = verified_file(&candidate).ok_or(TermsError::Conflict)?;
        first.get_or_insert(text);
    }
    first
        .or_else(|| root.and_then(|root| verified_file(&cache_path(root))))
        .ok_or(TermsError::Missing)
}

pub(crate) fn save_local(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let dir = path.parent().expect("fichier de réglages");
    fs::create_dir_all(dir)?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}

fn read_receipt(root: &Path) -> Option<Receipt> {
    let file = File::open(root.join("acceptance.json")).ok()?;
    serde_json::from_reader(file.take(8192)).ok()
}

fn download_terms(archive: &Archive, job: &Job) -> Option<String> {
    let mut response = reqwest::blocking::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(12))
        .timeout(Duration::from_secs(240))
        .build()
        .ok()?
        .get(format!("https://download.starnetastro.com/{}.zip", archive.stem))
        .send()
        .ok()?
        .error_for_status()
        .ok()?;
    if response.content_length().is_some_and(|size| size != archive.bytes) {
        return None;
    }
    let mut temp = tempfile::tempfile().ok()?;
    let mut sha = Sha256::new();
    let mut total = 0;
    let mut chunk = [0; 65536];
    while !job.is_cancelled() {
        let count = response.read(&mut chunk).ok()?;
        if count == 0 {
            break;
        }
        total += count as u64;
        if total > archive.bytes {
            return None;
        }
        sha.update(&chunk[..count]);
        temp.write_all(&chunk[..count]).ok()?;
    }
    if job.is_cancelled() || total != archive.bytes || format!("{:x}", sha.finalize()) != archive.sha {
        return None;
    }
    let mut zip = zip::ZipArchive::new(temp).ok()?;
    read_verified(zip.by_name(&format!("{}/LICENSE.txt", archive.stem)).ok()?)
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum Request {
    Check,
    Import { file: PathBuf },
    Download,
    Accept { token: String },
}

fn evaluate(
    path: Option<PathBuf>,
    root: Option<&Path>,
    request: Request,
    job: Option<&Job>,
) -> (Status, Option<Installation>) {
    let mut status = Status::new(Condition::Missing, None);
    let explicit = path.is_some();
    let paths = path.map_or_else(candidates, |path| vec![path]);
    let mut tried = std::collections::HashSet::new();
    let Some(installation) = paths.into_iter().find_map(|path| {
        if !tried.insert(path.clone()) || (!explicit && !path.is_file()) {
            return None;
        }
        match probe(&path) {
            Ok(installation) => Some(installation),
            Err((condition, version)) => {
                if status.path.is_none() {
                    status.condition = condition;
                    status.version = version;
                    status.path = Some(path);
                }
                None
            }
        }
    }) else {
        return (status, None);
    };
    status.path = Some(installation.path.clone());
    status.version = Some(installation.version());
    status.condition = Condition::Unverified;
    let mut terms = installation.terms(root);
    if terms == Err(TermsError::Missing) {
        let Some(archive) = installation.archive else {
            status.issue = Some("bundledTerms");
            return (status, None);
        };
        status.download_bytes = Some(archive.bytes);
        let (text, failure) = match request {
            Request::Import { ref file } => (verified_file(file), "invalidFile"),
            Request::Download => (job.and_then(|job| download_terms(archive, job)), "downloadFailed"),
            _ => (None, ""),
        };
        if let Some(text) = text {
            if root.is_some_and(|root| save_local(&cache_path(root), text.as_bytes()).is_ok()) {
                terms = installation.terms(root);
            } else {
                status.issue = Some("saveFailed");
            }
        } else if !failure.is_empty() && !job.is_some_and(Job::is_cancelled) {
            status.issue = Some(failure);
        }
    }
    if terms == Err(TermsError::Conflict) {
        status.issue = Some("conflict");
        status.download_bytes = None;
    }
    let Ok(text) = terms else {
        return (status, None);
    };
    let token = installation.key();
    let receipt = root.and_then(read_receipt);
    let mut accepted_at = receipt
        .as_ref()
        .filter(|receipt| receipt.current())
        .map(|r| r.accepted_at);
    if accepted_at.is_none()
        && let Request::Accept { token: submitted } = request
    {
        if token != submitted {
            status.issue = Some("stale");
        } else {
            let at = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            let record = Receipt {
                schema: 1,
                product: "starnet2".into(),
                checksum: TERMS_SHA.into(),
                revision: REVISION.into(),
                version: installation.version.clone(),
                build: installation.build.clone(),
                accepted_at: at,
            };
            if root.is_some_and(|root| {
                save_local(&root.join("acceptance.json"), &serde_json::to_vec(&record).unwrap()).is_ok()
            }) {
                accepted_at = Some(at);
            } else {
                status.issue = Some("saveFailed");
            }
        }
    }
    status.download_bytes = None;
    status.condition = if accepted_at.is_some() {
        Condition::Ready
    } else if receipt.is_some() {
        Condition::Changed
    } else {
        Condition::Pending
    };
    status.accepted_at = accepted_at;
    status.terms = Some(Terms {
        token,
        text,
        revision: REVISION,
    });
    (status, accepted_at.map(|_| installation))
}

#[tauri::command]
pub async fn star_engines(path: Option<PathBuf>, request: Request, app: AppHandle) -> Result<Status, String> {
    let job = if matches!(request, Request::Download) {
        let state = app.state::<AppState>();
        let mut download = state.starnet_download.acquire();
        if download.is_some() {
            return Err("StarNet: download active".into());
        }
        let job = Arc::new(Job::new());
        *download = Some(job.clone());
        Some(job)
    } else {
        None
    };
    let action = match &request {
        Request::Check => "check",
        Request::Import { .. } => "import",
        Request::Download => "download",
        Request::Accept { .. } => "accept",
    };
    let worker_job = job.clone();
    let handle = app.clone();
    let status = tauri::async_runtime::spawn_blocking(move || {
        let state = handle.state::<AppState>();
        let _guard = state.starnet_check.acquire();
        use crate::executable_consent::{Tool, allowed};
        let chosen = match path {
            Some(path) if EXE.matches(&path) => allowed(&handle, Tool::Starnet, &path).map(Some).ok_or(path),
            other => Ok(other),
        };
        let (mut status, installation) = match chosen {
            Ok(path) => evaluate(path, state.starnet_root.as_deref(), request, worker_job.as_deref()),
            Err(path) => (Status::new(Condition::Unchosen, Some(path)), None),
        };
        let mut project = state.project.write_safe();
        status.sxt = state.external_status.read_safe().stars.available;
        if let Some(project) = project.as_mut() {
            project.star_engine_available = installation.is_some() || status.sxt;
        }
        *state.starnet.write_safe() = installation;
        if std::env::var_os("HP_UI_STARNET").is_some() {
            eprintln!("Test StarNet : {action} · {:?} · {:?}", status.condition, status.issue);
        }
        status
    })
    .await;
    if job.is_some() {
        *app.state::<AppState>().starnet_download.acquire() = None;
    }
    status.map_err(|error| error.to_string())
}

#[tauri::command]
pub fn cancel_starnet_download(state: State<'_, AppState>) {
    if let Some(job) = state.starnet_download.acquire().as_ref() {
        job.cancel();
    }
}

pub(crate) fn laboratory_installation(path: &Path, accepted: Option<String>) -> Option<Installation> {
    let installation = probe(path).ok()?;
    (accepted.as_deref() == Some(TERMS_SHA) && resolve_terms(&installation.path, None).is_ok()).then_some(installation)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn cli_requires_supported_capabilities_and_only_recovers_terms_for_the_pinned_build() {
        let mut info = json!({
            "schema": "starnetastro.cli.machine-info.v1",
            "product": "starnet2", "version": VERSION, "build": BUILD,
            "options": [
                { "flags": ["--input"] }, { "flags": ["--output"] },
                { "flags": ["--machine-progress"] }, { "flags": ["--upsample"] }
            ],
            "models": [{ "default": true, "default_weights": "StarNet2_weights.onnx" }],
            "io": { "images": {
                "inputs": [{ "formats": ["fits"], "sample_types": ["float32"] }],
                "outputs": [{ "formats": ["fits"], "sample_types": ["float32"] }]
            } }
        });
        if cfg!(any(windows, target_os = "macos", target_os = "linux")) {
            assert!(compatible_cli(&info).unwrap().archive.is_some());
            info["build"] = json!("0243");
            assert!(compatible_cli(&info).unwrap().archive.is_none());
            info["version"] = json!("2.7.0");
            assert!(compatible_cli(&info).unwrap().archive.is_none());
        }
        for version in ["2.6.1", "3.0.0", "2.7.0-rc.1", "2.7.0+build", "bogus"] {
            info["version"] = json!(version);
            assert!(compatible_cli(&info).is_none());
        }
        info["version"] = json!(VERSION);
        info["build"] = json!("??");
        assert!(compatible_cli(&info).is_none());
        info["build"] = json!(BUILD);
        info["io"]["images"]["outputs"][0]["sample_types"] = json!(["uint16"]);
        assert!(compatible_cli(&info).is_none());
        info["io"]["images"]["outputs"][0]["sample_types"] = json!(["float32"]);
        info["options"].as_array_mut().unwrap().pop();
        assert!(compatible_cli(&info).is_none());
    }

    #[test]
    fn unrelated_and_changed_licences_cannot_enable_a_portable_installation() {
        let temp = tempfile::tempdir().unwrap();
        let bin = temp.path().join("portable");
        let root = temp.path().join("settings");
        fs::create_dir(&bin).unwrap();
        let exe = bin.join(EXE.name);
        let other_licence = b"StarNet licence\nThis text is not the official licence.";
        let unrelated = temp.path().join("share/doc/starnet2/LICENSE.txt");
        save_local(&unrelated, other_licence).unwrap();
        assert!(licence_locations(&exe).iter().all(|path| path.starts_with(&bin)));
        assert_eq!(resolve_terms(&exe, Some(&root)), Err(TermsError::Missing));
        save_local(&cache_path(&root), other_licence).unwrap();
        assert_eq!(resolve_terms(&exe, Some(&root)), Err(TermsError::Missing));
        save_local(&bin.join("LICENSE.txt"), other_licence).unwrap();
        assert_eq!(resolve_terms(&exe, Some(&root)), Err(TermsError::Conflict));
    }

    #[test]
    fn acceptance_reloads_and_a_different_checksum_does_not_apply() {
        let temp = tempfile::tempdir().unwrap();
        let mut receipt = Receipt {
            schema: 1,
            product: "starnet2".into(),
            checksum: TERMS_SHA.into(),
            revision: REVISION.into(),
            version: VERSION.into(),
            build: BUILD.into(),
            accepted_at: 1_767_052_800,
        };
        let path = temp.path().join("acceptance.json");
        save_local(&path, &serde_json::to_vec(&receipt).unwrap()).unwrap();
        let loaded = read_receipt(temp.path()).unwrap();
        assert!(loaded.current());
        assert_eq!(loaded.accepted_at, receipt.accepted_at);
        receipt.checksum = "another-revision".into();
        save_local(&path, &serde_json::to_vec(&receipt).unwrap()).unwrap();
        assert!(!read_receipt(temp.path()).unwrap().current());
    }
}
