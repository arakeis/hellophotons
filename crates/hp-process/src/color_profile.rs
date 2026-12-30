//! Réponse spectrale RVB d'un montage, échantillonnée sur la grille Gaia DR3.
use serde::{Deserialize, Serialize};

const FIRST_NM: usize = 336;
const LAST_NM: usize = 1020;
const STEP_NM: usize = 2;
pub const SAMPLE_COUNT: usize = (LAST_NM - FIRST_NM) / STEP_NM + 1;

/// Contrat d'import, sans déduire le contenu physique des trois canaux.
/// Aucun de ces profils n'autorise l'ajout d'une courbe de la bibliothèque.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum TransmissionSource {
    #[default]
    Legacy,
    Rgb,
    CsvColumn,
}

impl TransmissionSource {
    fn is_legacy(&self) -> bool {
        *self == Self::Legacy
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResponseProfile {
    pub name: String,
    #[serde(default, skip_serializing_if = "TransmissionSource::is_legacy")]
    transmission_source: TransmissionSource,
    /// Réponse de l’utilisateur, jamais déduite des valeurs du fichier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter_in_rgb: Option<bool>,
    /// Longueur d'onde en nm, réponses R/V/B et transmission du filtre.
    rows: Vec<[f64; 5]>,
}

impl ResponseProfile {
    pub fn from_csv(name: &str, csv: &str) -> Result<Self, hp_core::UiMessage> {
        if csv.len() > 64 * 1024 {
            return Err(hp_core::UiMessage::new(
                "error.profile.size",
                "Le profil doit faire au plus 64 Kio.",
            ));
        }
        let mut lines = csv
            .trim_start_matches('\u{feff}')
            .lines()
            .filter(|line| !line.trim().is_empty());
        let header = lines
            .next()
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .collect::<Vec<_>>();
        if !matches!(
            header.as_slice(),
            ["nm", "r", "v", "b"] | ["nm", "r", "v", "b", "transmission"]
        ) {
            return Err(hp_core::UiMessage::new(
                "error.profile.columns",
                "Colonnes attendues : nm,r,v,b avec transmission en option.",
            ));
        }
        let mut rows = Vec::new();
        for (index, line) in lines.enumerate() {
            let error = || {
                hp_core::UiMessage::new(
                    "error.profile.row",
                    format!("Valeurs invalides à la ligne {} du profil.", index + 2),
                )
                .arg("line", index + 2)
            };
            let mut fields = line.split(',');
            let mut row = [1.0; 5];
            for value in row.iter_mut().take(header.len()) {
                *value = fields
                    .next()
                    .and_then(|item| item.trim().parse().ok())
                    .ok_or_else(error)?;
            }
            if fields.next().is_some() {
                return Err(error());
            }
            rows.push(row);
        }
        let profile = Self {
            name: name.trim().chars().take(120).collect(),
            filter_in_rgb: None,
            transmission_source: if header.len() == 5 {
                TransmissionSource::CsvColumn
            } else {
                TransmissionSource::Rgb
            },
            rows,
        };
        profile.weights()?;
        Ok(profile)
    }

    /// Contrôle réservé aux nouveaux calculs. Le rejeu utilise les gains enregistrés.
    pub fn for_gaia(&self) -> Result<SpectralWeights, hp_core::UiMessage> {
        match (self.transmission_source, self.filter_in_rgb) {
            (TransmissionSource::Rgb, Some(true)) | (TransmissionSource::CsvColumn, Some(false)) => {}
            (TransmissionSource::CsvColumn, Some(true)) => return Err(transmission_conflict()),
            _ => {
                return Err(hp_core::UiMessage::new(
                    "error.profile.setup",
                    "Vérifie que ce profil décrit la caméra et le filtre du projet.",
                ));
            }
        }
        let weights = self.weights()?;
        // Tronquer une réponse encore active revient à la mettre à zéro hors du CSV.
        let active = |row: &[f64; 5]| row[4] > 0.0 && row[1..4].iter().any(|&v| v > 0.0);
        let first = &self.rows[0];
        let last = &self.rows[self.rows.len() - 1];
        // Un trou inhabituel dans une série échantillonnée n'est pas une mesure.
        let mut steps: Vec<_> = self.rows.windows(2).map(|p| p[1][0] - p[0][0]).collect();
        steps.sort_by(f64::total_cmp);
        let typical = steps[(steps.len() - 1) / 2].max(STEP_NM as f64);
        if (first[0] > FIRST_NM as f64 && active(first))
            || (last[0] < LAST_NM as f64 && active(last))
            || steps.last().is_some_and(|step| *step > 2.0 * typical)
        {
            return Err(hp_core::UiMessage::new(
                "error.profile.coverage",
                "Le profil coupe une réponse encore active ou présente un écart inhabituel entre deux mesures. Vérifie sa couverture.",
            ));
        }
        Ok(weights)
    }

    pub fn weights(&self) -> Result<SpectralWeights, hp_core::UiMessage> {
        if self.transmission_source == TransmissionSource::Rgb && self.rows.iter().any(|row| row[4] != 1.0) {
            return Err(transmission_conflict());
        }
        if self.rows.len() < 2
            || self.rows.len() > 2048
            || self.rows.windows(2).any(|pair| pair[0][0] >= pair[1][0])
            || self.rows.iter().any(|row| {
                !(FIRST_NM as f64..=LAST_NM as f64).contains(&row[0])
                    || row[1..].iter().any(|value| !(0.0..=1.0).contains(value))
            })
        {
            return Err(hp_core::UiMessage::new(
                "error.profile.range",
                "Le profil doit couvrir des longueurs d’onde croissantes entre 336 et 1 020 nm, avec des réponses de 0 à 1.",
            ));
        }

        let mut response = Vec::<[f64; 3]>::with_capacity(SAMPLE_COUNT);
        let mut index = 0;
        for nm in (FIRST_NM..=LAST_NM).step_by(STEP_NM) {
            let wavelength = nm as f64;
            while index + 1 < self.rows.len() - 1 && self.rows[index + 1][0] < wavelength {
                index += 1;
            }
            let [left, right] = [self.rows[index], self.rows[index + 1]];
            let weight = if wavelength < left[0] || wavelength > right[0] {
                [0.0; 3]
            } else {
                let t = (wavelength - left[0]) / (right[0] - left[0]);
                let value = |c: usize| left[c] * (1.0 - t) + right[c] * t;
                let edge = if nm == FIRST_NM || nm == LAST_NM { 0.5 } else { 1.0 };
                // Un seul facteur. Les anciens projets ont déjà une cinquième
                // valeur, égale à 1 si la colonne était absente du CSV.
                let transmission = match self.transmission_source {
                    TransmissionSource::Rgb => 1.0,
                    TransmissionSource::CsvColumn | TransmissionSource::Legacy => value(4),
                };
                std::array::from_fn(|c| edge * value(c + 1) * transmission)
            };
            response.push(weight);
        }

        let white: [f64; 3] = std::array::from_fn(|c| response.iter().map(|row| row[c]).sum());
        if white.iter().any(|&value| value <= 0.0) {
            return Err(hp_core::UiMessage::new(
                "error.profile.emptyChannel",
                "Chaque canal RVB doit transmettre de la lumière.",
            ));
        }
        // Un spectre de densité photonique constante doit donner des canaux égaux.
        for (index, row) in response.iter_mut().enumerate() {
            let nm = (FIRST_NM + index * STEP_NM) as f64;
            for (value, white) in row.iter_mut().zip(white) {
                *value *= nm / white;
            }
        }
        Ok(SpectralWeights(response))
    }
}

pub fn transmission_conflict() -> hp_core::UiMessage {
    hp_core::UiMessage::new(
        "error.profile.transmissionConflict",
        "Utilise un seul profil RVB pour Gaia. La transmission du filtre ne doit être appliquée qu’une fois.",
    )
}

pub struct SpectralWeights(Vec<[f64; 3]>);

impl SpectralWeights {
    pub fn magnitudes(&self, energy_fluxes: &[f64]) -> Option<[f32; 3]> {
        if energy_fluxes.len() != SAMPLE_COUNT {
            return None;
        }
        let fluxes: [f64; 3] =
            std::array::from_fn(|c| self.0.iter().zip(energy_fluxes).map(|(row, flux)| row[c] * flux).sum());
        if fluxes.iter().any(|value| !value.is_finite() || *value <= 0.0) {
            return None;
        }
        Some(fluxes.map(|value| (-2.5 * value.log10()) as f32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_gaia_requests_require_a_complete_declared_setup_without_changing_replay() {
        for separate in [false, true] {
            let suffix = if separate { ",transmission" } else { "" };
            let column = if separate { ",0.6" } else { "" };
            let mut profile = ResponseProfile::from_csv(
                "RGB",
                &format!("nm,r,v,b{suffix}\n400,0,0,0{column}\n500,0.2,0.4,0.9{column}\n600,0,0,0{column}"),
            )
            .unwrap();
            assert!(profile.for_gaia().is_err());
            profile.filter_in_rgb = Some(separate);
            assert!(profile.for_gaia().is_err());
            profile.filter_in_rgb = Some(!separate);
            assert_eq!(profile.for_gaia().unwrap().0, profile.weights().unwrap().0);
            let mut old = profile.clone();
            old.transmission_source = TransmissionSource::Legacy;
            assert!(old.for_gaia().is_err());
            assert!(old.weights().is_ok());
            profile.rows[0][1] = 0.1;
            assert!(profile.for_gaia().is_err());
            profile.rows[0][1] = 0.0;
            profile.rows[1][0] = 405.0;
            assert!(profile.for_gaia().is_err());
        }
    }

    #[test]
    fn transmission_is_used_once_and_the_legacy_product_is_unchanged() {
        let from = |csv| ResponseProfile::from_csv("Montage", csv).unwrap();
        let rgb = from("nm,r,v,b\n400,0,0.25,0.5\n500,0.5,0.5,0.5\n600,1,0.5,0");
        let column = from("nm,r,v,b,transmission\n400,0,0.5,1,0.5\n500,1,1,1,0.5\n600,1,0.5,0,1");
        assert_eq!(rgb.transmission_source, TransmissionSource::Rgb);
        assert_eq!(column.transmission_source, TransmissionSource::CsvColumn);
        // Une cinquième colonne active contredit une déclaration RVB seule.
        let mut effective = column.clone();
        effective.transmission_source = TransmissionSource::Rgb;
        assert!(effective.weights().is_err());
        let energy: Vec<_> = (336..=1020).step_by(2).map(|nm| (nm as f64).powi(2)).collect();
        let magnitudes = |p: &ResponseProfile| p.weights().unwrap().magnitudes(&energy).unwrap();
        for profile in [&rgb, &column] {
            let mut stored = serde_json::to_value(profile).unwrap();
            let copy: ResponseProfile = serde_json::from_value(stored.clone()).unwrap();
            assert_eq!(profile, &copy);
            stored.as_object_mut().unwrap().remove("transmissionSource");
            let legacy: ResponseProfile = serde_json::from_value(stored.clone()).unwrap();
            assert_eq!(magnitudes(profile), magnitudes(&legacy));
            assert_eq!(serde_json::to_value(legacy).unwrap(), stored);
        }
        // Une ligne par nœud isole le produit de l'effet de l'interpolation.
        let mut combined = String::from("nm,r,v,b\n");
        let mut separate = String::from("nm,r,v,b,transmission\n");
        let mut twice = separate.clone();
        for nm in (400..=600).step_by(2) {
            let t = if nm < 500 { 0.25 } else { 1.0 };
            let b = if nm < 500 { 1.0 } else { 0.5 };
            combined.push_str(&format!("{nm},{t},{t},{}\n", t * b));
            separate.push_str(&format!("{nm},1,1,{b},{t}\n"));
            twice.push_str(&format!("{nm},{t},{t},{},{t}\n", t * b));
        }
        let reference = magnitudes(&from(&combined));
        assert_eq!(reference, magnitudes(&from(&separate)));
        assert_ne!(reference, magnitudes(&from(&twice)));
    }

    #[test]
    fn photon_reference_is_neutral_and_filter_changes_red_to_blue() {
        let camera = "nm,r,v,b\n360,0,0,0\n440,0,0,1\n540,0,1,0\n650,1,0,0\n750,0,0,0";
        let filtered = "nm,r,v,b,transmission\n360,0,0,0,0\n440,0,0,1,0.2\n540,0,1,0,1\n650,1,0,0,1\n750,0,0,0,1";
        let base = ResponseProfile::from_csv("Caméra", camera).unwrap().weights().unwrap();
        let filtered = ResponseProfile::from_csv("Caméra et filtre", filtered)
            .unwrap()
            .weights()
            .unwrap();
        let flat: Vec<_> = (336..=1020).step_by(2).map(|nm| 1.0 / f64::from(nm)).collect();
        let bvr = filtered.magnitudes(&flat).unwrap();
        assert!(bvr.iter().all(|v| v.abs() < 1e-6));
        let tilted: Vec<_> = flat
            .iter()
            .enumerate()
            .map(|(i, f)| f * (1.0 + i as f64 / 171.0))
            .collect();
        let [r, v, b] = base.magnitudes(&tilted).unwrap();
        assert!(r < v && v < b);
        assert!(filtered.magnitudes(&tilted).unwrap()[2] < b);
        assert!(base.magnitudes(&flat[..340]).is_none());
    }

    #[test]
    fn rejects_unsorted_out_of_range_and_dark_channels() {
        for csv in [
            "nm,r,v,b\n500,1,1,1\n340,0,0,0",
            "nm,r,v,b\n300,1,1,1\n500,0,0,0",
            "nm,r,v,b\n400,1,1,0\n700,1,1,0",
            "nm,r,v,b\n400,1,1,NaN\n700,1,1,1",
        ] {
            assert!(ResponseProfile::from_csv("Test", csv).is_err());
        }
    }
}
