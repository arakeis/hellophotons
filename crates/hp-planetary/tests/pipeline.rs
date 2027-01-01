use hp_core::Job;
use hp_planetary::{
    quality::{Error, Rejection, analyze},
    selection::Selection,
    stack::{Options, stack},
    video::SerReader,
};
use std::io::Cursor;
const W: usize = 96;

#[cfg(feature = "experimental-local-quality")]
#[test]
fn automatic_geometry_preserves_the_global_witness_and_full_exposure() {
    use hp_planetary::experimental_local_quality::{Settings, run};
    let mut r = reader((0..12).map(|i| disk(i as f32 * 0.06, 0., 18. + i as f32)).collect());
    let a = analyze(&mut r, false, &Job::new()).unwrap();
    let output = run(
        &mut r,
        &a,
        Settings {
            percent: 100,
            step: 32,
            radius: 20,
            extra: None,
            automatic: true,
            parity: None,
        },
        &Job::new(),
    )
    .unwrap();
    assert!(!output.report.zones.is_empty());
    assert!(output.report.automatic.is_some());
    let original = stack(&mut r, &a, options(100), &Job::new()).unwrap();
    assert_eq!(original.image.data(), output.images[0].data());
    for (a, b) in output.images[0].data().iter().zip(output.images[2].data()) {
        assert!((a - b).abs() < 1e-6 || a.is_nan() && b.is_nan());
    }
    for (a, b) in output.images[1].data().iter().zip(output.images[3].data()) {
        assert!((a - b).abs() < 1e-6 || a.is_nan() && b.is_nan());
    }
    assert!(output.report.local_selected.iter().all(|v| v.len() == 12));
}

#[cfg(feature = "experimental-local-quality")]
#[test]
fn experimental_selection_at_100_percent_matches_alignment_only_without_changing_source() {
    use hp_planetary::experimental_local_quality::{Settings, run};
    let frames: Vec<_> = (0..12).map(|i| disk(i as f32 * 0.06, 0., 10. + i as f32)).collect();
    let mut r = reader(frames);
    let a = analyze(&mut r, false, &Job::new()).unwrap();
    for parity in [None, Some(0), Some(1)] {
        let output = run(
            &mut r,
            &a,
            Settings {
                percent: 100,
                step: 16,
                radius: 12,
                extra: Some((32, 24)),
                automatic: false,
                parity,
            },
            &Job::new(),
        )
        .unwrap();
        for (lhs, rhs) in [(0, 2), (1, 3)] {
            for (i, (a, b)) in output.images[lhs]
                .data()
                .iter()
                .zip(output.images[rhs].data())
                .enumerate()
            {
                assert_eq!(a.to_bits(), b.to_bits(), "pixel {i}, modes {lhs}/{rhs}");
            }
        }
        if let Some(p) = parity {
            assert!(output.report.indices.iter().all(|i| i % 2 == p));
            assert!(output.report.reference_indices.iter().all(|i| i % 2 == p));
        }
    }
    let output = run(
        &mut r,
        &a,
        Settings {
            percent: 25,
            step: 16,
            radius: 12,
            extra: None,
            automatic: false,
            parity: None,
        },
        &Job::new(),
    )
    .unwrap();
    assert!(output.report.local_selected.iter().all(|v| v.len() == 3));
    let original = stack(&mut r, &a, options(25), &Job::new()).unwrap();
    assert_eq!(original.image.data(), output.images[0].data());
}

fn disk(dx: f32, dy: f32, detail: f32) -> Vec<u8> {
    (0..W * W)
        .map(|i| {
            let x = (i % W) as f32 - 48. - dx;
            let y = (i / W) as f32 - 48. - dy;
            let alpha = ((22. - x.hypot(y)) * 0.5 + 0.5).clamp(0., 1.);
            (4. + alpha * (130. + detail * ((x * 0.49).sin() + (y * 0.69).cos()))) as u8
        })
        .collect()
}
fn reader(frames: Vec<Vec<u8>>) -> SerReader<Cursor<Vec<u8>>> {
    capture(frames, 0, 8)
}
fn capture(frames: Vec<Vec<u8>>, color: u32, bits: u32) -> SerReader<Cursor<Vec<u8>>> {
    let mut data = b"LUCAM-RECORDER".to_vec();
    for n in [0u32, color, 0, W as u32, W as u32, bits, frames.len() as u32] {
        data.extend(n.to_le_bytes());
    }
    data.resize(178, 0);
    for f in frames {
        data.extend(f);
    }
    SerReader::open(Cursor::new(data)).unwrap()
}

#[test]
fn full_sensor_rggb16_can_be_ranked_and_reopened_with_a_bounded_area() {
    let sensor = |height: u32| {
        let mut data = b"LUCAM-RECORDER".to_vec();
        for n in [0u32, 8, 0, 1936, height, 16, 1] {
            data.extend(n.to_le_bytes());
        }
        data.resize(178 + 1936 * height as usize * 2, 0);
        for (i, p) in disk(0., 0., 0.).into_iter().enumerate() {
            let offset = 178 + 2 * ((500 + i / W) * 1936 + 920 + i % W);
            data[offset..offset + 2].copy_from_slice(&(u16::from(p) * 257).to_le_bytes());
        }
        SerReader::open(Cursor::new(data)).unwrap()
    };
    let analysis = analyze(&mut sensor(1096), false, &Job::new()).unwrap();
    assert_eq!(analysis.ranked().len(), 1);
    let mut saved = serde_json::to_value(&analysis).unwrap();
    type Analysis = hp_planetary::quality::Analysis;
    assert!(serde_json::from_value::<Analysis>(saved.clone()).is_ok());
    saved["height"] = 1097.into();
    assert!(serde_json::from_value::<Analysis>(saved).is_err());
    assert_eq!(
        analyze(&mut sensor(1097), false, &Job::new()).unwrap_err(),
        Error::Budget
    );
}

#[test]
fn raw_stack_preserves_low_bits_and_color_planes() {
    let mask = disk(0., 0., 0.);
    let center = 48 * W + 48;
    for swap in [false, true] {
        let mono = mask
            .iter()
            .flat_map(|&p| {
                let v = if p > 50 { 32771u16 } else { 17 };
                if swap { v.to_be_bytes() } else { v.to_le_bytes() }
            })
            .collect();
        let mut r = capture(vec![mono], 0, 16);
        let a = analyze(&mut r, swap, &Job::new()).unwrap();
        let s = stack(&mut r, &a, options(100), &Job::new()).unwrap();
        assert_eq!(s.image.channels(), 1);
        assert_eq!(s.image.data()[center], 32771. / 65535.);
        assert_eq!(s.image.data()[0], 17. / 65535.);
    }
    for color in [8, 9, 101] {
        let mut pixels = vec![];
        for (i, &p) in mask.iter().enumerate() {
            let rgb = if p > 50 { [190, 115, 31] } else { [3, 3, 3] };
            if color == 101 {
                pixels.extend([rgb[2], rgb[1], rgb[0]]);
            } else {
                pixels.push(rgb[((i ^ usize::from(color == 9)) & 1) + ((i / W) & 1)]);
            }
        }
        let mut r = capture(vec![pixels], color, 8);
        let a = analyze(&mut r, false, &Job::new()).unwrap();
        let s = stack(&mut r, &a, options(100), &Job::new()).unwrap();
        for (c, v) in [190., 115., 31.].into_iter().enumerate() {
            assert_eq!(s.image.plane(c)[center], v / 255.);
        }
    }
}
#[test]
fn color16_stack_keeps_low_bits_in_all_three_planes() {
    let mask = disk(0., 0., 0.);
    let center = 48 * W + 48;
    let channels = [0xc1ffu16, 0x7101, 0x2013];
    for color in [8, 100, 101] {
        for swap in [false, true] {
            let mut pixels = Vec::new();
            for (i, &p) in mask.iter().enumerate() {
                let mut rgb = if p > 50 { channels } else { [17; 3] };
                if color == 101 {
                    rgb.reverse();
                }
                let mosaic = [(i & 1) + ((i / W) & 1)];
                let indices: &[usize] = if color == 8 { &mosaic } else { &[0, 1, 2] };
                for &c in indices {
                    let v = rgb[c];
                    pixels.extend(if swap { v.to_be_bytes() } else { v.to_le_bytes() });
                }
            }
            let mut r = capture(vec![pixels], color, 16);
            let a = analyze(&mut r, swap, &Job::new()).unwrap();
            let s = stack(&mut r, &a, options(100), &Job::new()).unwrap();
            for (c, v) in channels.into_iter().enumerate() {
                assert_eq!(s.image.plane(c)[center], v as f32 / 65535.);
            }
        }
    }
}

fn options(percent: u8) -> Options {
    Options {
        selection: Selection {
            percent,
            exclude: vec![],
            include: vec![],
        },
        local: false,
        weighted: false,
    }
}

#[test]
fn shift_sign_subpixel_coverage_and_determinism() {
    let mut r = reader(vec![disk(0., 0., 22.), disk(6.25, -3.5, 22.), disk(-5., 2., 22.)]);
    let a = analyze(&mut r, false, &Job::new()).unwrap();
    assert_eq!(a.ranked().len(), 3);
    for m in a.ranked() {
        let (x, y) = [(0., 0.), (6.25, -3.5), (-5., 2.)][m.index as usize];
        assert!((m.shift.dx - x).abs() < 0.1 && (m.shift.dy - y).abs() < 0.1, "{m:?}");
    }
    let s = stack(&mut r, &a, options(100), &Job::new()).unwrap();
    assert_eq!(s.coverage[48 * W + 48], 3);
    assert!(s.coverage.iter().all(|&n| n > 0) && s.coverage.contains(&1));
    let reference = [(0., 0.), (6.25, -3.5), (-5., 2.)][s.reference as usize];
    let original = disk(reference.0, reference.1, 22.);
    let rms = (s
        .image
        .data()
        .iter()
        .zip(original)
        .map(|(&v, p)| (v - p as f32 / 255.).powi(2))
        .sum::<f32>()
        / (W * W) as f32)
        .sqrt();
    assert!(rms < 0.015, "{rms}");
    let repeat = stack(&mut r, &a, options(100), &Job::new()).unwrap();
    assert_eq!(repeat.image, s.image);
}
#[test]
fn manual_choices_never_override_technical_failures() {
    let mut r = reader(vec![
        disk(0., 0., 1.),
        disk(0., 0., 20.),
        disk(0., 0., 20.),
        disk(34., 0., 1.),
        vec![0; W * W],
        disk(0., 0., 1.)
            .into_iter()
            .map(|p| if p > 100 { 255 } else { p })
            .collect(),
    ]);
    let a = analyze(&mut r, false, &Job::new()).unwrap();
    assert_eq!(a.ranked().iter().map(|m| m.index).collect::<Vec<_>>(), [1, 2, 0]);
    assert_eq!(
        a.rejected(),
        [
            (3, Rejection::Clipped),
            (4, Rejection::NoDisk),
            (5, Rejection::Saturated)
        ]
    );
    let mut o = options(25);
    assert_eq!(o.selection.resolve(&a).unwrap().len(), 1);
    o.selection.exclude = vec![1];
    assert_eq!(o.selection.resolve(&a).unwrap_err(), Error::Empty);
    o.selection.include = vec![4];
    assert_eq!(o.selection.resolve(&a).unwrap_err(), Error::Selection);
    o.selection.include = vec![0];
    assert_eq!(o.selection.resolve(&a).unwrap()[0].index, 0);
    let mut o = options(100);
    o.local = true;
    o.weighted = true;
    let s = stack(&mut r, &a, o, &Job::new()).unwrap();
    assert!(s.contributions[0].weight < s.contributions[1].weight);
    let field = s.contributions[2].field.as_ref().unwrap();
    assert!(field.nodes.iter().any(Option::is_none));
    assert!(field.nodes.iter().any(Option::is_some));
}
#[test]
fn cancellation_stops_work_and_preserves_analysis() {
    let mut r = reader(vec![disk(0., 0., 10.); 4]);
    let a = analyze(&mut r, false, &Job::new()).unwrap();
    let stop = Job::new();
    stop.cancel();
    assert_eq!(stack(&mut r, &a, options(100), &stop).unwrap_err(), Error::Cancelled);
    assert_eq!(analyze(&mut r, false, &stop).unwrap_err(), Error::Cancelled);
    assert_eq!(
        stack(&mut r, &a, options(50), &Job::new()).unwrap().contributions.len(),
        2
    );
}

#[test]
fn six_trials_use_the_same_pixels_as_the_full_stack() {
    use hp_planetary::trials::{RATES, compare};
    for (color, bits) in [(0, 8), (8, 8), (9, 8), (8, 16)] {
        let frames = (0..83)
            .map(|i| disk((i % 5) as f32 * 0.4, (i % 7) as f32 * 0.3, 25. - i as f32 * 0.15))
            .map(|frame| {
                if bits == 16 {
                    frame.into_iter().flat_map(|x| [x, 17]).collect()
                } else {
                    frame
                }
            })
            .collect();
        let mut r = capture(frames, color, bits);
        let a = analyze(&mut r, bits == 16, &Job::new()).unwrap();
        let trials = compare(&mut r, &a, &Job::new()).unwrap();
        assert_eq!(trials.len(), RATES.len());
        let disk = a.ranked()[0].disk;
        for (t, rate) in trials.iter().zip(RATES) {
            assert_eq!(t.rate, rate);
            assert!(t.detail.is_finite() && t.grain.is_finite());
            let full = stack(&mut r, &a, options(rate), &Job::new()).unwrap();
            assert_eq!(t.frames, full.contributions.len());
            let side = t.preview.width as usize;
            for y in 0..side {
                for x in 0..side {
                    let i = (disk.y.round() as usize + y - side / 2) * W + disk.x.round() as usize + x - side / 2;
                    for c in 0..3 {
                        let v = (full.image.plane(c.min(full.image.channels() - 1))[i] * 255.).round() as u8;
                        assert!(
                            t.preview.rgb[3 * (y * side + x) + c].abs_diff(v) <= 1,
                            "Bayer {color}, taux {rate}, ({x},{y}), canal {c}"
                        );
                    }
                }
            }
        }
        let job = Job::new();
        job.cancel();
        assert!(matches!(compare(&mut r, &a, &job), Err(Error::Cancelled)));
    }
}

#[test]
fn trials_require_distinct_selections_and_two_halves() {
    let mut r = reader(vec![disk(0., 0., 20.); 20]);
    let a = analyze(&mut r, false, &Job::new()).unwrap();
    assert!(matches!(
        hp_planetary::trials::compare(&mut r, &a, &Job::new()),
        Err(Error::Selection)
    ));
}

#[test]
fn preview_encloses_elongated_targets() {
    let mut image = disk(0., 0., 18.);
    for y in 9..87 {
        for x in 44..52 {
            image[y * W + x] = 144;
        }
    }
    let mut r = reader(vec![image]);
    let a = analyze(&mut r, false, &Job::new()).unwrap();
    let d = a.ranked()[0].disk;
    assert!(d.preview_half > 39);
    assert!(d.radius < 30.);
}

#[test]
fn exclusions_apply_after_each_cut_and_checkpoint_indices_are_checked() {
    use hp_planetary::{quality::Analysis, trials::compare_excluding};
    let mut r = reader(
        (0..80)
            .map(|i| disk((i % 3) as f32, 0., 20. - i as f32 / 10.))
            .collect(),
    );
    let a = analyze(&mut r, false, &Job::new()).unwrap();
    let excluded = [a.ranked()[0].index, a.ranked()[40].index];
    let trials = compare_excluding(&mut r, &a, &excluded, &Job::new()).unwrap();
    assert_eq!(
        trials.iter().map(|t| t.frames).collect::<Vec<_>>(),
        [3, 7, 19, 39, 58, 78]
    );
    assert!(
        trials
            .iter()
            .all(|t| t.preview.width as usize == 2 * a.ranked()[0].disk.preview_half)
    );
    let mut value = serde_json::to_value(a).unwrap();
    let restored: Analysis = serde_json::from_value(value.clone()).unwrap();
    let mut op = options(25);
    op.selection.exclude = excluded.to_vec();
    let full = stack(&mut r, &restored, op, &Job::new()).unwrap();
    assert_eq!(full.reference, restored.ranked()[1].index);
    assert_eq!(full.contributions.len(), trials[2].frames);
    value["ranked"][1]["index"] = value["ranked"][0]["index"].clone();
    assert!(serde_json::from_value::<Analysis>(value).is_err());
}

#[test]
fn live_measurements_keep_source_order_gaps_and_identical_ranking() {
    use hp_planetary::quality::{analyze_observed, inspect_disk};
    let mut r = capture(vec![disk(0., 0., 15.), vec![0; W * W], disk(2., 2., 24.)], 8, 8);
    let baseline = analyze(&mut r, false, &Job::new()).unwrap();
    let mut events = vec![];
    let live = analyze_observed(&mut r, false, &Job::new(), |index, entry| {
        assert_eq!(events.len(), index as usize);
        events.push(entry.map(|(frame, m)| {
            assert_eq!(index, m.index);
            let d = inspect_disk(frame, false).unwrap();
            assert_eq!((d.x, d.y), (m.disk.x, m.disk.y));
            let small = frame.disk_preview(&d, false);
            assert!(small.width <= 256);
            let center = 3 * (small.width / 2 * (small.width + 1)) as usize;
            let source = 3 * (d.y.round() as usize * W + d.x.round() as usize);
            assert_eq!(
                small.rgb[center..center + 3],
                frame.preview(W as u32, false).rgb[source..source + 3]
            );
            m.score
        }));
    })
    .unwrap();
    assert_eq!(events.len(), 3);
    assert_eq!(events[1], None);
    for m in live.ranked() {
        assert_eq!(events[m.index as usize], Some(m.score));
    }
    assert_eq!(
        serde_json::to_value(live).unwrap(),
        serde_json::to_value(baseline).unwrap()
    );
}

#[cfg(feature = "experimental-local-quality")]
#[test]
fn automatic_experiment_respects_exclusions_and_does_not_promote_global_frames() {
    use hp_planetary::experimental_local_quality::{Settings, run_excluding};
    let mut r = reader((0..20).map(|i| disk(i as f32 * 0.06, 0., 18. + i as f32)).collect());
    let a = analyze(&mut r, false, &Job::new()).unwrap();
    let exclude = [a.ranked()[0].index, a.ranked()[12].index];
    let mut op = options(25);
    op.selection.exclude = exclude.to_vec();
    let original = stack(&mut r, &a, op, &Job::new()).unwrap();
    let settings = Settings {
        percent: 25,
        step: 32,
        radius: 20,
        extra: None,
        automatic: true,
        parity: None,
    };
    let output = run_excluding(&mut r, &a, settings, &exclude, &Job::new()).unwrap();
    assert_eq!(output.report.selected_per_node, 4);
    assert_eq!(output.report.reference, original.reference);
    let mut selected = output.report.global_selected.clone();
    selected.sort_unstable();
    assert_eq!(
        selected,
        original.contributions.iter().map(|c| c.index).collect::<Vec<_>>()
    );
    assert!(output.report.indices.iter().all(|i| !exclude.contains(i)));
    assert!(output.report.reference_indices.iter().all(|i| !exclude.contains(i)));
    assert!(
        output
            .report
            .local_selected
            .iter()
            .all(|v| v.len() == 4 && v.iter().all(|i| !exclude.contains(i)))
    );
    for (x, y) in original.image.data().iter().zip(output.images[0].data()) {
        assert_eq!(x.to_bits(), y.to_bits());
    }
    let job = Job::new();
    job.cancel();
    assert!(matches!(
        run_excluding(&mut r, &a, settings, &exclude, &job),
        Err(Error::Cancelled)
    ));
    for invalid in [vec![exclude[0], exclude[0]], vec![u32::MAX]] {
        assert!(matches!(
            run_excluding(&mut r, &a, settings, &invalid, &Job::new()),
            Err(Error::Selection)
        ));
    }
}
