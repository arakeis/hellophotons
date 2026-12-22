//! Mesure les étapes de l'aperçu : `cargo run --release -p hp-preview --example preview_timing -- image.fits`

use hp_preview::{ChannelStats, DisplayStretch, Pyramid, Region, render};
use std::time::Instant;

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

fn main() {
    let path = std::env::args().nth(1).expect("indique un fichier .fits");
    let t = Instant::now();
    let img = hp_io::read_fits(path.as_ref()).expect("lecture impossible").image;
    println!("lecture              {:7.1} ms", ms(t));
    let (w, h) = (img.width() as f64, img.height() as f64);

    let t = Instant::now();
    let stats = ChannelStats::measure(&img, 16);
    println!("mesures du fond      {:7.1} ms", ms(t));

    let t = Instant::now();
    let pyr = Pyramid::build(img, 1024);
    println!(
        "pyramide             {:7.1} ms  ({} niveaux, {:.0} Mo)",
        ms(t),
        pyr.levels().len(),
        pyr.bytes() as f64 / 1e6
    );

    let t = Instant::now();
    let s = DisplayStretch::auto(&stats, 0.25);
    println!("table d'étirement    {:7.1} ms", ms(t));

    let t = Instant::now();
    let base = render(
        &pyr,
        &s,
        Region {
            x: 0.0,
            y: 0.0,
            w,
            h,
            out_w: 2048,
            out_h: (2048.0 * h / w) as usize,
        },
    );
    println!(
        "aperçu entier 2048   {:7.1} ms  ({:.1} Mo)",
        ms(t),
        base.len() as f64 / 1e6
    );

    let t = Instant::now();
    let zoom = render(
        &pyr,
        &s,
        Region {
            x: 1000.0,
            y: 800.0,
            w: 2880.0,
            h: 1800.0,
            out_w: 2880,
            out_h: 1800,
        },
    );
    println!(
        "zone à 100 % 2880    {:7.1} ms  ({:.1} Mo)",
        ms(t),
        zoom.len() as f64 / 1e6
    );
}
