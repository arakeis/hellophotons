//! Banc de comparaison des réglages et des sessions avec l'éditeur Python.
//! Requête préparée par `tools/dust-lab/compare_session.py`, réponse en JSON.
use hp_dust_detect::{
    Canvas, Controls, Detector, Engine, Maps, Method, Model, Options, Selection, Session, Source, Zone, sharing, tuning,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::Instant;

fn read<T: for<'a> Deserialize<'a>>(value: &Value) -> T {
    T::deserialize(value).unwrap()
}

/// Un geste du scénario. La réponse vaut `null` si le geste est refusé.
fn play(engine: &Engine, session: &mut Session, step: &Value) -> Value {
    let place = || read::<(f64, f64, f64)>(&step["at"]);
    let id = step["id"].as_u64().map(|v| v as usize);
    match step["do"].as_str().unwrap() {
        "point" => json!(session.point(engine, place().0, place().1).id),
        "measure" => json!(session.measure(engine, place(), step["name"].as_str(), true).ok()),
        "recenter" => {
            let (x, y, _) = place();
            json!(session.recenter(engine, id.unwrap(), (x, y, None)).is_ok())
        }
        "resize" => {
            let (x, y, r) = place();
            json!(session.recenter(engine, id.unwrap(), (x, y, Some(r))).is_ok())
        }
        "tune" => {
            let method: Option<Method> = read(&step["method"]);
            let Ok(found) = session.propose(engine, id, place(), method) else {
                return Value::Null;
            };
            let controls = with(&found.base, &step["controls"]);
            let name = step["name"].as_str();
            json!(session.keep(engine, &found.base, found.method, controls, name).ok())
        }
        "enable" => json!(session.enable(id.unwrap(), step["on"] == true).is_ok()),
        "undo" => json!(session.undo().is_some()),
        other => panic!("{other}"),
    }
}

/// Réglages donnés par rapport à la mesure : `inner` est en part du rayon.
fn with(base: &Zone, change: &Value) -> Controls {
    let start = tuning::settings(base);
    Controls {
        power: change["power"].as_u64().map_or(start.power, |v| v as u32),
        soft: change["soft"].as_u64().map_or(start.soft, |v| v as u32),
        inner: change["inner"].as_f64().map_or(start.inner, |v| v * base.radius),
        sign: Option::deserialize(&change["sign"]).unwrap().unwrap_or(start.sign),
    }
}

fn main() {
    let path = std::env::args().nth(1).unwrap();
    let request: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let bytes = std::fs::read(request["pixels"].as_str().unwrap()).unwrap();
    let words = bytes.as_chunks::<4>().0;
    let data: Vec<f32> = words.iter().map(|b| f32::from_le_bytes(*b)).collect();
    let size = |key: &str| request[key].as_u64().unwrap() as usize;
    let pattern = request["pattern"].as_str().map(|p| p.as_bytes().try_into().unwrap());
    let source = Source::new(&data, size("width"), size("height"), pattern).expect("dimensions");
    let (detector, maps) = (Detector::default(), Maps::new(&source));
    let engine = Engine {
        detector: &detector,
        source,
        maps: &maps,
    };
    let write = |key: &str, i: usize, pixels: &[f32]| {
        let bytes: Vec<u8> = pixels.iter().flat_map(|v| v.to_le_bytes()).collect();
        std::fs::write(format!("{}/{key}-{i}.bin", request["out"].as_str().unwrap()), bytes).unwrap();
    };
    let list = |key: &str| request[key].as_array().cloned().unwrap_or_default();

    let adjusted: Vec<Value> = list("adjust")
        .iter()
        .map(|case| {
            let base: Zone = read(&case["base"]);
            let controls = with(&base, &case["controls"]);
            let zone = tuning::adjust(&base, &controls).ok();
            json!({"zone": zone, "max": tuning::max_power(&base)})
        })
        .collect();
    let manual: Vec<Value> = list("manual")
        .iter()
        .map(|at| json!(tuning::manual(&source, &[], 1, read(at)).ok()))
        .collect();
    let mut played = vec![];
    if let Some(steps) = request["steps"].as_array() {
        // L'éditeur Python de référence suit la V4, sans suggérer de traces.
        let options = Options {
            model: Option::deserialize(&request["model"]).unwrap().unwrap_or(Model::V4),
            companions: false,
            ..Options::default()
        };
        let mut session = Session::new(&engine, options);
        let (mut canvas, mut pixels) = (Canvas::default(), source.data.to_vec());
        for step in steps {
            let answer = play(&engine, &mut session, step);
            canvas.show(&mut pixels, &source, session.active());
            played.push(json!({"answer": answer, "selection": session.selection(&source)}));
        }
        write("steps", 0, &pixels);
    }
    let reopened: Vec<Value> = list("selections")
        .iter()
        .enumerate()
        .map(|(i, saved)| {
            let saved: Selection = read(saved);
            let start = Instant::now();
            let session = match Session::reopen(&engine, &saved) {
                Ok(session) => session,
                Err(reason) => return json!({"refused": reason}),
            };
            let ms = start.elapsed().as_millis() as u64;
            let (mut canvas, mut pixels) = (Canvas::default(), source.data.to_vec());
            canvas.show(&mut pixels, &source, session.active());
            write("reopen", i, &pixels);
            let lots: Vec<Value> = [true, false]
                .iter()
                .map(|&recipe| {
                    let start = Instant::now();
                    let sent = sharing::cutouts(&session, &source)
                        .and_then(|list| sharing::packet(&session, &source, &pixels, &list, recipe));
                    match sent {
                        Ok(sent) => {
                            let name = format!("{}/{i}-{recipe}.lot", request["out"].as_str().unwrap());
                            std::fs::write(&name, &sent.body).unwrap();
                            json!({"file": name, "media": sent.media.name(), "ms": start.elapsed().as_millis() as u64})
                        }
                        Err(why) => json!({"refused": why}),
                    }
                })
                .collect();
            json!({"selection": session.selection(&source), "found": session.zones().len(), "ms": ms, "lots": lots})
        })
        .collect();
    println!(
        "{}",
        json!({"adjust": adjusted, "manual": manual, "steps": played, "reopened": reopened})
    );
}
