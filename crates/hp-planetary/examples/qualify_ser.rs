//! Un processus par acquisition pour mesurer le pic résident indépendamment.
use hp_core::Job;
use hp_planetary::{
    quality::analyze,
    selection::Selection,
    stack::{Options, stack},
    trials::compare,
    video::{SerReader, VideoReader},
};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{fs::File, time::Instant};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let source = std::env::args_os().nth(1).ok_or("qualify_ser <source.ser>")?;
    let file = File::open(source)?;
    let bytes = file.metadata()?.len();
    let mut reader = SerReader::open(file)?;
    let start = Instant::now();
    let analysis = analyze(&mut reader, false, &Job::new())?;
    let analyze_s = start.elapsed().as_secs_f64();
    let start = Instant::now();
    let trials = compare(&mut reader, &analysis, &Job::new())?;
    let compare_s = start.elapsed().as_secs_f64();
    let mut hash = Sha256::new();
    for trial in &trials {
        hash.update(&trial.preview.rgb);
    }
    let trial_sha256 = format!("{:x}", hash.finalize());
    let start = Instant::now();
    let result = stack(
        &mut reader,
        &analysis,
        Options {
            selection: Selection {
                percent: 25,
                include: vec![],
                exclude: vec![],
            },
            local: true,
            weighted: true,
        },
        &Job::new(),
    )?;
    let stack_s = start.elapsed().as_secs_f64();
    let mut hash = Sha256::new();
    for v in result.image.data() {
        hash.update(v.to_le_bytes());
    }
    let d = reader.description();
    println!(
        "{}",
        json!({"frames":d.readable,"width":d.width,"height":d.height,"format":d.format,"camera":d.camera,
        "sourceBytes":bytes,"usable":analysis.ranked().len(),"kept":result.contributions.len(),
        "analysisSeconds":analyze_s,"comparisonSeconds":compare_s,"stackSeconds":stack_s,
        "trials":trials,"previewSha256":trial_sha256,"stackSha256":format!("{:x}",hash.finalize())})
    );
    Ok(())
}
