//! Types de lecture du projet d'empilement. On valide une copie et conserve le
//! document d'origine, notamment ses fiches spectrales et ses anciens réglages.
use hp_core::UiMessage;
use hp_stack::{Frame, Kind, Report, Settings};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)] // Champs contrôlés par leur désérialisation, sans réécriture.
struct Archive {
    paths: Vec<String>,
    folder: String,
    frames: Vec<Frame>,
    issues: Vec<hp_stack::Problem>,
    originals: BTreeMap<String, Labels>,
    excluded: Vec<String>,
    choices: BTreeMap<String, Choice>,
    recipes: BTreeMap<String, Recipe>,
    target: String,
    reports: Vec<Report>,
    active_report: Option<usize>,
    scope: Option<Scope>,
    #[serde(default)]
    inferred_darks: Vec<String>,
    triage: Option<BTreeMap<String, Triage>>,
}

#[derive(Deserialize)]
#[allow(dead_code)]
struct Labels {
    kind: Kind,
    object: String,
    filter: String,
    creator: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
struct Choice {
    links: BTreeMap<String, Vec<String>>,
    confirmed: bool,
    auto: Option<bool>,
    dark_gain_override: Option<hp_stack::DarkGainOverride>,
}

#[derive(Deserialize)]
#[allow(dead_code)]
struct Recipe {
    nights: String,
    settings: Settings,
    references: BTreeMap<String, String>,
    flats: Option<String>,
}

#[derive(Deserialize)]
struct Scope {
    hashes: Vec<String>,
    mode: String,
}

#[derive(Deserialize)]
#[allow(dead_code)]
struct Triage {
    auto: bool,
    hashes: Vec<String>,
    soft: Option<Vec<String>>,
}

fn invalid() -> UiMessage {
    UiMessage::new(
        "error.stack.project.incompatible",
        "Projet d’empilement inconnu ou incompatible.",
    )
}

pub(super) fn validate(value: &serde_json::Value) -> hp_stack::Result<()> {
    let p: Archive = serde_json::from_value(value.clone()).map_err(|_| invalid())?;
    let hashes = |items: &[String]| items.iter().all(|h| hp_stack::valid_hash(h));
    if p.frames.iter().any(|f| !f.valid_archive())
        || !hashes(&p.excluded)
        || !hashes(&p.inferred_darks)
        || p.scope
            .as_ref()
            .is_some_and(|s| !hashes(&s.hashes) || !matches!(s.mode.as_str(), "together" | "one" | "separate"))
        || p.choices.values().any(|c| c.links.values().any(|hs| !hashes(hs)))
        || p.recipes.values().any(|r| {
            !matches!(r.nights.as_str(), "" | "together" | "separate")
                || r.flats.as_ref().is_some_and(|s| !matches!(s.as_str(), "yes" | "no"))
                || r.references.values().any(|h| !hp_stack::valid_hash(h))
                || !r.settings.low.is_finite()
                || !r.settings.high.is_finite()
        })
        || p.triage.as_ref().is_some_and(|t| {
            t.values()
                .any(|v| !hashes(&v.hashes) || v.soft.as_ref().is_some_and(|h| !hashes(h)))
        })
    {
        return Err(invalid().into());
    }
    for report in &p.reports {
        report.validate_archive()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn archive() -> serde_json::Value {
        json!({"paths":[],"folder":"/offline","frames":[{
            "path":"/offline/light.fits","hash":"a".repeat(64),"bytes":1,"kind":"light","master":false,
            "object":"NGC 7000","filter":"L","camera":"cam","date":"2026-12-18T21:00:00",
            "night":"2026-12-18","exposure":120.,"temp":null,"gain":121.,"offset":30.,"focal":null,
            "bin":[1,1],"width":90,"height":60,"channels":3,"bayer":"","bits":16,"creator":"","library":false,"metrics":null
        }],"issues":[],"originals":{},"excluded":[],"choices":{},"recipes":{},"target":"","reports":[]})
    }

    #[test]
    fn offline_archive_without_new_optional_fields_is_preserved() {
        let p = archive();
        let before = p.clone();
        validate(&p).unwrap();
        assert_eq!(p, before);
    }

    #[test]
    fn hostile_hash_gain_offset_and_numeric_metadata_are_rejected() {
        for field in ["hash", "gain", "offset", "exposure", "width", "channels", "master"] {
            let mut p = archive();
            p["frames"][0][field] = json!("\"><img src=x onerror=window.__hpSecurityInjection=1>");
            assert!(validate(&p).is_err(), "{field}");
        }
    }

    #[test]
    #[ignore = "corpus .hpstack local fourni dans HP_SECURITY_STACK_CORPUS (liste JSON)"]
    fn legacy_stack_corpus_reopens_offline_without_rewriting() {
        let paths: Vec<std::path::PathBuf> =
            serde_json::from_str(&std::env::var("HP_SECURITY_STACK_CORPUS").unwrap()).unwrap();
        assert!(!paths.is_empty());
        for path in paths {
            let before = std::fs::read(&path).unwrap();
            if path.extension().is_some_and(|s| s == "hpstack") {
                super::super::load(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            } else {
                hp_stack::load_report(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            }
            assert_eq!(std::fs::read(&path).unwrap(), before);
            eprintln!("COMPATIBLE {} · lecture seule", path.display());
        }
    }
}
