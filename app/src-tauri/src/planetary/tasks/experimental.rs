//! Explicit experimental comparison only. See tools/planetary-local-quality/ACTIVATION.md.
//! A local-selection result has different contributors at each pixel. Do not
//! disguise it as a native global Stack or save misleading v1 session evidence.
use super::{Engine, STANDARD, preview};
use hp_core::Job;
use hp_planetary::{
    experimental_local_quality::{Settings, run_excluding},
    quality::Analysis,
    video::VideoReader,
};
use serde_json::{Value, json};

pub(super) fn compare(
    reader: &mut impl VideoReader,
    analysis: &Analysis,
    percent: u8,
    exclude: &[u32],
    job: &Job,
) -> Result<Value, String> {
    let result = run_excluding(
        reader,
        analysis,
        Settings {
            percent: percent as usize,
            step: 32,
            radius: 20,
            extra: None,
            automatic: true,
            parity: None,
        },
        exclude,
        job,
    )
    .map_err(|e| e.to_string())?;
    if job.is_cancelled() {
        return Err("cancelled".into());
    }
    // Same linear display mapping for both. No sharpening or per-image exposure.
    let images = [0, 3]
        .into_iter()
        .map(|i| preview(&result.images[i]).map(|png| STANDARD.encode(png)))
        .collect::<Result<Vec<_>, _>>()?;
    let r = result.report;
    Ok(json!({"images": images, "width": result.images[0].width(),
        "height": result.images[0].height(), "zones": r.zones,
        "frames": r.selected_per_node, "candidates": r.candidates,
        "placement": r.automatic, "referenceMs": r.reference_ms}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use hp_planetary::{quality::analyze, video::SerReader};
    use std::io::Cursor;

    #[test]
    fn comparison_computes_real_pngs_and_keeps_excluded_sources_out() {
        let mut bytes = b"LUCAM-RECORDER".to_vec();
        for n in [0u32, 0, 0, 96, 96, 8, 20] {
            bytes.extend(n.to_le_bytes());
        }
        bytes.resize(178, 0);
        for k in 0..20 {
            for i in 0..96 * 96 {
                let (x, y) = ((i % 96) as f32 - 48., (i / 96) as f32 - 48.);
                let value = if x.hypot(y) < 22. {
                    130. + (18. + k as f32) * ((x * 0.49).sin() + (y * 0.69).cos())
                } else {
                    4.
                };
                bytes.push(value as u8);
            }
        }
        let mut reader = SerReader::open(Cursor::new(bytes)).unwrap();
        let a = analyze(&mut reader, false, &Job::new()).unwrap();
        let excluded = a.ranked()[0].index;
        let out = compare(&mut reader, &a, 25, &[excluded], &Job::new()).unwrap();
        assert_eq!(out["frames"], 4);
        assert_eq!(out["candidates"], 19);
        assert!(!out["zones"].as_array().unwrap().is_empty());
        for image in out["images"].as_array().unwrap() {
            let png = STANDARD.decode(image.as_str().unwrap()).unwrap();
            assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
            assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), 96);
            assert_eq!(u32::from_be_bytes(png[20..24].try_into().unwrap()), 96);
        }
        let job = Job::new();
        job.cancel();
        assert_eq!(compare(&mut reader, &a, 25, &[], &job).unwrap_err(), "cancelled");
    }
}
