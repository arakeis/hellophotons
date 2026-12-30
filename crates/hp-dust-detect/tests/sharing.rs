//! Le lot de partage : ce qui part, sous quelle forme, et ce qui reste sur l'ordinateur.
mod common;

use common::{H, W, classic, scene};
use flate2::read::ZlibDecoder;
use hp_dust_detect::sharing::{Cutout, Decision, Media, Packet, Unshareable, cutouts, packet};
use hp_dust_detect::{Canvas, Detector, Engine, Maps, Options, Session, Sign, Source, tuning};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::io::Read;

const DARK: (f64, f64, f64, f64) = (260.0, 300.0, 60.0, -0.03);
const BRIGHT: (f64, f64, f64, f64) = (690.0, 520.0, 84.0, 0.028);

fn with_session(test: impl FnOnce(&Engine, Session)) {
    let (_, dusty) = scene(&[DARK, BRIGHT]);
    let source = Source::new(&dusty, W, H, None).unwrap();
    let (detector, maps) = (Detector::default(), Maps::new(&source));
    let engine = Engine {
        detector: &detector,
        source,
        maps: &maps,
    };
    let session = Session::new(&engine, classic());
    assert_eq!(session.zones().len(), 2);
    test(&engine, session);
}

fn corrected(session: &Session, source: &Source) -> Vec<f32> {
    let mut pixels = source.data.to_vec();
    Canvas::default().show(&mut pixels, source, session.active());
    pixels
}

/// Extrait attendu, lu directement dans l'image.
fn crop(data: &[f32], c: &Cutout) -> Vec<u8> {
    let mut out = vec![];
    for plane in data.as_chunks::<{ W * H }>().0 {
        for y in c.top..c.top + c.height() {
            for x in c.left..c.left + c.width() {
                out.extend(plane[y * W + x].to_le_bytes());
            }
        }
    }
    out
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> &'a [u8] {
        let (head, rest) = self.0.split_at(n);
        self.0 = rest;
        head
    }

    fn size(&mut self) -> usize {
        u32::from_be_bytes(self.take(4).try_into().unwrap()) as usize
    }
}

fn header(packet: &Packet) -> (Value, Reader<'_>) {
    let mut reader = Reader(&packet.body);
    let size = reader.size();
    (serde_json::from_slice(reader.take(size)).unwrap(), reader)
}

/// Relire un lot compressé : avant, puis après ou son empreinte.
fn unpack(packet: &Packet, cutouts: &[Cutout]) -> Vec<(Vec<u8>, Vec<u8>, bool)> {
    let (_, mut reader) = header(packet);
    let raw = reader.size();
    assert_eq!(raw, cutouts.iter().map(|c| 24 * c.width() * c.height()).sum::<usize>());
    let read = |c: &Cutout| {
        let plane = 12 * c.width() * c.height();
        let single = packet.media == Media::Recipe && reader.take(1) == [1];
        let digest = if single { reader.take(32).to_vec() } else { vec![] };
        let (mut before, mut after) = (vec![], vec![]);
        while before.len() < plane {
            let size = (128 << 10).min(plane - before.len());
            let count = reader.size();
            let mut block = vec![];
            ZlibDecoder::new(reader.take(count)).read_to_end(&mut block).unwrap();
            assert_eq!(block.len(), if single { size } else { 2 * size });
            let byte = |part: usize, i: usize| block[part * size + i % 4 * (size / 4) + i / 4];
            before.extend((0..size).map(|i| byte(0, i)));
            if !single {
                after.extend((0..size).map(|i| byte(0, i) ^ byte(1, i)));
            }
        }
        (before, if single { digest } else { after }, single)
    };
    let found = cutouts.iter().map(read).collect();
    assert!(reader.0.is_empty());
    found
}

#[test]
fn every_point_leaves_with_its_status_and_exact_pixels() {
    with_session(|engine, mut session| {
        let source = &engine.source;
        session.enable(1, false).unwrap();
        let start = tuning::settings(&session.zones()[0]);
        let place = (500.0, 800.0, 50.0);
        let base = session
            .propose(engine, None, place, Some(hp_dust_detect::Method::Manual))
            .unwrap();
        session.keep(engine, &base.base, base.method, start, Some("A")).unwrap();
        let result = corrected(&session, source);
        let list = cutouts(&session, source).unwrap();
        let decisions: Vec<_> = list.iter().map(Cutout::decision).collect();
        assert_eq!(
            decisions,
            [Decision::Invalidated, Decision::Validated, Decision::Created]
        );

        let light = packet(&session, source, &result, &list, true).unwrap();
        let full = packet(&session, source, &result, &list, false).unwrap();
        assert_eq!((light.media, full.media), (Media::Recipe, Media::Pairs));
        assert!(light.body.len() < full.body.len());
        assert_eq!(header(&light).0, header(&full).0);
        for (c, (before, after, single)) in list.iter().zip(unpack(&light, &list)) {
            assert!(single && before == crop(source.data, c));
            assert_eq!(after, Sha256::digest(crop(&result, c)).to_vec());
        }
        for (c, (before, after, _)) in list.iter().zip(unpack(&full, &list)) {
            assert!(before == crop(source.data, c) && after == crop(&result, c));
        }
    });
}

#[test]
fn only_the_listed_fields_leave_the_computer() {
    with_session(|engine, mut session| {
        let id = session.zones().iter().find(|z| z.sign == Sign::Dark).unwrap().id;
        let controls = tuning::settings(&session.zones()[id - 1]);
        session
            .settle(engine, id, hp_dust_detect::Controls { power: 60, ..controls })
            .unwrap();
        let source = &engine.source;
        let list = cutouts(&session, source).unwrap();
        let sent = packet(&session, source, &corrected(&session, source), &list, true).unwrap();
        let (meta, _) = header(&sent);
        let keys = |v: &Value| v.as_object().unwrap().keys().cloned().collect::<BTreeSet<_>>();
        let set = |names: &str| names.split(' ').map(String::from).collect::<BTreeSet<_>>();
        assert_eq!(
            keys(&meta),
            set("schema consent client version detector weights mode diffuse paired channels bayer items")
        );
        for (item, c) in meta["items"].as_array().unwrap().iter().zip(&list) {
            assert_eq!(
                keys(item),
                set("width height origin point selected decision zone initial")
            );
            let zone = keys(&item["zone"]);
            assert!(zone.is_subset(&set(
                "x y radius sign score log_profile axis_ratio angle inner_radius log_harmonics halo_offset"
            )));
            // Les coordonnées sont celles de l'extrait.
            let x = item["zone"]["x"].as_f64().unwrap();
            assert_eq!(x, session.zone(c.id).unwrap().x - c.left as f64);
            assert_eq!(item["initial"].is_null(), c.id != id);
        }
    });
}

#[test]
fn a_neighbour_in_the_cutout_sends_both_images() {
    with_session(|engine, session| {
        let source = &engine.source;
        let list = cutouts(&session, source).unwrap();
        let mut result = corrected(&session, source);
        // Un seul bit d'écart suffit.
        let corner = list[0].top * W + list[0].left;
        result[corner] = f32::from_bits(result[corner].to_bits() + 1);
        let sent = packet(&session, source, &result, &list, true).unwrap();
        let singles: Vec<_> = unpack(&sent, &list).iter().map(|p| p.2).collect();
        assert_eq!(singles, [false, true]);
    });
}

#[test]
fn incompressible_pixels_leave_as_they_are() {
    with_session(|engine, session| {
        let source = &engine.source;
        let mut seed = 7u64;
        let mut noise = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            f32::from_bits((seed >> 16) as u32)
        };
        let before: Vec<f32> = source.data.iter().map(|_| noise()).collect();
        let after: Vec<f32> = source.data.iter().map(|_| noise()).collect();
        let list = cutouts(&session, source).unwrap();
        let source = Source::new(&before, W, H, None).unwrap();
        let sent = packet(&session, &source, &after, &list, true).unwrap();
        assert_eq!(sent.media, Media::Raw);
        let (_, reader) = header(&sent);
        let expected: Vec<u8> = list
            .iter()
            .flat_map(|c| [crop(&before, c), crop(&after, c)].concat())
            .collect();
        assert!(reader.0 == expected);
    });
}

#[test]
fn a_selection_covering_the_image_stays_here() {
    with_session(|engine, session| {
        let small = Source::new(&engine.source.data[..3 * 400 * 400], 400, 400, None).unwrap();
        assert_eq!(cutouts(&session, &small).err(), Some(Unshareable::Area));
    });
}

#[test]
fn the_weights_are_those_of_the_training_files() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools/dust-lab/");
    let network = concat!(env!("CARGO_MANIFEST_DIR"), "/data/lost-v5.bin");
    let mut digest = Sha256::new();
    for name in ["dust-v0.npz", "context-v2.npz"] {
        digest.update(std::fs::read(format!("{folder}{name}")).unwrap());
    }
    let v4 = format!("{:x}", digest.clone().finalize());
    digest.update(std::fs::read(network).unwrap());
    let v5 = format!("{:x}", digest.finalize());
    with_session(|engine, session| {
        let newer = Session::new(engine, Options::default());
        for (session, expected) in [(session, v4), (newer, v5)] {
            let list = cutouts(&session, &engine.source).unwrap();
            let sent = packet(&session, &engine.source, engine.source.data, &list, true).unwrap();
            assert_eq!(header(&sent).0["weights"], expected);
        }
    });
}

#[test]
fn a_suggestion_never_ticked_stays_here() {
    let couple = |x: f64, y: f64, dark: f64, bright: f64| [(x, y, 60.0, -dark), (x + 210.0, y + 40.0, 60.0, bright)];
    let traces = [
        couple(200.0, 200.0, 0.03, 0.03),
        couple(620.0, 250.0, 0.03, 0.03),
        couple(300.0, 600.0, 0.0026, 0.0014),
    ]
    .concat();
    let (_, dusty) = scene(&traces);
    let source = Source::new(&dusty, W, H, None).unwrap();
    let (detector, maps) = (Detector::default(), Maps::new(&source));
    let engine = Engine {
        detector: &detector,
        source,
        maps: &maps,
    };
    let mut session = Session::new(&engine, classic());
    let count = session.zones().len();
    let id = session.zones().iter().find(|z| z.is_suggestion()).unwrap().id;
    let sent =
        |session: &Session| -> Vec<usize> { cutouts(session, &engine.source).unwrap().iter().map(|c| c.id).collect() };
    assert!(sent(&session).len() == count - 1 && !sent(&session).contains(&id));
    session.enable(id, true).unwrap();
    assert_eq!(sent(&session).len(), count);
}
