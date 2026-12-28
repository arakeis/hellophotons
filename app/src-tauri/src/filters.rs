//! Bibliothèque personnelle hors ligne. Les projets et les fiches intégrées restent indépendants.
use super::{AppState, Project};
use hp_analyze::filter::{FilterChoice, FilterRecord, Origin, PhysicalKind, Reference, Resolver, Status, normalize};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::Mutex,
};
use uuid::Uuid;

const LIMIT: u64 = 4 * 1024 * 1024;
const FILE: &str = "filters.json";
const BACKUP: &str = "filters.backup.json";
type Result<T> = std::result::Result<T, &'static str>;

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Data {
    version: u32,
    records: Vec<FilterRecord>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Snapshot {
    #[serde(flatten)]
    data: Data,
    index: Resolver,
    recovered: bool,
    read_only: bool,
    token: String,
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "camelCase", deny_unknown_fields)]
pub(super) enum Change {
    Save {
        id: Option<String>,
        manufacturer: String,
        model: String,
        aliases: Vec<String>,
        #[serde(rename = "physicalKind")]
        physical_kind: PhysicalKind,
        shared: bool,
    },
    Delete {
        id: String,
    },
}

fn valid_name(s: &str) -> bool {
    s.trim() == s && s.encode_utf16().count() <= 66 && !s.chars().any(char::is_control) && !normalize(s).is_empty()
}

fn validate(record: &FilterRecord) -> Result<()> {
    if record.origin != Origin::User
        || record.revision == 0
        || record.processing_kind != record.physical_kind.processing()
        || !record
            .id
            .strip_prefix("user-")
            .is_some_and(|s| Uuid::parse_str(s).is_ok_and(|id| id.to_string() == s))
    {
        return Err("invalid");
    }
    if !valid_name(&record.model)
        || (!record.manufacturer.is_empty() && !valid_name(&record.manufacturer))
        || !valid_name(&record.title())
    {
        return Err("name");
    }
    if record.aliases.len() > 32 {
        return Err("aliases");
    }
    let mut keys = HashSet::new();
    for name in record.names() {
        if !valid_name(&name) || !keys.insert(normalize(&name)) {
            return Err("aliases");
        }
        if matches!(
            Resolver::builtins().resolve(Some(&name)).status,
            Status::Composition | Status::Generic
        ) {
            return Err("reserved");
        }
    }
    Ok(())
}

fn read(path: &Path) -> Result<Option<Data>> {
    let file = match File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err("io"),
    };
    let mut bytes = Vec::new();
    file.take(LIMIT + 1).read_to_end(&mut bytes).map_err(|_| "io")?;
    if bytes.len() as u64 > LIMIT {
        return Err("limit");
    }
    // Vérifier la version avant le contenu : une évolution du schéma n'est pas une corruption.
    #[derive(Deserialize)]
    struct Format {
        version: u64,
    }
    let format: Format = serde_json::from_slice(&bytes).map_err(|_| "invalid")?;
    if format.version != 1 {
        return Err("version");
    }
    let data: Data = serde_json::from_slice(&bytes).map_err(|_| "invalid")?;
    let mut ids = HashSet::new();
    for record in &data.records {
        validate(record)?;
        if !ids.insert(&record.id) {
            return Err("invalid");
        }
    }
    Ok(Some(data))
}

fn write(dir: &Path, file: &str, data: &Data) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(data).map_err(|_| "invalid")?;
    if bytes.len() as u64 > LIMIT {
        return Err("limit");
    }
    let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(|_| "io")?;
    tmp.write_all(&bytes).map_err(|_| "io")?;
    tmp.as_file().sync_all().map_err(|_| "io")?;
    tmp.persist(dir.join(file)).map_err(|_| "io")?;
    Ok(())
}

impl Snapshot {
    fn new(data: Data, recovered: bool, read_only: bool) -> Self {
        Self {
            index: Resolver::with_personal(&data.records),
            data,
            recovered,
            read_only,
            token: Uuid::new_v4().to_string(),
        }
    }

    fn load(dir: Option<&Path>) -> Self {
        let empty = Data {
            version: 1,
            records: vec![],
        };
        let Some(dir) = dir else {
            return Self::new(empty, false, true);
        };
        match read(&dir.join(FILE)) {
            Ok(Some(data)) => Self::new(data, false, false),
            Ok(None) if !dir.join(BACKUP).exists() => Self::new(empty, false, false),
            Err("version" | "io" | "limit") => Self::new(empty, false, true),
            _ => match read(&dir.join(BACKUP)) {
                Ok(Some(data)) => Self::new(data, true, false),
                _ => Self::new(empty, false, true),
            },
        }
    }

    fn changed(&self, change: Change) -> Result<Data> {
        let mut next = self.data.clone();
        let rows = &mut next.records;
        match change {
            Change::Delete { id } => {
                let pos = rows.iter().position(|r| r.id == id).ok_or("missing")?;
                rows.remove(pos);
            }
            Change::Save {
                id,
                manufacturer,
                model,
                aliases,
                physical_kind,
                shared,
            } => {
                let (id, revision) = if let Some(id) = id {
                    let pos = rows.iter().position(|r| r.id == id).ok_or("missing")?;
                    let revision = rows.remove(pos).revision.checked_add(1).ok_or("invalid")?;
                    (id, revision)
                } else {
                    (format!("user-{}", Uuid::new_v4()), 1)
                };
                let record = FilterRecord {
                    id,
                    revision,
                    origin: Origin::User,
                    manufacturer,
                    model,
                    aliases,
                    physical_kind,
                    processing_kind: physical_kind.processing(),
                };
                validate(&record)?;
                if !shared
                    && record
                        .names()
                        .any(|name| self.index.resolve(Some(&name)).ids.iter().any(|id| id != &record.id))
                {
                    return Err("conflict");
                }
                rows.push(record);
            }
        }
        Ok(next)
    }
}

pub(super) struct Library {
    dir: Option<PathBuf>,
    current: Mutex<Snapshot>,
}
impl Default for Library {
    fn default() -> Self {
        Self::open(None)
    }
}
impl Library {
    pub fn open(dir: Option<PathBuf>) -> Self {
        Self {
            current: Mutex::new(Snapshot::load(dir.as_deref())),
            dir,
        }
    }

    /// Une proposition est locale à la nouvelle acquisition. Aucun ancien projet n'est réinterprété.
    pub fn propose(&self, p: &mut Project) {
        let Some(a) = p.analysis.as_mut() else { return };
        let Some(raw) = a.header.filter.as_deref() else { return };
        let library = self.current.lock().expect("verrou");
        let result = library.index.resolve(Some(raw));
        if !result.ids.iter().any(|id| id.starts_with("user-")) {
            return;
        }
        let single = if result.status == Status::Unique {
            library.data.records.iter().find(|r| r.id == result.ids[0])
        } else {
            None
        };
        if let Some(sim) = a.image_type.similarity {
            a.image_type = hp_analyze::image_type::decide(sim, None);
        }
        p.filter_proposal = Some(FilterChoice {
            raw: raw.into(),
            name: single
                .map(FilterRecord::title)
                .unwrap_or_else(|| raw.chars().take(66).collect()),
            kind: result.kind,
            confirmed: false,
            record: single.map(|r| Reference {
                id: r.id.clone(),
                revision: r.revision,
            }),
        });
    }

    fn update(&self, token: &str, change: Change) -> Result<Snapshot> {
        let mut current = self.current.lock().map_err(|_| "io")?;
        if current.read_only {
            return Err("readOnly");
        }
        if current.token != token {
            return Err("stale");
        }
        let next = current.changed(change)?;
        let dir = self.dir.as_deref().ok_or("io")?;
        fs::create_dir_all(dir).map_err(|_| "io")?;
        let lock = File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(dir.join(".lock"))
            .map_err(|_| "io")?;
        lock.try_lock().map_err(|_| "stale")?;
        let disk = Snapshot::load(Some(dir));
        if disk.read_only || disk.data != current.data || disk.recovered != current.recovered {
            return Err("stale");
        }
        if disk.recovered && dir.join(FILE).exists() {
            fs::copy(dir.join(FILE), dir.join(format!("invalid-{}.json", Uuid::new_v4()))).map_err(|_| "io")?;
        }
        if !disk.recovered && dir.join(FILE).exists() {
            write(dir, BACKUP, &disk.data)?;
        }
        write(dir, FILE, &next)?;
        // La sauvegarde antérieure reste valide si cette seconde écriture échoue.
        let _ = write(dir, BACKUP, &next);
        *current = Snapshot::new(next, false, false);
        Ok(current.clone())
    }
}

#[tauri::command]
pub(super) fn filter_library(state: tauri::State<'_, AppState>) -> Result<Snapshot> {
    Ok(state.filters.current.lock().map_err(|_| "io")?.clone())
}

#[tauri::command]
pub(super) fn change_filter(state: tauri::State<'_, AppState>, token: String, change: Change) -> Result<Snapshot> {
    state.filters.update(&token, change)
}

#[cfg(test)]
mod tests {
    use super::*;
    use hp_analyze::filter::FilterKind;

    fn save(id: Option<String>, model: &str, aliases: &[&str], shared: bool) -> Change {
        Change::Save {
            id,
            manufacturer: String::new(),
            model: model.into(),
            aliases: aliases.iter().map(|s| s.to_string()).collect(),
            physical_kind: PhysicalKind::Unknown,
            shared,
        }
    }
    fn open(dir: &Path) -> Library {
        Library::open(Some(dir.into()))
    }
    fn token(lib: &Library) -> String {
        lib.current.lock().unwrap().token.clone()
    }

    #[test]
    fn personal_entries_persist_without_learning_other_aliases() {
        let d = tempfile::tempdir().unwrap();
        let lib = open(d.path());
        let saved = lib
            .update(&token(&lib), save(None, "Jardin", &["Roue 3"], false))
            .unwrap();
        let id = saved.data.records[0].id.clone();
        let reopened = open(d.path());
        let index = reopened.current.lock().unwrap().index.clone();
        let result = index.resolve(Some("ROUE-3"));
        assert_eq!(result.ids, [id.clone()]);
        assert_eq!(result.kind, FilterKind::Unknown);
        let mut p = Project::open("x".into(), hp_core::Image::black(32, 32, 3).unwrap());
        p.analysis = Some(hp_analyze::analyze(
            p.current.image(),
            &[],
            &[("Instrument:Filter:Name".into(), "ROUE-3".into())],
        ));
        reopened.propose(&mut p);
        let proposed = p.filter_proposal.unwrap();
        assert_eq!(proposed.name, "Jardin");
        assert_eq!(proposed.raw, "ROUE-3");
        assert_eq!(proposed.record.unwrap().id, id);
        assert!(!proposed.confirmed);
        let edit = reopened
            .update(&token(&reopened), save(Some(id.clone()), "Jardin II", &["Slot"], false))
            .unwrap();
        assert_eq!(edit.data.records[0].revision, 2);
        assert_eq!(edit.data.records[0].id, id);
        assert_eq!(edit.index.resolve(Some("Roue 3")).status, Status::Unknown);
        assert_eq!(
            lib.update(&saved.token, Change::Delete { id: id.clone() }).unwrap_err(),
            "stale"
        );
        reopened.update(&edit.token, Change::Delete { id }).unwrap();
        assert!(open(d.path()).current.lock().unwrap().data.records.is_empty());
    }

    #[test]
    fn conflicts_require_confirmation_and_never_select_a_winner() {
        let d = tempfile::tempdir().unwrap();
        let lib = open(d.path());
        let initial = token(&lib);
        let aliases = ["ZWO Duo_Band", "Antlia Tri-Band"];
        assert_eq!(
            lib.update(&initial, save(None, "Jardin", &aliases, false)).unwrap_err(),
            "conflict"
        );
        let s = lib.update(&initial, save(None, "Jardin", &aliases, true)).unwrap();
        let r = s.index.resolve(Some("ZWO Duo-Band"));
        assert_eq!(
            (r.status, r.kind, r.ids.len()),
            (Status::Ambiguous, FilterKind::Unknown, 2)
        );
        assert_eq!(s.index.resolve(Some("Antlia Tri-Band")).ids.len(), 3);
        assert_eq!(
            lib.update(&s.token, save(None, "Test", &["jardin"], false))
                .unwrap_err(),
            "conflict"
        );
        let mut p = Project::open("x".into(), hp_core::Image::black(32, 32, 3).unwrap());
        p.analysis = Some(hp_analyze::analyze(
            p.current.image(),
            &[("FILTER".into(), "ZWO Duo-Band".into())],
            &[],
        ));
        lib.propose(&mut p);
        let c = p.filter_proposal.unwrap();
        assert!(!c.confirmed && c.record.is_none() && c.kind == FilterKind::Unknown);
    }

    #[test]
    fn invalid_changes_do_not_touch_disk_or_builtins() {
        let d = tempfile::tempdir().unwrap();
        let lib = open(d.path());
        let s = lib.update(&token(&lib), save(None, "Jardin", &[], false)).unwrap();
        let before = fs::read(d.path().join(FILE)).unwrap();
        for change in [
            save(None, "", &[], false),
            save(None, "Test", &["a", "A"], false),
            save(None, "Test", &["SHO"], true),
            save(None, "Test", &["no filter"], true),
            save(None, "Test", &["UV/IR"], true),
            save(Some("zwo-duo-band".into()), "Non", &[], true),
            Change::Delete {
                id: "zwo-duo-band".into(),
            },
        ] {
            assert!(lib.update(&s.token, change).is_err());
        }
        assert_eq!(fs::read(d.path().join(FILE)).unwrap(), before);
        assert_eq!(lib.update("old", save(None, "Non", &[], false)).unwrap_err(), "stale");
    }

    #[test]
    fn future_format_cannot_be_replaced_by_an_old_backup() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path();
        let lib = open(dir);
        lib.update(&token(&lib), save(None, "Avant", &[], false)).unwrap();
        let future = br#"{"version":2,"newFormat":[]}"#;
        fs::write(dir.join(FILE), future).unwrap();
        let next = open(dir);
        assert_eq!(
            next.update(&token(&next), save(None, "Après", &[], false)).unwrap_err(),
            "readOnly"
        );
        assert_eq!(fs::read(dir.join(FILE)).unwrap(), future);
    }

    #[test]
    fn duplicate_ids_and_corrupt_files_are_never_silently_discarded() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path();
        let lib = open(dir);
        let mut data = lib.update(&token(&lib), save(None, "Jardin", &[], false)).unwrap().data;
        data.records.push(data.records[0].clone());
        write(dir, FILE, &data).unwrap();
        assert_eq!(read(&dir.join(FILE)).unwrap_err(), "invalid");
        let recovered = open(dir);
        assert!(recovered.current.lock().unwrap().recovered);
        let s = recovered
            .update(&token(&recovered), save(None, "Deux", &[], false))
            .unwrap();
        assert_eq!(s.data.records.len(), 2);
        assert!(
            fs::read_dir(dir)
                .unwrap()
                .any(|e| e.unwrap().file_name().to_string_lossy().starts_with("invalid-"))
        );
        fs::write(dir.join(FILE), b"{").unwrap();
        assert!(open(dir).current.lock().unwrap().recovered);
        fs::write(dir.join(BACKUP), b"broken").unwrap();
        let broken = open(dir);
        assert_eq!(
            broken
                .update(&token(&broken), save(None, "Non", &[], false))
                .unwrap_err(),
            "readOnly"
        );
        assert_eq!(fs::read(dir.join(FILE)).unwrap(), b"{");
    }
}
