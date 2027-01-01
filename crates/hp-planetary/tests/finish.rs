use hp_core::{Image, Job};
use hp_planetary::finish::{Alignment, Error, Offset, Recipe, Version, render, suggest};

fn pattern(x: f32, y: f32) -> f32 {
    0.02 + 0.6 / (1. + (((x - 42.).hypot(y - 50.) - 26.) / 1.6).exp())
        + 0.11 * (-((x - 40.).powi(2) + (y - 40.).powi(2)) / 40.).exp()
}

fn settings(alignment: Alignment) -> Recipe {
    Recipe {
        version: Version::V1,
        alignment,
        gains: [1.; 3],
        details: [0.; 4],
        denoise: 0.,
        contrast: 0.,
        saturation: 1.,
    }
}

#[test]
fn observed_offsets_are_sampled_in_the_right_direction() {
    let mut raw = Image::black(96, 96, 3).unwrap();
    for (c, (dx, dy, gain)) in [(2.25, -1.5, 0.75), (0., 0., 1.), (-1., 3., 0.6)]
        .into_iter()
        .enumerate()
    {
        for i in 0..96 * 96 {
            raw.plane_mut(c)[i] = gain * pattern((i % 96) as f32 - dx, (i / 96) as f32 - dy);
        }
    }
    let job = Job::new();
    let a = suggest(&raw, &job).unwrap().unwrap();
    assert!((a.red.dx - 2.25).abs() < 0.08 && (a.red.dy + 1.5).abs() < 0.08, "{a:?}");
    assert!((a.blue.dx + 1.).abs() < 0.08 && (a.blue.dy - 3.).abs() < 0.08, "{a:?}");
    let out = render(&raw, &settings(a), &Job::new()).unwrap();
    for i in 0..96 * 96 {
        if out.plane(1)[i].is_nan() {
            assert!(out.plane(0)[i].is_nan() && out.plane(2)[i].is_nan());
            continue;
        }
        assert!((out.plane(0)[i] / 0.75 - out.plane(1)[i]).abs() < 0.01);
        assert!((out.plane(2)[i] / 0.6 - out.plane(1)[i]).abs() < 0.01);
    }
    assert!(out.plane(1)[0].is_nan());
    assert!(suggest(&Image::black(96, 96, 3).unwrap(), &job).unwrap().is_none());
}

#[test]
fn masked_pixels_stay_missing_without_darkening_neighbours() {
    let mut raw = Image::from_planes(80, 60, 1, vec![0.4; 4800]).unwrap();
    raw.plane_mut(0)[3000] = f32::NAN;
    for r in [
        Recipe::default(),
        Recipe {
            version: Version::V1,
            alignment: Alignment::default(),
            gains: [1.; 3],
            details: [6.; 4],
            denoise: 1.,
            contrast: 0.,
            saturation: 1.,
        },
    ] {
        let out = render(&raw, &r, &Job::new()).unwrap();
        assert!(
            out.data()
                .iter()
                .zip(raw.data())
                .all(|(v, w)| v.to_bits() == w.to_bits())
        );
    }
    let a = Alignment {
        red: Offset { dx: 1., dy: 0. },
        ..Default::default()
    };
    assert_eq!(render(&raw, &settings(a), &Job::new()), Err(Error::Invalid));
}

#[test]
fn sharpening_contrast_noise_and_headroom() {
    let mut raw = Image::from_planes(
        96,
        96,
        1,
        (0..96 * 96)
            .map(|i| pattern((i % 96) as f32, (i / 96) as f32))
            .collect(),
    )
    .unwrap();
    let r = Recipe {
        version: Version::V1,
        alignment: Alignment::default(),
        gains: [1.; 3],
        details: [1., 1., 0., 0.],
        denoise: 0.,
        contrast: 0.,
        saturation: 1.,
    };
    let out = render(&raw, &r, &Job::new()).unwrap();
    assert!(out.data()[40 * 96 + 40] > raw.data()[40 * 96 + 40]);
    for (i, v) in raw.plane_mut(0).iter_mut().enumerate() {
        *v = 0.5 + 0.001 * (i % 2) as f32;
    }
    let smooth = Recipe {
        version: Version::V1,
        alignment: Alignment::default(),
        gains: [1.; 3],
        details: [0.; 4],
        denoise: 1.,
        contrast: 0.,
        saturation: 1.,
    };
    let out = render(&raw, &smooth, &Job::new()).unwrap();
    assert!(out.data()[51] - out.data()[50] < 0.0002);
    let extreme = Recipe {
        version: Version::V1,
        alignment: Alignment::default(),
        gains: [3., 1., 0.25],
        details: [8.; 4],
        denoise: 0.2,
        contrast: 1.,
        saturation: 2.,
    };
    let rgb = Image::from_planes(
        96,
        96,
        3,
        (0..96 * 96 * 3)
            .map(|i| pattern((i % 96) as f32, ((i / 96) % 96) as f32))
            .collect(),
    )
    .unwrap();
    let out = render(&rgb, &extreme, &Job::new()).unwrap();
    assert!(out.data().iter().all(|&x| x > 0. && x < 1.));
    let job = Job::new();
    job.cancel();
    assert_eq!(render(&raw, &r, &job), Err(Error::Cancelled));
    assert!(serde_json::from_str::<Recipe>(&serde_json::to_string(&r).unwrap().replace("\"1\"", "\"3\"")).is_err());
}

#[test]
fn tint_is_a_suggestion_and_needs_enough_unsaturated_pixels() {
    use hp_planetary::finish::suggest_gains;
    let mut image = Image::black(32, 32, 3).unwrap();
    assert!(suggest_gains(&image).is_none());
    for (c, v) in [0.4, 0.6, 0.3].into_iter().enumerate() {
        image.plane_mut(c).fill(v);
    }
    let gains = suggest_gains(&image).unwrap();
    assert!((gains[0] - 1.5).abs() < 0.0001 && gains[1] == 1. && gains[2] == 2.);
    assert_eq!(image.plane(0)[0], 0.4);
    image.plane_mut(1).fill(1.);
    assert!(suggest_gains(&image).is_none());
}

#[test]
fn psf_checks_restoration_and_mask() {
    use hp_planetary::finish::{Kernel, render_with_psf};
    let samples: Vec<_> = (0..81)
        .map(|i: i32| 0.75 * (-((i % 9 - 4).pow(2) + (i / 9 - 4).pow(2)) as f32 / 2.).exp())
        .collect();
    let kernel = Kernel::measured(&samples, 0.14, 0.14).unwrap();
    assert!(matches!(Kernel::measured(&samples, 0.14, 0.16), Err(Error::Sampling)));
    let mut broken = samples.clone();
    broken[40] = 1.;
    assert!(matches!(Kernel::measured(&broken, 1., 1.), Err(Error::Saturated)));
    broken.swap(40, 41);
    assert!(matches!(Kernel::measured(&broken, 1., 1.), Err(Error::Center)));
    assert!(Kernel::measured(&[0.; 25], 1., 1.).is_err());
    let mut raw = Image::from_planes(96, 96, 1, vec![0.4; 96 * 96]).unwrap();
    raw.plane_mut(0)[501] = f32::NAN;
    let run = |img: &Image| render_with_psf(img, &Recipe::default(), Some((&kernel, 4)), &Job::new()).unwrap();
    let flat = run(&raw);
    assert!(flat.data()[501].is_nan());
    for (i, &v) in flat.data().iter().enumerate() {
        assert!(i == 501 || (v - 0.4).abs() < 2e-6);
    }
    for (i, v) in raw.plane_mut(0).iter_mut().enumerate() {
        let r = (i % 96) as f32 - 48.;
        let y = (i / 96) as f32 - 48.;
        *v = 0.01 + 0.48 * (-(r * r + y * y) / 10.).exp();
    }
    let out = run(&raw);
    assert!(out.data()[48 * 97] > raw.data()[48 * 97] + 0.03);
    assert!(out.data().iter().all(|&x| x > 0. && x < 1.));
}

#[test]
fn limb_rings_shadow_and_moon_survive_moderate_restoration() {
    use hp_planetary::finish::{Kernel, render_with_psf};
    // Un disque, un anneau vu de face, une ombre et un petit satellite.
    let scene = |x: i32, y: i32| {
        let r = x * x + y * y;
        if (x + 12).pow(2) + y * y <= 9 {
            0.11
        } else if r <= 30 * 30 {
            0.64
        } else if (38 * 38..=42 * 42).contains(&r) {
            0.41
        } else if (x - 53).pow(2) + y * y <= 9 {
            0.57
        } else {
            0.02
        }
    };
    let samples: Vec<_> = (0..81)
        .map(|i: i32| 0.75 * (-((i % 9 - 4).pow(2) + (i / 9 - 4).pow(2)) as f32 / 2.).exp())
        .collect();
    let kernel = Kernel::measured(&samples, 0.1, 0.1).unwrap();
    let sum = samples.iter().sum::<f32>();
    let mut image = Image::black(128, 128, 1).unwrap();
    for (i, p) in image.plane_mut(0).iter_mut().enumerate() {
        let (x, y) = ((i % 128) as i32 - 64, (i / 128) as i32 - 64);
        *p = samples
            .iter()
            .enumerate()
            .map(|(j, k)| k * scene(x + (j % 9) as i32 - 4, y + (j / 9) as i32 - 4))
            .sum::<f32>()
            / sum;
    }
    let out = render_with_psf(&image, &Recipe::default(), Some((&kernel, 2)), &Job::new()).unwrap();
    let at = |img: &Image, x: i32| img.data()[(64 * 128 + 64 + x) as usize];
    let span = |img: &Image, a, b| at(img, a) - at(img, b);
    for (a, b) in [(30, 31), (40, 35), (-5, -12), (53, 48)] {
        assert!(span(&out, a, b) > span(&image, a, b));
    }
    let (min, max) = out.data().iter().fold((1f32, 0f32), |(a, b), &v| (a.min(v), b.max(v)));
    println!("Plage après deux passes {min:.5} – {max:.5}");
    assert!(min > 0.01 && max < 0.7);
    assert!((at(&out, 61) - 0.02).abs() < 0.0001);
}

#[test]
fn stronger_detail_does_not_weaken_high_contrast_edges() {
    let mut raw = Image::from_planes(64, 64, 1, vec![0.4; 4096]).unwrap();
    let center = 32 * 64 + 32;
    raw.plane_mut(0)[center] = 0.55;
    let at = |version, gain| {
        let recipe = Recipe {
            version,
            details: [0., gain, 0., 0.],
            ..Recipe::default()
        };
        render(&raw, &recipe, &Job::new()).unwrap().plane(0)[center]
    };
    let mut last = at(Version::V2, 0.);
    for gain in [4., 8., 12., 25., 32.] {
        let y = at(Version::V2, gain);
        assert!(y > last && y < 1., "gain {gain} : {y} après {last}");
        last = y;
    }
    let old:Recipe=serde_json::from_str(r#"{"version":"1","alignment":{"red":{"dx":0,"dy":0},"blue":{"dx":0,"dy":0}},"gains":[1,1,1],"details":[0,8,0,0],"denoise":0,"contrast":0,"saturation":1}"#).unwrap();
    let band = (0.55_f32 - 0.4) * (0.375_f32.powi(2) - (0.375_f32.powi(2) + 2. * 0.25 * 0.0625).powi(2));
    let delta = band * 8.;
    let expected = 0.55 + delta * 0.55 / 0.575 / (1. + (delta / 0.15).powi(2));
    assert!((render(&raw, &old, &Job::new()).unwrap().plane(0)[center] - expected).abs() < 1e-6);
    let strong = Recipe {
        details: [8., 32., 16., 8.],
        ..old
    };
    assert_eq!(strong.validate(1), Err(Error::Invalid));
    let v2 = Recipe {
        version: Version::V2,
        ..strong
    };
    assert!(v2.validate(1).is_ok());
    assert_eq!(
        Recipe {
            details: [0., 32.01, 0., 0.],
            ..v2
        }
        .validate(1),
        Err(Error::Invalid)
    );
}
