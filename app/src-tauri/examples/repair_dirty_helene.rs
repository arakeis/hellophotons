//! Rejoue le cas de référence sans toucher au projet original.
#[allow(dead_code)]
#[path = "../src/rc_astro.rs"]
mod rc_astro;
use hp_core::{Image, Job, Process};
use hp_process::Registry;
use std::{
    fs::{self, File},
    io::{Read, Seek, SeekFrom, Write},
    path::PathBuf,
};
fn size(f: &mut File) -> u64 {
    let mut b = [0; 8];
    f.read_exact(&mut b).unwrap();
    u64::from_le_bytes(b)
}
fn save(root: &std::path::Path, index: usize, image: &Image) {
    hp_io::write_xisf(
        &mut File::create(root.join(format!("fixed-{index}.xisf"))).unwrap(),
        image,
        &[],
        hp_io::XisfOptions {
            compression: Some(hp_io::Codec::Lz4),
            shuffle: true,
        },
    )
    .unwrap();
}
fn main() {
    let root = PathBuf::from(std::env::args_os().nth(1).unwrap());
    let mut source = File::open("/Users/apple/Downloads/dirty-helene.hellophotons").unwrap();
    source.seek(SeekFrom::Start(8)).unwrap();
    let n = size(&mut source);
    let mut data = vec![0; n as usize];
    source.read_exact(&mut data).unwrap();
    let mut meta: serde_json::Value = serde_json::from_slice(&data).unwrap();
    let cursor = meta["cursor"].as_u64().unwrap() as usize;
    let mut recipe = meta["states"][cursor - 1]["recipe"].clone();
    let entries = recipe["entries"].as_array().unwrap().clone();
    let params = |step| entries.iter().find(|e| e["step"] == step).unwrap()["params"].clone();
    let registry = Registry::new();
    let cli = rc_astro::Cli {
        path: "/usr/local/bin/rc-astro".into(),
        version: Some("2.7.0".into()),
    };
    let runner = hp_external::Runner::default();
    let mut image = hp_io::read_fits(std::path::Path::new(
        "/Users/apple/Downloads/20261218_708872e-dirty_Helene_NGC_6960_image_StackMosaicOnly.fits",
    ))
    .unwrap()
    .image;
    println!("Correct Only protégé");
    let first = root.join("fixed-correct.xisf");
    image = if first.exists() {
        hp_io::read_xisf(&first).unwrap().image
    } else {
        let v = rc_astro::blur(
            &image,
            &cli,
            None,
            &Job::with_progress(|p| println!("correct {:.0}%", p * 100.)),
            &runner,
        )
        .unwrap();
        hp_io::write_xisf(
            &mut File::create(&first).unwrap(),
            &v,
            &[],
            hp_io::XisfOptions {
                compression: Some(hp_io::Codec::Lz4),
                shuffle: true,
            },
        )
        .unwrap();
        v
    };
    println!("Gradient et couleurs");
    image = registry
        .for_step(3)
        .unwrap()
        .run(&image, &params(3), &Job::new())
        .unwrap();
    save(&root, 1, &image);
    let settings = hp_process::color::ColorParams::parse(&params(4)).unwrap();
    let (result, report) = hp_process::color::run(&image, &settings, &Job::new()).unwrap();
    image = result;
    save(&root, 0, &image);
    for e in recipe["entries"].as_array_mut().unwrap() {
        if e["step"] == 4 {
            e["params"]["gains"] = serde_json::json!(report.gains);
            e["params"]["sky"] = serde_json::json!(report.sky);
        }
        if e["step"] == 5 || e["step"] == 11 {
            e["params"]["tileOverlap"] = serde_json::json!(rc_astro::BLUR_OVERLAP);
            e["params"]["borderPadding"] = serde_json::json!(rc_astro::BLUR_MARGIN);
            e["params"]["preserveBackground"] = serde_json::json!(true);
        }
    }
    println!("Netteté BXT protégée");
    image = rc_astro::blur(
        &image,
        &cli,
        Some(serde_json::from_value(params(5)).unwrap()),
        &Job::with_progress(|p| println!("sharp {:.0}%", p * 100.)),
        &runner,
    )
    .unwrap();
    save(&root, 2, &image);
    println!("NoiseXTerminator");
    image = rc_astro::run(
        &image,
        &cli,
        params(6)["intensity"].as_u64().unwrap() as u8,
        &Job::with_progress(|p| println!("noise {:.0}%", p * 100.)),
        &runner,
    )
    .unwrap();
    save(&root, 3, &image);
    println!("GHS");
    image = registry
        .for_step(7)
        .unwrap()
        .run(&image, &params(7), &Job::new())
        .unwrap();
    save(&root, 4, &image);
    let original = image;
    println!("StarXTerminator");
    let object = rc_astro::remove_stars(
        &original,
        &cli,
        &Job::with_progress(|p| println!("stars {:.0}%", p * 100.)),
        &runner,
    )
    .unwrap();
    save(&root, 5, &object);
    let mut stars = original.clone();
    for (v, o) in stars.data_mut().iter_mut().zip(object.data()) {
        *v -= o;
    }
    save(&root, 6, &stars);
    println!("Finition");
    image = registry
        .for_step(9)
        .unwrap()
        .run(&object, &params(9), &Job::new())
        .unwrap();
    save(&root, 7, &image);
    let mut final_image = image.clone();
    for (v, s) in final_image.data_mut().iter_mut().zip(stars.data()) {
        *v = (*v + s).clamp(0., 1.);
    }
    let png = "/Users/apple/Downloads/NGC6960-corrige.png";
    hp_io::write_png(std::io::BufWriter::new(File::create(png).unwrap()), &final_image).unwrap();
    // Les états gardent leur historique ; seuls les pixels et paramètres recalculés sont remplacés.
    for state in meta["states"].as_array_mut().unwrap() {
        for entry in state["recipe"]["entries"].as_array_mut().unwrap() {
            let original = recipe["entries"]
                .as_array()
                .unwrap()
                .iter()
                .find(|e| e["step"] == entry["step"] && e["process"] == entry["process"]);
            if let Some(e) = original {
                entry["params"] = e["params"].clone();
            }
        }
        state["color"] = serde_json::Value::Null;
    }
    meta["step"] = serde_json::json!(10);
    let encoded = serde_json::to_vec(&meta).unwrap();
    let path = "/Users/apple/Downloads/dirty-helene-corrige.hellophotons";
    let mut out = std::io::BufWriter::new(File::create(path).unwrap());
    out.write_all(b"HPROJ\x01\0\0").unwrap();
    out.write_all(&(encoded.len() as u64).to_le_bytes()).unwrap();
    out.write_all(&encoded).unwrap();
    for i in 0..meta["count"].as_u64().unwrap() as usize {
        let data = fs::read(root.join(format!("fixed-{i}.xisf"))).unwrap();
        out.write_all(&(data.len() as u64).to_le_bytes()).unwrap();
        out.write_all(&data).unwrap();
    }
    out.flush().unwrap();
    fs::write(
        "/Users/apple/Downloads/NGC6960-corrige.recette.json",
        serde_json::to_vec_pretty(&recipe).unwrap(),
    )
    .unwrap();
    println!("DONE {png} {path}");
}
