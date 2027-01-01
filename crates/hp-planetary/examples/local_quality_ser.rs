//! Opt-in experimental benchmark; source videos remain read-only.
use hp_core::{Image, Job};
use hp_planetary::{
    experimental_local_quality::{Settings, run},
    quality::analyze,
    selection::Selection,
    stack::{Options, stack},
    video::SerReader,
};
use std::{
    fs::{File, create_dir_all},
    io::{BufWriter, Write},
    path::Path,
    time::Instant,
};
fn save(path: &Path, image: &Image) -> std::io::Result<()> {
    let mut file = BufWriter::new(File::create(path)?);
    for p in image.data() {
        file.write_all(&p.to_le_bytes())?;
    }
    file.flush()
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() < 2 {
        return Err("local_quality_ser source.ser output [percent] [step] [radius]".into());
    }
    let folder = Path::new(&args[1]);
    create_dir_all(folder)?;
    let percent = args.get(2).map(|s| s.parse()).transpose()?.unwrap_or(25);
    let step = args.get(3).map(|s| s.parse()).transpose()?.unwrap_or(32);
    let radius = args.get(4).map(|s| s.parse()).transpose()?.unwrap_or(20);
    let automatic = args.get(5).is_some_and(|s| s == "auto");
    let extra = args
        .get(5)
        .filter(|s| s.as_str() != "auto")
        .map(|s| {
            let (step, radius) = s.split_once(':').ok_or("extra mesh requires step:radius")?;
            Ok::<_, Box<dyn std::error::Error>>((step.parse()?, radius.parse()?))
        })
        .transpose()?;
    let mut reader = SerReader::open(File::open(&args[0])?)?;
    let start = Instant::now();
    let analysis = analyze(&mut reader, false, &Job::new())?;
    serde_json::to_writer(BufWriter::new(File::create(folder.join("analysis.json"))?), &analysis)?;
    println!("analysis: {:.2}s", start.elapsed().as_secs_f64());
    for (name, local) in [("current-global", false), ("current-local", true)] {
        let t = Instant::now();
        let s = stack(
            &mut reader,
            &analysis,
            Options {
                selection: Selection {
                    percent: percent as u8,
                    exclude: vec![],
                    include: vec![],
                },
                local,
                weighted: false,
            },
            &Job::new(),
        )?;
        save(&folder.join(format!("{name}.f32")), &s.image)?;
        println!("{name}: {:.2}s", t.elapsed().as_secs_f64());
    }
    for (name, parity) in [("all", None), ("even", Some(0)), ("odd", Some(1))] {
        let t = Instant::now();
        let result = run(
            &mut reader,
            &analysis,
            Settings {
                percent,
                step,
                radius,
                extra,
                automatic,
                parity,
            },
            &Job::new(),
        )?;
        for (mode, image) in ["global", "align", "quality", "both"].iter().zip(&result.images) {
            save(&folder.join(format!("{name}-{mode}.f32")), image)?;
        }
        let seconds = t.elapsed().as_secs_f64();
        if let Some(auto) = &result.report.automatic {
            println!(
                "{name} geometry: {:.3}ms placement + {:.3}ms mapping, {} zones, {:.1}% signal covered; reference {:.1}ms",
                auto.placement_ms,
                auto.mapping_ms,
                result.report.active_nodes.iter().filter(|&&b| b).count(),
                100. * auto.covered_signal_fraction,
                result.report.reference_ms
            );
        }
        serde_json::to_writer_pretty(
            BufWriter::new(File::create(folder.join(format!("{name}.json")))?),
            &serde_json::json!({"seconds":seconds,"report":result.report}),
        )?;
        println!("{name}: {seconds:.2}s");
    }
    Ok(())
}
