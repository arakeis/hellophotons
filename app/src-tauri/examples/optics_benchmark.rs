//! Comparaison sur les mêmes étoiles de référence, sans redétection après correction.
//! Usage : cargo run --release -p hellophotons --example optics_benchmark -- IMAGE.fits [--bxt] [--points X,Y X,Y ...]
#[allow(dead_code)]
#[path = "../src/rc_astro.rs"]
mod rc_astro;
use hp_analyze::stars::{Star, detect};
use hp_core::{Image, Job, stats::median_in_place};
use serde_json::json;
use std::{path::PathBuf, time::Instant};

// Ouverture fixe indépendante de l'estimation pondérée du moteur.
fn measure(img: &Image, s: &Star, c: Option<usize>) -> [f64; 7] {
    let get = |x: isize, y: isize| {
        let i = (s.y as isize + y) as usize * img.width() + (s.x as isize + x) as usize;
        c.map_or_else(
            || (0..img.channels()).map(|k| img.plane(k)[i]).sum::<f32>() / img.channels() as f32,
            |k| img.plane(k)[i],
        )
    };
    let mut ring = Vec::new();
    for y in -8..=8 {
        for x in -8..=8 {
            if x * x + y * y >= 49 {
                ring.push(get(x, y));
            }
        }
    }
    let sky = median_in_place(&mut ring);
    let mut m = [0.; 8];
    let mut peak = 0_f64;
    for y in -5..=5 {
        for x in -5..=5 {
            if x * x + y * y > 25 {
                continue;
            }
            let v = (get(x, y) - sky) as f64;
            peak = peak.max(v);
            let (x, y) = (x as f64, y as f64);
            for (u, p) in m
                .iter_mut()
                .zip([1., x, y, x * x, y * y, x * y, x * (x * x + y * y), y * (x * x + y * y)])
            {
                *u += v * p;
            }
        }
    }
    let [f, x, y, xx, yy, xy, tx, ty] = m;
    let (a, b, d) = (
        xx / f - (x / f).powi(2),
        yy / f - (y / f).powi(2),
        xy / f - x * y / (f * f),
    );
    // Moment radial d'ordre trois centré, normalisé par la taille. Il est
    // également sensible au bruit et aux voisins dans le disque de mesure.
    let (u, v) = (x / f, y / f);
    let sx = tx / f - u * (3. * a + b + u * u + v * v) - 2. * v * d;
    let sy = ty / f - v * (3. * b + a + u * u + v * v) - 2. * u * d;
    [
        f,
        u,
        v,
        (a - b).hypot(2. * d) / (a + b),
        ((a + b) * 0.5).sqrt(),
        sx.hypot(sy) / (a + b).powf(1.5),
        peak,
    ]
}
fn report(img: &Image, input: &Image, stars: &[Star]) -> serde_json::Value {
    let mut data = [const { Vec::new() }; 7];
    for s in stars {
        let [f, x, y, e, r, skew, peak] = measure(img, s, None);
        let [f0, x0, y0, _, r0, _, peak0] = measure(input, s, None);
        let shift = if img.channels() == 3 {
            let red = measure(img, s, Some(0));
            let blue = measure(img, s, Some(2));
            (red[1] - blue[1]).hypot(red[2] - blue[2])
        } else {
            0.
        };
        for (v, k) in data.iter_mut().zip([
            e,
            shift,
            (f / f0 - 1.).abs(),
            (x - x0).hypot(y - y0),
            r / r0,
            skew,
            peak / peak0,
        ]) {
            if k.is_finite() {
                v.push(k as f32);
            }
        }
    }
    let stats = data.map(|mut v| {
        assert_eq!(v.len(), stars.len(), "Mesure non finie, comparaison interrompue");
        v.sort_unstable_by(f32::total_cmp);
        [v[v.len() / 2], v[v.len() * 9 / 10]]
    });
    let mut noise = Vec::new();
    for i in (1..img.plane_len()).step_by(137) {
        noise.push((img.plane(0)[i] - img.plane(0)[i - 1]).abs());
    }
    json!({"stars":stars.len(),"ellipticity":stats[0],"redBluePx":stats[1],"absFluxChange":stats[2],"centerShiftPx":stats[3],"radiusRatio":stats[4],"asymmetry":stats[5],"peakRatio":stats[6],"medianAdjacentDiff":median_in_place(&mut noise)})
}
// Diamètre du disque de même aire que les pixels dépassant la
// demi-hauteur dans le rendu étiré, en pixels de l'image à 100 %.
fn apparent(img: &Image, input: &Image) {
    use hp_preview::{ChannelStats, DisplayStretch};
    let Some(start) = std::env::args().position(|v| v == "--points") else {
        return;
    };
    let stretch = DisplayStretch::auto(&ChannelStats::measure(input, 16), 0.25);
    let mut diameters = Vec::new();
    for pair in std::env::args().skip(start + 1).take_while(|v| !v.starts_with("--")) {
        let (x, y) = pair.split_once(',').expect("Position attendue x,y");
        let (x, y) = (x.parse::<usize>().unwrap(), y.parse::<usize>().unwrap());
        assert!(x >= 5 && y >= 5 && x < img.width() - 5 && y < img.height() - 5);
        let mut sky = Vec::new();
        let mut disk = Vec::new();
        for row in y - 5..=y + 5 {
            for col in x - 5..=x + 5 {
                let r2 = col.abs_diff(x).pow(2) + row.abs_diff(y).pow(2);
                if r2 > 25 {
                    continue;
                }
                let i = row * img.width() + col;
                let v = (0..img.channels())
                    .map(|c| stretch.apply(c, img.plane(c)[i]) as f32)
                    .sum::<f32>()
                    / img.channels() as f32;
                if r2 <= 16 {
                    disk.push(v);
                } else {
                    sky.push(v);
                }
            }
        }
        let half = (median_in_place(&mut sky) + disk.iter().copied().fold(0., f32::max)) * 0.5;
        let area = disk.iter().filter(|&&v| v > half).count();
        diameters.push(2. * (area as f32 / std::f32::consts::PI).sqrt());
    }
    assert!(!diameters.is_empty(), "Indiquer les positions après --points");
    let median = median_in_place(&mut diameters.clone());
    println!("{}", json!({"apparentDiameterPx":diameters,"median":median}));
}
fn main() {
    let path = PathBuf::from(std::env::args_os().nth(1).unwrap());
    let img = hp_io::read_fits(&path).unwrap().image;
    let stars = detect(&img, &Job::new()).unwrap();
    assert!(!stars.is_empty());
    println!(
        "{} {}×{} input {}",
        path.display(),
        img.width(),
        img.height(),
        report(&img, &img, &stars)
    );
    apparent(&img, &img);
    if std::env::args().any(|a| a == "--bxt") {
        let cli = rc_astro::probe(None).cli(rc_astro::Tool::Correct).unwrap();
        let start = Instant::now();
        let result = rc_astro::blur(&img, &cli, None, &Job::new(), &hp_external::Runner::default()).unwrap();
        let elapsed = start.elapsed();
        apparent(&result, &img);
        println!("BXT {:?} {elapsed:?} {}", cli.version, report(&result, &img, &stars));
        return;
    }

    let mut times = Vec::new();
    for pass in 0..6 {
        let start = Instant::now();
        let (result, diagnostic) = hp_process::optics::apply(&img, &Job::new()).unwrap();
        let elapsed = start.elapsed();
        if pass == 0 {
            apparent(&result, &img);
            println!("HP {diagnostic:?} {}", report(&result, &img, &stars));
        } else {
            times.push(elapsed);
        }
    }
    times.sort_unstable();
    println!("HelloPhotons médiane {:?}, cinq passages {times:?}", times[2]);
}
