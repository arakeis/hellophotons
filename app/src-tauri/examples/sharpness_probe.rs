//! Diagnostic reproductible de la netteté sur les pixels d’un projet extrait.
use hp_analyze::{Frame, psf};
use hp_core::{Image, Job, stats::median_in_place};
use hp_preview::DisplayStretch;
use hp_process::deconvolution::{self, Settings};
use serde_json::json;
use std::{
    fs::{self, File},
    path::PathBuf,
};

fn lum(img: &Image, i: usize) -> f32 {
    if img.channels() == 1 {
        img.plane(0)[i]
    } else {
        0.2126 * img.plane(0)[i] + 0.7152 * img.plane(1)[i] + 0.0722 * img.plane(2)[i]
    }
}
fn median(mut values: Vec<f32>) -> f32 {
    median_in_place(&mut values)
}
fn quantile(mut values: Vec<f32>, q: f32) -> f32 {
    values.sort_unstable_by(f32::total_cmp);
    values[((values.len() - 1) as f32 * q) as usize]
}
fn noise(img: &Image, frame: Frame) -> f32 {
    let mut residual = Vec::new();
    let w = img.width();
    for y in frame.y + 1..frame.y + frame.height - 1 {
        for x in frame.x + 1..frame.x + frame.width - 1 {
            let i = y * w + x;
            residual.push(lum(img, i) - (lum(img, i - 1) + lum(img, i + 1) + lum(img, i - w) + lum(img, i + w)) * 0.25);
        }
    }
    let center = median(residual.clone());
    1.4826 * median(residual.iter().map(|v| (v - center).abs()).collect()) / (1.25_f32).sqrt()
}
fn write_patch(img: &Image, stretch: &DisplayStretch, frame: Frame, path: PathBuf) {
    let n = frame.width * frame.height;
    let mut data = vec![0.0; n * img.channels()];
    for c in 0..img.channels() {
        for y in 0..frame.height {
            for x in 0..frame.width {
                data[c * n + y * frame.width + x] =
                    stretch.apply(c, img.plane(c)[(frame.y + y) * img.width() + frame.x + x]) as f32 / 255.0;
            }
        }
    }
    hp_io::write_png(
        File::create(path).unwrap(),
        &Image::from_planes(frame.width, frame.height, img.channels(), data).unwrap(),
    )
    .unwrap();
}
fn read_preserved(root: &std::path::Path, name: &str) -> Image {
    let normal = hp_io::read_xisf(&root.join(format!("{name}.xisf"))).unwrap().image;
    let bytes = fs::read(root.join(format!("{name}.raw"))).unwrap();
    let values = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| f32::from_le_bytes(*p))
        .collect();
    Image::from_planes(normal.width(), normal.height(), normal.channels(), values).unwrap()
}
fn main() {
    let root = PathBuf::from(
        std::env::args()
            .nth(1)
            .expect("dossier before.xisf / applied16.xisf / manifest.json"),
    );
    let label = std::env::args().nth(2).unwrap_or("baseline".into());
    let out = root.join(&label);
    fs::create_dir_all(&out).unwrap();
    let before = read_preserved(&root, "before");
    let applied = read_preserved(&root, "applied16");
    let m: serde_json::Value = serde_json::from_slice(&fs::read(root.join("manifest.json")).unwrap()).unwrap();
    let state = &m["states"][m["cursor"].as_u64().unwrap() as usize - 1];
    let transitions: Vec<Vec<(u16, u8)>> = serde_json::from_value(state["previous"]["display"].clone()).unwrap();
    let stretch = DisplayStretch::from_transitions(&transitions).unwrap();
    let measured = psf::measure(&before, &Job::new()).unwrap().unwrap();
    let area = Frame {
        x: 0,
        y: 0,
        width: before.width(),
        height: before.height(),
    };
    let center = &m["workspace"]["center"];
    let crop = Frame {
        x: (center[0].as_f64().unwrap() as usize)
            .saturating_sub(128)
            .min(before.width() - 256),
        y: (center[1].as_f64().unwrap() as usize)
            .saturating_sub(128)
            .min(before.height() - 256),
        width: 256,
        height: 256,
    };
    write_patch(&before, &stretch, crop, out.join("before.png"));
    write_patch(&applied, &stretch, crop, out.join("saved16.png"));
    let width = before.width();
    let mut patches = Vec::new();
    for y in (64..before.height() - 128).step_by(256) {
        for x in (64..before.width() - 128).step_by(256) {
            let f = Frame {
                x,
                y,
                width: 96,
                height: 96,
            };
            let level = median(
                (y..y + 96)
                    .flat_map(|y| (x..x + 96).map(move |x| y * width + x))
                    .map(|i| lum(&before, i))
                    .collect(),
            );
            patches.push((level, f));
        }
    }
    patches.sort_by(|a, b| a.0.total_cmp(&b.0));
    let sky: Vec<_> = patches.iter().take(20).map(|(_, f)| *f).collect();
    let base_noise: Vec<_> = sky.iter().map(|f| noise(&before, *f)).collect();
    let mut measurements = Vec::new();
    for strength in [0, 1, 8, 16, 17, 25, 33, 34, 50, 100] {
        let start = std::time::Instant::now();
        let result = deconvolution::apply(
            &before,
            area,
            Some(measured),
            Settings {
                strength,
                protect_stars: true,
            },
            &Job::new(),
        )
        .unwrap();
        let errors: Vec<_> = result
            .data()
            .iter()
            .zip(before.data())
            .step_by(19)
            .map(|(a, b)| (a - b).abs())
            .collect();
        let deltas: Vec<_> = result
            .data()
            .iter()
            .zip(before.data())
            .step_by(19)
            .map(|(a, b)| a - b)
            .collect();
        let ratios: Vec<_> = sky
            .iter()
            .zip(&base_noise)
            .map(|(f, n)| noise(&result, *f) / n)
            .collect();
        let reproduce = (strength == 16).then(|| {
            result
                .data()
                .iter()
                .zip(applied.data())
                .map(|(a, b)| (a - b).abs())
                .fold(0.0_f32, f32::max)
        });
        let entry = json!({"strength":strength,"milliseconds":start.elapsed().as_millis(),"absDeltaP95":quantile(errors,0.95),"meanDelta":deltas.iter().sum::<f32>()/deltas.len() as f32,"skyNoiseRatioMedian":median(ratios),"savedMaxError":reproduce});
        println!("{entry}");
        measurements.push(entry);
        write_patch(&result, &stretch, crop, out.join(format!("force{strength}.png")));
    }
    fs::write(out.join("measurements.json"),serde_json::to_vec_pretty(&json!({"psf":measured,"crop":crop,"sameDisplay":state["image"]["display"]==state["previous"]["display"],"measurements":measurements})).unwrap()).unwrap();
}
