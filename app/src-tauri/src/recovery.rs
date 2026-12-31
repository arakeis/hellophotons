//! Secours privé par document. Seul l'index change à chaque écriture. Les
//! projets ouverts par chemin restent autonomes et ne lisent aucun bloc externe.
use super::{AppState, Project, ProjectView, Shown, Timeline, Workspace, err};
use crate::native_message::NativeMessages;
use hp_core::UiMessage;
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File, TryLockError},
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
    sync::Mutex,
    time::UNIX_EPOCH,
};
use tauri::{Manager, State, ipc::InvokeError};
use uuid::Uuid;

const INDEX: &str = "index.hpr";
const LEGACY: &str = "origine.hellophotons";
const LOCK: &str = "session.lock";

#[derive(Serialize)]
pub struct CopyInfo {
    id: String,
    name: Option<String>,
    modified: u64,
}

// Ne lire ni les pixels ni les recettes pour annoncer les copies au démarrage.
fn project_name(file: &mut File, size: u64) -> Option<String> {
    #[derive(Deserialize)]
    struct Header {
        cursor: usize,
        states: Vec<Name>,
        workspace: Option<Title>,
    }
    #[derive(Deserialize)]
    struct Title {
        #[serde(rename = "recoveryTitle")]
        title: Option<String>,
    }
    #[derive(Deserialize)]
    struct Name {
        name: String,
        identity: Option<Target>,
    }
    #[derive(Deserialize)]
    struct Target {
        object: Option<String>,
    }
    let bytes = super::read_manifest(file, size).ok()?;
    let header: Header = serde_json::from_slice(&bytes).ok()?;
    let active = header.states.get(header.cursor.checked_sub(1)?)?;
    let name = header
        .workspace
        .and_then(|w| w.title)
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            active
                .identity
                .as_ref()?
                .object
                .clone()
                .filter(|s| !s.trim().is_empty())
        })
        .unwrap_or_else(|| active.name.clone());
    let label: String = name.chars().filter(|c| !c.is_control()).take(160).collect();
    (!label.trim().is_empty()).then_some(label)
}

fn valid_key(key: &str) -> bool {
    key.len() == 64 && key.bytes().all(|c| c.is_ascii_hexdigit())
}

fn regular(path: &Path) -> Result<bool, UiMessage> {
    match path.symlink_metadata() {
        Ok(meta) if meta.is_file() => Ok(true),
        Ok(_) => Err(err("Fichier de secours invalide")),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        Err(e) => Err(err(e)),
    }
}

// Le verrou est distinct de l'index remplacé par renommage. Il est libéré
// automatiquement par le système, y compris si le processus s'interrompt.
struct Session {
    dir: PathBuf,
    lock: File,
    verified: HashMap<String, u64>,
}

impl Session {
    fn create(root: &Path) -> Result<Self, UiMessage> {
        fs::create_dir_all(root).map_err(err)?;
        let dir = root.join(Uuid::new_v4().to_string());
        fs::create_dir(&dir).map_err(err)?;
        let tmp = tempfile::NamedTempFile::new_in(&dir).map_err(err)?;
        tmp.as_file().try_lock().map_err(err)?;
        let lock = tmp.persist(dir.join(LOCK)).map_err(err)?;
        Ok(Self {
            dir,
            lock,
            verified: HashMap::new(),
        })
    }

    fn claim(root: &Path, id: &str) -> Result<Option<Self>, UiMessage> {
        let uuid = Uuid::parse_str(id).map_err(err)?;
        let dir = root.join(uuid.to_string());
        if !dir.symlink_metadata().map_err(err)?.is_dir() || !regular(&dir.join(LOCK))? {
            return Ok(None);
        }
        let lock = File::options()
            .read(true)
            .write(true)
            .open(dir.join(LOCK))
            .map_err(err)?;
        match lock.try_lock() {
            Ok(()) => Ok(Some(Self {
                dir,
                lock,
                verified: HashMap::new(),
            })),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(e)) => Err(err(e)),
        }
    }

    fn id(&self) -> String {
        self.dir.file_name().unwrap().to_string_lossy().into_owned()
    }

    fn info(&self) -> Result<Option<CopyInfo>, UiMessage> {
        for name in [INDEX, LEGACY] {
            let path = self.dir.join(name);
            if regular(&path)? {
                let mut file = File::open(path).map_err(err)?;
                let meta = file.metadata().map_err(err)?;
                return Ok(Some(CopyInfo {
                    id: self.id(),
                    name: project_name(&mut file, meta.len()),
                    modified: meta
                        .modified()
                        .map_err(err)?
                        .duration_since(UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_millis() as u64,
                }));
            }
        }
        Ok(None)
    }

    fn store_frame(&mut self, shown: &Shown) -> Result<Vec<u8>, UiMessage> {
        let key = shown.recovery_hash();
        let path = self.dir.join(format!("{key}.xisf"));
        if regular(&path)? && self.verified.get(key) == Some(&path.metadata().map_err(err)?.len()) {
            return Ok(key.as_bytes().to_vec());
        }
        let bytes = super::encode_frame(shown)?;
        if bytes.len() as u64 > super::MAX_FRAME {
            return Err(err("Image de secours trop volumineuse"));
        }
        let mut tmp = tempfile::NamedTempFile::new_in(&self.dir).map_err(err)?;
        tmp.write_all(&bytes).map_err(err)?;
        tmp.as_file().sync_all().map_err(err)?;
        tmp.persist(path).map_err(err)?;
        self.verified.insert(key.to_owned(), bytes.len() as u64);
        Ok(key.as_bytes().to_vec())
    }

    fn read_frame(&mut self, bytes: &[u8]) -> Result<Shown, UiMessage> {
        let key = std::str::from_utf8(bytes).map_err(err)?;
        if !valid_key(key) {
            return Err(err("Référence de secours invalide"));
        }
        let path = self.dir.join(format!("{key}.xisf"));
        if !regular(&path)? || path.metadata().map_err(err)?.len() > super::MAX_FRAME {
            return Err(err("Image de secours absente ou invalide"));
        }
        let data = fs::read(path).map_err(err)?;
        let shown = super::decode_frame(&data)?;
        if shown.recovery_hash() != key {
            return Err(err("Image de secours endommagée"));
        }
        self.verified.insert(key.to_owned(), data.len() as u64);
        Ok(shown)
    }

    fn load(&mut self) -> Result<(Timeline, u8, Option<Workspace>), UiMessage> {
        let index = self.dir.join(INDEX);
        if regular(&index)? {
            return super::load_with(&index, 64, |key| self.read_frame(key));
        }
        let old = self.dir.join(LEGACY);
        if !regular(&old)? {
            return Err(err("Sauvegarde introuvable"));
        }
        super::load(&old)
    }

    fn save(
        &mut self,
        past: &[Project],
        future: &[Project],
        step: u8,
        workspace: Option<Workspace>,
    ) -> Result<(), UiMessage> {
        let mut keep = HashSet::new();
        super::save_with(&self.dir.join(INDEX), past, future, step, workspace, |shown| {
            keep.insert(shown.recovery_hash().to_owned());
            self.store_frame(shown)
        })?;
        // L'index complet est publié. Jusqu'ici, même une panne de disque
        // laisse tous les blocs de la copie précédente à leur place.
        self.verified.retain(|key, _| keep.contains(key));
        self.prune(&keep)
    }

    fn prune(&self, keep: &HashSet<String>) -> Result<(), UiMessage> {
        for entry in fs::read_dir(&self.dir).map_err(err)? {
            let entry = entry.map_err(err)?;
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            if name == LEGACY
                || name.starts_with(".tmp")
                || name
                    .strip_suffix(".xisf")
                    .is_some_and(|key| valid_key(key) && !keep.contains(key))
            {
                fs::remove_file(entry.path()).map_err(err)?;
            }
        }
        Ok(())
    }

    fn finish(self) -> Result<(), UiMessage> {
        let index = self.dir.join(INDEX);
        if regular(&index)? {
            fs::remove_file(index).map_err(err)?;
        }
        self.prune(&HashSet::new())?;
        fs::remove_file(self.dir.join(LOCK)).map_err(err)?;
        drop(self.lock);
        fs::remove_dir(self.dir).map_err(err)
    }
}

#[derive(Default)]
pub struct Sessions(Mutex<HashMap<String, Session>>);

fn paths(app: &tauri::AppHandle) -> Result<(PathBuf, PathBuf), UiMessage> {
    if let Some(report) = std::env::var_os("HP_AUTOTEST")
        && let Some(dir) = Path::new(&report).parent()
    {
        return Ok((dir.join("test-recoveries"), dir.join("test-recovery.hellophotons")));
    }
    let dir = app.path().app_local_data_dir().map_err(err)?;
    Ok((dir.join("recuperations"), dir.join("recuperation.hellophotons")))
}

fn list(root: &Path, old: &Path) -> Result<Vec<CopyInfo>, UiMessage> {
    if regular(old)? {
        let session = Session::create(root)?;
        if let Err(e) = fs::rename(old, session.dir.join(LEGACY)) {
            session.finish()?;
            if e.kind() != ErrorKind::NotFound {
                return Err(err(e));
            }
        }
    }
    let mut copies = Vec::new();
    if root.try_exists().map_err(err)? {
        for entry in fs::read_dir(root).map_err(err)? {
            let entry = entry.map_err(err)?;
            let id = entry.file_name().to_string_lossy().into_owned();
            if !entry.file_type().map_err(err)?.is_dir() || Uuid::parse_str(&id).is_err() {
                continue;
            }
            if let Some(session) = Session::claim(root, &id)? {
                if let Some(info) = session.info()? {
                    copies.push(info);
                } else {
                    // Interruption avant la première publication de l'index.
                    session.finish()?;
                }
            }
        }
    }
    copies.sort_by_key(|copy| (copy.name.is_none(), std::cmp::Reverse(copy.modified)));
    Ok(copies)
}

async fn blocking<T: Send + 'static>(
    task: impl FnOnce() -> Result<T, UiMessage> + Send + 'static,
) -> Result<T, UiMessage> {
    tauri::async_runtime::spawn_blocking(task).await.map_err(err)?
}

#[tauri::command(rename = "list_recoveries")]
pub async fn list_ipc(app: tauri::AppHandle, messages: NativeMessages) -> Result<Vec<CopyInfo>, InvokeError> {
    messages.reply(
        blocking(move || {
            let (root, old) = paths(&app)?;
            list(&root, &old)
        })
        .await,
    )
}

#[tauri::command(rename = "save_recovery")]
pub async fn save_ipc(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    id: Option<String>,
    step: u8,
    workspace: Option<Workspace>,
    messages: NativeMessages,
) -> Result<String, InvokeError> {
    let snapshot = super::snapshot(&state);
    messages.reply(
        blocking(move || {
            let (past, future) = snapshot?;
            let store = app.state::<Sessions>();
            let mut sessions = store.0.lock().expect("secours");
            if let Some(id) = id {
                let session = sessions
                    .get_mut(&id)
                    .ok_or_else(|| err("Session de secours introuvable"))?;
                session.save(&past, &future, step, workspace)?;
                return Ok(id);
            }
            let mut session = Session::create(&paths(&app)?.0)?;
            if let Err(error) = session.save(&past, &future, step, workspace) {
                // Ne pas remplir le disque à chaque nouvelle tentative si la
                // première écriture s'arrête faute de place.
                if !session.dir.join(INDEX).try_exists().map_err(err)? {
                    session.finish()?;
                }
                return Err(error);
            }
            let id = session.id();
            sessions.insert(id.clone(), session);
            Ok(id)
        })
        .await,
    )
}

#[tauri::command(rename = "open_recovery")]
pub async fn open_ipc(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    id: String,
    messages: NativeMessages,
) -> Result<(ProjectView, u8, Option<Workspace>), InvokeError> {
    messages.reply(
        blocking(move || {
            let mut session =
                Session::claim(&paths(&app)?.0, &id)?.ok_or_else(|| err("Sauvegarde déjà ouverte ou indisponible"))?;
            let loaded = session.load()?;
            app.state::<Sessions>().0.lock().expect("secours").insert(id, session);
            Ok(loaded)
        })
        .await
        .and_then(|(timeline, step, workspace)| Ok((super::install(timeline, &state)?, step, workspace))),
    )
}

// L'interface ne peut retirer que la copie effectivement écrite ou ouverte
// par ce processus. Elle ne fournit jamais de chemin à supprimer.
#[tauri::command(rename = "finish_recovery")]
pub async fn finish_ipc(app: tauri::AppHandle, id: String, messages: NativeMessages) -> Result<(), InvokeError> {
    messages.reply(
        blocking(move || {
            if let Some(session) = app.state::<Sessions>().0.lock().expect("secours").remove(&id) {
                session.finish()?;
            }
            Ok(())
        })
        .await,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{slice::from_ref, time::Duration};

    fn image(name: &str, level: f32) -> Project {
        let data = (0..64 * 48).map(|i| level + (i % 31) as f32 * 0.0001).collect();
        Project::open(name.into(), hp_core::Image::from_planes(64, 48, 1, data).unwrap())
    }

    fn blocks(dir: &Path) -> Vec<PathBuf> {
        fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|ext| ext == "xisf"))
            .collect()
    }

    #[test]
    #[ignore = "projet local fourni dans HP_RECOVERY_PROJECT"]
    fn real_project_reuses_pixels_and_restores_the_complete_timeline() {
        let path = PathBuf::from(std::env::var_os("HP_RECOVERY_PROJECT").unwrap());
        let (timeline, step, mut view) = super::super::load(&path).unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let mut session = Session::create(tmp.path()).unwrap();
        session
            .save(&timeline.past, &timeline.future, step, view.clone())
            .unwrap();
        let stamp = |file: &Path| {
            let metadata = file.metadata().unwrap();
            (metadata.len(), metadata.modified().unwrap())
        };
        let before: HashMap<_, _> = blocks(&session.dir)
            .into_iter()
            .map(|p| (p.clone(), stamp(&p)))
            .collect();
        let settings = view.as_mut().unwrap();
        settings.stars_amount = if settings.stars_amount == 70 { 75 } else { 70 };
        settings.recovery_title = Some("Version A".to_owned());
        session
            .save(&timeline.past, &timeline.future, step, view.clone())
            .unwrap();
        assert_eq!(session.info().unwrap().unwrap().name.as_deref(), Some("Version A"));
        assert_eq!(blocks(&session.dir).len(), before.len());
        for (file, expected) in &before {
            assert_eq!(stamp(file), *expected);
        }
        eprintln!(
            "{} blocs inchangés ({} octets), index de {} octets",
            before.len(),
            before.values().map(|v| v.0).sum::<u64>(),
            stamp(&session.dir.join(INDEX)).0
        );
        let (loaded, saved_step, saved_view) = session.load().unwrap();
        assert_eq!((saved_step, saved_view), (step, view));
        assert_eq!(loaded.past.len(), timeline.past.len());
        assert_eq!(loaded.future.len(), timeline.future.len());
        for (a, b) in timeline
            .past
            .iter()
            .chain(&timeline.future)
            .zip(loaded.past.iter().chain(&loaded.future))
        {
            assert_eq!(a.current.image(), b.current.image());
            assert_eq!(a.recipe, b.recipe);
        }
    }

    #[test]
    fn legacy_copy_is_preserved_and_live_sessions_are_never_offered() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("copies");
        let old = tmp.path().join("recuperation.hellophotons");
        let original = image("M51.fits", 0.25);
        let future = image("M51 suite", 0.5);
        super::super::save(&old, from_ref(&original), from_ref(&future), 5, None).unwrap();
        let bytes = fs::read(&old).unwrap();
        File::options()
            .write(true)
            .open(&old)
            .unwrap()
            .set_modified(UNIX_EPOCH + Duration::from_secs(1700000000))
            .unwrap();
        let mut active = Session::create(&root).unwrap();
        active.save(&[image("Autre", 0.6)], &[], 2, None).unwrap();
        let pending = list(&root, &old).unwrap();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].name.as_deref(), Some("M51.fits"));
        assert_eq!(pending[0].modified, 1700000000000);
        let id = &pending[0].id;
        assert!(!old.exists());
        assert_eq!(fs::read(root.join(id).join(LEGACY)).unwrap(), bytes);
        assert_eq!(&list(&root, &old).unwrap()[0].id, id);
        drop(active); // arrêt sans nettoyage de l'autre processus
        assert_eq!(list(&root, &old).unwrap().len(), 2);
        let mut session = Session::claim(&root, id).unwrap().unwrap();
        assert!(Session::claim(&root, id).unwrap().is_none());
        let (timeline, step, _) = session.load().unwrap();
        assert_eq!(step, 5);
        assert_eq!(timeline.past[0].current.image(), original.current.image());
        assert_eq!(timeline.future[0].current.image(), future.current.image());
        session.save(&timeline.past, &timeline.future, 6, None).unwrap();
        assert!(!session.dir.join(LEGACY).exists());
        assert_eq!(
            session.load().unwrap().0.future[0].current.image(),
            future.current.image()
        );
        session.finish().unwrap();
        let pending = list(&root, &old).unwrap();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].name.as_deref(), Some("Autre"));
    }

    #[test]
    fn only_new_pixels_are_written_and_recovery_restores_the_workspace() {
        let tmp = tempfile::tempdir().unwrap();
        let mut session = Session::create(tmp.path()).unwrap();
        let original = image("Iris", 0.1234);
        let same = image("Iris", 0.1234);
        let changed = image("Iris", 0.6);
        let workspace: Workspace = serde_json::from_value(serde_json::json!({
            "fitted":false,"center":[12,30],"scale":2.5,"split":0.3,"raw":true,
            "starsAmount":90,"starsSize":85,"drafts":[{"step":3,"pending":true}]
        }))
        .unwrap();
        session.save(from_ref(&original), &[], 1, None).unwrap();
        let block = blocks(&session.dir).pop().unwrap();
        let stamp = UNIX_EPOCH + Duration::from_secs(1711000000);
        File::options()
            .write(true)
            .open(&block)
            .unwrap()
            .set_modified(stamp)
            .unwrap();
        session
            .save(&[original.clone(), same], &[], 4, Some(workspace.clone()))
            .unwrap();
        assert_eq!(blocks(&session.dir), vec![block.clone()]);
        assert_eq!(block.metadata().unwrap().modified().unwrap(), stamp);
        session
            .save(from_ref(&original), from_ref(&changed), 6, Some(workspace.clone()))
            .unwrap();
        assert_eq!(blocks(&session.dir).len(), 2);
        assert_eq!(block.metadata().unwrap().modified().unwrap(), stamp);
        let id = session.id();
        drop(session);
        let mut session = Session::claim(tmp.path(), &id).unwrap().unwrap();
        let (timeline, step, saved) = session.load().unwrap();
        assert_eq!(saved, Some(workspace));
        assert_eq!(step, 6);
        assert_eq!(timeline.past[0].current.image(), original.current.image());
        assert_eq!(timeline.future[0].current.image(), changed.current.image());
        session.save(&timeline.future, &[], 7, None).unwrap();
        assert_eq!(blocks(&session.dir).len(), 1);
        assert!(!block.exists());
        let file = tmp.path().join("projet.hellophotons");
        super::super::save(&file, &timeline.future, &[], 7, None).unwrap();
        session.finish().unwrap();
        assert_eq!(
            super::super::load(&file).unwrap().0.past[0].current.image(),
            changed.current.image()
        );
    }

    #[test]
    fn failed_write_leaves_the_previous_index_and_pixels_recoverable() {
        let tmp = tempfile::tempdir().unwrap();
        let mut session = Session::create(tmp.path()).unwrap();
        let original = image("Iris", 0.13);
        session.save(from_ref(&original), &[], 2, None).unwrap();
        let index = fs::read(session.dir.join(INDEX)).unwrap();
        let later = image("Suite", 0.72);
        // Une écriture impossible après le premier nouveau bloc.
        let blocked = session.dir.join(format!("{}.xisf", later.current.recovery_hash()));
        fs::create_dir(&blocked).unwrap();
        assert!(
            session
                .save(&[image("Autre", 0.51), later.clone()], &[], 3, None)
                .is_err()
        );
        assert_eq!(fs::read(session.dir.join(INDEX)).unwrap(), index);
        assert_eq!(
            session.load().unwrap().0.past[0].current.image(),
            original.current.image()
        );
        fs::remove_dir(blocked).unwrap();
        session.save(&[later], &[], 3, None).unwrap();
        assert_eq!(blocks(&session.dir).len(), 1);
        assert_eq!(session.load().unwrap().1, 3);
    }

    #[test]
    fn a_damaged_image_or_foreign_path_cannot_be_restored() {
        let tmp = tempfile::tempdir().unwrap();
        let mut session = Session::create(tmp.path()).unwrap();
        session.save(&[image("Iris", 0.12)], &[], 1, None).unwrap();
        let block = blocks(&session.dir).pop().unwrap();
        fs::write(
            &block,
            super::super::encode_frame(&image("Autre", 0.42).current).unwrap(),
        )
        .unwrap();
        assert!(session.load().is_err());
        fs::remove_file(block).unwrap();
        assert!(session.load().is_err());
        assert!(session.read_frame(b"../projet").is_err());
        assert!(Session::claim(tmp.path(), "../").is_err());
        assert!(session.dir.join(INDEX).exists());
    }
}
