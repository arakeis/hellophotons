use hp_core::{Image, Job};
use hp_planetary::series::Field;
use hp_planetary::series::projection::{Geometry, Jupiter, combine, project};
use std::{fs, path::Path};

#[test]
#[ignore = "Expositions HST préparées par tools/planetary-p4/hubble.py"]
fn hubble_reference() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/diagnostics/planetary-p4/reference");
    let views: Vec<serde_json::Value> = serde_json::from_slice(&fs::read(folder.join("views.json")).unwrap()).unwrap();
    let job = Job::new();
    let geometry = |i: usize| serde_json::from_value::<Geometry>(views[i]["geometry"].clone()).unwrap();
    let save = |name: &str, image: &Image| {
        let bytes: Vec<u8> = image.data().iter().flat_map(|v| v.to_le_bytes()).collect();
        fs::write(folder.join(format!("{name}.bin")), bytes).unwrap()
    };
    let read = |name: &str, w: usize, h: usize| {
        let raw = fs::read(folder.join(name)).unwrap();
        assert_eq!(raw.len(), w * h * 4);
        Image::from_planes(
            w,
            h,
            1,
            raw.as_chunks::<4>().0.iter().map(|p| f32::from_le_bytes(*p)).collect(),
        )
        .unwrap()
    };
    let saturn = read("saturn.raw", 320, 320);
    let angle = fs::read_to_string(folder.join("saturn.angle"))
        .unwrap()
        .parse()
        .unwrap();
    let field = Field {
        x: 160.,
        y: 160.,
        clockwise_deg: angle,
    };
    save("saturn", &field.frame(&saturn, 160, &job).unwrap());
    for globe in [false, true] {
        let mut target = geometry(0);
        if !globe {
            target.jupiter = None
        }
        let mut images = vec![];
        for (i, v) in views.iter().enumerate() {
            let src = read(
                &format!("{i}.raw"),
                v["width"].as_u64().unwrap() as usize,
                v["height"].as_u64().unwrap() as usize,
            );
            let mut from = geometry(i);
            if !globe {
                from.jupiter = None
            }
            images.push(project(&src, from, target, 160, &job).unwrap());
        }
        let mode = if globe { "globe" } else { "field" };
        save(&format!("{mode}-rgb"), &combine(&images[..3], true, &job).unwrap());
        images.drain(1..3);
        save(&format!("{mode}-start"), &images[0]);
        save(&format!("{mode}-end"), &images[1]);
        save(&format!("{mode}-mean"), &combine(&images, false, &job).unwrap());
    }
}

fn disk(west_deg: f64) -> Geometry {
    Geometry {
        x: 24.,
        y: 24.,
        equatorial_px: 20.,
        north_deg: 0.,
        jupiter: Some(Jupiter {
            west_deg,
            latitude_deg: 0.,
        }),
    }
}

#[test]
fn meridian_wrap_field_orientation_occultation_and_rings() {
    let job = Job::new();
    let mut image = Image::from_planes(48, 48, 1, vec![0.; 48 * 48]).unwrap();
    image.data_mut()[34 * 48 + 24] = 1.; // 30° à l'équateur, champ tourné de 90°
    image.data_mut()[46 * 48 + 24] = 0.5; // repère externe
    let mut from = disk(20.);
    from.north_deg = 90.;
    let mut target = disk(350.);
    let out = project(&image, from, target, 24, &job).unwrap();
    assert!((out.data()[24 * 48 + 24] - 1.).abs() < 1e-6);
    assert!(out.data()[24 * 48 + 42].is_nan()); // caché à la date source
    assert!(out.data()[24 * 48 + 46].is_nan()); // hors disque
    assert!(out.data()[5 * 48 + 24].is_nan()); // aplatissement polaire
    assert!(out.data()[24 * 48 + 5].is_finite());
    from.jupiter = None;
    assert!(project(&image, from, target, 24, &job).is_err());
    target.jupiter = None;
    let rigid = project(&image, from, target, 24, &job).unwrap();
    assert_eq!(rigid.data()[24 * 48 + 46], 0.5);
    assert_eq!(rigid.data()[24 * 48 + 34], 1.);
    job.cancel();
    assert!(project(&image, from, target, 24, &job).is_err());
}

#[test]
fn rgb_preserves_order_scale_and_common_support() {
    let job = Job::new();
    let mut frames = vec![];
    for i in 1..=3 {
        let mut img = Image::from_planes(48, 48, 1, vec![0.; 48 * 48]).unwrap();
        img.data_mut()[24 * 48 + 24 + 3 * i] = i as f32 / 4.;
        let mut g = disk(0.);
        g.equatorial_px = (6 * i) as f64;
        frames.push(project(&img, g, disk(0.), 24, &job).unwrap());
    }
    assert!(combine(&frames[..2], true, &job).is_err());
    let p = 24 * 48 + 34;
    frames[2].data_mut()[p + 1] = f32::NAN;
    let rgb = combine(&frames, true, &job).unwrap();
    for k in 0..3 {
        assert_eq!(rgb.plane(k)[p], (k + 1) as f32 / 4.);
        assert!(rgb.plane(k)[p + 1].is_nan());
    }
    let mean = combine(&frames, false, &job).unwrap();
    assert_eq!(mean.data()[p], 0.5);
    assert!(mean.data()[p + 1].is_nan());
    job.cancel();
    assert!(combine(&frames, true, &job).is_err());
}
