//! Compare les pixels linéaires d'une expérience BXT et le fond de ciel.
use hp_core::{Image, Process, stats::median_in_place};
use hp_preview::{DisplayStretch, Pyramid, Region};
use std::{
    fs::{self, File},
    path::PathBuf,
};
fn png(path: PathBuf, img: Image, display: &DisplayStretch, ow: usize) {
    let (w, h) = (img.width(), img.height());
    let oh = h * ow / w;
    let p = Pyramid::build(img, 1024);
    let rgba = hp_preview::render(
        &p,
        display,
        Region {
            x: 0.,
            y: 0.,
            w: w as f64,
            h: h as f64,
            out_w: ow,
            out_h: oh,
        },
    );
    let mut small = Image::black(ow, oh, 3).unwrap();
    for c in 0..3 {
        for i in 0..ow * oh {
            small.plane_mut(c)[i] = rgba[4 * i + c] as f32 / 255.;
        }
    }
    hp_io::write_png(File::create(path).unwrap(), &small).unwrap();
}
fn main() {
    let root = PathBuf::from(std::env::args_os().nth(1).unwrap());
    let file = PathBuf::from(std::env::args_os().nth(2).unwrap());
    let label = std::env::args().nth(3).unwrap();
    let m: serde_json::Value = serde_json::from_slice(&fs::read(root.join("manifest.json")).unwrap()).unwrap();
    let entries = m["states"][m["cursor"].as_u64().unwrap() as usize - 1]["recipe"]["entries"]
        .as_array()
        .unwrap();
    let params = &entries.iter().find(|e| e["step"] == 7).unwrap()["params"];
    let input = hp_io::read_xisf(&root.join("frame-0.xisf")).unwrap().image;
    let mut output = hp_io::read_xisf(&file).unwrap().image;
    if std::env::var_os("HP_PRESERVE_BACKGROUND").is_some() {
        output = hp_process::background_guard::preserve(&input, &output, &hp_core::Job::new()).unwrap();
        hp_io::write_xisf(
            &mut File::create(root.join(format!("{label}.xisf"))).unwrap(),
            &output,
            &[],
            hp_io::XisfOptions {
                compression: Some(hp_io::Codec::Lz4),
                shuffle: true,
            },
        )
        .unwrap();
    }
    let curves = hp_process::ghs::Ghs.curves(&input, params).unwrap().unwrap();
    let display = DisplayStretch::from_curves(&curves);
    let (w, h) = (input.width(), input.height());
    let mut background = Image::black(64, 64, 3).unwrap();
    let mut delta = Image::black(64, 64, 3).unwrap();
    let mut cells = Vec::new();
    for gy in 0..64 {
        for gx in 0..64 {
            for c in 0..3 {
                let mut b = Vec::new();
                let mut d = Vec::new();
                for y in (gy * h / 64..(gy + 1) * h / 64).step_by(4) {
                    for x in (gx * w / 64..(gx + 1) * w / 64).step_by(4) {
                        let i = y * w + x;
                        b.push(output.plane(c)[i]);
                        d.push(output.plane(c)[i] - input.plane(c)[i]);
                    }
                }
                let v = median_in_place(&mut b);
                let diff = median_in_place(&mut d);
                background.plane_mut(c)[gy * 64 + gx] = v;
                delta.plane_mut(c)[gy * 64 + gx] = (0.5 + diff * 5000.).clamp(0., 1.);
                cells.push(serde_json::json!({"x":gx,"y":gy,"channel":c,"output":v,"delta":diff}));
            }
        }
    }
    fs::write(
        root.join(format!("{label}-cells.json")),
        serde_json::to_vec(&cells).unwrap(),
    )
    .unwrap();
    png(root.join(format!("{label}-background.png")), background, &display, 512);
    png(
        root.join(format!("{label}-delta.png")),
        delta,
        &DisplayStretch::identity(3),
        512,
    );
    png(root.join(format!("{label}-stretched.png")), output, &display, 1200);
}
