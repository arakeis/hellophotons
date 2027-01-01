//! Dossier autonome v1. Le manifeste ne fournit jamais de chemin à ouvrir.
mod finish;
use super::{Analysis, File, Job, Options, Stack, Tasks, Value, VideoReader, json};
pub use finish::*;
use hp_core::Image;
use hp_planetary::{
    stack::Contribution,
    video::{Description, Format, SerReader, TimeTable},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Seek, Write},
    path::{Path, PathBuf},
};
use tempfile::TempDir;

const INVALID: &str = "invalidSession";
const WRITE: &str = "sessionWrite";
const FULL: &str = "storageFull";

fn write_error(error: std::io::Error, fallback: &'static str) -> &'static str {
    match error.kind() {
        std::io::ErrorKind::StorageFull | std::io::ErrorKind::QuotaExceeded => FULL,
        _ => fallback,
    }
}
// Sur certains partages SMB macOS, F_FULLFSYNC est indisponible mais fsync
// est pris en charge. Ne jamais masquer une erreur d’écriture ou de quota.
fn sync_file(file: &File) -> std::io::Result<()> {
    let result = file.sync_all();
    #[cfg(target_os = "macos")]
    if matches!(&result, Err(e) if e.kind() == std::io::ErrorKind::Unsupported) {
        return rustix::fs::fsync(file).map_err(Into::into);
    }
    result
}

const CHANGED: &str = "sourceChanged";
const RAW: &str = "stack.fits";
const MAX_MASK_BYTES: usize = hp_core::MAX_PLANETARY_PIXELS * size_of::<u32>();
const MASK: &str = "coverage.u32";
const PROOF: &str = "provenance.json";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Correction {
    field: String,
    original: Option<String>,
    value: String,
    reason: String,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Evidence<A, C> {
    name: String,
    bytes: String,
    sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hash_mode: Option<SourceHash>,
    description: Description,
    corrections: Vec<Correction>,
    analysis: A,
    options: Options,
    reference: u32,
    contributions: C,
    utc_ticks: Vec<Option<String>>,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
enum SourceHash {
    #[serde(rename = "sampled-3pct-v1")]
    Sampled3PctV1,
}

type Saved = Evidence<Analysis, Vec<Contribution>>;

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

impl Tasks {
    pub(super) fn verify_analysis(&self, job: &Job) -> Result<String, String> {
        let sha256 = self.fingerprint(job)?;
        if self.cache.lock().map_err(|_| CHANGED)?.sha256.as_ref() != Some(&sha256) {
            return Err(CHANGED.into());
        }
        Ok(sha256)
    }

    // Les anciens projets ne possèdent qu'un SHA complet. Leur reprise reste
    // fondée sur les métadonnées ; établir la nouvelle empreinte sans tout relire.
    fn source_fingerprint(&self, e: &Saved, job: &Job) -> Result<String, String> {
        if self.stamp.ok_or(CHANGED)?.0.to_string() != e.bytes {
            return Err(CHANGED.into());
        }
        let hash = self.fingerprint(job)?;
        if e.hash_mode.is_some() && hash != e.sha256 {
            return Err(CHANGED.into());
        }
        Ok(hash)
    }
}

fn order(d: &Description, swap: bool) -> Option<&'static str> {
    d.format
        .is_16bit()
        .then_some(if (d.endian_flag == 1) ^ swap { "big" } else { "little" })
}

fn corrections(d: &Description, swap: bool, items: &[Correction]) -> Result<(), String> {
    let mut fields = std::collections::BTreeSet::new();
    for c in items {
        if !fields.insert(c.field.as_str())
            || c.reason.trim().is_empty()
            || c.reason.chars().count() > 500
            || c.value.trim().is_empty()
            || c.value.chars().count() > 160
        {
            return Err(INVALID.into());
        }
        let ok = match c.field.as_str() {
            "camera" => c.original.as_deref().unwrap_or_default() == d.camera,
            "filter" => c.original.is_none(),
            "byteOrder" => swap && order(d, false) == c.original.as_deref() && order(d, true) == Some(&c.value),
            "utcOffsetTicks" => {
                let offset = c.value.parse::<i64>().map_err(|_| INVALID)?;
                c.original.as_deref() == Some("0")
                    && d.frame_utc_bounds.as_ref().is_some_and(|bounds| {
                        bounds.iter().all(|v| {
                            v.parse::<i64>()
                                .ok()
                                .and_then(|t| t.checked_add(offset))
                                .is_some_and(|t| (1..=3155378975999999999).contains(&t))
                        })
                    })
            }
            _ => false,
        };
        if !ok {
            return Err(INVALID.into());
        }
    }
    if swap != fields.contains("byteOrder") {
        return Err("missingReason".into());
    }
    Ok(())
}

fn artifact(name: &str, data: &[u8]) -> Value {
    json!({"name":name,"sha256":digest(data)})
}

fn manifest<A: std::borrow::Borrow<Analysis>, C>(e: &Evidence<A, C>, proof: &[u8], raw: &[u8], mask: &[u8]) -> Value {
    let d = &e.description;
    let a = e.analysis.borrow();
    let format = serde_json::to_value(d.format).unwrap();
    let endian = (d.endian_flag <= 1).then_some(d.endian_flag);
    let mut doc = json!({"kind":"planetarySession","schemaVersion":1,
        "source":{"id":"capture","name":e.name,"sha256":e.sha256,"bytes":e.bytes,"declared":d.declared,
            "readable":d.readable,"headerUtcTicks":d.header_utc_ticks,"timeTable":d.time_table},
        "decode":{"format":format!("ser.{}",format.as_str().unwrap()),"width":d.width,"height":d.height,
            "endianFlag":endian,"byteOrder":order(d,a.swap())},
        "corrections":e.corrections,
        "steps":[
            {"id":"decode","rev":1,"inputs":["capture"],"params":{"swap":a.swap(),"debayer":"bilinear","recover":d.declared>d.readable}},
            {"id":"global","rev":1,"inputs":["decode"],"params":{"anchor":a.anchor(),"convention":"observedDisplacement"}},
            {"id":"quality","rev":1,"inputs":["global"],"params":{"metric":"centralGradientRms"}},
            {"id":"selection","rev":1,"inputs":["quality"],"params":e.options.selection},
            {"id":"stack","rev":1,"inputs":["decode","selection","global"],"params":{"referenceIndex":e.reference,
               "local":e.options.local,"weighted":e.options.weighted,"interpolation":"bilinear","sum":"f64","order":"source"},
               "evidence":artifact(PROOF,proof)}
        ],
        "result":{"step":"stack","raw":artifact(RAW,raw),"xywh":[0,0,d.width,d.height],
            "planes":if matches!(d.format,Format::Mono8|Format::Mono16){"mono"}else{"rgb"},
            "firstUtcTicks":e.utc_ticks.first(),"lastUtcTicks":e.utc_ticks.last(),"used":e.utc_ticks.len(),"coverage":artifact(MASK,mask)}
    });
    if let Some(mode) = e.hash_mode {
        doc["source"]["hashMode"] = json!(mode);
    }
    doc
}

fn fits(image: &Image, frames: usize, rate: u8, reference: u32, sha: &str) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    hp_io::write_fits(
        &mut bytes,
        image,
        &[
            ("HPSTACK", "T"),
            ("NCOMBINE", &frames.to_string()),
            ("HPKEEP", &rate.to_string()),
            ("HPREF", &reference.to_string()),
            ("HPSHA256", &format!("'{sha}'")),
        ],
    )
    .map_err(|_| WRITE)?;
    Ok(bytes)
}

pub(super) struct Pending(TempDir, PathBuf);
impl Pending {
    pub(super) fn publish(self) -> Result<Value, String> {
        fs::rename(self.0.path(), &self.1).map_err(|e| write_error(e, WRITE))?;
        Ok(json!({"manifest":self.1.join("session.json"),"raw":self.1.join(RAW)}))
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Save {
    pub(super) stack_id: String,
    directory: PathBuf,
    corrections: Vec<Correction>,
}

fn snapshot<'a>(
    tasks: &Tasks,
    reader: &mut SerReader<File>,
    a: &'a Analysis,
    s: &'a Stack,
    corrections_list: Vec<Correction>,
    job: &Job,
) -> Result<Evidence<&'a Analysis, &'a Vec<Contribution>>, String> {
    let description = reader.description().clone();
    corrections(&description, a.swap(), &corrections_list)?;
    let sha256 = tasks.verify_analysis(&job.segment(0., 0.74))?;
    let mut times = Vec::with_capacity(s.contributions.len());
    for c in &s.contributions {
        if job.is_cancelled() {
            return Err("cancelled".into());
        }
        times.push(reader.utc_at(c.index).map_err(|_| CHANGED)?.map(|t| t.to_string()));
    }
    let evidence = Evidence {
        name: tasks.name.clone(),
        description,
        corrections: corrections_list,
        bytes: tasks.stamp.ok_or(CHANGED)?.0.to_string(),
        sha256,
        hash_mode: Some(SourceHash::Sampled3PctV1),
        analysis: a,
        options: s.options.clone(),
        reference: s.reference,
        contributions: &s.contributions,
        utc_ticks: times,
    };
    Ok(evidence)
}

impl Save {
    pub(super) fn prepare(
        self,
        tasks: &Tasks,
        reader: &mut SerReader<File>,
        a: &Analysis,
        s: &Stack,
        job: &Job,
    ) -> Result<Pending, String> {
        let evidence = snapshot(tasks, reader, a, s, self.corrections, job)?;
        let raw = fits(
            &s.image,
            s.contributions.len(),
            s.options.selection.percent,
            s.reference,
            &evidence.sha256,
        )?;
        let mask: Vec<_> = s.coverage.iter().flat_map(|v| v.to_le_bytes()).collect();
        let proof = serde_json::to_vec(&evidence).map_err(|_| WRITE)?;
        let doc = serde_json::to_vec_pretty(&manifest(&evidence, &proof, &raw, &mask)).map_err(|_| WRITE)?;
        let tmp = tempfile::Builder::new()
            .prefix(".hp-")
            .tempdir_in(&self.directory)
            .map_err(|e| write_error(e, WRITE))?;
        for (i, (name, data)) in [(RAW, raw), (MASK, mask), (PROOF, proof), ("session.json", doc)]
            .into_iter()
            .enumerate()
        {
            job.step(0.78 + 0.05 * i as f32).map_err(|_| "cancelled")?;
            let mut f = File::create_new(tmp.path().join(name)).map_err(|e| write_error(e, WRITE))?;
            f.write_all(&data)
                .and_then(|_| sync_file(&f))
                .map_err(|e| write_error(e, WRITE))?;
        }
        // Réouvrir avant publication pour contrôler les pièces réellement écrites.
        read(&tmp.path().join("session.json"))?;
        job.step(1.).map_err(|_| "cancelled")?;
        Ok(Pending(
            tmp,
            self.directory.join(format!(
                "HelloPhotons-{}pct-{}",
                s.options.selection.percent,
                uuid::Uuid::new_v4()
            )),
        ))
    }
}

fn part(path: &Path, limit: u64) -> Result<Vec<u8>, String> {
    let meta = path.symlink_metadata().map_err(|_| INVALID)?;
    if !meta.is_file() || meta.len() > limit {
        return Err(INVALID.into());
    }
    let mut data = Vec::new();
    File::open(path)
        .map_err(|_| INVALID)?
        .take(limit + 1)
        .read_to_end(&mut data)
        .map_err(|_| INVALID)?;
    if data.len() as u64 != meta.len() {
        return Err(INVALID.into());
    }
    Ok(data)
}

fn validate(e: &Saved, image: &Image, mask: &[u8]) -> Result<(), String> {
    let d = &e.description;
    let a = &e.analysis;
    let used = e.contributions.len();
    let channels = if matches!(d.format, Format::Mono8 | Format::Mono16) {
        1
    } else {
        3
    };
    if e.name.is_empty()
        || e.name.contains(['/', '\\'])
        || e.bytes.parse::<u64>().is_err()
        || e.sha256.len() != 64
        || !e
            .sha256
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        || !a.matches_source(d)
        || d.readable > d.declared
        || ![5, 10, 25, 50, 75, 100].contains(&e.options.selection.percent)
        || (image.width(), image.height(), image.channels()) != (d.width as usize, d.height as usize, channels)
        || mask.len() != image.plane_len() * 4
        || used != e.utc_ticks.len()
    {
        return Err(INVALID.into());
    }
    corrections(d, a.swap(), &e.corrections)?;
    let mut selected = e.options.selection.resolve(a).map_err(|_| INVALID)?;
    let first = selected[0];
    if first.index != e.reference || selected.len() != used {
        return Err(INVALID.into());
    }
    selected.sort_by_key(|m| m.index);
    let mut last = 0;
    for ((m, c), t) in selected.iter().zip(&e.contributions).zip(&e.utc_ticks) {
        let weight = if e.options.weighted && first.score > 0. {
            (m.score as f64 / first.score as f64).max(0.1)
        } else {
            1.
        };
        if m.index != c.index
            || c.weight != weight
            || c.shift.dx != m.shift.dx - first.shift.dx
            || c.shift.dy != m.shift.dy - first.shift.dy
            || c.field.is_some() != (e.options.local && c.index != first.index)
        {
            return Err(INVALID.into());
        }
        if let Some(f) = &c.field
            && (f.step != 32
                || f.cols != image.width().div_ceil(32) + 1
                || f.nodes.len() != f.cols * (image.height().div_ceil(32) + 1))
        {
            return Err(INVALID.into());
        }
        if t.is_some() != (d.time_table == TimeTable::Ordered) {
            return Err(INVALID.into());
        }
        if let Some(t) = t {
            let tick = t.parse::<u64>().map_err(|_| INVALID)?;
            if tick <= last || tick > 3155378975999999999 {
                return Err(INVALID.into());
            }
            last = tick;
        }
    }
    for (i, count) in mask.as_chunks::<4>().0.iter().enumerate() {
        let n = u32::from_le_bytes(*count) as usize;
        if n > used {
            return Err(INVALID.into());
        }
        for c in 0..channels {
            let v = image.plane(c)[i];
            if (n == 0 && !v.is_nan()) || (n != 0 && !(0. ..=1.000001).contains(&v)) {
                return Err(INVALID.into());
            }
        }
    }
    Ok(())
}

fn read(path: &Path) -> Result<(Saved, Image, Vec<u8>), String> {
    if path.file_name().and_then(|s| s.to_str()) != Some("session.json") {
        return Err(INVALID.into());
    }
    let dir = path.parent().ok_or(INVALID)?;
    let doc: Value = serde_json::from_slice(&part(path, 8 << 20)?).map_err(|_| INVALID)?;
    if doc["schemaVersion"] != 1 || doc["kind"] != "planetarySession" {
        return Err(INVALID.into());
    }
    let proof = part(&dir.join(PROOF), 384 << 20)?;
    let raw = part(&dir.join(RAW), 26 << 20)?;
    let mask = part(&dir.join(MASK), MAX_MASK_BYTES as u64)?;
    if doc["steps"][4]["evidence"] != artifact(PROOF, &proof) {
        return Err(INVALID.into());
    }
    let e: Saved = serde_json::from_slice(&proof).map_err(|_| INVALID)?;
    if doc != manifest(&e, &proof, &raw, &mask) {
        return Err(INVALID.into());
    }
    let image = hp_io::read_sensor_fits(&raw).map_err(|_| INVALID)?.image;
    validate(&e, &image, &mask)?;
    if fits(
        &image,
        e.contributions.len(),
        e.options.selection.percent,
        e.reference,
        &e.sha256,
    )? != raw
    {
        return Err(INVALID.into());
    }
    Ok((e, image, mask))
}

pub(in crate::planetary) fn resume(path: &Path, tasks: &Tasks, d: &Description) -> Result<Value, String> {
    let (e, _, _) = read(path)?;
    if &e.description != d || tasks.stamp.ok_or(CHANGED)?.0.to_string() != e.bytes {
        return Err(CHANGED.into());
    }
    let hash = tasks.source_fingerprint(&e, &Job::new())?;
    let id = uuid::Uuid::new_v4().to_string();
    let mut cache = tasks.cache.lock().map_err(|_| CHANGED)?;
    let info = json!({"analysisId":id,"usable":e.analysis.ranked().len(),"rejected":e.analysis.rejected().len(),
        "selection":e.options.selection,"local":e.options.local,"weighted":e.options.weighted,"corrections":e.corrections,"swap":e.analysis.swap()});
    cache.sha256 = Some(hash);
    cache.analysis = Some((id, std::sync::Arc::new(e.analysis)));
    Ok(info)
}

#[tauri::command]
pub async fn planetary_session(path: PathBuf) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        use base64::{Engine, engine::general_purpose::STANDARD};
        let (e, image, _) = read(&path)?;
        let png = super::preview(&image)?;
        Ok(
            json!({"name":e.name,"count":e.contributions.len(),"percent":e.options.selection.percent,
            "corrections":e.corrections,"preview":STANDARD.encode(png)}),
        )
    })
    .await
    .map_err(|_| INVALID)?
}

#[cfg(test)]
mod tests {
    use super::*;
    use hp_planetary::{selection::Selection, stack::stack};

    #[test]
    fn reject_replaced_open_capture() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.ser");
        fs::write(&path, b"original".repeat(128)).unwrap();
        let file = File::open(&path).unwrap();
        let tasks = Tasks::new(&file, &path).unwrap();
        let modified = file.metadata().unwrap().modified().unwrap();
        tasks.cache.lock().unwrap().sha256 = Some(tasks.fingerprint(&Job::new()).unwrap());
        fs::write(&path, b"modified".repeat(128)).unwrap();
        File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(modified)
            .unwrap();
        assert_eq!(tasks.verify_analysis(&Job::new()).unwrap_err(), CHANGED);
        fs::rename(&path, dir.path().join("old.ser")).unwrap();
        fs::write(&path, b"replaced".repeat(128)).unwrap();
        File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(modified)
            .unwrap();
        assert_eq!(tasks.check().unwrap_err(), CHANGED);
        fs::remove_file(&path).unwrap();
        assert_eq!(tasks.check().unwrap_err(), CHANGED);
    }

    #[test]
    fn offline_recovery_relocation_and_invalid_files() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("test.ser");
        let mut data = b"LUCAM-RECORDER".to_vec();
        for v in [0u32, 0, 0, 64, 64, 16, 24] {
            data.extend(v.to_le_bytes());
        }
        data.resize(178, 0);
        for n in 0..24 {
            for y in 0i32..64 {
                for x in 0i32..64 {
                    let r = (x - 32 - n % 3).pow(2) + (y - 32).pow(2);
                    let light: u16 = if r < 225 { 32123 + r as u16 * 27 } else { 12 };
                    data.extend(light.to_be_bytes());
                }
            }
        }
        for i in 0..24u64 {
            data.extend((638713702242561773 + i).to_le_bytes());
        }
        fs::write(&path, &data).unwrap();
        let file = File::open(&path).unwrap();
        let tasks = Tasks::new(&file, &path).unwrap();
        let mut reader = SerReader::open(file).unwrap();
        let (a, hash) = tasks.rank(&mut reader, true, &Job::new(), None).unwrap();
        assert_eq!(hash, tasks.fingerprint(&Job::new()).unwrap());
        let options = Options {
            selection: Selection {
                percent: 50,
                exclude: vec![a.ranked()[0].index],
                include: vec![],
            },
            local: false,
            weighted: true,
        };
        let s = stack(&mut reader, &a, options, &Job::new()).unwrap();
        tasks.cache.lock().unwrap().sha256 = Some(hash);
        let save = || Save {
            stack_id: "test".into(),
            directory: folder.path().into(),
            corrections: vec![
                Correction {
                    field: "byteOrder".into(),
                    original: Some("little".into()),
                    value: "big".into(),
                    reason: "capture".into(),
                },
                Correction {
                    field: "utcOffsetTicks".into(),
                    original: Some("0".into()),
                    value: "-30".into(),
                    reason: "clock".into(),
                },
            ],
        };
        let pending = save().prepare(&tasks, &mut reader, &a, &s, &Job::new()).unwrap();
        let manifest = PathBuf::from(pending.publish().unwrap()["manifest"].as_str().unwrap());
        let job = Job::new();
        job.cancel();
        assert_eq!(
            save().prepare(&tasks, &mut reader, &a, &s, &job).err().unwrap(),
            "cancelled"
        );
        let moved = folder.path().join("moved.ser");
        fs::rename(&path, &moved).unwrap();
        let (stored, img, _) = read(&manifest).unwrap();
        assert_eq!(stored.contributions.len(), s.contributions.len());
        assert_eq!(stored.corrections.len(), 2);
        assert!(
            img.data()
                .iter()
                .zip(s.image.data())
                .all(|(x, y)| x.to_bits() == y.to_bits())
        );
        let relink = |path: &Path| {
            let f = File::open(path).unwrap();
            let tasks = Tasks::new(&f, path).unwrap();
            resume(&manifest, &tasks, SerReader::open(f).unwrap().description())
        };
        assert_eq!(relink(&moved).unwrap()["swap"], true);
        // Une modification dans un extrait est détectée à la reprise.
        let other = data.len() / 2;
        data[other] ^= 1;
        fs::write(&path, data).unwrap();
        assert_eq!(relink(&path).unwrap_err(), CHANGED);
        let dir = manifest.parent().unwrap();
        for name in [MASK, RAW, PROOF] {
            let part = dir.join(name);
            let mut original = fs::read(&part).unwrap();
            original[3] ^= 1;
            fs::write(&part, &original).unwrap();
            assert!(read(&manifest).is_err());
            original[3] ^= 1;
            fs::write(&part, &original).unwrap();
        }
        let mut doc: Value = serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
        doc["schemaVersion"] = json!(2);
        fs::write(&manifest, doc.to_string()).unwrap();
        assert!(read(&manifest).is_err());
        doc["schemaVersion"] = json!(1);
        doc["result"]["raw"]["name"] = json!("../stack.fits");
        fs::write(&manifest, doc.to_string()).unwrap();
        assert!(read(&manifest).is_err());
        doc["result"]["raw"]["name"] = json!(RAW);
        fs::write(&manifest, doc.to_string()).unwrap();
        assert!(read(&manifest).is_ok());
        #[cfg(unix)]
        {
            let copy = folder.path().join("external.fits");
            fs::rename(dir.join(RAW), &copy).unwrap();
            std::os::unix::fs::symlink(copy, dir.join(RAW)).unwrap();
            assert!(read(&manifest).is_err());
        }
    }
}
