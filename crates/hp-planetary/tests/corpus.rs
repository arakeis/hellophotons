//! Les captures des auteurs restent hors Git. Lancer avec --ignored sur le poste du corpus P0.
use hp_planetary::video::{Format, SerReader, TimeTable, VideoReader};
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
        assert_eq!(case["endian_flag"], d.endian_flag);
        assert_eq!(
            case["raw_format"],
            match d.format {
                Format::Mono8 => "gray",
                Format::Mono16 => "gray16le",
                Format::Rggb8 => "bayer_rggb8",
                Format::Rggb16 => "bayer_rggb16le",
                Format::Rgb16 => "rgb48le",
                Format::Bgr16 => "bgr48le",
                Format::Grbg8 => "bayer_grbg8",
                Format::Bgr8 => "bgr24",
            }
        );
        assert_eq!(case["first_utc"].is_null(), d.time_table == TimeTable::Absent);
        let count = d.readable;
        let center = ((d.height / 2) * d.width + d.width / 2) as usize;
        let format = d.format;
        let bounds = d.frame_utc_bounds.clone();
        let mut previous = None;
        let mut hash = Sha256::new();
        for i in 0..count {
            let frame = r.frame(i).unwrap();
            assert_eq!(frame.index, i);
            if let Some(times) = &bounds {
                let stamp = frame.utc_ticks.unwrap();
                assert!(previous.is_none_or(|t| t < stamp));
                previous = Some(stamp);
                if i == 0 || i == count - 1 {
                    assert_eq!(stamp.to_string(), times[usize::from(i != 0)]);
                }
            } else {
                assert_eq!(frame.utc_ticks, None);
            }
            if let Some(k) = [0, count / 2, count - 1].iter().position(|&index| index == i) {
                let sample = match format {
                    Format::Mono16 => serde_json::json!(frame.mono16(false).unwrap().nth(center).unwrap()),
                    Format::Rggb16 | Format::Rgb16 | Format::Bgr16 => {
                        let channels = if format == Format::Rggb16 { 1 } else { 3 };
                        let words = frame.bytes().as_chunks::<2>().0;
                        let start = center * channels;
                        let values: Vec<_> = words[start..start + channels]
                            .iter()
                            .copied()
                            .map(u16::from_le_bytes)
                            .collect();
                        if channels == 1 {
                            serde_json::json!(values[0])
                        } else {
                            serde_json::json!(values)
                        }
                    }
                    Format::Bgr8 => serde_json::json!(&frame.bytes()[3 * center..3 * center + 3]),
                    _ => serde_json::json!(frame.bytes()[center]),
                };
                assert_eq!(case["center_samples"][k], sample, "{name} · {i}");
            }
            hash.update(frame.bytes());
        }
        assert!(r.frame(count).is_err());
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
