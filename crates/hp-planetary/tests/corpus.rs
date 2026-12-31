//! Les captures des auteurs restent hors Git. Lancer avec --ignored sur le poste du corpus P0.
use hp_planetary::video::{SerReader, TimeTable, VideoReader};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    path::{Path, PathBuf},
};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/diagnostics/planetary-p0")
}

#[test]
#[ignore = "corpus P0"]
fn short_files_and_ramps() {
    let manifest: serde_json::Value =
        serde_json::from_str(include_str!("../../../docs/PLAN-PLANETAIRE-V2-SER.json")).unwrap();
    for case in manifest.as_array().unwrap() {
        let name = case["source"].as_str().unwrap().rsplit('/').next().unwrap();
        let mut r = SerReader::open(File::open(root().join("corpus/ser-tests").join(name)).unwrap()).unwrap();
        let d = r.description();
        assert_eq!(case["frames"], d.readable);
        assert_eq!(case["width"], d.width);
        assert_eq!(case["height"], d.height);
        assert_eq!(case["first_utc"].is_null(), d.time_table == TimeTable::Absent);
        let mut hash = Sha256::new();
        for i in 0..d.readable {
            let frame = r.frame(i).unwrap();
            hash.update(frame.bytes());
        }
        assert_eq!(case["raw_sha256"], format!("{:x}", hash.finalize()), "{name}");
    }
    for endian in ["le", "be"] {
        let file = File::open(root().join(format!("corpus/EDGE-16/ramp-16-{endian}.ser"))).unwrap();
        let frame = SerReader::open(file).unwrap().frame(0).unwrap();
        assert!(frame.mono16(false).unwrap().eq(0..=u16::MAX));
    }
}

#[test]
#[ignore = "corpus P0"]
fn planets_and_truncations() {
    for name in [
        "jupiter-robin-1200.ser",
        "corpus/saturn-borodog-1200.ser",
        "corpus/mars-borodog-1200.ser",
    ] {
        let mut r = SerReader::open(File::open(root().join(name)).unwrap()).unwrap();
        assert_eq!(r.description().time_table, TimeTable::Ordered);
        assert_eq!(r.description().readable, 1200);
        let mut prev = 0;
        for i in [0, 600, 1199] {
            let frame = r.frame(i).unwrap();
            assert!(frame.utc_ticks.unwrap() > prev);
            prev = frame.utc_ticks.unwrap();
            if i == 0 && name.starts_with("jupiter") {
                assert_eq!(prev, 638713702242561773);
            }
            let preview = frame.preview(1200, false);
            assert_eq!(preview.rgb.len(), 3 * frame.bytes().len());
        }
        assert!(r.frame(1200).is_err());
    }
    let dir = root().join("corpus/EDGE-01");
    let cases: serde_json::Value = serde_json::from_reader(File::open(dir.join("expected.json")).unwrap()).unwrap();
    for (name, expected) in cases.as_object().unwrap() {
        let reader = SerReader::open(File::open(dir.join(name)).unwrap());
        if expected["whole_frames"].is_null() {
            assert!(reader.is_err());
            continue;
        }
        let mut r = reader.unwrap();
        let d = r.description();
        assert_eq!(expected["whole_frames"], d.readable);
        assert_eq!(
            d.time_table == TimeTable::Ordered,
            expected["whole_timestamp_values"] == 8
        );
        let n = d.readable;
        assert!(r.frame(n - 1).is_ok() && r.frame(n).is_err());
    }
}
