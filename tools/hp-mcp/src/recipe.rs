//! Lecture du manifeste seul. Aucun instantané, aperçu, chemin source ou chemin d'export n'est ouvert.
use crate::{
    ReadResult,
    library::{Kind, Library},
};
use hp_core::Recipe;
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::Read;

const MAX_MANIFEST: u64 = 16 * 1024 * 1024;
const INVALID: &str = "Recette ou manifeste HelloPhotons invalide ou incompatible.";

#[derive(Deserialize)]
struct Manifest {
    states: Vec<State>,
    cursor: usize,
    step: u8,
}

#[derive(Deserialize)]
struct State {
    recipe: Recipe,
    stretched: bool,
}

fn project(mut reader: impl Read) -> ReadResult<(Recipe, Value)> {
    let mut header = [0; 16];
    reader.read_exact(&mut header).map_err(|_| INVALID)?;
    if &header[..8] != b"HPROJ\x01\0\0" {
        return Err(INVALID);
    }
    let size = u64::from_le_bytes(header[8..].try_into().unwrap());
    if !(1..=MAX_MANIFEST).contains(&size) {
        return Err(INVALID);
    }
    let mut bytes = vec![0; size as usize];
    reader.read_exact(&mut bytes).map_err(|_| INVALID)?;
    let mut manifest: Manifest = serde_json::from_slice(&bytes).map_err(|_| INVALID)?;
    let count = manifest.states.len();
    if !(1..=count).contains(&manifest.cursor) || count > 14 {
        return Err(INVALID);
    }
    let active = manifest.states.swap_remove(manifest.cursor - 1);
    Ok((
        active.recipe,
        json!({"step":manifest.step,"stretched":active.stretched,"cursor":manifest.cursor,"states":count}),
    ))
}

// Ne transmettre que des réglages simples. En particulier, les profils de gain,
// les chemins locaux, les aperçus et les paramètres internes restent dans le fichier.
fn settings(params: &Value) -> Value {
    let mut fields = serde_json::Map::new();
    for key in [
        "strength",
        "intensity",
        "saturation",
        "contrast",
        "sharpness",
        "protectStars",
        "smoothing",
        "diffuse",
        "x",
        "y",
        "width",
        "height",
        "degree",
        "imageType",
        "objectKind",
        "mode",
        "engine",
        "correction",
        "detector",
        "version",
    ] {
        if let Some(value) = params.get(key)
            && (value.is_number()
                || value.is_boolean()
                || value
                    .as_str()
                    .is_some_and(|s| s.len() <= 64 && !s.contains(['/', '\\', ':'])))
        {
            fields.insert(key.into(), value.clone());
        }
    }
    if let Some(zones) = params.get("zones").and_then(Value::as_array) {
        fields.insert("zoneCount".into(), json!(zones.len()));
        let details: Vec<_> = zones
            .iter()
            .take(50)
            .map(|z| {
                json!({
                    "x":z["x"].as_f64(),"y":z["y"].as_f64(),"outerRadiusPx":z["radius"].as_f64(),
                    "innerRadiusPx":z["inner_radius"].as_f64(),"axisRatio":z["axis_ratio"].as_f64(),
                    "sign":z["sign"].as_str().filter(|s|matches!(*s,"dark"|"bright"))
                })
            })
            .collect();
        fields.insert("zones".into(), Value::Array(details));
    }
    Value::Object(fields)
}

pub fn read(library: &Library, path: &str) -> ReadResult<Value> {
    let (kind, file) = library.open(path)?;
    let (recipe, project) = match kind {
        Kind::Project => project(file)?,
        Kind::Recipe => {
            let mut data = vec![];
            file.take(MAX_MANIFEST + 1)
                .read_to_end(&mut data)
                .map_err(|_| INVALID)?;
            if data.len() as u64 > MAX_MANIFEST {
                return Err(INVALID);
            }
            (serde_json::from_slice(&data).map_err(|_| INVALID)?, Value::Null)
        }
        _ => return Err("Choisis un fichier .hellophotons ou .recette.json."),
    };
    let entries: Vec<_> = recipe
        .entries()
        .iter()
        .map(|e| {
            let quality = e.quality.as_ref().map(|q| {
                json!({"before":q.before.as_ref().map(|v|&v.values),
            "after":q.after.values,"effects":q.effects})
            });
            let step_name = hp_process::steps::by_number(e.step).map(|s| s.name);
            json!({"step":e.step,"stepName":step_name,"action":e.action,"process":e.process,"at":e.at,
            "durationMs":e.duration_ms,"settings":settings(&e.params),"quality":quality})
        })
        .collect();
    Ok(json!({"path":path,"project":project,"schemaVersion":recipe.schema_version,"entries":entries}))
}
