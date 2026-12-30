//! Banc hors ligne du ticket #12. Aucune courbe de produit ni donnée d'acquisition.
//! Les comparaisons portent sur les rapports de canaux avant ajustement des étoiles.
use hp_process::color_profile::{ResponseProfile, SAMPLE_COUNT};
use std::fmt::Write;

type Rgb = [f64; 3];
const SLOPES: [i32; 3] = [-2, 0, 2];

#[derive(Clone, Copy)]
enum Band {
    Wide,
    Notch,
    Pair { width: f64, shift: f64 },
}

fn peak(x: f64, center: f64, width: f64) -> f64 {
    (-4.0 * std::f64::consts::LN_2 * ((x - center) / width).powi(2)).exp()
}

fn transmission(x: f64, band: Band) -> f64 {
    match band {
        Band::Wide => peak(x, 570., 220.),
        Band::Notch => 1.0 - 0.95 * peak(x, 510., 42.),
        Band::Pair { width, shift } => peak(x, 500.7, width).max(peak(x, 656.0 + shift, width)),
    }
}

fn camera(x: f64) -> Rgb {
    [(626., 130.), (546., 140.), (460., 100.)].map(|(center, half)| (1.0 - (x - center).abs() / half).max(0.0))
}

// Densité d'énergie. La pente 0 est le blanc photonique du moteur.
fn energy(x: f64, slope: i32) -> f64 {
    (x / 550.).powi(slope) / x
}

#[derive(Clone, Copy)]
enum Input {
    Complete,
    Gap,
    Partial,
    Combined,
    Twice,
}

fn engine(band: Band, input: Input) -> [Rgb; 3] {
    let combined = matches!(input, Input::Combined);
    let mut csv = String::from(if combined {
        "nm,r,v,b\n"
    } else {
        "nm,r,v,b,transmission\n"
    });
    for nm in (336..=1020).step_by(2) {
        if matches!(input, Input::Gap) && (482..540).contains(&nm)
            || matches!(input, Input::Partial) && !(480..=700).contains(&nm)
        {
            continue;
        }
        let x = f64::from(nm);
        let t = transmission(x, band);
        let [r, g, b] = if combined || matches!(input, Input::Twice) {
            camera(x).map(|v| v * t)
        } else {
            camera(x)
        };
        write!(&mut csv, "{nm},{r:.15},{g:.15},{b:.15}").unwrap();
        if !combined {
            write!(&mut csv, ",{t:.15}").unwrap();
        }
        csv.push('\n');
    }
    let weights = ResponseProfile::from_csv("Audit", &csv).unwrap().weights().unwrap();
    SLOPES.map(|s| {
        let flux: Vec<_> = (336..=1020).step_by(2).map(|nm| energy(f64::from(nm), s)).collect();
        assert_eq!(flux.len(), SAMPLE_COUNT);
        let [r, g, b] = weights.magnitudes(&flux).unwrap().map(f64::from);
        [r - g, 0., b - g].map(|m| 10_f64.powf(-0.4 * m))
    })
}

// Intégration indépendante de la réponse analytique complète, avant tout retrait de données.
// Les réponses RVB s'annulent aux deux bornes. Le pas est commun aux numérateurs et dénominateurs.
fn reference(band: Band, per_nm: usize) -> [Rgb; 3] {
    let mut areas = [0.; 3];
    let mut sums = [[0.; 3]; 3];
    for i in 336 * per_nm..=1020 * per_nm {
        let x = i as f64 / per_nm as f64;
        let t = transmission(x, band);
        let rgb = camera(x);
        for c in 0..3 {
            let w = rgb[c] * t;
            areas[c] += w;
            for (j, s) in SLOPES.iter().enumerate() {
                sums[j][c] += w * (x / 550.).powi(*s);
            }
        }
    }
    sums.map(|v| {
        let normalized: Rgb = std::array::from_fn(|c| v[c] / areas[c]);
        normalized.map(|x| x / normalized[1])
    })
}

fn error(measured: [Rgb; 3], expected: [Rgb; 3]) -> f64 {
    measured
        .into_iter()
        .flatten()
        .zip(expected.into_iter().flatten())
        .map(|(m, e)| {
            assert!(m.is_finite() && e.is_finite() && e > 0.);
            100. * (m / e - 1.).abs()
        })
        .fold(0., f64::max)
}

fn measure(band: Band, input: Input) -> f64 {
    let fine = reference(band, 100);
    assert!(error(reference(band, 50), fine) < 0.00001);
    let measured = engine(band, input);
    assert!(measured[1].iter().all(|v| (v - 1.).abs() < 1e-6));
    error(measured, fine)
}

fn main() {
    println!("cas,ecart_max_pct");
    for (name, band, input) in [
        ("large", Band::Wide, Input::Complete),
        ("encoche", Band::Notch, Input::Complete),
        ("encoche_lacune_480_540", Band::Notch, Input::Gap),
        ("large_limite_480_700", Band::Wide, Input::Partial),
        ("encoche_incluse", Band::Notch, Input::Combined),
        ("encoche_double", Band::Notch, Input::Twice),
    ] {
        println!("{name},{:.6}", measure(band, input));
    }
    for width in [1., 2., 3., 5., 7., 12., 20.] {
        let worst = (0..20)
            .map(|i| {
                measure(
                    Band::Pair {
                        width,
                        shift: i as f64 / 10.,
                    },
                    Input::Complete,
                )
            })
            .fold(0., f64::max);
        println!("deux_pics_{width}_nm,{worst:.6}");
    }
}
