use super::*;

fn stats(name: &str, img: &Image, stretch: &hp_preview::DisplayStretch) {
    let mut green = img.plane(1).to_vec();
    let len = green.len();
    let median = *green.select_nth_unstable_by(len / 2, f32::total_cmp).1;
    let black = green.iter().filter(|v| stretch.apply(1, **v) == 0).count();
    let (min, max) = img
        .data()
        .iter()
        .fold((f32::MAX, f32::MIN), |(a, b), &v| (a.min(v), b.max(v)));
    eprintln!(
        "{name} [{min}, {max}] G median {} black {:.4}% sky {}",
        median * 65535.,
        100. * black as f64 / len as f64,
        stretch.apply(1, median)
    );
}

fn shared_stretch(before: &Image, after: &Image) -> hp_preview::DisplayStretch {
    display::shared_stretch(
        [before, after].map(|image| hp_core::stats::ChannelStats::measure(image, 16)[image.channels() / 2]),
    )
}

fn write_pair(
    dir: &Path,
    name: &str,
    before: &Pyramid,
    after: &Pyramid,
    initial: &hp_preview::DisplayStretch,
    shared: &hp_preview::DisplayStretch,
) {
    let (w, h) = (before.full().width() as f64, before.full().height() as f64);
    let scale = (1242. / w).min(843. / h).min(1.);
    let region = Region {
        x: 0.,
        y: 0.,
        w,
        h,
        out_w: (w * scale).round() as usize,
        out_h: (h * scale).round() as usize,
    };
    for (mode, view, pyramid) in [
        ("before-common", initial, before),
        ("common", initial, after),
        ("before-auto", shared, before),
        ("auto", shared, after),
    ] {
        let rgba = render(pyramid, view, region);
        jpeg_encoder::Encoder::new_file(dir.join(format!("{name}-{mode}.jpg")), 96)
            .unwrap()
            .encode(
                &rgba,
                region.out_w as u16,
                region.out_h as u16,
                jpeg_encoder::ColorType::Rgba,
            )
            .unwrap();
    }
}

#[test]
#[ignore = "NGC 7023 et GraXpert avec modèles installés"]
fn iris_graxpert_audit() {
    let path = PathBuf::from(std::env::var_os("HP_IRIS").unwrap());
    let dir = PathBuf::from(std::env::var_os("HP_REPORT").unwrap());
    let (timeline, _, _) = crate::project::file::load(&path).unwrap();
    let p = timeline.past.last().unwrap();
    let src = p.source(3);
    let curve = src.linked_stretch();
    let cli = Cli {
        path: std::env::var_os("HP_REAL_GRAXPERT").unwrap().into(),
        version: Some("audit-cpu".into()),
    };
    // Même moteur CPU que le lancement indépendant, sans modifier les préférences.
    CPU_FALLBACK
        .lock()
        .unwrap()
        .extend([(cli.clone(), false), (cli.clone(), true)]);
    let img = src.image();
    stats("input", img, curve);
    let show = |name: &str, input: &Image, image: Image| {
        let before_hash = crate::quality::fingerprint(input);
        let before = Pyramid::build(input.clone(), 1024);
        let hash = crate::quality::fingerprint(&image);
        let shown = Shown::new(image, false);
        let recalc = &shared_stretch(input, shown.image());
        stats(&format!("{name}-before-result-only"), input, shown.linked_stretch());
        stats(&format!("{name}-result-only"), shown.image(), shown.linked_stretch());
        stats(&format!("{name}-auto"), shown.image(), recalc);
        stats(&format!("{name}-before-auto"), before.full(), recalc);
        write_pair(&dir, name, &before, &shown.pyramid, curve, recalc);
        assert_eq!(before_hash, crate::quality::fingerprint(before.full()));
        assert_eq!(hash, crate::quality::fingerprint(shown.image()));
    };
    let direct = |name: &str, input: &Image, op: Operation, scale: bool| {
        let work = Workspace::new().unwrap();
        let k = if scale {
            input.data().iter().copied().fold(1., f32::max)
        } else {
            1.
        };
        let mut scaled = input.clone();
        scaled.data_mut().iter_mut().for_each(|v| *v /= k);
        let ex = work.exchange(&scaled, Format::LinearFits).unwrap();
        assert!(
            hp_io::read_sensor_fits(&std::fs::read(&ex.input).unwrap())
                .unwrap()
                .image
                == scaled
        );
        drop(scaled);
        let mut cmd = execution_command(&cli, &ex.input, &ex.output, op, true);
        let result = cmd.output().unwrap();
        std::fs::write(dir.join(format!("{name}.log")), [result.stdout, result.stderr].concat()).unwrap();
        assert!(result.status.success());
        let mut raw = hp_io::read_sensor_fits(&std::fs::read(&ex.output).unwrap())
            .unwrap()
            .image;
        stats(&format!("{name}-fits"), &raw, curve);
        let imported = ex.read_result().unwrap();
        assert!(raw == imported, "Import FITS modifié pour {name}");
        stats(&format!("{name}-import"), &imported, curve);
        drop(imported);
        raw.data_mut().iter_mut().for_each(|v| *v *= k);
        stats(name, &raw, curve);
        if scale {
            let hp = run(input, &cli, op, &Job::new(), &Runner::default()).unwrap();
            let delta = hp
                .data()
                .iter()
                .zip(raw.data())
                .map(|(a, b)| (a - b).abs())
                .fold(0., f32::max);
            eprintln!("{name} écart maximal HelloPhotons / GraXpert {delta}");
            assert!(hp == raw);
        }
        raw
    };
    let gradient = Operation::Gradient {
        division: false,
        smoothing: 10,
    };
    let noise = Operation::Noise(60);
    show("legacy", img, direct("legacy", img, gradient, false));
    let grad = direct("gradient", img, gradient, true);
    show("gradient", img, grad.clone());
    let index = img
        .data()
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .unwrap()
        .0
        % img.plane_len();
    let (w, h) = (640, 432);
    let x = (index % img.width()).saturating_sub(w / 2).min(img.width() - w);
    let y = (index / img.width()).saturating_sub(h / 2).min(img.height() - h);
    eprintln!("region {x} {y} {w} {h}");
    let crop = |image: &Image| {
        let mut pixels = Vec::new();
        for c in 0..3 {
            for j in y..y + h {
                let i = j * image.width() + x;
                pixels.extend_from_slice(&image.plane(c)[i..i + w]);
            }
        }
        Image::from_planes(w, h, 3, pixels).unwrap()
    };
    for (name, input) in [("sequence", &crop(&grad)), ("noise", &crop(img))] {
        stats(&format!("{name}-input"), input, curve);
        show(name, input, direct(name, input, noise, false));
        let scaled = format!("{name}-scaled");
        show(&scaled, input, direct(&scaled, input, noise, true));
    }
}

/// Contrôle de la règle de la maquette sur des empilements linéaires indépendants.
/// Le chemin de chaque original est uniquement utilisé pour le lire.
#[test]
#[ignore = "nécessite des FITS linéaires et GraXpert avec son modèle de gradient"]
fn graxpert_display_threshold() {
    use hp_preview::ChannelStats;
    let cli = Cli {
        path: std::env::var_os("HP_REAL_GRAXPERT").unwrap().into(),
        version: Some("audit-seuil-cpu".into()),
    };
    CPU_FALLBACK.lock().unwrap().push((cli.clone(), false));
    let paths = std::env::var_os("HP_AUDIT_FITS").unwrap();
    let mut count = 0;
    for path in std::env::split_paths(&paths) {
        let before = Shown::new(hp_io::read_fits(&path).unwrap().image, false);
        let reference = before.linked_stretch();
        let channel = before.image().channels() / 2;
        let sky = |image: &Image| ChannelStats::measure(image, 16)[channel].median;
        let start = sky(before.image());
        for division in [false, true] {
            let mode = if division { "division" } else { "soustraction" };
            let op = Operation::Gradient {
                division,
                smoothing: 10,
            };
            let after = run(before.image(), &cli, op, &Job::new(), &Runner::default()).unwrap();
            let medians = [start, sky(&after)];
            let initial = medians.map(|m| reference.apply(channel, m));
            let shared = shared_stretch(before.image(), &after);
            let alternative = medians.map(|m| shared.apply(channel, m));
            let adapt = initial.into_iter().any(|v| v < 16) && alternative.into_iter().all(|v| v >= 16);
            eprintln!(
                "{:?} {mode} médianes {medians:?} initial {initial:?} commun {alternative:?} adaptation {adapt}",
                path.file_name().unwrap()
            );
            assert!(medians.iter().all(|m| m.is_finite() && *m > 0.));
            if adapt && let Some(dir) = std::env::var_os("HP_REPORT") {
                let hash = crate::quality::fingerprint(&after);
                let result = Pyramid::build(after, 1024);
                write_pair(
                    Path::new(&dir),
                    &format!("pair-{count}-{mode}"),
                    &before.pyramid,
                    &result,
                    reference,
                    &shared,
                );
                assert_eq!(hash, crate::quality::fingerprint(result.full()));
            }
            count += 1;
        }
    }
    assert!(count > 0);
}
