//! Banc P2. Sorties locales en plans f32 little-endian, sans traitement d'affichage.
use hp_core::Job;
use hp_planetary::{
    quality::analyze,
    selection::Selection,
    stack::{Options, stack},
    video::SerReader,
};
use std::{
    fs::{File, create_dir_all},
    io::{BufWriter, Write},
    path::PathBuf,
    time::Instant,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let mut reader = SerReader::open(File::open(args.next().ok_or("stack_ser <source.ser> <dossier>")?)?)?;
    let dir = PathBuf::from(args.next().ok_or("dossier manquant")?);
    create_dir_all(&dir)?;
    let job = Job::new();
    let start = Instant::now();
    let a = analyze(&mut reader, false, &job)?;
    serde_json::to_writer(BufWriter::new(File::create(dir.join("analysis.json"))?), &a)?;
    println!(
        "analyse {:?}, {} utilisables, {} rejets",
        start.elapsed(),
        a.ranked().len(),
        a.rejected().len()
    );
    for (percent, local, weighted) in [
        (5, false, false),
        (10, false, false),
        (25, false, false),
        (50, false, false),
        (75, false, false),
        (100, false, false),
        (25, true, false),
        (25, true, true),
    ] {
        let start = Instant::now();
        let name = format!(
            "{percent}-{}-{}",
            if local { "local" } else { "global" },
            if weighted { "weighted" } else { "mean" }
        );
        let s = stack(
            &mut reader,
            &a,
            Options {
                selection: Selection {
                    percent,
                    exclude: vec![],
                    include: vec![],
                },
                local,
                weighted,
            },
            &Job::new(),
        )?;
        let duration = start.elapsed();
        let mut writer = BufWriter::new(File::create(dir.join(format!("{name}.f32")))?);
        for v in s.image.data() {
            writer.write_all(&v.to_le_bytes())?;
        }
        writer.flush()?;
        let fallback = s
            .contributions
            .iter()
            .filter_map(|m| m.field.as_ref())
            .flat_map(|f| &f.nodes)
            .filter(|n| n.is_none())
            .count();
        let report = serde_json::json!({"reference":s.reference,"options":s.options,"seconds":duration.as_secs_f64(),
 "fullCoverage":s.coverage.iter().filter(|&&n|n==s.contributions.len() as u32).count(),"fallback":fallback,"contributions":s.contributions});
        serde_json::to_writer(BufWriter::new(File::create(dir.join(format!("{name}.json")))?), &report)?;
        println!(
            "{name} {:?}, {} images, référence {}",
            duration,
            s.contributions.len(),
            s.reference
        );
    }
    Ok(())
}
