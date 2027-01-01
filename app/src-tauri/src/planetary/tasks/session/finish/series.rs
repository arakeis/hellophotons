//! Un projet P3 autonome par capture. L'index ne contient aucun chemin à suivre.
mod animation;
mod composition;
use super::*;
use animation::Movie;
use hp_planetary::{quality::analyze, series::interval};
use std::collections::BTreeSet;

const INVALID_SERIES: &str = "invalidSeries";
const LIMIT: usize = 128;
const INDEX: &str = "series.json";

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum SeriesAction {
    Batch {
        directory: PathBuf,
        inputs: Vec<Input>,
        options: Options,
        profile: Option<Profile>,
    },
    Open {
        path: PathBuf,
    },
    Preview {
        path: PathBuf,
        movie: Movie,
        id: usize,
    },
    Measure {
        path: PathBuf,
        ids: Vec<usize>,
    },
    Compose {
        path: PathBuf,
        recipe: composition::Composition,
        destination: Option<PathBuf>,
    },
    Export {
        path: PathBuf,
        movie: Movie,
        destination: PathBuf,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Input {
    path: PathBuf,
    object: String,
    setup: String,
    filter: String,
    #[serde(default)]
    corrections: Vec<Correction>,
    #[serde(default)]
    swap: bool,
    #[serde(default)]
    suggest_rgb: bool,
    options: Option<Options>,
    profile: Option<Profile>,
}

// Seuls les réglages du profil P3 sont mutualisables.
#[derive(Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    details: [f32; 4],
    denoise: f32,
    contrast: f32,
}

#[derive(Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Clone)]
#[serde(deny_unknown_fields)]
struct Group {
    object: String,
    setup: String,
    filter: String,
    camera: String,
    width: u32,
    height: u32,
    channels: usize,
}

#[derive(Serialize, Deserialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Dates {
    first: String,
    mean: String,
    last: String,
    offset_ticks: String,
}

fn dates(e: &Saved) -> Result<Option<Dates>, String> {
    let d = &e.description;
    if d.time_table != TimeTable::Ordered {
        return Ok(None);
    }
    let bounds = d.frame_utc_bounds.as_ref().ok_or(INVALID)?;
    let start = bounds[0].parse::<u64>().map_err(|_| INVALID)?;
    let end = bounds[1].parse::<u64>().map_err(|_| INVALID)?;
    let offset = correction(e, "utcOffsetTicks")
        .unwrap_or("0")
        .parse::<i64>()
        .map_err(|_| INVALID)?;
    let ticks = e.utc_ticks.iter().zip(&e.contributions).map(|(s, c)| {
        let t = s
            .as_ref()
            .and_then(|v| v.parse::<u64>().ok())
            .filter(|v| (start..=end).contains(v))
            .unwrap_or(0);
        (t, c.weight)
    });
    let times = interval(ticks, offset).map_err(|e| e.to_string())?;
    // ISO 8601, sept décimales fixes pour un ordre lexical exact, même avant 1970.
    let utc = |ticks: u64| -> Result<String, String> {
        let seconds = (ticks / 10_000_000) as i64 - 62_135_596_800;
        let t = chrono::DateTime::from_timestamp(seconds, 0).ok_or(INVALID)?;
        Ok(format!("{}.{:07}Z", t.format("%Y-%m-%dT%H:%M:%S"), ticks % 10_000_000))
    };
    Ok(Some(Dates {
        first: utc(times.first)?,
        mean: utc(times.mean)?,
        last: utc(times.last)?,
        offset_ticks: offset.to_string(),
    }))
}

fn correction<'a>(e: &'a Saved, field: &str) -> Option<&'a str> {
    e.corrections
        .iter()
        .find(|c| c.field == field)
        .map(|c| c.value.as_str())
}

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Row {
    id: usize,
    name: String,
    source_sha256: String,
    project_sha256: String,
    group: Group,
    dates: Option<Dates>,
    count: usize,
    percent: u8,
    half: usize,
    radius: f32,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Series {
    version: u8,
    rows: Vec<Row>,
    errors: Vec<(usize, String)>,
    cancelled: bool,
}

impl Row {
    fn verified(&self, dir: &Path) -> Result<(Root, Recipe, u8), String> {
        let r = self;
        let bytes = part(&project_path(dir, r.id), 419 << 20)?;
        let hash = digest(&bytes);
        if hash != r.project_sha256 {
            return Err(CHANGED.into());
        }
        let (root, recipe, passes) = Root::decode(&bytes)?;
        drop(bytes);
        let g = &r.group;
        if root.row(r.id, g.object.clone(), g.setup.clone(), g.filter.clone(), hash)? != *r {
            return Err(CHANGED.into());
        }
        Ok((root, recipe, passes))
    }
}

fn label(s: &str) -> bool {
    !s.trim().is_empty() && s.trim() == s && s.chars().count() <= 160 && !s.chars().any(char::is_control)
}
fn project_path(dir: &Path, id: usize) -> PathBuf {
    dir.join(format!("capture-{id:03}.hellophotons"))
}

impl Root {
    fn video(&self) -> Result<&Saved, String> {
        match &self.origin {
            Origin::Video(e) => Ok(e),
            Origin::External(_) => Err("missingCapture".into()),
        }
    }
    pub(super) fn disk(&self) -> Result<Disk, String> {
        let e = self.video()?;
        e.analysis
            .ranked()
            .iter()
            .find(|m| m.index == e.reference)
            .map(|m| m.disk)
            .ok_or(INVALID.into())
    }
    fn row(
        &self,
        id: usize,
        object: String,
        setup: String,
        filter: String,
        project_sha256: String,
    ) -> Result<Row, String> {
        let e = self.video()?;
        if ![&object, &setup, &filter].into_iter().all(|v| label(v)) {
            return Err(INVALID_SERIES.into());
        }
        if correction(e, "filter").is_some_and(|v| v != filter) {
            return Err("filterConflict".into());
        }
        let d = &e.description;
        let camera = correction(e, "camera").unwrap_or(&d.camera).to_owned();
        let group = Group {
            object,
            setup,
            filter,
            camera,
            width: d.width,
            height: d.height,
            channels: self.image.channels(),
        };
        let disk = self.disk()?;
        Ok(Row {
            id,
            name: e.name.clone(),
            source_sha256: e.sha256.clone(),
            project_sha256,
            group,
            dates: dates(e)?,
            count: e.contributions.len(),
            percent: e.options.selection.percent,
            half: disk.preview_half,
            radius: disk.radius,
        })
    }
}

fn from_ser(
    path: &Path,
    swap: bool,
    corrections_list: Vec<Correction>,
    options: Options,
    job: &Job,
) -> Result<Root, String> {
    if !path.is_file() {
        return Err(CHANGED.into());
    }
    let file = File::open(path).map_err(|_| CHANGED)?;
    let tasks = Tasks::new(&file, path).map_err(|_| CHANGED)?;
    let mut reader = SerReader::open(file).map_err(|e| e.to_string())?;
    let d = reader.description();
    if d.declared != d.readable {
        return Err("partialFrames".into());
    }
    if swap && !d.format.is_16bit() {
        return Err(INVALID.into());
    }
    corrections(d, swap, &corrections_list)?;
    let hash = tasks.fingerprint(&job.segment(0., 0.08))?;
    tasks.cache.lock().map_err(|_| CHANGED)?.sha256 = Some(hash);
    let a = analyze(&mut reader, swap, &job.segment(0.08, 0.5)).map_err(|e| e.to_string())?;
    let stack = stack(&mut reader, &a, options, &job.segment(0.5, 0.9)).map_err(|e| e.to_string())?;
    let proof = snapshot(&tasks, &mut reader, &a, &stack, corrections_list, &job.segment(0.9, 1.))?;
    let evidence = Saved {
        name: proof.name,
        bytes: proof.bytes,
        sha256: proof.sha256,
        description: proof.description,
        corrections: proof.corrections,
        options: proof.options,
        reference: proof.reference,
        utc_ticks: proof.utc_ticks,
        analysis: a,
        contributions: stack.contributions,
    };
    let mask: Vec<_> = stack.coverage.into_iter().flat_map(u32::to_le_bytes).collect();
    validate(&evidence, &stack.image, &mask)?;
    Ok(Root {
        origin: Origin::Video(Box::new(evidence)),
        image: stack.image,
        mask,
        psf: None,
    })
}

fn prepare(
    input: Input,
    options: &Options,
    profile: Option<Profile>,
    dir: &Path,
    id: usize,
    job: &Job,
) -> Result<Row, String> {
    let path = &input.path;
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let (root, mut recipe, passes) = if ext == "ser" {
        (
            from_ser(
                path,
                input.swap,
                input.corrections,
                input.options.unwrap_or_else(|| options.clone()),
                &job.segment(0., 0.85),
            )?,
            Recipe::default(),
            0,
        )
    } else {
        if input.swap || !input.corrections.is_empty() || input.options.is_some() {
            return Err("immutableStack".into());
        }
        match ext.as_str() {
            "json" => (Root::from_session(path)?, Recipe::default(), 0),
            "hellophotons" => Root::decode(&part(path, 419 << 20)?)?,
            _ => return Err(INVALID_SERIES.into()),
        }
    };
    // Comme dans P3, la mesure est propre à chaque pile. Un projet
    // déjà réglé conserve sa recette, y compris si elle est neutre.
    if input.suggest_rgb && ext != "hellophotons" && root.image.channels() == 3 {
        let Recipe::V1 {
            alignment,
            gains,
            saturation,
            ..
        } = &mut recipe;
        if let Some(a) = engine::suggest(&root.image, &job.segment(0.85, 0.98)).map_err(|e| e.to_string())? {
            *alignment = a;
        }
        if let Some(g) = engine::suggest_gains(&root.image) {
            *gains = g;
            *saturation = 1.15;
        }
    }
    if let Some(p) = input.profile.or(profile) {
        let Recipe::V1 {
            details,
            denoise,
            contrast,
            ..
        } = &mut recipe;
        *details = p.details;
        *denoise = p.denoise;
        *contrast = p.contrast;
    }
    let bytes = root.project(recipe, passes)?;
    let row = root.row(id, input.object, input.setup, input.filter, digest(&bytes))?;
    drop(root);
    if job.is_cancelled() {
        return Err("cancelled".into());
    }
    publish(&project_path(dir, id), "hellophotons", bytes)?;
    Ok(row)
}

fn batch(
    directory: &Path,
    inputs: Vec<Input>,
    options: Options,
    profile: Option<Profile>,
    job: &Job,
) -> Result<Value, String> {
    let n = inputs.len();
    if !(1..=LIMIT).contains(&n) || !options.selection.include.is_empty() || !options.selection.exclude.is_empty() {
        return Err(INVALID_SERIES.into());
    }
    let dir = directory.join(format!("HelloPhotons-{}", uuid::Uuid::new_v4()));
    fs::create_dir(&dir).map_err(|e| write_error(e, FAILED))?;
    let path = dir.join(INDEX);
    let mut doc = Series {
        version: 1,
        rows: vec![],
        errors: vec![],
        cancelled: false,
    };
    for (id, input) in inputs.into_iter().enumerate() {
        if job.is_cancelled() {
            doc.cancelled = true;
            break;
        }
        let part = job.segment(id as f32 / n as f32, (id + 1) as f32 / n as f32);
        match prepare(input, &options, profile, &dir, id, &part.segment(0., 0.9)) {
            Ok(row) => doc.rows.push(row),
            Err(error) if error == "cancelled" => {
                doc.cancelled = true;
                break;
            }
            Err(error) if error == FULL => return Err(error),
            Err(error) => doc.errors.push((id, error)),
        }
        // Un arrêt entre deux prises laisse un index complet et explicitement
        // interrompu. Le précédent reste lisible si la nouvelle écriture échoue.
        if id + 1 < n {
            doc.cancelled = true;
            checkpoint(&path, &mut doc, Write::write_all)?;
            doc.cancelled = false;
        }
        if part.step(1.).is_err() {
            doc.cancelled = true;
            break;
        }
    }
    checkpoint(&path, &mut doc, Write::write_all)?;
    Ok(json!({"path":path,"series":doc}))
}

fn checkpoint(
    path: &Path,
    doc: &mut Series,
    write: impl FnOnce(&mut File, &[u8]) -> std::io::Result<()>,
) -> Result<(), String> {
    doc.rows.sort_by(|a, b| {
        let key = |r: &Row| r.dates.is_none();
        a.group.cmp(&b.group).then_with(|| key(a).cmp(&key(b))).then_with(|| {
            a.dates
                .as_ref()
                .map(|d| &d.mean)
                .cmp(&b.dates.as_ref().map(|d| &d.mean))
        })
    });
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().ok_or(FAILED)?).map_err(|e| write_error(e, FAILED))?;
    let data = serde_json::to_vec_pretty(doc).map_err(|_| FAILED)?;
    write(tmp.as_file_mut(), &data)
        .and_then(|_| tmp.as_file().sync_all())
        .map_err(|e| write_error(e, FAILED))?;
    // Le dossier est neuf et propre à ce lot. Seul son index est remplacé.
    tmp.persist(path).map_err(|e| write_error(e.error, FAILED))?;
    Ok(())
}

fn load(path: &Path) -> Result<Series, String> {
    if path.file_name().and_then(|v| v.to_str()) != Some(INDEX) {
        return Err(INVALID_SERIES.into());
    }
    let doc: Series = serde_json::from_slice(&part(path, 2 << 20)?).map_err(|_| INVALID_SERIES)?;
    let mut ids = BTreeSet::new();
    if doc.version != 1
        || doc.rows.len() + doc.errors.len() > LIMIT
        || doc.rows.iter().any(|r| {
            r.id >= LIMIT
                || !ids.insert(r.id)
                || !(8..=512).contains(&r.half)
                || !matches!(r.group.channels, 1 | 3)
                || r.radius <= 0.
        })
    {
        return Err(INVALID_SERIES.into());
    }
    Ok(doc)
}

#[tauri::command]
pub async fn planetary_series(
    action: SeriesAction,
    request_id: String,
    progress: Channel<f32>,
    finish: State<'_, FinishState>,
) -> Result<Value, String> {
    let job = finish.start(request_id, progress)?;
    let result = tauri::async_runtime::spawn_blocking(move || match action {
        SeriesAction::Batch {
            directory,
            inputs,
            options,
            profile,
        } => batch(&directory, inputs, options, profile, &job),
        SeriesAction::Open { path } => Ok(json!({"path":path,"series":load(&path)?})),
        SeriesAction::Preview { path, movie, id } => movie.preview(&path, id, &job),
        SeriesAction::Measure { path, ids } => composition::measure(&path, &ids, &job),
        SeriesAction::Compose {
            path,
            recipe,
            destination,
        } => recipe.run(&path, destination.as_deref(), &job),
        SeriesAction::Export {
            path,
            movie,
            destination,
        } => movie.export(&path, &destination, &job),
    })
    .await;
    finish.end();
    result.map_err(|_| INVALID_SERIES)?
}

#[cfg(test)]
mod tests;
