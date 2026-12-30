//! Une séance complète : cocher, régler, déplacer, annuler, enregistrer et rouvrir.
mod common;

use common::{H, W, classic, scene};
use hp_dust_detect::{
    Canvas, Controls, Detector, Engine, GestureStatus, Maps, Method, Model, Options, Refusal, Selection, Session, Sign,
    Sky, Source, Zone, tuning,
};
use serde_json::{Value, json};

const DARK: (f64, f64, f64, f64) = (260.0, 300.0, 60.0, -0.03);
const BRIGHT: (f64, f64, f64, f64) = (690.0, 520.0, 84.0, 0.028);

fn with_engine(traces: &[(f64, f64, f64, f64)], test: impl FnOnce(&Engine)) {
    let (_, dusty) = scene(traces);
    let source = Source::new(&dusty, W, H, None).unwrap();
    let (detector, maps) = (Detector::default(), Maps::new(&source));
    test(&Engine {
        detector: &detector,
        source,
        maps: &maps,
    });
}

/// Correction calculée d'un trait depuis l'original, sans passer par la toile de la séance.
fn corrected<'a>(source: &Source, zones: impl IntoIterator<Item = &'a Zone>) -> Vec<f32> {
    let mut data = source.data.to_vec();
    for zone in zones {
        assert!(hp_dust::Zone::from(zone).apply_f32(&mut data, W, H));
    }
    data
}

/// La recette telle qu'un projet l'enregistre puis la relit.
fn saved(session: &Session, source: &Source) -> Selection {
    let text = serde_json::to_string(&session.selection(source)).unwrap();
    serde_json::from_str(&text).unwrap()
}

fn id_of(session: &Session, sign: Sign) -> usize {
    session.zones().iter().find(|z| z.sign == sign).unwrap().id
}

#[test]
fn checkboxes_give_back_the_original_pixels() {
    with_engine(&[DARK, BRIGHT], |engine| {
        let source = &engine.source;
        let mut session = Session::new(engine, classic());
        let (mut canvas, mut pixels) = (Canvas::default(), source.data.to_vec());
        for (id, on) in [
            (1, true),
            (1, false),
            (2, false),
            (2, true),
            (1, true),
            (2, false),
            (1, false),
        ] {
            session.enable(id, on).unwrap();
            let changed = canvas.show(&mut pixels, source, session.active());
            assert!(pixels == corrected(source, session.active()));
            assert!(
                changed
                    .iter()
                    .all(|[x0, y0, x1, y1]| x0 < x1 && y0 < y1 && *x1 <= W && *y1 <= H)
            );
        }
        assert!(pixels == source.data);
        assert!(canvas.show(&mut pixels, source, session.active()).is_empty());
        assert!(session.enable(3, true).is_err() && session.enable(0, true).is_err());
    });
}

#[test]
fn settings_never_stack_and_undo_restores_the_measure() {
    with_engine(&[DARK, BRIGHT], |engine| {
        let source = &engine.source;
        let mut session = Session::new(engine, classic());
        let (mut canvas, mut pixels) = (Canvas::default(), source.data.to_vec());
        let start = session.zones().to_vec();
        let id = id_of(&session, Sign::Dark);
        let base = session.zone(id).unwrap().clone();
        let mut controls = tuning::settings(&base);
        // Un aperçu ne garde rien.
        controls.power = 40;
        let item = tuning::adjust(&base, &controls).unwrap();
        canvas.show(&mut pixels, source, session.preview(&item));
        assert!(pixels == corrected(source, session.preview(&item)));
        canvas.show(&mut pixels, source, session.active());
        assert!(pixels == corrected(source, &start));

        for power in [40, 90, 40] {
            controls.power = power;
            session.keep(engine, &base, Method::Current, controls, None).unwrap();
            let zone = session.zone(id).unwrap();
            for (value, start) in zone.log_profile.iter().zip(base.log_profile) {
                assert!((value - start * f64::from(power) / 100.0).abs() < 1e-15);
            }
            assert_eq!(zone.proposal.as_deref(), Some(&base));
        }
        assert!(session.recenter(engine, id, (900.0, 300.0, None)).is_err());
        session.recenter(engine, id, (263.0, 298.0, Some(66.0))).unwrap();
        let moved = session.zone(id).unwrap();
        assert_eq!((moved.x, moved.y, moved.radius), (263.0, 298.0, 66.0));
        assert!(moved.proposal.is_none() && moved.controls.is_none());
        canvas.show(&mut pixels, source, session.active());
        assert!(pixels == corrected(source, session.active()));

        let reopened = Session::reopen(engine, &saved(&session, source)).unwrap();
        assert_eq!(reopened.zones(), session.zones());
        assert_eq!(reopened.gestures(), session.gestures());

        assert_eq!(session.undo().unwrap().status, GestureStatus::Resized);
        for _ in 0..3 {
            assert_eq!(session.undo().unwrap().status, GestureStatus::Tuned);
        }
        assert!(session.undo().is_none());
        assert_eq!(session.zones(), start);
    });
}

#[test]
fn a_point_without_a_measure_gets_a_weak_setting_to_check() {
    with_engine(&[BRIGHT], |engine| {
        let source = &engine.source;
        let mut session = Session::new(engine, classic());
        let place = (250.0, 250.0, 60.0);
        assert_eq!(
            session.measure(engine, place, Some("A"), true),
            Err(Refusal::LowContrast)
        );
        assert!(session.propose(engine, None, place, Some(Method::Measured)).is_err());
        let found = session.propose(engine, None, place, None).unwrap();
        assert_eq!(
            (found.method, found.refusal),
            (Method::Manual, Some(Refusal::LowContrast))
        );
        assert!(found.base.log_profile.iter().all(|v| v.abs() <= 0.0151));
        assert!(session.gestures().is_empty() && session.zones().len() == 1);

        let controls = Controls {
            power: 120,
            soft: 60,
            inner: 20.0,
            sign: Sign::Bright,
        };
        let id = session
            .keep(engine, &found.base, found.method, controls, Some("A"))
            .unwrap();
        assert_eq!(session.zone(id).unwrap().label.as_deref(), Some("A"));
        let near = session.propose(engine, None, (290.0, 250.0, 60.0), None);
        assert_eq!(near.unwrap_err(), Refusal::Overlap { point: "A".into() });
        assert_eq!(
            session.propose(engine, None, (4.0, 4.0, 60.0), None).unwrap_err(),
            Refusal::TwoEdges
        );
        assert_eq!(
            session.propose(engine, None, (500.0, 250.0, 400.0), None).unwrap_err(),
            Refusal::Position
        );
        // Une croix au ras d'un seul bord reste réglable, et le moteur accepte le résultat.
        let edge = session
            .propose(engine, None, (5.0, 600.0, 80.0), Some(Method::Manual))
            .unwrap();
        assert!(edge.base.clipped);
        session
            .keep(engine, &edge.base, edge.method, tuning::settings(&edge.base), Some("B"))
            .unwrap();
        corrected(source, session.active());
        let reopened = Session::reopen(engine, &saved(&session, source)).unwrap();
        assert_eq!(reopened.zones(), session.zones());
        assert_eq!(reopened.gestures().len(), 2);
    });
}

#[test]
fn controls_stay_within_the_engine_limits() {
    with_engine(&[DARK], |engine| {
        let session = Session::new(engine, classic());
        let base = session.zone(1).unwrap();
        assert_eq!(tuning::adjust(base, &tuning::settings(base)).unwrap(), *base);
        let start = tuning::settings(base);
        for (power, soft, inner) in [
            (0, 25, 0.0),
            (151, 25, 0.0),
            (100, 76, 0.0),
            (100, 25, base.radius),
            (100, 25, f64::NAN),
        ] {
            let controls = Controls {
                power,
                soft,
                inner,
                ..start
            };
            assert_eq!(tuning::adjust(base, &controls), Err(Refusal::Controls));
        }
        for sign in [Sign::Dark, Sign::Bright] {
            for soft in [0, 75] {
                for inner in [0.0, 0.5, 0.95] {
                    let inner = inner * base.radius;
                    let power = tuning::max_power(base);
                    let item = tuning::adjust(
                        base,
                        &Controls {
                            power,
                            soft,
                            inner,
                            sign,
                        },
                    )
                    .unwrap();
                    assert!(hp_dust::Zone::from(&item).valid_for(W, H, 2));
                }
            }
        }
        let pair = Zone {
            halo_offset: Some([30.0, 0.0]),
            ..base.clone()
        };
        let soft = Controls { soft: 40, ..start };
        let bright = Controls {
            sign: Sign::Bright,
            ..start
        };
        assert_eq!(tuning::adjust(&pair, &soft), Err(Refusal::PairTogether));
        assert_eq!(tuning::adjust(&pair, &bright), Err(Refusal::PairSign));
        assert!(tuning::adjust(&pair, &Controls { power: 50, ..start }).is_ok());
    });
}

#[test]
fn a_saved_selection_always_wins_over_a_new_search() {
    with_engine(&[DARK, BRIGHT], |engine| {
        let source = &engine.source;
        // Première recette connue : cercles de la grille, sans détecteur, sans note ni gestes.
        let old: Selection = serde_json::from_value(json!({
            "version": 1, "width": W, "height": H, "channels": 3,
            "zones": [{"id": 7, "x": 263.0, "y": 305.0, "radius": 66.0, "sign": "dark", "log_profile": vec![-0.01; 15]}],
        }))
        .unwrap();
        let session = Session::reopen(engine, &old).unwrap();
        let active: Vec<_> = session.active().collect();
        assert_eq!((active.len(), active[0].id, active[0].radius), (1, 1, 66.0));
        assert_eq!(active[0].log_profile, old.zones[0].log_profile);
        // Le halo reste proposé, décoché. L'ancienne ombre a pris la place de la nouvelle.
        assert_eq!(session.zones().len(), 2);
        assert_eq!((session.zones()[1].sign, session.is_enabled(2)), (Sign::Bright, false));
        assert_eq!(session.selection(source).version, 1);

        for change in [json!({"width": W + 1}), json!({"channels": 1}), json!({"version": 4})] {
            let mut wrong = serde_json::to_value(&old).unwrap();
            for (key, value) in change.as_object().unwrap() {
                wrong[key] = value.clone();
            }
            let wrong: Selection = serde_json::from_value(wrong).unwrap();
            assert_eq!(Session::reopen(engine, &wrong).err(), Some(Refusal::Selection));
        }
    });
}

#[test]
fn a_rounded_inner_edge_still_replays_the_measured_profile() {
    with_engine(&[DARK], |engine| {
        let source = &engine.source;
        let mut session = Session::new(engine, classic());
        let zone = session.zone(1).unwrap().clone();
        let found = session
            .propose(engine, Some(1), (zone.x, zone.y, zone.radius), None)
            .unwrap();
        assert!(found.method == Method::Measured && found.base.inner_radius.is_some());
        let controls = Controls {
            power: 70,
            ..tuning::settings(&found.base)
        };
        session.keep(engine, &found.base, found.method, controls, None).unwrap();
        // Un autre moteur donne le même bord à un arrondi près.
        let mut recipe: Value = serde_json::to_value(session.selection(source)).unwrap();
        let inner = recipe["marks"][0]["controls"]["inner"].as_f64().unwrap();
        recipe["marks"][0]["controls"]["inner"] = json!(inner + 1e-4);
        let recipe: Selection = serde_json::from_value(recipe).unwrap();
        let mut replayed = Session::new(engine, classic());
        replayed.replay(engine, &recipe.marks);
        assert_eq!(replayed.zones(), session.zones());
    });
}

#[test]
fn repeated_settings_make_one_gesture_and_keep_the_checkbox() {
    with_engine(&[DARK, BRIGHT], |engine| {
        let source = &engine.source;
        let mut session = Session::new(engine, classic());
        let id = id_of(&session, Sign::Dark);
        let base = session.zone(id).unwrap().clone();
        let start = tuning::settings(&base);
        session.enable(id, false).unwrap();
        for power in [80, 60, 45] {
            session.settle(engine, id, Controls { power, ..start }).unwrap();
        }
        assert!(session.gestures().len() == 1 && !session.is_enabled(id));
        // Un nouveau rayon change la mesure, le dosage suivant s'y rapporte.
        let found = session.propose(engine, Some(id), (base.x, base.y, 64.0), None).unwrap();
        let resized = tuning::settings(&found.base);
        session
            .resettle(engine, found, Controls { power: 45, ..resized })
            .unwrap();
        session.settle(engine, id, Controls { power: 70, ..resized }).unwrap();
        let gesture = &session.gestures()[0];
        assert_eq!((session.gestures().len(), gesture.radius), (1, Some(64.0)));
        assert_eq!(gesture.controls.unwrap().power, 70);
        assert_eq!(gesture.previous.as_deref(), Some(&base));
        // Un réglage refusé ne perd pas le précédent.
        let kept = session.zones().to_vec();
        assert_eq!(
            session.settle(engine, id, Controls { power: 0, ..resized }),
            Err(Refusal::Controls)
        );
        assert!(session.zones() == kept && session.gestures().len() == 1);

        session.enable(id, true).unwrap();
        let mut replayed = Session::new(engine, classic());
        replayed.replay(engine, &saved(&session, source).marks);
        assert_eq!(replayed.zones(), session.zones());
        session.undo();
        assert_eq!(session.zone(id), Some(&base));
    });
}

#[test]
fn an_added_point_can_be_removed_without_disturbing_the_others() {
    with_engine(&[DARK, BRIGHT], |engine| {
        let source = &engine.source;
        let mut session = Session::new(engine, classic());
        for (i, x) in [150.0, 450.0, 820.0].into_iter().enumerate() {
            assert_eq!(session.free_name(), ["A", "B", "C"][i]);
            let found = session
                .propose(engine, None, (x, 780.0, 50.0), Some(Method::Manual))
                .unwrap();
            let (name, controls) = (session.free_name(), tuning::settings(&found.base));
            session
                .keep(engine, &found.base, found.method, controls, Some(&name))
                .unwrap();
        }
        let start = tuning::settings(session.zone(5).unwrap());
        session.settle(engine, 5, Controls { power: 60, ..start }).unwrap();
        session.enable(3, false).unwrap();
        assert!(!session.is_added(2) && !session.remove(2) && !session.remove(6));
        assert!(session.remove(4));
        let names: Vec<_> = session.zones().iter().map(|z| z.label.as_deref()).collect();
        assert_eq!(names, [None, None, Some("A"), Some("C")]);
        assert!(session.zones().iter().enumerate().all(|(i, z)| z.id == i + 1));
        assert!(!session.is_enabled(3) && session.is_enabled(4) && !session.is_enabled(5));
        assert_eq!(session.zone(4).unwrap().controls.unwrap().power, 60);
        assert_eq!(session.free_name(), "B");
        session.enable(3, true).unwrap();
        let reopened = Session::reopen(engine, &saved(&session, source)).unwrap();
        assert_eq!(reopened.zones(), session.zones());
        assert_eq!(session.undo().unwrap().id, 4);
        assert_eq!(session.zones().len(), 3);
    });
}

#[test]
fn a_new_search_keeps_the_work_already_done() {
    with_engine(&[DARK, BRIGHT], |engine| {
        let mut session = Session::new(engine, classic());
        let dark = id_of(&session, Sign::Dark);
        let start = tuning::settings(session.zone(dark).unwrap());
        session.settle(engine, dark, Controls { power: 70, ..start }).unwrap();
        session.enable(id_of(&session, Sign::Bright), false).unwrap();
        let diffuse = Options {
            diffuse: true,
            ..classic()
        };
        let next = session.research(engine, diffuse);
        assert!(next.options().diffuse);
        let kept = next.zone(id_of(&next, Sign::Dark)).unwrap();
        assert_eq!(kept.controls.unwrap().power, 70);
        assert!(!next.is_enabled(id_of(&next, Sign::Bright)));
    });
}

#[test]
fn the_sky_view_shows_rings_and_follows_each_correction() {
    with_engine(&[DARK, BRIGHT], |engine| {
        let source = &engine.source;
        let session = Session::new(engine, classic());
        let (mut canvas, mut pixels) = (Canvas::default(), source.data.to_vec());
        let mut sky = Sky::new(source);
        // Moyenne sur la couronne, moins celle du ciel voisin.
        let depth = |sky: &Sky, after, (x, y, r, _): (f64, f64, f64, f64)| {
            let mean = |d: f64| {
                let tone =
                    |i| f64::from(sky.tone(after, x + d * f64::cos(f64::from(i)), y + d * f64::sin(f64::from(i))));
                (0..60).map(tone).sum::<f64>() / 60.0
            };
            mean(0.7 * r) - mean(1.6 * r)
        };
        assert!(depth(&sky, false, DARK) < -20.0 && depth(&sky, false, BRIGHT) > 20.0);
        let areas = canvas.show(&mut pixels, source, session.active());
        let corrected = Source {
            data: &pixels,
            ..*source
        };
        sky.refresh(&corrected, &areas);
        for ring in [DARK, BRIGHT] {
            assert!(depth(&sky, true, ring).abs() < 0.2 * depth(&sky, false, ring).abs());
        }
        // Une mise à jour locale vaut un nouveau calcul de toute l'image.
        let mut whole = Sky::new(source);
        whole.refresh(&corrected, &[[0, 0, W, H]]);
        for y in (0..H).step_by(3) {
            for x in (0..W).step_by(3) {
                let at = |sky: &Sky| sky.tone(true, x as f64, y as f64);
                assert_eq!(at(&sky), at(&whole), "{x} {y}");
            }
        }
    });
}

/// Un flat décalé : la même poussière laisse une ombre, puis un halo un peu plus loin.
const SHIFT: (f64, f64) = (210.0, 40.0);

fn couple(x: f64, y: f64, radius: f64, dark: f64, bright: f64) -> [(f64, f64, f64, f64); 2] {
    [(x, y, radius, -dark), (x + SHIFT.0, y + SHIFT.1, radius, bright)]
}

#[test]
fn a_faint_halo_is_suggested_from_two_clear_couples() {
    let clear = [
        couple(200.0, 200.0, 60.0, 0.03, 0.03),
        couple(620.0, 250.0, 60.0, 0.03, 0.03),
    ]
    .concat();
    let faint = couple(300.0, 600.0, 60.0, 0.0026, 0.0014);
    with_engine(&[clear.clone(), faint.to_vec()].concat(), |engine| {
        let mut session = Session::new(engine, classic());
        let found: Vec<&Zone> = session.zones().iter().filter(|z| z.is_suggestion()).collect();
        assert_eq!(found.len(), 1);
        let halo = found[0].clone();
        assert_eq!(halo.sign, Sign::Bright);
        assert!((halo.x - faint[1].0).hypot(halo.y - faint[1].1) < 0.35 * halo.radius);
        // Rien ne change dans l'image tant que l'utilisateur n'a pas coché la suggestion.
        assert!(!session.is_enabled(halo.id) && session.active().all(|z| !z.is_suggestion()));
        assert!(!session.is_added(halo.id));
        // Cochée, elle se retrouve à la réouverture avec les mêmes pixels.
        session.enable(halo.id, true).unwrap();
        let again = Session::reopen(engine, &saved(&session, &engine.source)).unwrap();
        assert_eq!(again.zones(), session.zones());
        assert!(corrected(&engine.source, again.active()) == corrected(&engine.source, session.active()));
        // Une sélection plus ancienne se rouvre sans suggestion.
        session.enable(halo.id, false).unwrap();
        let old = Selection {
            companions: None,
            ..saved(&session, &engine.source)
        };
        let again = Session::reopen(engine, &old).unwrap();
        assert!(again.zones().iter().all(|z| !z.is_suggestion()));
        assert!(corrected(&engine.source, again.active()) == corrected(&engine.source, session.active()));
    });
    // Le halo manque vraiment, ou aucun couple ne donne le déplacement : rien à proposer.
    let alone = vec![faint[0]];
    for traces in [[clear, alone.clone()].concat(), [vec![DARK, BRIGHT], alone].concat()] {
        with_engine(&traces, |engine| {
            let session = Session::new(engine, classic());
            assert!(session.zones().iter().all(|z| !z.is_suggestion()));
        });
    }
}

#[test]
fn a_halo_cut_by_the_edge_is_corrected_like_a_shadow() {
    for depth in [-0.11, 0.11] {
        let (clean, dusty) = scene(&[(500.0, 850.0, 120.0, depth)]);
        let source = Source::new(&dusty, W, H, None).unwrap();
        let (detector, maps) = (Detector::default(), Maps::new(&source));
        let engine = Engine {
            detector: &detector,
            source,
            maps: &maps,
        };
        let mut session = Session::new(&engine, classic());
        let id = session.measure(&engine, (500.0, 850.0, 120.0), None, true).unwrap();
        let zone = session.zone(id).unwrap().clone();
        assert!(zone.clipped);
        let fixed = corrected(&engine.source, [&zone]);
        // Écart restant sur la couronne visible, comparé au ciel sans poussière.
        let mut gaps: Vec<f64> = (0..W * H)
            .filter(|i| {
                let d = ((i % W) as f64 - 500.0).hypot((i / W) as f64 - 850.0) / 120.0;
                (0.5..0.85).contains(&d)
            })
            .map(|i| f64::from(fixed[i] / clean[i]).ln())
            .collect();
        gaps.sort_by(f64::total_cmp);
        let left = gaps[gaps.len() / 2];
        // Le gain garde 10 % de marge, dans un sens comme dans l’autre.
        assert!(left.abs() < 0.18 * depth.abs(), "{depth} : {left}");
    }
}

#[test]
fn an_unticked_point_leaves_its_place_free() {
    with_engine(&[DARK, BRIGHT], |engine| {
        let source = &engine.source;
        let mut session = Session::new(engine, classic());
        let id = id_of(&session, Sign::Dark);
        let place = (DARK.0 + 50.0, DARK.1, 80.0);
        let taken = Refusal::Overlap { point: id.to_string() };
        let manual = Some(Method::Manual);
        assert_eq!(session.propose(engine, None, place, manual).unwrap_err(), taken);
        // Une croix sur le même anneau le reconnaît, coché ou non.
        session.enable(id, false).unwrap();
        assert_eq!(session.mark(engine, (DARK.0, DARK.1), Some("A")).id, Some(id));

        let found = session.propose(engine, None, place, manual).unwrap();
        let start = tuning::settings(&found.base);
        let added = session
            .keep(engine, &found.base, found.method, start, Some("A"))
            .unwrap();
        assert_eq!((added, session.zones().len()), (3, 3));
        // Jamais deux corrections sur les mêmes pixels.
        let blocked = Refusal::Overlap { point: "A".into() };
        assert_eq!(session.enable(id, true), Err(blocked.clone()));
        assert_eq!(session.blocker(id).map(|z| z.id), Some(added));
        let dose = tuning::settings(session.zone(id).unwrap());
        assert_eq!(session.settle(engine, id, dose), Err(blocked));
        let (mut canvas, mut pixels) = (Canvas::default(), source.data.to_vec());
        canvas.show(&mut pixels, source, session.active());
        assert!(pixels == corrected(source, session.active()));

        // Réouverture : mêmes points, mêmes cases, et l'ajout reste annulable.
        let reopened = Session::reopen(engine, &saved(&session, source)).unwrap();
        assert_eq!(reopened.zones(), session.zones());
        assert_eq!(reopened.gestures(), session.gestures());
        for zone in session.zones() {
            assert_eq!(reopened.is_enabled(zone.id), session.is_enabled(zone.id));
        }
        // Une nouvelle recherche garde aussi le point ajouté.
        let diffuse = Options {
            diffuse: true,
            ..classic()
        };
        for next in [session.research(engine, diffuse), session.restart(engine)] {
            let a = next.zones().iter().find(|z| z.label.as_deref() == Some("A")).unwrap();
            assert!(next.is_enabled(a.id) && !next.is_enabled(id_of(&next, Sign::Dark)));
            // Le halo est à vérifier depuis la V5, à laquelle revient « Rétablir ».
            let v5 = next.options().model == Model::V5;
            assert_eq!(next.is_enabled(id_of(&next, Sign::Bright)), !v5);
        }
        // Décocher l'ajout rend la place.
        session.enable(added, false).unwrap();
        session.enable(id, true).unwrap();
        assert_eq!(session.blocker(added).map(|z| z.id), Some(id));
    });
}

#[test]
fn a_shadow_from_the_network_can_be_moved_dosed_and_reopened() {
    with_engine(&[DARK, BRIGHT], |engine| {
        let source = &engine.source;
        let mut session = Session::new(engine, Options::default());
        let (id, halo) = (id_of(&session, Sign::Dark), id_of(&session, Sign::Bright));
        assert!(session.is_enabled(id) && !session.is_enabled(halo));
        let start = session.zone(id).unwrap().clone();
        // Un autre rayon relit la carte. Le curseur d'intensité agit aussi sur les harmoniques.
        session
            .recenter(engine, id, (start.x + 4.0, start.y, Some(start.radius + 9.0)))
            .unwrap();
        let moved = session.zone(id).unwrap().clone();
        assert_eq!((moved.x, moved.radius), (start.x + 4.0, start.radius + 9.0));
        let half = Controls {
            power: 50,
            ..tuning::settings(&moved)
        };
        session.settle(engine, id, half).unwrap();
        let dosed = session.zone(id).unwrap();
        let mean = |z: &Zone| z.log_harmonics.unwrap()[0][3];
        assert!((mean(dosed) - 0.5 * mean(&moved)).abs() < 1e-12);
        assert!(session.recenter(engine, id, (start.x + 200.0, start.y, None)).is_err());
        session.enable(halo, true).unwrap();

        let recipe = saved(&session, source);
        assert_eq!(recipe.detector, Some(Model::V5));
        let reopened = Session::reopen(engine, &recipe).unwrap();
        assert_eq!(reopened.zones(), session.zones());
        assert!(corrected(source, reopened.active()) == corrected(source, session.active()));
    });
}

#[test]
fn a_project_older_than_the_network_keeps_its_own_search() {
    with_engine(&[DARK, BRIGHT], |engine| {
        let session = Session::new(engine, classic());
        // Les premières sélections de la V4 ne nommaient pas toutes leur détecteur.
        for detector in [Some(Model::V4), None] {
            let old = Selection {
                detector,
                ..saved(&session, &engine.source)
            };
            let again = Session::reopen(engine, &old).unwrap();
            assert_eq!(again.options().model, Model::V4);
            assert_eq!(again.zones(), session.zones());
            assert!(again.zones().iter().all(|z| again.is_enabled(z.id)));
        }
    });
}
