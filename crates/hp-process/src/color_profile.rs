//! Réponse spectrale RVB d'un montage, échantillonnée sur la grille Gaia DR3.
use serde::{Deserialize, Serialize};

const FIRST_NM: usize = 336;
const LAST_NM: usize = 1020;
const STEP_NM: usize = 2;
pub const SAMPLE_COUNT: usize = (LAST_NM - FIRST_NM) / STEP_NM + 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResponseProfile {
    pub name: String,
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
            rows,
        };
        profile.weights()?;
        Ok(profile)
    }

    pub fn weights(&self) -> Result<SpectralWeights, hp_core::UiMessage> {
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
                std::array::from_fn(|c| edge * value(c + 1) * value(4))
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
