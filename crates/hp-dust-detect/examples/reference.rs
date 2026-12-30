//! Banc de comparaison avec le moteur Python. Lit des pixels bruts préparés par
//! `tools/dust-lab/compare_rust.py` et écrit les zones trouvées en JSON.
use hp_dust_detect::{Detector, Maps, Mode, Model, Options, Source};
use serde_json::{Value, json};
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let request: Value = serde_json::from_slice(&std::fs::read(&args[1]).unwrap()).unwrap();
    let bytes = std::fs::read(request["pixels"].as_str().unwrap()).unwrap();
    let data: Vec<f32> = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect();
    let size = |key: &str| request[key].as_u64().unwrap() as usize;
    let pattern = request["pattern"].as_str().map(|p| p.as_bytes().try_into().unwrap());
    let source = Source::new(&data, size("width"), size("height"), pattern).expect("dimensions");
    let detector = Detector::default();
    let start = Instant::now();
    let maps = Maps::new(&source);
    let prepared = start.elapsed().as_millis() as u64;
    let mut results = vec![];
    for case in request["cases"].as_array().unwrap() {
        let options = Options {
            model: Model::V4,
            companions: false,
            mode: if case["mode"] == "missing" {
                Mode::Missing
            } else {
                Mode::Auto
            },
            diffuse: case["diffuse"] == true,
            ..Options::default()
        };
        let start = Instant::now();
        let mut zones = detector.detect(&source, &maps, &options);
        let detected = start.elapsed().as_millis() as u64;
        let point = |p: &Value| -> Vec<f64> { p.as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect() };
        let list = |key: &str| case[key].as_array().cloned().unwrap_or_default();
        let marks: Vec<_> = list("points")
            .iter()
            .map(|p| detector.assist(&source, &maps, &mut zones, (point(p)[0], point(p)[1]), &options))
            .collect();
        let markers: Vec<_> = list("markers")
            .iter()
            .map(|p| {
                let p = point(p);
                match detector.measure_marker(&source, &zones, (p[0], p[1], p[2]), true, &options) {
                    Ok(zone) => json!(zone),
                    Err(reason) => json!(reason),
                }
            })
            .collect();
        let refits: Vec<_> = list("refits")
            .iter()
            .map(|p| {
                let p = point(p);
                let current = &zones[p[0] as usize - 1];
                let target = (p[1], p[2], p.get(3).copied());
                match detector.refit(&source, &maps, &zones, current, target, &options) {
                    Ok(zone) => json!(zone),
                    Err(reason) => json!(reason),
                }
            })
            .collect();
        results.push(json!({"zones": zones, "marks": marks, "markers": markers, "refits": refits, "ms": detected}));
    }
    println!("{}", json!({"prepareMs": prepared, "cases": results}));
}
