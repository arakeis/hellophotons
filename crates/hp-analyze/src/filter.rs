//! Le nom acquis et son interprétation restent deux données distinctes.
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::LazyLock};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FilterKind {
    #[default]
    Unknown,
    Broadband,
    UvIr,
    LightPollution,
    DualBand,
    Multiband,
    None,
}

/// Choix local au projet, sans apprendre d'alias ni réécrire l'acquisition.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FilterChoice {
    pub raw: String,
    pub name: String,
    pub kind: FilterKind,
    #[serde(default)]
    pub confirmed: bool,
}

pub fn normalize(name: &str) -> String {
    name.to_lowercase()
        .replace('α', "a")
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// Règles partagées avec le formulaire. Ce n'est pas un catalogue spectral.
pub fn classify(name: Option<&str>) -> FilterKind {
    static RULES: LazyLock<BTreeMap<String, Vec<String>>> =
        LazyLock::new(|| serde_json::from_str(include_str!("filter-rules.json")).expect("règles de filtre embarquées"));
    let key = normalize(name.unwrap_or_default());
    if key.is_empty() {
        return FilterKind::Unknown;
    }
    let candidates: Vec<_> = catalogue()
        .iter()
        .filter(|r| r.names().any(|name| normalize(&name) == key))
        .collect();
    if candidates.len() > 1 {
        return FilterKind::Multiband;
    }
    if let Some(record) = candidates.first() {
        return record.processing_kind;
    }
    // Un suffixe inconnu n'est pas supprimé : il peut désigner d'autres bandes.
    RULES
        .iter()
        .find(|(_, names)| names.contains(&key))
        .map_or(FilterKind::Unknown, |(k, _)| {
            serde_json::from_value(serde_json::Value::String(k.clone())).expect("catégorie embarquée")
        })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilterRecord {
    pub manufacturer: String,
    pub model: String,
    pub processing_kind: FilterKind,
    pub aliases: Vec<String>,
}
impl FilterRecord {
    fn names(&self) -> impl Iterator<Item = String> + '_ {
        std::iter::once(format!("{} {}", self.manufacturer, self.model)).chain(
            self.aliases
                .iter()
                .flat_map(|a| [a.clone(), format!("{} {}", self.manufacturer, a)]),
        )
    }
}
pub fn catalogue() -> &'static [FilterRecord] {
    static CATALOGUE: LazyLock<Vec<FilterRecord>> =
        LazyLock::new(|| serde_json::from_str(include_str!("filter-catalogue.json")).expect("catalogue embarqué"));
    &CATALOGUE
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn name_does_not_invent_transmitted_lines() {
        assert_eq!(classify(None), FilterKind::Unknown);
        assert_eq!(classify(Some(" ")), FilterKind::Unknown);
        assert_eq!(classify(Some("Sans filtre")), FilterKind::None);
        assert_eq!(classify(Some("Mon filtre")), FilterKind::Unknown);
        assert_eq!(classify(Some("Antlia Tri-Band")), FilterKind::Multiband);
        assert_eq!(classify(Some("Quad-Band")), FilterKind::Multiband);
        assert_eq!(classify(Some("Antlia ALP-T")), FilterKind::Multiband);
        assert_eq!(classify(Some("SV220")), FilterKind::Multiband);
        assert_eq!(classify(Some("SV220 7nm")), FilterKind::Multiband);
        assert_eq!(classify(Some("Antlia ALP-T 5nm SII Hb")), FilterKind::Multiband);
        assert_eq!(classify(Some("SVBONY SV220 7nm SII OIII")), FilterKind::Multiband);
        assert_eq!(classify(Some("ZWO Duo-Band")), FilterKind::DualBand);
        assert_eq!(classify(Some("SVBONY SV220 3nm Ha OIII")), FilterKind::DualBand);
        assert_eq!(classify(Some("Hα + OIII")), FilterKind::DualBand);
        assert_eq!(classify(Some("Optolong L_eXtreme")), FilterKind::DualBand);
        assert_eq!(classify(Some("Optolong L-eXtreme SII")), FilterKind::Unknown);
        assert_eq!(classify(Some("L-eNhance")), FilterKind::Multiband);
        assert_eq!(
            classify(Some("Antlia Triband RGB Ultra II")),
            FilterKind::LightPollution
        );
        assert_eq!(classify(Some("SV260")), FilterKind::LightPollution);
    }
    #[test]
    fn fits_and_xisf_keep_the_capture_name_and_prioritize_filter_keyword() {
        let props = [("Instrument:Filter:Name".into(), "Antlia Tri-Band".into())];
        let xisf = crate::header::HeaderInfo::read(&[], &props);
        assert_eq!(xisf.filter.as_deref(), Some("Antlia Tri-Band"));
        assert_eq!(classify(xisf.filter.as_deref()), FilterKind::Multiband);
        let fits = crate::header::HeaderInfo::read(&[("FILTER".into(), "'ZWO Duo_Band'".into())], &props);
        assert_eq!(fits.filter.as_deref(), Some("ZWO Duo_Band"));
        assert_eq!(classify(fits.filter.as_deref()), FilterKind::DualBand);
        assert_eq!(classify(Some("HOO")), FilterKind::Unknown);
    }

    #[test]
    fn ambiguous_header_does_not_override_pixel_estimate() {
        let sim = crate::Similarity {
            rg: 0.99,
            rb: 0.99,
            gb: 0.99,
        };
        for name in ["Antlia Tri-Band", "SV220", "ALP-T SII Hb", "quadband"] {
            assert_eq!(crate::image_type::decide(sim, Some(name)).kind, crate::ImageType::Osc);
        }
        assert_eq!(
            crate::image_type::decide(sim, Some("ZWO Duo-Band")).kind,
            crate::ImageType::BiBand
        );
    }
    #[test]
    fn catalogue_sources_and_identifiers_are_present() {
        let data: serde_json::Value = serde_json::from_str(include_str!("filter-catalogue.json")).unwrap();
        let mut ids = std::collections::HashSet::new();
        for row in data.as_array().unwrap() {
            assert!(ids.insert(row["id"].as_str().unwrap()));
            assert!(
                row["sourceUrls"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|u| u.as_str().unwrap().starts_with("https://"))
            );
            assert!(row["transmissionCurve"].is_null());
            for b in row["passbands"].as_array().unwrap() {
                for key in ["centerNm", "fwhmNm"] {
                    assert!(b[key].is_null() || b[key].as_f64().unwrap() > 0.0);
                }
            }
        }
    }
}
