//! Images de synthèse dont les poussières sont connues. La recette obtenue est relue et
//! appliquée par `hp-dust`, comme dans HelloPhotons.
mod common;

use common::{H, W, classic, scene};
use hp_dust_detect::{Detector, Maps, MarkStatus, Mode, Options, Refusal, Sign, Source, Zone};

fn detect(data: &[f32], options: &Options) -> Vec<Zone> {
    let source = Source::new(data, W, H, None).unwrap();
    Detector::default().detect(&source, &Maps::new(&source), options)
}

fn error(a: &[f32], b: &[f32], zone: &Zone) -> f64 {
    let inside = (0..W * H).filter(|i| ((i % W) as f64 - zone.x).hypot((i / W) as f64 - zone.y) < zone.radius);
    let (sum, n) = inside.fold((0.0, 0), |(s, n), i| (s + f64::from((a[i] / b[i]).ln().abs()), n + 1));
    sum / f64::from(n)
}

#[test]
fn shadows_and_halos_are_found_and_corrected() {
    let traces = [(260.0, 300.0, 60.0, -0.03), (690.0, 520.0, 84.0, 0.028)];
    let (clean, dusty) = scene(&traces);
    let zones = detect(&dusty, &classic());
    assert_eq!(zones.len(), 2);
    let mut corrected = dusty.clone();
    for (x, y, radius, depth) in traces {
        let zone = zones.iter().find(|z| (z.x - x).hypot(z.y - y) < 3.0).expect("zone");
        assert_eq!(zone.sign, if depth < 0.0 { Sign::Dark } else { Sign::Bright });
        assert!((zone.radius / radius - 1.0).abs() < 0.05, "{}", zone.radius);
        let recipe: hp_dust::Zone = serde_json::from_value(serde_json::to_value(zone).unwrap()).unwrap();
        assert!(recipe.valid_for(W, H, 2));
        assert!(recipe.apply_f32(&mut corrected, W, H));
        assert!(error(&corrected, &clean, zone) < 0.35 * error(&dusty, &clean, zone));
    }
    let missing = detect(
        &dusty,
        &Options {
            mode: Mode::Missing,
            ..classic()
        },
    );
    assert!(missing.len() == 1 && missing[0].sign == Sign::Dark);
}

#[test]
fn an_even_sky_has_no_dust() {
    let (clean, _) = scene(&[]);
    assert!(
        detect(
            &clean,
            &Options {
                diffuse: true,
                ..classic()
            }
        )
        .is_empty()
    );
}

#[test]
fn a_marker_is_measured_or_refused_with_a_reason() {
    let (_, dusty) = scene(&[(260.0, 300.0, 60.0, -0.03), (690.0, 520.0, 84.0, 0.028)]);
    let source = Source::new(&dusty, W, H, None).unwrap();
    let detector = Detector::default();
    let options = classic();
    let measured = detector
        .measure_marker(&source, &[], (260.0, 300.0, 60.0), true, &options)
        .unwrap();
    assert!(measured.manual && (measured.x, measured.y, measured.radius) == (260.0, 300.0, 60.0));
    let refuse = |zones: &[Zone], place, options: &Options| {
        detector
            .measure_marker(&source, zones, place, true, options)
            .unwrap_err()
    };
    let known = std::slice::from_ref(&measured);
    assert_eq!(
        refuse(known, (300.0, 300.0, 40.0), &options),
        Refusal::Overlap { point: "1".into() }
    );
    assert_eq!(refuse(known, (690.0, 200.0, 60.0), &options), Refusal::LowContrast);
    assert_eq!(refuse(known, (690.0, 520.0, 400.0), &options), Refusal::Position);
    let shadows = Options {
        mode: Mode::Missing,
        ..options
    };
    assert_eq!(refuse(known, (690.0, 520.0, 84.0), &shadows), Refusal::Bright);
    // La croix propose sa propre mesure, puis reconnaît la zone qu'elle vient d'ajouter.
    let maps = Maps::new(&source);
    let mut zones = vec![];
    for status in [MarkStatus::Added, MarkStatus::Matched] {
        let mark = detector.assist(&source, &maps, &mut zones, (268.0, 294.0), &options);
        assert_eq!((mark.status, mark.id), (status, Some(1)));
    }
    let moved = detector
        .refit(&source, &maps, &zones, &zones[0], (262.0, 301.0, Some(64.0)), &options)
        .unwrap();
    assert_eq!((moved.x, moved.y, moved.radius, moved.id), (262.0, 301.0, 64.0, 1));
    let far = detector.refit(&source, &maps, &zones, &zones[0], (400.0, 301.0, None), &options);
    assert_eq!(far.unwrap_err(), Refusal::Position);
}

#[test]
fn a_shifted_flat_gives_one_paired_correction() {
    // Une même couronne, en creux à sa vraie place et en relief là où le flat l'a vue.
    let (radius, shift) = (170.0, [90.0, -70.0]);
    let (x, y) = (450.0, 480.0);
    let traces = [(x, y, radius, -0.019), (x + shift[0], y + shift[1], radius, 0.019)];
    let (clean, dusty) = scene(&traces);
    let zones = detect(&dusty, &classic());
    assert_eq!(zones.len(), 1);
    let zone = &zones[0];
    let offset = zone.halo_offset.expect("paire");
    assert!((zone.x - x).hypot(zone.y - y) < 6.0 && (zone.radius / radius - 1.0).abs() < 0.06);
    // La paire se mesure sur des blocs de 6 px.
    assert!((offset[0] - shift[0]).hypot(offset[1] - shift[1]) < 9.0);
    let recipe: hp_dust::Zone = serde_json::from_value(serde_json::to_value(zone).unwrap()).unwrap();
    let mut corrected = dusty.clone();
    assert!(recipe.valid_for(W, H, 3) && recipe.apply_f32(&mut corrected, W, H));
    assert!(error(&corrected, &clean, zone) < 0.4 * error(&dusty, &clean, zone));
}

#[test]
fn a_ring_between_the_two_largest_sizes_is_found() {
    let (x, y, radius) = (470.0, 450.0, 204.0);
    let (clean, dusty) = scene(&[(x, y, radius, -0.04)]);
    let zones = detect(&dusty, &classic());
    assert_eq!(zones.len(), 1);
    assert!((zones[0].x - x).hypot(zones[0].y - y) < 6.0 && (zones[0].radius / radius - 1.0).abs() < 0.06);
    let recipe: hp_dust::Zone = serde_json::from_value(serde_json::to_value(&zones[0]).unwrap()).unwrap();
    let mut corrected = dusty.clone();
    assert!(recipe.apply_f32(&mut corrected, W, H));
    assert!(error(&corrected, &clean, &zones[0]) < 0.35 * error(&dusty, &clean, &zones[0]));
}

/// Écart restant dans une zone une fois sa correction rejouée, 1 si rien n'a changé.
fn left(dusty: &[f32], clean: &[f32], zone: &Zone) -> f64 {
    let recipe: hp_dust::Zone = serde_json::from_value(serde_json::to_value(zone).unwrap()).unwrap();
    let mut corrected = dusty.to_vec();
    assert!(recipe.valid_for(W, H, 2) && recipe.apply_f32(&mut corrected, W, H));
    error(&corrected, clean, zone) / error(dusty, clean, zone)
}

#[test]
fn the_network_finds_shadows_and_leaves_halos_to_be_checked() {
    let traces = [(260.0, 300.0, 60.0, -0.03), (690.0, 520.0, 84.0, 0.028)];
    let (clean, dusty) = scene(&traces);
    let zones = detect(&dusty, &Options::default());
    let [shadow, halo] = &zones[..] else {
        panic!("{} zones", zones.len())
    };
    assert_eq!((shadow.id, shadow.sign, shadow.is_suggestion()), (1, Sign::Dark, false));
    assert!((shadow.x - 260.0).hypot(shadow.y - 300.0) < 10.0 && (shadow.radius / 60.0 - 1.0).abs() < 0.15);
    assert!(left(&dusty, &clean, shadow) < 0.3);
    assert_eq!((halo.id, halo.sign, halo.is_suggestion()), (2, Sign::Bright, true));
}

#[test]
fn a_shadow_cut_by_the_edge_is_found() {
    for depth in [-0.03, -0.11] {
        let (clean, dusty) = scene(&[(500.0, 850.0, 120.0, depth)]);
        let zones = detect(&dusty, &Options::default());
        assert!(zones.len() == 1 && zones[0].clipped, "{depth}");
        assert!(left(&dusty, &clean, &zones[0]) < 0.4, "{depth}");
    }
}

#[test]
fn a_couple_wins_over_the_shadow_alone() {
    let (_, dusty) = scene(&[(450.0, 480.0, 170.0, -0.019), (540.0, 410.0, 170.0, 0.019)]);
    let zones = detect(&dusty, &Options::default());
    assert!(zones.len() == 1 && zones[0].halo_offset.is_some());
}

#[test]
fn a_hole_or_a_tiny_field_never_becomes_dust() {
    // Un carré sans mesure, comme un bord d'empilement oublié.
    let (mut clean, _) = scene(&[]);
    for plane in clean.as_chunks_mut::<{ W * H }>().0 {
        for y in 400..520 {
            plane[y * W + 300..y * W + 420].fill(0.0);
        }
    }
    assert!(detect(&clean, &Options::default()).is_empty());
    let tiny = vec![0.1; 180 * 180];
    let source = Source::new(&tiny, 180, 180, None).unwrap();
    let options = Options::default();
    assert!(
        Detector::default()
            .detect(&source, &Maps::new(&source), &options)
            .is_empty()
    );
}
