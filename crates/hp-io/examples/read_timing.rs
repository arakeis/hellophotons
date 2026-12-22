//! Mesure le temps de lecture d'une image : `cargo run --release -p hp-io --example read_timing -- image.fits` (ou `.xisf`)

use std::time::Instant;

fn main() {
    let path = std::env::args().nth(1).expect("indique un fichier .fits ou .xisf");
    let t = Instant::now();
    let f = hp_io::read_image(path.as_ref()).expect("lecture impossible");
    let img = &f.image;
    println!(
        "{} × {} px, {} canal(aux), {:.0} Mo lus en {:.0} ms",
        img.width(),
        img.height(),
        img.channels(),
        img.bytes() as f64 / 1e6,
        t.elapsed().as_secs_f64() * 1000.0
    );
}
