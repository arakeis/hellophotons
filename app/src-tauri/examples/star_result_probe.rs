//! Compare une nouvelle séparation aux instantanés, puis recalcule la finition.
use hp_core::{Image, Job, Process};
use hp_preview::{DisplayStretch, Pyramid, Region};
use std::{
    fs::{self, File},
    path::PathBuf,
};
fn png(path: PathBuf, img: &Image) {
    let (w, h) = (img.width(), img.height());
    let p = Pyramid::build(img.clone(), 1024);
    let ow = 1200;
    let oh = h * ow / w;
    let rgba = hp_preview::render(
        &p,
        &DisplayStretch::identity(3),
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
    let newfile = PathBuf::from(std::env::args_os().nth(2).unwrap());
    let label = std::env::args().nth(3).unwrap();
    let m: serde_json::Value = serde_json::from_slice(&fs::read(root.join("manifest.json")).unwrap()).unwrap();
    let entries = m["states"][m["cursor"].as_u64().unwrap() as usize - 1]["recipe"]["entries"]
        .as_array()
        .unwrap();
    let params = &entries.iter().find(|e| e["step"] == 9).unwrap()["params"];
    let original = hp_io::read_xisf(&root.join("frame-4.xisf")).unwrap().image;
    let old = hp_io::read_xisf(&root.join("frame-5.xisf")).unwrap().image;
    let new = hp_io::read_xisf(&newfile).unwrap().image;
    let negative = original.data().iter().zip(old.data()).filter(|(a, b)| a < b).count();
    println!("Negative star residuals: {negative}/{}", old.data().len());
    let process = hp_process::boost::Boost;
    for (name, img) in [("old", &old), (label.as_str(), &new)] {
        png(root.join(format!("{name}-starless.png")), img);
        let finished = process.run(img, params, &Job::new()).unwrap();
        let mut result = finished.clone();
        let mut clipped = finished;
        for (((out, clipped), &src), &object) in result
            .data_mut()
            .iter_mut()
            .zip(clipped.data_mut())
            .zip(original.data())
            .zip(img.data())
        {
            *out = (*out + src - object).clamp(0., 1.);
            *clipped = (*clipped + (src - object).max(0.)).clamp(0., 1.);
        }
        png(root.join(format!("{name}-recomposed.png")), &result);
        png(root.join(format!("{name}-clipped-recomposed.png")), &clipped);
        hp_io::write_xisf(
            &mut File::create(root.join(format!("{name}-finished.xisf"))).unwrap(),
            &result,
            &[],
            hp_io::XisfOptions::default(),
        )
        .unwrap();
    }
}
