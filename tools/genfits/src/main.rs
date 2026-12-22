//! Outil en ligne de commande : écrit l'image de test dans un fichier FITS.
//!
//! Utilisation : `cargo run --release -p genfits -- [--width 6000] [--height 4000] [--sorte osc|bibande|mono] sortie.fits`

use std::time::Instant;

struct Args {
    width: usize,
    height: usize,
    variant: genfits::Variant,
    out: String,
}
fn parse_args() -> Result<Args, String> {
    let mut a = Args {
        width: 6000,
        height: 4000,
        variant: genfits::Variant::Osc,
        out: String::new(),
    };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--width" => {
                a.width = it
                    .next()
                    .and_then(|v| v.parse().ok())
                    .ok_or("--width attend un nombre")?
            }
            "--height" => {
                a.height = it
                    .next()
                    .and_then(|v| v.parse().ok())
                    .ok_or("--height attend un nombre")?
            }
            "--sorte" => {
                a.variant = it
                    .next()
                    .and_then(|v| genfits::Variant::from_name(&v))
                    .ok_or("--sorte attend osc, bibande ou mono")?
            }
            _ if a.out.is_empty() && !arg.starts_with('-') => a.out = arg,
            _ => return Err(format!("argument inconnu : {arg}")),
        }
    }
    if a.out.is_empty() {
        return Err("indique le fichier de sortie, par exemple test.fits".into());
    }
    Ok(a)
}

fn main() {
    let args = parse_args().unwrap_or_else(|e| {
        eprintln!("genfits : {e}\nUtilisation : genfits [--width 6000] [--height 4000] [--sorte osc|bibande|mono] sortie.fits|sortie.xisf");
        std::process::exit(2);
    });
    let t = Instant::now();
    let img = genfits::generate_variant(args.width, args.height, args.variant);
    // Le format suit l'extension : .fits ou .xisf.
    let object = match args.variant {
        genfits::Variant::BiBand => "NGC 7000 (synthese)",
        _ => "M51 (synthese)",
    };
    let header = [
        ("OBJECT".to_string(), object.to_string()),
        ("FOCALLEN".to_string(), "800".to_string()),
        ("XPIXSZ".to_string(), "3.76".to_string()),
        ("CREATOR".to_string(), "HelloPhotons genfits".to_string()),
    ];
    hp_io::save_image(std::path::Path::new(&args.out), &img, &header).expect("écriture impossible");
    println!(
        "{} : {} × {} px, {} canal(aux), {:.0} Mo, en {:.1} s",
        args.out,
        args.width,
        args.height,
        img.channels(),
        img.bytes() as f64 / 1e6,
        t.elapsed().as_secs_f64()
    );
}
