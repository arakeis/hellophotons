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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record: Option<Reference>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snapshot: Option<FilterSnapshot>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Reference {
    pub id: String,
    pub revision: u32,
}

/// Origine du choix, distincte de celle de la fiche (fabricant ou utilisateur).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChoiceSource {
    Metadata,
    Selection,
    Manual,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FilterSnapshot {
    pub version: u32,
    pub source: ChoiceSource,
    pub status: Status,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub definition: Option<Definition>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub candidates: Vec<String>,
}

/// Les données documentaires (bandes, sources et notes) appartiennent à cette
/// révision. Conserver même les propriétés non exploitées par le moteur.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Definition {
    #[serde(flatten)]
    pub record: FilterRecord,
    #[serde(flatten)]
    pub properties: BTreeMap<String, serde_json::Value>,
}

impl FilterChoice {
    pub fn from_metadata(raw: &str, resolution: &Resolution, personal: &[FilterRecord]) -> Self {
        static DEFINITIONS: LazyLock<Vec<Definition>> =
            LazyLock::new(|| serde_json::from_str(include_str!("filter-catalogue.json")).expect("fiches embarquées"));
        let lookup = |id: &String| {
            DEFINITIONS.iter().find(|d| d.record.id == *id).cloned().or_else(|| {
                personal.iter().find(|r| r.id == *id).map(|r| Definition {
                    record: r.clone(),
                    properties: BTreeMap::new(),
                })
            })
        };
        let definition = match resolution.ids.as_slice() {
            [id] => lookup(id),
            _ => None,
        };
        let candidates = if resolution.status == Status::Ambiguous {
            resolution
                .ids
                .iter()
                .filter_map(lookup)
                .map(|d| d.record.title())
                .collect()
        } else {
            Vec::new()
        };
        Self {
            raw: raw.into(),
            name: definition
                .as_ref()
                .map(|d| d.record.title())
                .unwrap_or_else(|| raw.chars().take(66).collect()),
            kind: resolution.kind,
            confirmed: false,
            record: definition.as_ref().map(|d| Reference {
                id: d.record.id.clone(),
                revision: d.record.revision,
            }),
            snapshot: Some(FilterSnapshot {
                version: 1,
                source: ChoiceSource::Metadata,
                status: resolution.status,
                definition,
                candidates,
            }),
        }
    }

    pub fn valid_snapshot(&self) -> bool {
        let Some(s) = &self.snapshot else { return true };
        if s.version != 1 || self.raw.len() > 16384 || self.name.chars().count() > 66 {
            return false;
        }
        match (&self.record, &s.definition) {
            (Some(reference), Some(d)) => {
                s.status == Status::Unique
                    && reference.id == d.record.id
                    && reference.revision == d.record.revision
                    && reference.revision > 0
                    && !reference.id.is_empty()
                    && self.kind == d.record.processing_kind
                    && d.record
                        .spectrum
                        .as_ref()
                        .is_none_or(|s| d.record.origin == Origin::User && s.valid())
                    && self.name == d.record.title()
                    && (d.record.origin == Origin::BuiltIn || self.kind == d.record.physical_kind.processing())
            }
            (None, None) => s.status != Status::Unique,
            _ => false,
        }
    }
}

pub fn normalize(name: &str) -> String {
    // Garder les décimales des références (3.5 nm et 35 nm sont distincts).
    let lower = name.to_lowercase().replace('α', "a");
    let mut chars = lower.chars().peekable();
    let mut key = String::new();
    let mut digit = false;
    while let Some(c) = chars.next() {
        if c.is_alphanumeric() {
            key.push(c);
        } else if digit && matches!(c, '.' | ',') && chars.peek().is_some_and(char::is_ascii_digit) {
            key.push('.');
        }
        digit = c.is_ascii_digit();
    }
    key
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PhysicalKind {
    Unknown,
    Broadband,
    UvIr,
    LightPollution,
    Single,
    Dual,
    Tri,
    Quad,
    Multi,
}

impl PhysicalKind {
    /// Le nombre de fenêtres ne prouve jamais la présence de Hα et OIII.
    pub fn processing(self) -> FilterKind {
        match self {
            Self::Unknown | Self::Single => FilterKind::Unknown,
            Self::Broadband => FilterKind::Broadband,
            Self::UvIr => FilterKind::UvIr,
            Self::LightPollution => FilterKind::LightPollution,
            Self::Dual | Self::Tri | Self::Quad | Self::Multi => FilterKind::Multiband,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Origin {
    BuiltIn,
    User,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FilterRecord {
    pub id: String,
    pub revision: u32,
    pub origin: Origin,
    pub manufacturer: String,
    pub model: String,
    pub physical_kind: PhysicalKind,
    pub processing_kind: FilterKind,
    pub aliases: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spectrum: Option<Box<crate::filter_spectrum::Spectrum>>,
}
impl FilterRecord {
    pub fn title(&self) -> String {
        format!("{} {}", self.manufacturer, self.model).trim().to_owned()
    }
    pub fn names(&self) -> impl Iterator<Item = String> + '_ {
        let brand = normalize(&self.manufacturer);
        std::iter::once(self.title()).chain(self.aliases.iter().cloned()).chain(
            self.aliases
                .iter()
                .filter(move |a| self.origin == Origin::BuiltIn && !normalize(a).starts_with(&brand))
                .map(|a| format!("{} {}", self.manufacturer, a)),
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Absent,
    Unknown,
    Generic,
    Composition,
    Unique,
    Ambiguous,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Resolution {
    pub status: Status,
    pub kind: FilterKind,
    pub ids: Vec<String>,
}

impl Resolution {
    fn new(status: Status, kind: FilterKind) -> Self {
        Self {
            status,
            kind,
            ids: Vec::new(),
        }
    }
}

/// Index de correspondances exactes. Les deux écrans reçoivent la même table via Tauri.
#[derive(Clone, Debug, Serialize)]
#[serde(transparent)]
pub struct Resolver(BTreeMap<String, Resolution>);

impl Resolver {
    pub fn builtins() -> &'static Self {
        static INDEX: LazyLock<Resolver> = LazyLock::new(|| {
            let rules: BTreeMap<String, Vec<String>> =
                serde_json::from_str(include_str!("filter-rules.json")).expect("règles de filtre embarquées");
            let mut index = Resolver(BTreeMap::new());
            for (kind, names) in rules {
                let kind = serde_json::from_value(serde_json::Value::String(kind)).expect("catégorie embarquée");
                for key in names {
                    index.0.insert(key, Resolution::new(Status::Generic, kind));
                }
            }
            for key in ["sho", "hoo"] {
                index
                    .0
                    .insert(key.into(), Resolution::new(Status::Composition, FilterKind::Unknown));
            }
            for record in catalogue() {
                index.add(record);
            }
            index
        });
        &INDEX
    }

    pub fn with_personal(records: &[FilterRecord]) -> Self {
        let mut index = Self::builtins().clone();
        for record in records {
            index.add(record);
        }
        index
    }

    fn add(&mut self, record: &FilterRecord) {
        for name in record.names() {
            let entry = self
                .0
                .entry(normalize(&name))
                .or_insert_with(|| Resolution::new(Status::Unique, record.processing_kind));
            if entry.ids.contains(&record.id) {
                continue;
            }
            if entry.ids.is_empty() {
                entry.status = Status::Unique;
                entry.kind = record.processing_kind;
            } else {
                entry.status = Status::Ambiguous;
                // Compatibilité #6 des familles multibandes connues. Une collision
                // personnelle, même avec un bi-bande confirmé, ne prouve rien.
                entry.kind = if record.origin == Origin::BuiltIn {
                    FilterKind::Multiband
                } else {
                    FilterKind::Unknown
                };
            }
            entry.ids.push(record.id.clone());
        }
    }

    pub fn resolve(&self, raw: Option<&str>) -> Resolution {
        let raw = raw.unwrap_or_default();
        if raw.trim().is_empty() {
            return Resolution::new(Status::Absent, FilterKind::Unknown);
        }
        self.0
            .get(&normalize(raw))
            .cloned()
            .unwrap_or_else(|| Resolution::new(Status::Unknown, FilterKind::Unknown))
    }
}

pub fn classify(name: Option<&str>) -> FilterKind {
    Resolver::builtins().resolve(name).kind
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
    fn explicit_candidates_preserve_variants_and_absence() {
        assert_ne!(normalize("Test 3.5nm"), normalize("Test 35nm"));
        assert_eq!(normalize("Test 3.5nm"), normalize("Test 3,5 nm"));
        let r = Resolver::builtins();
        for (raw, status, count) in [
            (" ", Status::Absent, 0),
            ("???", Status::Unknown, 0),
            ("H-O-O", Status::Composition, 0),
            ("L", Status::Generic, 0),
            ("Antlia Antlia Tri-Band", Status::Unknown, 0),
            ("SV220", Status::Ambiguous, 3),
            ("SV220 7nm", Status::Ambiguous, 2),
            ("SV240", Status::Ambiguous, 2),
            ("SVBONY SV240", Status::Ambiguous, 2),
            ("ZWO Duo_Band", Status::Unique, 1),
            ("L-eXtreme F2", Status::Unique, 1),
        ] {
            let got = r.resolve(Some(raw));
            assert_eq!((got.status, got.ids.len()), (status, count), "{raw}");
        }
        for item in catalogue() {
            assert_eq!(r.resolve(Some(&item.title())).ids, std::slice::from_ref(&item.id));
            assert_eq!(item.origin, Origin::BuiltIn);
        }
        assert_eq!(PhysicalKind::Dual.processing(), FilterKind::Multiband);
    }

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
            let sources = row["sourceUrls"].as_array().unwrap();
            assert!(!sources.is_empty());
            assert!(sources.iter().all(|u| u.as_str().unwrap().starts_with("https://")));
            for lang in ["fr", "en"] {
                assert!(!row["notes"][lang].as_str().unwrap().trim().is_empty());
            }
            assert!(row["transmissionCurve"].is_null());
            for b in row["passbands"].as_array().unwrap() {
                for key in ["centerNm", "fwhmNm", "toleranceNm", "rangeNm"] {
                    assert!(b.get(key).is_some(), "{} · {key}", row["id"]);
                }
                if let Some(t) = b["toleranceNm"].as_f64() {
                    assert!(t > 0.0 && t < b["fwhmNm"].as_f64().unwrap());
                } else {
                    assert!(b["toleranceNm"].is_null());
                }
                for key in ["centerNm", "fwhmNm"] {
                    assert!(b[key].is_null() || b[key].as_f64().unwrap() > 0.0);
                }
                if !b["rangeNm"].is_null() {
                    let [lo, hi]: [f64; 2] = serde_json::from_value(b["rangeNm"].clone()).unwrap();
                    assert!(0.0 < lo && lo < hi);
                }
            }
        }
    }

    #[test]
    fn nominal_bands_stay_with_their_model_and_generation() {
        let resolver = Resolver::builtins();
        let bands = |raw: &str| {
            let choice = FilterChoice::from_metadata(raw, &resolver.resolve(Some(raw)), &[]);
            assert!(choice.valid_snapshot(), "{raw}");
            let d = choice.snapshot.unwrap().definition.unwrap();
            d.properties["passbands"].clone()
        };
        let nbz = bands("IDAS NBZ");
        for (i, line) in ["Hα", "OIII"].iter().enumerate() {
            assert_eq!(nbz[i]["lines"], *line);
            assert!(nbz[i]["centerNm"].is_null());
            assert_eq!(nbz[i]["fwhmNm"], 12);
            assert_eq!(nbz[i]["toleranceNm"], 0.4);
        }
        let second = bands("IDAS NBZ-II");
        assert_eq!(second[0]["fwhmNm"], 9.5);
        assert_eq!(second[1]["fwhmNm"], 8);
        let d2 = bands("Askar Colour Magic Super D2");
        assert_eq!(d2[0]["lines"], "SII");
        assert_eq!(d2[0]["centerNm"], 672);
        assert_eq!(d2[1]["centerNm"], 500.7);
        let d1 = bands("Askar Colour Magic Super D1");
        assert_eq!(d1[0]["lines"], "Hα");
        assert_eq!(d1[0]["centerNm"], 656.6);
        assert_eq!(d1[1]["centerNm"], 500.7);
        let enhance = bands("L-eNhance");
        assert_eq!(enhance[0]["lines"], "Hα");
        assert_eq!(enhance[1]["lines"], "Hβ + OIII");
        assert!(enhance.as_array().unwrap().iter().all(|b| b["fwhmNm"].is_null()));
        let alpt = bands("Antlia ALP-T 5nm Ha OIII");
        assert_eq!(alpt[0]["centerNm"], 656.3);
        assert_eq!(alpt[1]["centerNm"], 500.7);
        assert_eq!(bands("Antlia ALP-T 5nm SII Hb")[1]["centerNm"], 486.1);
    }

    #[test]
    fn sv240_requires_a_size_or_sku_and_keeps_unassigned_widths_out_of_bands() {
        let resolver = Resolver::builtins();
        let generic = resolver.resolve(Some("SV240"));
        assert_eq!(generic.kind, FilterKind::Multiband);
        assert_eq!(generic.ids, ["svbony-sv240-w9191a", "svbony-sv240-w9191b"]);
        let proposal = FilterChoice::from_metadata("SV240", &generic, &[]);
        assert!(proposal.record.is_none() && proposal.valid_snapshot());
        for (i, names) in [
            ["SV240 2″", "SVBONY SV240 2 inch", "W9191A"],
            ["SV240 1,25″", "SVBONY SV240 1.25 inch", "W9191B"],
        ]
        .iter()
        .enumerate()
        {
            for name in names {
                let result = resolver.resolve(Some(name));
                assert_eq!(result.ids, [generic.ids[i].clone()]);
                let choice = FilterChoice::from_metadata(name, &result, &[]);
                assert!(choice.valid_snapshot());
                let def = choice.snapshot.unwrap().definition.unwrap();
                assert!(def.properties["passbands"].as_array().unwrap().is_empty());
                assert_eq!(def.record.processing_kind, FilterKind::Multiband);
            }
        }
        assert_eq!(resolver.resolve(Some("SV240 125")).status, Status::Unknown);
    }
}
