//! Diagnostic salle blanche : appelle le CLI installé et mesure ses pixels de bord.
#[allow(dead_code)]
#[path = "../src/rc_astro.rs"]
mod rc_astro;

use hp_core::{Image, Job, stats::median_in_place};
use serde_json::json;
use std::{fs, path::PathBuf};

fn edges(before: &Image, after: &Image) -> serde_json::Value {
    let (w, h) = (before.width(), before.height());
    let mut rows = Vec::new();
    for side in ["top", "bottom", "left", "right"] {
        for d in [0, 1, 2, 3, 4, 6, 8, 12, 16, 24, 32, 48, 64, 96, 128] {
            for c in 0..before.channels() {
                let mut a = Vec::new();
                let mut b = Vec::new();
                let mut delta = Vec::new();
                let n = if side == "top" || side == "bottom" { w } else { h };
                for t in 0..n {
                    let (x, y) = match side {
                        "top" => (t, d),
                        "bottom" => (t, h - 1 - d),
                        "left" => (d, t),
                        _ => (w - 1 - d, t),
                    };
                    let i = y * w + x;
                    a.push(before.plane(c)[i]);
                    b.push(after.plane(c)[i]);
                    delta.push(b[b.len() - 1] - a[a.len() - 1]);
                }
                rows.push(json!({"side":side,"distance":d,"channel":c,"before":median_in_place(&mut a),"after":median_in_place(&mut b),"delta":median_in_place(&mut delta),"zerosBefore":a.iter().filter(|v| **v==0.0).count(),"zerosAfter":b.iter().filter(|v| **v==0.0).count()}));
            }
        }
    }
    json!(rows)
}

fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let input = hp_io::read_fits(&args[0]).unwrap().image;
    fs::create_dir_all(&args[1]).unwrap();
    println!(
        "Input {}×{}, {} channels",
        input.width(),
        input.height(),
        input.channels()
    );
    if std::env::var_os("HP_PREPARE_ONLY").is_some() {
        hp_io::write_xisf(
            &mut fs::File::create(args[1].join("original-source.xisf")).unwrap(),
            &input,
            &[],
            hp_io::XisfOptions::default(),
        )
        .unwrap();
        return;
    }
    let cli = rc_astro::Cli {
        path: "/usr/local/bin/rc-astro".into(),
        version: None,
    };
    let runner = hp_external::Runner::default();
    let job = Job::with_progress(|p| println!("Progress {:.0}%", p * 100.0));
    let pad = std::env::var("HP_EDGE_PADDING")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(0);
    let cache = args[1].join(format!("correct-only-{pad}.fits"));
    let output = if cache.exists() {
        hp_io::read_fits(&cache).unwrap().image
    } else {
        let output = if pad == 0 {
            rc_astro::blur(&input, &cli, None, &job, &runner).unwrap()
        } else {
            let (w, h) = (input.width(), input.height());
            let (pw, ph) = (w + 2 * pad, h + 2 * pad);
            let mirror = |v: usize, n: usize| {
                let q = v as isize - pad as isize;
                if q < 0 {
                    (-q - 1) as usize
                } else if q >= n as isize {
                    (2 * n as isize - q - 1) as usize
                } else {
                    q as usize
                }
            };
            let mut extended = Image::black(pw, ph, input.channels()).unwrap();
            for c in 0..input.channels() {
                for y in 0..ph {
                    for x in 0..pw {
                        extended.plane_mut(c)[y * pw + x] = input.plane(c)[mirror(y, h) * w + mirror(x, w)];
                    }
                }
            }
            let corrected = rc_astro::blur(&extended, &cli, None, &job, &runner).unwrap();
            let mut result = Image::black(w, h, input.channels()).unwrap();
            for c in 0..input.channels() {
                for y in 0..h {
                    result.plane_mut(c)[y * w..(y + 1) * w]
                        .copy_from_slice(&corrected.plane(c)[(y + pad) * pw + pad..(y + pad) * pw + pad + w]);
                }
            }
            result
        };
        hp_io::write_fits(&mut fs::File::create(&cache).unwrap(), &output, &[]).unwrap();
        output
    };
    fs::write(
        args[1].join(format!("edges-{pad}.json")),
        serde_json::to_vec_pretty(&edges(&input, &output)).unwrap(),
    )
    .unwrap();
    if pad != 0 {
        let normal = hp_io::read_fits(&args[1].join("correct-only-0.fits")).unwrap().image;
        let stretch = hp_preview::DisplayStretch::auto(&hp_preview::ChannelStats::measure(&input, 16), 0.25);
        for (name, cw, ch, x, y) in [
            ("right", 192, 512, input.width() - 192, input.height() / 2 - 256),
            ("top", 512, 96, input.width() / 2 - 256, 0),
        ] {
            let mut contact = Image::black(cw * 3, ch, input.channels()).unwrap();
            for (panel, img) in [&input, &normal, &output].iter().enumerate() {
                for c in 0..img.channels() {
                    for yy in 0..ch {
                        for xx in 0..cw {
                            contact.plane_mut(c)[yy * cw * 3 + panel * cw + xx] =
                                f32::from(stretch.apply(c, img.plane(c)[(y + yy) * img.width() + x + xx])) / 255.0;
                        }
                    }
                }
            }
            hp_io::write_png(
                fs::File::create(args[1].join(format!("{name}-before-normal-padded.png"))).unwrap(),
                &contact,
            )
            .unwrap();
        }
    }
    println!("Saved edge measurements");
}
