//! Résumé d'un projet ou d'un bilan récent, pour le reconnaître sans l'ouvrir.
use super::*;
use serde_json::Value;
use std::{collections::HashSet, time::UNIX_EPOCH};

#[derive(Debug, Serialize)]
pub struct Card {
    pub object: String,
    pub filter: String,
    pub poses: usize,
    pub seconds: f64,
    pub nights: usize,
    /// Vrai si au moins une image empilée est disponible.
    pub stacked: bool,
    /// Empreintes des résultats, pour ne pas montrer un projet et son bilan.
    pub results: Vec<String>,
    pub image: String,
    /// Date du fichier, en millisecondes.
    pub modified: u64,
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().into()
}
fn items(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}
/// Poses retenues par un projet jamais empilé. Une cible regroupe les brutes
/// que l'interface identifie par les mêmes caractéristiques.
fn waiting(project: &Value) -> Vec<&Value> {
    let target: Value = project["target"]
        .as_str()
        .and_then(|t| serde_json::from_str(t).ok())
        .unwrap_or_default();
    let excluded: HashSet<_> = items(&project["excluded"]).filter_map(Value::as_str).collect();
    let keys = [
        "object", "filter", "camera", "width", "height", "channels", "bin", "bayer", "bits",
    ];
    items(&project["frames"])
        .filter(|f| f["kind"] == "light" && f["hash"].as_str().is_none_or(|h| !excluded.contains(h)))
        .filter(|f| keys.iter().enumerate().all(|(i, k)| f[k] == target[i]))
        .filter(|f| {
            let choice = &project["filterChoices"][text(&f["hash"])];
            let id = &choice["record"];
            let key = if !id.is_null() {
                serde_json::json!([id["id"], id["revision"]])
            } else if choice["confirmed"] == true {
                serde_json::json!(["manual", choice["name"], choice["kind"]])
            } else {
                Value::Null
            };
            target[9] == key
        })
        .collect()
}
pub fn card(path: &Path) -> Result<Card> {
    let modified = fs::metadata(path)?.modified()?;
    let doc: Value = serde_json::from_slice(&fs::read(path)?)?;
    let project = &doc["project"];
    if !project["frames"].is_array() && !doc["plan"]["groups"].is_array() {
        return Err(
            hp_core::UiMessage::new("error.stack.recent.unknownDocument", "Ni projet ni bilan d’empilement.").into(),
        );
    }
    let reports: Vec<_> = if project.is_object() {
        items(&project["reports"]).collect()
    } else {
        vec![&doc]
    };
    let shown = project["activeReport"]
        .as_u64()
        .and_then(|i| reports.get(i as usize))
        .or(reports.last());
    let lights = match shown {
        Some(r) => items(&r["plan"]["groups"]).flat_map(|g| items(&g["lights"])).collect(),
        None => waiting(project),
    };
    // Un projet sans brute retenue reste valide et doit pouvoir se rouvrir.
    let label = |key| lights.first().map(|f| text(&f[key])).unwrap_or_default();
    Ok(Card {
        object: label("object"),
        filter: label("filter"),
        poses: lights.len(),
        seconds: lights.iter().filter_map(|f| f["exposure"].as_f64()).sum(),
        nights: lights.iter().map(|f| f["night"].as_str()).collect::<HashSet<_>>().len(),
        stacked: shown.is_some(),
        results: reports.iter().map(|r| text(&r["hash"])).collect(),
        image: shown.map(|r| text(&r["comparison"]["after"])).unwrap_or_default(),
        modified: modified.duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64,
    })
}
