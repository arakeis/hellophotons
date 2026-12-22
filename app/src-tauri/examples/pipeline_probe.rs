//! Lecture non destructive des instantanés pour diagnostiquer une rupture de traitement.
use hp_core::{Image, Process};
use hp_preview::{DisplayStretch, Pyramid, Region};
use std::{
    fs::{self, File},
    io::{Read, Seek, SeekFrom},
    path::PathBuf,
};
fn size(f: &mut File) -> u64 {
    let mut a = [0; 8];
    f.read_exact(&mut a).unwrap();
    u64::from_le_bytes(a)
}
fn png(path: PathBuf, rgba: &[u8], w: usize, h: usize) {
    let mut image = Image::black(w, h, 3).unwrap();
    for c in 0..3 {
        for i in 0..w * h {
            image.plane_mut(c)[i] = rgba[4 * i + c] as f32 / 255.;
        }
    }
    hp_io::write_png(File::create(path).unwrap(), &image).unwrap();
}
fn main() {
    let mut args = std::env::args_os().skip(1);
    let source = PathBuf::from(args.next().unwrap());
    let out = PathBuf::from(args.next().unwrap());
    fs::create_dir_all(&out).unwrap();
    let mut f = File::open(&source).unwrap();
    f.seek(SeekFrom::Start(8)).unwrap();
    let n = size(&mut f);
    let mut meta = vec![0; n as usize];
    f.read_exact(&mut meta).unwrap();
    let m: serde_json::Value = serde_json::from_slice(&meta).unwrap();
    fs::write(out.join("manifest.json"), &meta).unwrap();
    let entries = m["states"][m["cursor"].as_u64().unwrap() as usize - 1]["recipe"]["entries"]
        .as_array()
        .unwrap();
    let params = &entries.iter().find(|e| e["step"] == 7).unwrap()["params"];
    let mut summaries = Vec::new();
    for index in 0..m["count"].as_u64().unwrap() {
        let n = size(&mut f);
        let mut bytes = vec![0; n as usize];
        f.read_exact(&mut bytes).unwrap();
        let image = hp_io::read_xisf_bytes(&bytes).unwrap().image;
        drop(bytes);
        println!("frame {index} {}x{}", image.width(), image.height());
        let stretched = index >= 4;
        let display = if stretched {
            DisplayStretch::identity(3)
        } else {
            let curves = hp_process::ghs::Ghs.curves(&image, params).unwrap().unwrap();
            DisplayStretch::from_curves(&curves)
        };
        let (w, h) = (image.width(), image.height());
        let mut cells = Vec::new();
        let mut medians = Vec::new();
        for gy in 0..64 {
            for gx in 0..64 {
                let mut sum = [0.0_f64; 3];
                let mut k = 0.;
                let mut samples: [Vec<f32>; 3] = std::array::from_fn(|_| Vec::new());
                for y in (gy * h / 64..(gy + 1) * h / 64).step_by(4) {
                    for x in (gx * w / 64..(gx + 1) * w / 64).step_by(4) {
                        for c in 0..3 {
                            let v = image.plane(c)[y * w + x];
                            sum[c] += v as f64;
                            samples[c].push(v);
                        }
                        k += 1.;
                    }
                }
                cells.push(sum.map(|v| v / k));
                medians.push(samples.map(|mut a| hp_core::stats::median_in_place(&mut a)));
            }
        }
        summaries.push(serde_json::json!({"index":index,"cells":cells,"medians":medians}));
        let medimage = Image::from_planes(
            64,
            64,
            3,
            (0..3).flat_map(|c| medians.iter().map(move |a| a[c])).collect(),
        )
        .unwrap();
        let mp = Pyramid::build(medimage, 64);
        let mx = hp_preview::render(
            &mp,
            &display,
            Region {
                x: 0.,
                y: 0.,
                w: 64.,
                h: 64.,
                out_w: 512,
                out_h: 512,
            },
        );
        png(out.join(format!("stage-{index}-background.png")), &mx, 512, 512);
        let pyramid = Pyramid::build(image, 1024);
        let ow = 1200;
        let oh = h * ow / w;
        let rgba = hp_preview::render(
            &pyramid,
            &display,
            Region {
                x: 0.,
                y: 0.,
                w: w as f64,
                h: h as f64,
                out_w: ow,
                out_h: oh,
            },
        );
        png(out.join(format!("stage-{index}.png")), &rgba, ow, oh);
        for (name, x, y) in [("sky", 1100, 2300), ("upper", 2300, 800)] {
            let pixels = hp_preview::render(
                &pyramid,
                &display,
                Region {
                    x: x as f64,
                    y: y as f64,
                    w: 512.,
                    h: 512.,
                    out_w: 512,
                    out_h: 512,
                },
            );
            png(out.join(format!("stage-{index}-{name}.png")), &pixels, 512, 512);
        }
    }
    fs::write(out.join("cells.json"), serde_json::to_vec(&summaries).unwrap()).unwrap();
}
