//! Banc de parité avec Python : écrit les vues et les cartes du réseau.
//! Requête préparée par `tools/dust-bench/export.py --check`.
use hp_dust_detect::{Source, lost_maps};
use serde_json::{Value, json};
use std::time::Instant;

fn main() {
    let path = std::env::args().nth(1).unwrap();
    let request: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let bytes = std::fs::read(request["pixels"].as_str().unwrap()).unwrap();
    let words = bytes.as_chunks::<4>().0;
    let data: Vec<f32> = words.iter().map(|b| f32::from_le_bytes(*b)).collect();
    let size = |key: &str| request[key].as_u64().unwrap() as usize;
    let source = Source::new(&data, size("width"), size("height"), None).expect("dimensions");
    let start = Instant::now();
    let maps = lost_maps(&source).expect("champ trop petit");
    let ms = start.elapsed().as_millis() as u64;
    let bytes: Vec<u8> = maps.iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
    std::fs::write(format!("{}/maps.bin", request["out"].as_str().unwrap()), bytes).unwrap();
    println!("{}", json!({"ms": ms}));
}
