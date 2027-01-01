//! Ticket #4. Simulation uniquement. Aucun fichier d'acquisition en entrée.
//! cargo run --locked -p hp-stack --example dark_gain > mesures.csv
use hp_core::Image;
use hp_stack::{Bounds, Calibrations, DarkGainOverride, Frame, Group, Plan, Result, inspect, ui_error};
use std::path::Path;

const W: usize = 256;
const H: usize = 192;
const LIGHTS: usize = 16;
const DARKS: usize = 31;
const SKY: f64 = 20.; // électrons par pose, hypothèse de simulation
const ADU_PER_ELECTRON: f64 = 10.; // unités numériques par électron à 304, hypothèse
const BLACK: f64 = 512.; // niveau fixe, indépendant du gain
const RUNS: u64 = 6;

struct Noise(u64);
impl Noise {
    fn uniform(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 11) as f64 + 0.5) / (1_u64 << 53) as f64
    }

    fn normal(&mut self) -> f64 {
        (-2. * self.uniform().ln()).sqrt() * (std::f64::consts::TAU * self.uniform()).cos()
    }

    fn sample(&mut self, electrons: f64) -> f64 {
        // Poisson pour les petits comptes, approximation normale pour étoiles et pixels chauds.
        let shot = if electrons > 40. {
            (electrons + electrons.sqrt() * self.normal()).round()
        } else {
            let stop = (-electrons).exp();
            let mut product = self.uniform();
            let mut n = 0.;
            while product > stop {
                product *= self.uniform();
                n += 1.;
            }
            n
        };
        shot + 1.3 * self.normal()
    }
}

// Coordonnées paires = photosites rouges. Champ fixe sans décalage entre les poses.
fn hot(x: usize, y: usize) -> bool {
    (192..240).contains(&x) && (16..112).contains(&y) && x.is_multiple_of(16) && y.is_multiple_of(12)
}

fn sky(x: usize, y: usize) -> f64 {
    let mut signal = SKY;
    for (j, (u, v)) in [
        (25, 26),
        (45, 60),
        (76, 78),
        (105, 103),
        (158, 92),
        (90, 33),
        (140, 40),
        (60, 110),
        (164, 65),
        (120, 80),
        (89, 121),
        (28, 91),
        (63, 158),
        (150, 155),
        (24, 131),
        (112, 165),
    ]
    .into_iter()
    .enumerate()
    {
        let d2 = (x.abs_diff(u).pow(2) + y.abs_diff(v).pow(2)) as f64;
        signal += (1000. - j as f64 * 40.) * (-d2 / 6.).exp();
    }
    signal
}

fn digitize(e: f64, gain: i32) -> f32 {
    let ratio = 10_f64.powf(f64::from(gain - 304) / 200.);
    (BLACK + ADU_PER_ELECTRON * ratio * e).round().clamp(0., 16383.) as f32
}

fn fits(root: &Path, name: &str, data: Vec<f32>, gain: i32, kind: &str) -> Result<Frame> {
    let path = root.join(format!("{name}.fits"));
    let image = Image::from_planes(W, H, 1, data)?;
    let gain = gain.to_string();
    let mut cards = vec![
        ("OBJECT", "'SIMULATION'"),
        ("INSTRUME", "'ZWO ASI533MC Pro'"),
        ("BAYERPAT", "'RGGB'"),
        ("IMAGETYP", kind),
        ("EXPTIME", "120"),
        ("CCD-TEMP", "-10"),
        ("OFFSET", "50"),
        ("GAIN", gain.as_str()),
        ("XBINNING", "1"),
        ("YBINNING", "1"),
        ("DATE-OBS", "'2026-12-29T22:00:00'"),
    ];
    let n = DARKS.to_string();
    if kind == "'Master Dark'" {
        cards.push(("NCOMBINE", &n));
    }
    hp_io::write_fits_with_white(&mut std::fs::File::create_new(&path)?, &image, &cards, 16_383.)?;
    inspect(&path, false)
}

fn plan(root: &Path, name: &str, frames: &[Frame], dark: Option<&Frame>) -> Plan {
    Plan {
        folder: root.join(name),
        groups: vec![Group {
            lights: frames.to_vec(),
            calibration: Calibrations {
                dark: dark.into_iter().cloned().collect(),
                ..Default::default()
            },
        }],
        reference: Some(frames[0].hash.clone()),
        settings: Default::default(),
        economic: true,
        confirmed_filter: false,
    }
}

fn stack(p: Plan) -> Result<(Image, Bounds)> {
    std::fs::create_dir(&p.folder)?;
    let report = p.run(&|_| Ok(()))?;
    let info = &report.preparation;
    assert_eq!(info.frames.len(), LIGHTS);
    assert_eq!(info.frames[info.reference].hash, p.reference.unwrap());
    assert_eq!(info.bounds.channels, 3);
    assert_eq!(info.bounds.scale, 1);
    Ok((hp_io::read_image(&report.fits)?.image, info.bounds))
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(f64::total_cmp);
    (v[(v.len() - 1) / 2] + v[v.len() / 2]) / 2.
}

// Même zone du capteur dans chaque pile, indépendamment de la taille des marges.
fn metrics(seed: u64, case: &str, stage: &str, pixel: impl Fn(usize, usize) -> f64) {
    let mut background = vec![];
    let mut defects = vec![];
    for y in (16..176).step_by(2) {
        for x in (190..246).step_by(2) {
            let value = pixel(x, y);
            assert!(value.is_finite());
            if y >= 124 {
                background.push(value);
            }
            if hot(x, y) {
                defects.push(value);
            }
        }
    }
    assert_eq!(defects.len(), 24);
    let level = median(&mut background);
    let noise = (background.iter().map(|v| (v - level).powi(2)).sum::<f64>() / background.len() as f64).sqrt();
    let excess = median(&mut defects) - level;
    let count = defects.iter().filter(|v| **v > level + 5. * noise).count();
    println!("{seed},{case},{stage},{level:.5},{noise:.5},{excess:.5},{count}");
}

fn measure_stack(seed: u64, case: &str, stage: &str, image: &Image, bounds: Bounds) {
    // Le moteur divise ces données flottantes en ADU par 65535 à l'export.
    metrics(seed, case, stage, |x, y| {
        let u = (x as i32 - bounds.x) as usize;
        let v = (y as i32 - bounds.y) as usize;
        f64::from(image.plane(0)[v * bounds.width + u]) * 65535.
    });
}

fn simulate(seed: u64) -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let mut rng = Noise(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let mut raw = vec![vec![0_f32; W * H]; LIGHTS];
    let mut master = vec![0.; W * H];
    for (i, d) in master.iter_mut().enumerate() {
        let (x, y) = (i % W, i / W);
        let thermal = if hot(x, y) { 400. } else { 0.3 };
        let signal = sky(x, y) + thermal;
        for light in &mut raw {
            light[i] = digitize(rng.sample(signal), 304);
        }
        // Réalisations appariées pour isoler le seul effet du gain. La médiane
        // d'un effectif impair commute avec la numérisation monotone.
        let mut draws: [f64; DARKS] = std::array::from_fn(|_| rng.sample(thermal));
        *d = median(&mut draws);
    }
    let lights = raw
        .iter()
        .enumerate()
        .map(|(i, v)| fits(root, &format!("light{i}"), v.clone(), 304, "'Light Frame'"))
        .collect::<Result<Vec<_>>>()?;
    assert_eq!(lights[0].gain, Some(304.));
    for (case, gain) in [
        ("304", Some(304)),
        ("302", Some(302)),
        ("289", Some(289)),
        ("none", None),
    ] {
        let dark = gain
            .map(|g| {
                fits(
                    root,
                    &format!("dark{g}"),
                    master.iter().map(|v| digitize(*v, g)).collect(),
                    g,
                    "'Master Dark'",
                )
            })
            .transpose()?;
        let native = plan(root, &format!("native-{case}"), &lights, dark.as_ref());
        let mut corrected = raw.clone();
        if let Some(frame) = &dark {
            assert!(frame.master);
            assert_eq!(frame.gain, gain.map(f64::from));
            let m = frame.load()?;
            for v in &mut corrected {
                for (value, bias_and_dark) in v.iter_mut().zip(m.data()) {
                    *value -= bias_and_dark;
                }
            }
        }
        metrics(seed, case, "raw", |x, y| {
            corrected.iter().map(|v| f64::from(v[y * W + x])).sum::<f64>() / LIGHTS as f64
        });
        let mut approved = native;
        if let Some(g) = gain.filter(|g| *g != 304) {
            std::fs::create_dir(&approved.folder)?;
            let error = approved.prepare(&|_| Ok(())).unwrap_err();
            assert_eq!(ui_error(error.as_ref()).code, "error.stack.calibration.association");
            approved.folder = root.join(format!("accepted-{case}"));
            approved.groups[0].calibration.dark_gain_override = Some(DarkGainOverride {
                light_gain: 304.,
                dark_gain: f64::from(g),
                lights: lights.iter().map(|l| l.hash.clone()).collect(),
                darks: [dark.as_ref().unwrap().hash.clone()].into(),
            });
        }
        let (image, bounds) = stack(approved)?;
        // Vérifier le moteur contre la soustraction indépendante de la simulation initiale.
        if seed == 1 && gain.is_some() {
            let derived = corrected
                .into_iter()
                .enumerate()
                .map(|(i, v)| fits(root, &format!("sub-{case}-{i}"), v, 304, "'Light Frame'"))
                .collect::<Result<Vec<_>>>()?;
            let (reference, b) = stack(plan(root, &format!("pile-{case}"), &derived, None))?;
            assert_eq!(bounds, b);
            assert!(
                reference
                    .data()
                    .iter()
                    .zip(image.data())
                    .all(|(a, b)| a.to_bits() == b.to_bits())
            );
        }
        measure_stack(seed, case, "rgb", &image, bounds);
        // Contrôle négatif pour identifier l'effet de la correction cosmétique.
        if gain.is_none() {
            let mut plain = plan(root, "sans-cosmetique", &lights, None);
            plain.settings.cosmetic = false;
            let (image, bounds) = stack(plain)?;
            measure_stack(seed, case, "rgb_no_cosmetic", &image, bounds);
        }
    }
    Ok(())
}

fn main() -> Result<()> {
    println!("seed,dark,stage,sky_adu,rms_adu,hot_excess_adu,hot_above_5rms");
    for seed in 1..=RUNS {
        simulate(seed)?;
    }
    Ok(())
}

#[test]
fn gain_is_the_only_mismatch() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let make = |name: &str, gain, kind| fits(dir.path(), name, vec![512.; W * H], gain, kind);
    let light = make("light", 304, "'Light Frame'")?;
    for (name, kind) in [("master", "'Master Dark'"), ("raw", "'Dark Frame'")] {
        let dark = make(name, 302, kind)?;
        let mut cal = Calibrations {
            dark: vec![dark],
            ..Default::default()
        };
        let error = cal.validate(&light).unwrap_err();
        assert_eq!(ui_error(error.as_ref()).code, "error.stack.calibration.association");
        cal.dark_gain_override = Some(DarkGainOverride {
            light_gain: 304.,
            dark_gain: 302.,
            lights: [light.hash.clone()].into(),
            darks: [cal.dark[0].hash.clone()].into(),
        });
        hp_stack::calibration_preview(&light, &cal, dir.path(), &|_| Ok(()))?;
        cal.dark_gain_override = None;
        cal.dark[0] = make(&format!("{name}-304"), 304, kind)?;
        cal.validate(&light)?;
    }
    Ok(())
}
