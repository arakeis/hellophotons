//! Histogramme et forme de l'histogramme.
//!
//! L'histogramme compte combien de pixels ont chaque niveau de luminosité (0 à gauche, 1 à droite).
//! On le regarde en **échelle logarithmique** (verticale) : les quelques pixels clairs restent visibles
//! à côté des millions de pixels du fond.
//!
//! Après un bon étirement (méthode publiée du tutoriel GHS), on veut :
//! - un sommet (le fond de ciel) vers 0,2 ;
//! - une pente **presque droite** du sommet vers la droite, en échelle log ;
//! - **pas de second pic** : il trahirait une zone écrasée ou un étirement mal placé.

use serde::Serialize;

/// Compte les valeurs dans `bins` cases régulières de 0 à 1.
pub fn histogram(values: impl Iterator<Item = f32>, bins: usize) -> Vec<u32> {
    let mut h = vec![0u32; bins.max(1)];
    let last = h.len() - 1;
    for v in values {
        let i = (v.clamp(0.0, 1.0) * last as f32).round() as usize;
        h[i] += 1;
    }
    h
}

/// La forme de l'histogramme, mesurée pour vérifier un étirement.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shape {
    /// Position du sommet, entre 0 et 1.
    pub peak: f32,
    /// Droiture de la pente à droite du sommet (en échelle log) : 1 = parfaitement droite.
    /// C'est le coefficient de détermination (R²) d'une droite ajustée aux points.
    pub straightness: f32,
    /// Vrai si un second pic apparaît à droite du sommet.
    pub second_peak: bool,
}

/// Mesure la forme d'un histogramme.
pub fn shape(hist: &[u32]) -> Shape {
    let n = hist.len();
    let last = (n - 1).max(1) as f32;
    let peak = (0..n).max_by_key(|&i| hist[i]).unwrap_or(0);
    // On regarde du sommet jusqu'au niveau qui laisse 0,5 % des pixels à sa droite.
    let total: u64 = hist.iter().map(|&c| c as u64).sum();
    let mut acc = 0u64;
    let mut end = n - 1;
    for (i, &c) in hist.iter().enumerate() {
        acc += c as u64;
        if acc as f64 >= 0.995 * total as f64 {
            end = i.max(peak);
            break;
        }
    }
    // Comptes en échelle log, lissés sur 5 cases (le bruit du comptage ne doit pas compter pour un pic).
    let log: Vec<f64> = hist.iter().map(|&c| ((c as f64) + 1.0).ln()).collect();
    let smooth: Vec<f64> = (0..n)
        .map(|i| {
            let (a, b) = (i.saturating_sub(2), (i + 2).min(n - 1));
            log[a..=b].iter().sum::<f64>() / (b - a + 1) as f64
        })
        .collect();

    // Second pic : après le sommet, la courbe redescend puis remonte nettement (× 1,5 au moins).
    let mut lowest = f64::INFINITY;
    let mut second_peak = false;
    // Quand le point noir coupe presque tout, la zone à examiner peut être vide.
    for &v in smooth.iter().take(end + 1).skip(peak + 3) {
        lowest = lowest.min(v);
        if v - lowest > 1.5f64.ln() {
            second_peak = true;
            break;
        }
    }

    // Droiture : droite des moindres carrés sur (position, log du compte), puis R².
    let pts: Vec<(f64, f64)> = (peak..=end)
        .filter(|&i| hist[i] > 0)
        .map(|i| (i as f64, log[i]))
        .collect();
    let straightness = if pts.len() < 3 {
        1.0
    } else {
        let k = pts.len() as f64;
        let (mx, my) = (
            pts.iter().map(|p| p.0).sum::<f64>() / k,
            pts.iter().map(|p| p.1).sum::<f64>() / k,
        );
        let sxy: f64 = pts.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum();
        let sxx: f64 = pts.iter().map(|p| (p.0 - mx).powi(2)).sum();
        let syy: f64 = pts.iter().map(|p| (p.1 - my).powi(2)).sum();
        if sxx == 0.0 || syy == 0.0 {
            1.0
        } else {
            (sxy * sxy / (sxx * syy)) as f32 as f64
        }
    };
    Shape {
        peak: peak as f32 / last,
        straightness: straightness as f32,
        second_peak,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comptage() {
        let h = histogram([0.0, 0.5, 0.5, 1.0, 2.0, -1.0].into_iter(), 3);
        assert_eq!(h, vec![2, 2, 2]);
    }

    #[test]
    fn pente_droite_sans_second_pic() {
        // Décroissance exponentielle : une droite parfaite en échelle log.
        let h: Vec<u32> = (0..256)
            .map(|i| {
                if i < 50 {
                    0
                } else {
                    (1e6 * (-(i as f64 - 50.0) / 20.0).exp()) as u32
                }
            })
            .collect();
        let s = shape(&h);
        assert!((s.peak - 50.0 / 255.0).abs() < 1e-6);
        assert!(s.straightness > 0.99, "{s:?}");
        assert!(!s.second_peak);
    }

    #[test]
    fn point_noir_au_dela_du_fond() {
        let s = shape(&[999, 0, 0, 0, 1]);
        assert_eq!(s.peak, 0.0);
        assert!(!s.second_peak);
    }

    #[test]
    fn second_pic_detecte() {
        let h: Vec<u32> = (0..256)
            .map(|i| {
                let x = i as f64;
                (1e6 * (-((x - 40.0) / 8.0).powi(2)).exp() + 5e4 * (-((x - 120.0) / 10.0).powi(2)).exp() + 10.0) as u32
            })
            .collect();
        assert!(shape(&h).second_peak);
    }
}
