//! Laboratoire local. Les références ne sont jamais réécrites par une vérification.
mod compare;
mod replay;

use crate::{
    project::Project,
    quality::{self, Point, Values},
};
use hp_core::{Action, Entry, Image, Job, Recipe};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    time::Instant,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const USAGE: &str = "--laboratoire optique IMAGE DOSSIER | reference IMAGE RECETTE DOSSIER | verifier IMAGE REFERENCE DOSSIER [--isoler ETAPE] [--repetitions N] [--seuils JSON] [--externes]";

#[derive(Serialize, Deserialize)]
struct Trace {
    index: usize,
    step: u8,
    algorithm: String,
    version: u32,
    input: String,
    output: String,
    dimensions: [usize; 3],
    points: Vec<Point>,
    metrics: Values,
    runs: Vec<f64>,
    unstable: bool,
    artifacts: Vec<String>,
}

fn median(sorted: &[f64]) -> f64 {
    let n = sorted.len();
    (sorted[(n - 1) / 2] + sorted[n / 2]) * 0.5
}

#[derive(Serialize, Deserialize)]
struct Baseline {
    is_reference: bool,
    metrics_version: u32,
    recipe: Recipe,
    traces: Vec<Trace>,
}

struct Options {
    reference: Option<PathBuf>,
    output: PathBuf,
    external: bool,
    isolated: Option<u8>,
    repeat: usize,
    rules: compare::Rules,
}

fn write_json(path: &Path, data: &impl Serialize) -> Result<()> {
    fs::write(path, serde_json::to_vec_pretty(data)?)?;
    Ok(())
}

// Les flottants négatifs et hors gamut doivent survivre au rejeu isolé.
// Les codecs d'import destinés à la photo normalisent ces valeurs.
fn save_frame(dir: &Path, index: usize, img: &Image) -> Result<()> {
    let mut file = fs::File::create(dir.join(format!("{index}.f32")))?;
    let mut buf = Vec::with_capacity(262144);
    for chunk in img.data().chunks(65536) {
        buf.clear();
        for v in chunk {
            buf.extend_from_slice(&v.to_le_bytes());
        }
        file.write_all(&buf)?;
    }
    Ok(())
}
fn load_frame(dir: &Path, t: &Trace) -> Result<Image> {
    let [w, h, c] = t.dimensions;
    let mut file = fs::File::open(dir.join(format!("{}.f32", t.index)))?;
    let n = w
        .checked_mul(h)
        .and_then(|n| n.checked_mul(c))
        .ok_or("Dimensions invalides")?;
    if !matches!(c, 1 | 3) || n.checked_mul(4) != Some(file.metadata()?.len() as usize) {
        return Err("Instantané incomplet".into());
    }
    let mut data = Vec::with_capacity(n);
    let mut buf = vec![0; 262144];
    while data.len() < n {
        let size = buf.len().min((n - data.len()) * 4);
        file.read_exact(&mut buf[..size])?;
        data.extend(buf[..size].as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)));
    }
    let img = Image::from_planes(w, h, c, data)?;
    if quality::fingerprint(&img) != t.output {
        return Err(format!("Instantané {} altéré", t.index).into());
    }
    Ok(img)
}

fn optical_recipe(p: &Project) -> Recipe {
    let mut r = p.recipe.clone();
    r.push(Entry {
        step: 11,
        action: Action::Applied,
        process: hp_process::optics::ID.into(),
        params: json!({"engine":"integrated","correctOnly":true,"version":hp_process::optics::VERSION}),
        label: "Correction optique".into(),
        at: 0,
        duration_ms: 0,
        quality: None,
        preview_sd: None,
    });
    r
}

fn encode(p: &Project, e: &Entry, image: &Image, dir: &Path, index: usize) -> Result<Vec<String>> {
    use sha2::{Digest, Sha256};
    let formats: Vec<hp_io::ExportFormat> = serde_json::from_value(e.params["formats"].clone())?;
    if formats.is_empty() {
        return Err("Aucun format d’export".into());
    }
    let jpeg = e.params["jpegQuality"].as_u64().unwrap_or(92).clamp(1, 100) as u8;
    let mut header = p.header.clone();
    if let Some(saved) = e.params.get("wcs") {
        let wcs: Option<hp_analyze::wcs::Wcs> = serde_json::from_value(saved.clone())?;
        if let Some(wcs) = wcs {
            wcs.write_header(&mut header);
        } else {
            header.retain(|(key, _)| !hp_analyze::wcs::is_wcs_key(key));
        }
    }
    let mut paths = hp_io::export(&dir.join(format!("export-{index}")), image, &header, &formats, jpeg)?;
    let finish: crate::FinishExport = serde_json::from_value(e.params.clone())?;
    if finish
        .annotation
        .as_ref()
        .is_some_and(|o| o.clean_copy && !o.clean_only && o.overlays())
    {
        let mut clean = e.clone();
        clean.params["annotation"]["cleanOnly"] = json!(true);
        let raster = replay::calculate(p, &clean, &p.current, false)?;
        paths.extend(hp_io::export(
            &dir.join(format!("export-{index}-sans-annotations")),
            &raster,
            &header,
            &formats,
            jpeg,
        )?);
    }
    paths
        .iter()
        .map(|path| {
            let mut hash = Sha256::new();
            std::io::copy(&mut fs::File::open(path)?, &mut hash)?;
            Ok(format!("{:x}", hash.finalize()))
        })
        .collect()
}

fn run_image(p: &mut Project, e: &Entry, index: usize, opt: &Options, old: Option<&Trace>) -> Result<Trace> {
    let source = replay::input(p, e)?;
    let mut runs = Vec::new();
    let mut first = None;
    let mut unstable = false;
    let mut artifacts = Vec::new();
    for _ in 0..opt.repeat {
        let start = Instant::now();
        let image = replay::calculate(p, e, &source, opt.external)?;
        let hashes = if e.step == 10 {
            encode(p, e, &image, &opt.output, index)?
        } else {
            vec![]
        };
        runs.push(start.elapsed().as_secs_f64() * 1000.);
        if let Some(img) = &first {
            let original: &Image = img;
            unstable |= original.data().len() != image.data().len()
                || original.width() != image.width()
                || original.height() != image.height()
                || original
                    .data()
                    .iter()
                    .zip(image.data())
                    .any(|(a, b)| a.to_bits() != b.to_bits())
                || hashes != artifacts;
        } else {
            first = Some(image);
            artifacts = hashes;
        }
    }
    runs.sort_by(f64::total_cmp);
    let duration = median(&runs).round() as u64;
    let image = first.unwrap();
    let size = [image.width(), image.height(), image.channels()];
    let points = if let Some(t) = old {
        t.points.clone()
    } else {
        let field = if e.step == 2 { &image } else { source.image() };
        hp_analyze::stars::detect(field, &Job::new())?
            .iter()
            .map(|s| [s.x as usize, s.y as usize])
            .collect()
    };
    if opt.reference.is_none() {
        save_frame(&opt.output, index, &image)?;
    }
    let mut metrics = compare::metrics(&image, source.image(), &points, e.step);
    if e.step == 10 {
        let formats: Vec<hp_io::ExportFormat> = serde_json::from_value(e.params["formats"].clone())?;
        p.export_measured(&formats, &[], duration, &image);
        let mut settings = e.params.clone();
        settings["files"] = json!([]);
        p.record_finish(settings);
    } else {
        replay::commit(p, e, source.clone(), image, duration)?;
        if let Some(layers) = p.star_layers.as_ref().filter(|_| e.step == 8) {
            let mut error = 0.;
            for ((&a, &b), &s) in layers
                .original
                .image()
                .data()
                .iter()
                .zip(layers.object.image().data())
                .zip(layers.stars.image().data())
            {
                error += ((b + s - a) as f64).powi(2);
            }
            metrics.insert(
                "full.recompositionRmse".into(),
                (error / source.image().data().len() as f64).sqrt(),
            );
        }
    }
    let q = p.recipe.entries().last().unwrap().quality.as_ref().unwrap();
    metrics.extend(q.after.values.clone());
    metrics.extend(q.effects.clone());
    Ok(Trace {
        index,
        step: e.step,
        algorithm: q.algorithm.clone(),
        version: q.algorithm_version,
        input: source.metrics().fingerprint.clone(),
        output: q.after.fingerprint.clone(),
        dimensions: size,
        points,
        metrics,
        runs,
        unstable,
        artifacts,
    })
}

fn execute(mut p: Project, recipe: Recipe, opt: &Options, baseline: Option<&Baseline>) -> Result<i32> {
    let entries = recipe.entries();
    let first = entries
        .first()
        .filter(|e| e.process == "load" && e.step == 1 && e.action == Action::Applied)
        .ok_or("Recette sans chargement initial")?;
    let source = p.current.metrics();
    if let Some(q) = &first.quality {
        if q.after.fingerprint != source.fingerprint {
            return Err("L’empreinte de la source ne correspond pas à la recette".into());
        }
    } else if p.name != recipe.source {
        return Err("Ancienne recette sans empreinte, nom de fichier différent".into());
    }
    let selected = opt
        .isolated
        .map(|step| {
            entries
                .iter()
                .rposition(|e| e.step == step && step != 1 && e.action == Action::Applied)
                .ok_or("Étape à isoler absente ou passée")
        })
        .transpose()?;
    let mut traces = Vec::new();
    let mut rows = Vec::new();
    let mut first_change = None;
    let mut first_alert = None;
    let mut rc = 0;
    for (i, e) in entries.iter().enumerate().skip(1) {
        let index = i + 1;
        if selected.is_some_and(|n| i > n) {
            break;
        }
        if e.action == Action::Skipped && !e.process.is_empty() {
            return Err("Étape passée avec traitement ambigu".into());
        }
        if e.action == Action::Skipped {
            p.skip(e.step)?;
            continue;
        }
        if e.step == 1 && e.process == "identify" {
            p.confirm(serde_json::from_value(e.params.clone())?);
            continue;
        }
        let old = baseline
            .map(|b| {
                b.traces
                    .iter()
                    .find(|t| t.index == index)
                    .ok_or("Mesure de référence manquante")
            })
            .transpose()?;
        if let Some(t) = old {
            let q = e.quality.as_ref().ok_or("Action de référence sans mesures")?;
            if t.step != e.step
                || t.algorithm != quality::algorithm(&e.process).0
                || t.algorithm != q.algorithm
                || t.version != q.algorithm_version
                || q.metrics_version != quality::METRICS_VERSION
                || t.output != q.after.fingerprint
                || q.before.as_ref().is_none_or(|m| t.input != m.fingerprint)
                || t.runs.is_empty()
                || t.points
                    .iter()
                    .any(|&[x, y]| x >= t.dimensions[0] || y >= t.dimensions[1])
                || ["width", "height", "channels"]
                    .iter()
                    .zip(t.dimensions)
                    .any(|(key, n)| q.after.values.get(*key) != Some(&(n as f64)))
            {
                return Err(format!("Référence incohérente à l’action {index}").into());
            }
        }
        if selected.is_some_and(|n| i < n) {
            if e.step != 10 {
                let frame = load_frame(opt.reference.as_ref().unwrap(), old.unwrap())?;
                let src = replay::input(&p, e)?;
                replay::commit(&mut p, e, src, frame, 0)?;
            }
            continue;
        }
        if let Some(b) = old
            && selected.is_some()
            && replay::input(&p, e)?.metrics().fingerprint != b.input
        {
            return Err("Entrée de l’étape isolée différente".into());
        }
        let linear = !p.ctx.stretched && !matches!(e.step, 7..=10);
        let t =
            run_image(&mut p, e, index, opt, old).map_err(|err| format!("Action {index} ({}) — {err}", e.process))?;
        let mut row =
            json!({"index":index,"step":e.step,"process":e.process,"medianMs":median(&t.runs),"unstable":t.unstable});
        if let Some(b) = old {
            let mut verdict = compare::compare(b, &t, e.step, &opt.rules);
            if t.output != b.output || t.artifacts != b.artifacts || t.unstable {
                first_change.get_or_insert(index);
                if t.dimensions == b.dimensions && t.output != b.output {
                    let reference = load_frame(opt.reference.as_ref().unwrap(), b)?;
                    let export;
                    let current = if e.step == 10 {
                        export = replay::calculate(&p, e, &p.current, false)?;
                        &export
                    } else {
                        p.current.image()
                    };
                    verdict["regions"] = json!(compare::regions(&reference, current, &opt.output, index, linear)?);
                }
            }
            if verdict["status"] != "stable" {
                first_alert.get_or_insert(index);
            }
            if verdict["status"] == "régression" {
                rc = 3;
            } else if verdict["status"] == "à examiner" {
                rc = rc.max(2);
            }
            row["comparison"] = verdict;
        } else {
            let matches = e.quality.as_ref().map(|q| {
                q.after.fingerprint == t.output && q.before.as_ref().is_some_and(|m| m.fingerprint == t.input)
            });
            row["matchesOriginalRecipe"] = json!(matches);
            if matches == Some(false) || t.unstable {
                rc = 2;
                first_change.get_or_insert(index);
            }
        }
        eprintln!(
            "Action {index} · {} · {:.1} ms · {}",
            e.process,
            median(&t.runs),
            row["comparison"]["status"]
                .as_str()
                .unwrap_or(if t.unstable { "instable" } else { "référence" })
        );
        rows.push(row);
        traces.push(t);
    }
    if traces.is_empty() {
        return Err("Aucun traitement à mesurer".into());
    }
    let report = json!({"firstDivergence":first_change,"firstOutOfTolerance":first_alert,"exitCode":rc,"isolatedStep":opt.isolated,"actions":rows,
        "sourceVerified":first.quality.is_some(),"os":std::env::consts::OS,"arch":std::env::consts::ARCH});
    let snapshot = Baseline {
        is_reference: baseline.is_none(),
        metrics_version: quality::METRICS_VERSION,
        recipe: p.recipe,
        traces,
    };
    write_json(&opt.output.join("rapport.json"), &report)?;
    write_json(&opt.output.join("seuils.json"), &opt.rules)?;
    write_json(&opt.output.join("mesures.json"), &snapshot)?;
    Ok(rc)
}

pub fn run(args: Vec<String>) -> Result<i32> {
    let mut args = args.into_iter();
    let cmd = args.next().ok_or(USAGE)?;
    let image = PathBuf::from(args.next().ok_or(USAGE)?);
    let path = if cmd == "optique" {
        None
    } else {
        Some(PathBuf::from(args.next().ok_or(USAGE)?))
    };
    let output = PathBuf::from(args.next().ok_or(USAGE)?);
    let mut opt = Options {
        reference: None,
        output,
        external: false,
        isolated: None,
        repeat: 1,
        rules: compare::defaults(),
    };
    if cmd == "verifier" {
        let saved = path.as_ref().ok_or(USAGE)?.join("seuils.json");
        let rules: compare::Rules = serde_json::from_slice(&fs::read(saved)?)?;
        opt.rules.extend(rules);
    }
    while let Some(key) = args.next() {
        match key.as_str() {
            "--externes" => opt.external = true,
            "--isoler" if cmd == "verifier" => opt.isolated = Some(args.next().ok_or(USAGE)?.parse()?),
            "--repetitions" => opt.repeat = args.next().ok_or(USAGE)?.parse()?,
            "--seuils" => {
                let rules: compare::Rules = serde_json::from_slice(&fs::read(args.next().ok_or(USAGE)?)?)?;
                opt.rules.extend(rules);
            }
            _ => return Err(USAGE.into()),
        }
    }
    if opt.rules.values().any(|r| r.absolute < 0. || r.relative < 0.) {
        return Err("Tolérance négative".into());
    }
    if !(1..=25).contains(&opt.repeat) {
        return Err("Choisir entre 1 et 25 répétitions".into());
    }
    let start = Instant::now();
    let file = hp_io::read_image(&image)?;
    let mut project = Project::open(image.file_name().unwrap().to_string_lossy().into(), file.image);
    project.record_load(start.elapsed().as_millis() as u64);
    project.header = file.header;
    if let Some(wcs) = hp_analyze::wcs::Wcs::from_header(&project.header) {
        project.set_wcs(wcs);
    }
    let mut baseline = None;
    let recipe = match cmd.as_str() {
        "optique" => optical_recipe(&project),
        "reference" => Recipe::from_json(&fs::read_to_string(path.unwrap())?)?,
        "verifier" => {
            let folder = path.unwrap();
            let b: Baseline = serde_json::from_slice(&fs::read(folder.join("mesures.json"))?)?;
            if !b.is_reference {
                return Err("Utiliser une référence complète, pas un rapport de vérification".into());
            }
            if b.metrics_version != quality::METRICS_VERSION {
                return Err("Version des métriques incompatible, recréer une référence distincte".into());
            }
            opt.reference = Some(folder);
            let recipe = b.recipe.clone();
            baseline = Some(b);
            recipe
        }
        _ => return Err(USAGE.into()),
    };
    if recipe.schema_version > 2 {
        return Err("Version de recette inconnue".into());
    }
    fs::create_dir(&opt.output)?;
    execute(project, recipe, &opt, baseline.as_ref())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replay_legacy_adjustments_and_detect_regression() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let image = root.join("input.fits");
        let mut img = Image::from_planes(96, 96, 1, vec![0.25; 96 * 96])?;
        for y in 0..96 {
            img.data_mut()[y * 96 + 80] = 1.;
        }
        hp_io::save_image(&image, &img, &[])?;
        let crop = |x: usize| {
            let frame = json!({"x":x,"y":0,"width":72,"height":80});
            json!({"step":2,"process":"crop","action":"applied","params":{"frame":frame,"auto":frame,"ratio":"free","rotate":0,"mirror":false},"at":0,"duration_ms":0,"label":"Recadrage"})
        };
        let recipe = json!({"source":"input.fits","entries":[
            {"step":1,"process":"load","action":"applied","params":null,"at":0,"duration_ms":0,"label":"Ouverture"},
            crop(0),crop(1),
            {"step":10,"process":"export","action":"applied","params":{"formats":["png"],"files":[image]},"at":0,"duration_ms":0,"label":"Export"}
        ]});
        write_json(&root.join("recipe.json"), &recipe)?;
        let invoke = |cmd: &str, input: &str, out: &str, step: Option<&str>| {
            let mut args = vec![cmd.to_owned()];
            for name in ["input.fits", input, out] {
                args.push(root.join(name).display().to_string());
            }
            if let Some(step) = step {
                args.extend(["--isoler".into(), step.into()]);
            }
            run(args)
        };
        assert_eq!(invoke("reference", "recipe.json", "ref", None)?, 0);
        assert_eq!(invoke("verifier", "ref", "full", None)?, 0);
        assert_eq!(invoke("verifier", "ref", "one", Some("10"))?, 0);
        assert!(invoke("verifier", "ref", "one", None).is_err());
        let path = root.join("ref/mesures.json");
        let mut baseline: serde_json::Value = serde_json::from_slice(&fs::read(&path)?)?;
        // Simuler le décalage d’un recadrage avec apparition d’une colonne saturée.
        baseline["recipe"]["entries"][2]["params"]["frame"]["x"] = json!(12);
        write_json(&path, &baseline)?;
        assert_eq!(invoke("verifier", "ref", "changed", None)?, 3);
        let report: serde_json::Value = serde_json::from_slice(&fs::read(root.join("changed/rapport.json"))?)?;
        assert_eq!(report["firstDivergence"], 3);
        assert_eq!(report["actions"][1]["comparison"]["status"], "régression");
        assert_eq!(report["actions"][2]["comparison"]["inputChanged"], true);
        assert!(root.join("changed/zone-3-0.png").exists());
        fs::write(root.join("ref/3.f32"), b"broken")?;
        assert!(invoke("verifier", "ref", "broken", Some("10")).is_err());
        img.data_mut()[0] = 0.75;
        hp_io::save_image(&image, &img, &[])?;
        assert!(invoke("verifier", "ref", "wrong-source", None).is_err());
        Ok(())
    }
}
