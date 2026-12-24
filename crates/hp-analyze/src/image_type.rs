//! Reconnaître le type d'image : mono, couleur classique (OSC) ou bi-bande.
//!
//! **L'idée** : sur une photo couleur classique, les trois canaux montrent les mêmes formes
//! (la galaxie, les étoiles), seulement plus ou moins fort. Ils se **ressemblent** beaucoup.
//! Avec un filtre bi-bande sur une caméra couleur, le rouge reçoit surtout l'hydrogène alpha
//! (Hα), le vert et le bleu surtout l'oxygène III (OIII) : le vert et le bleu se ressemblent,
//! le rouge montre d'autres formes.
//!
//! **La mesure** : le coefficient de corrélation de Pearson entre deux canaux.
//! Il vaut 1 si les deux canaux montent et descendent ensemble, 0 s'ils n'ont rien à voir.
//!
//! `r = Σ (a − ā)(b − b̄) / √( Σ (a − ā)² · Σ (b − b̄)² )`
//!
//! Avant de mesurer, on réduit l'image (moyenne par blocs) : le bruit diminue, les formes restent.
//! On écrête aussi les valeurs extrêmes (étoiles brillantes), qui sinon pèseraient trop.

use hp_core::Image;
use serde::{Deserialize, Serialize};

/// Le type d'image proposé.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ImageType {
    /// Une seule couche (caméra monochrome, ou trois canaux identiques).
    Mono,
    /// Couleur classique : caméra couleur (OSC) sans filtre à bandes étroites.
    Osc,
    /// Caméra couleur avec un filtre bi-bande (Hα et OIII).
    BiBand,
}

impl ImageType {
    pub fn label(self) -> &'static str {
        match self {
            Self::Mono => "Mono (une couche)",
            Self::Osc => "Couleur classique (OSC)",
            Self::BiBand => "Bi-bande (Hα + OIII)",
        }
    }
}

/// Ressemblance des canaux deux à deux (corrélation de Pearson, de −1 à 1).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Similarity {
    pub rg: f32,
    pub rb: f32,
    pub gb: f32,
}

/// La proposition, avec sa raison en une phrase.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TypeGuess {
    pub kind: ImageType,
    /// Faux quand les indices sont faibles : l'appli le dit et demande de vérifier.
    pub sure: bool,
    pub reason: String,
    #[serde(skip)]
    pub reason_message: Option<hp_core::UiMessage>,
    /// Absente pour une image à une couche.
    pub similarity: Option<Similarity>,
}

/// Taille maximale de l'image réduite : 128 pixels suffisent pour voir les formes, et le bruit
/// baisse fortement (sur une image de 6 000 pixels, chaque point réduit est la moyenne de 47 × 47 pixels).
const REDUCED: usize = 128;

/// Propose un type d'image à partir des pixels et, s'il est connu, du nom du filtre.
pub fn guess(img: &Image, filter: Option<&str>) -> TypeGuess {
    if img.channels() < 3 {
        return TypeGuess {
            kind: ImageType::Mono,
            sure: true,
            reason: "L'image n'a qu'une couche.".into(),
            reason_message: Some(hp_core::UiMessage::new(
                "identify.imageType.mono",
                "L'image n'a qu'une couche.",
            )),
            similarity: None,
        };
    }
    let planes: Vec<Vec<f32>> = (0..3)
        .map(|c| reduce(img.plane(c), img.width(), img.height()))
        .collect();
    if planes[0] == planes[1] && planes[1] == planes[2] {
        return TypeGuess {
            kind: ImageType::Mono,
            sure: true,
            reason: "Les trois canaux sont identiques : c'est une image mono enregistrée en couleur.".into(),
            reason_message: Some(hp_core::UiMessage::new(
                "identify.imageType.identical",
                "Les trois canaux sont identiques : c'est une image mono enregistrée en couleur.",
            )),
            similarity: Some(Similarity {
                rg: 1.0,
                rb: 1.0,
                gb: 1.0,
            }),
        };
    }
    let clipped: Vec<Vec<f32>> = planes.into_iter().map(clip).collect();
    let sim = Similarity {
        rg: pearson(&clipped[0], &clipped[1]),
        rb: pearson(&clipped[0], &clipped[2]),
        gb: pearson(&clipped[1], &clipped[2]),
    };
    decide(sim, filter)
}

/// La règle de décision, séparée du calcul pour pouvoir la tester seule.
pub fn decide(sim: Similarity, filter: Option<&str>) -> TypeGuess {
    let with = |kind, sure, reason: hp_core::UiMessage| TypeGuess {
        kind,
        sure,
        reason: reason.to_string(),
        reason_message: Some(reason),
        similarity: Some(sim),
    };
    if let Some(f) = filter.filter(|f| is_dual_band(f)) {
        return with(
            ImageType::BiBand,
            true,
            hp_core::UiMessage::new(
                "identify.imageType.dualFilter",
                format!("Le filtre « {f} » est un filtre bi-bande."),
            )
            .arg("filter", f),
        );
    }
    let red = sim.rg.min(sim.rb);
    if sim.gb >= 0.85 && red <= sim.gb - 0.15 {
        return with(
            ImageType::BiBand,
            false,
            hp_core::UiMessage::new(
                "identify.imageType.dualSignal",
                "Le vert et le bleu se ressemblent, le rouge montre d'autres formes : cela ressemble à un filtre bi-bande.",
            ),
        );
    }
    let min = red.min(sim.gb);
    if min >= 0.8 {
        return with(
            ImageType::Osc,
            min >= 0.9,
            hp_core::UiMessage::new(
                "identify.imageType.osc",
                "Les trois canaux montrent les mêmes formes : c'est une image couleur classique.",
            ),
        );
    }
    with(
        ImageType::Osc,
        false,
        hp_core::UiMessage::new(
            "identify.imageType.uncertain",
            "Les canaux se ressemblent peu : je propose une image couleur classique, vérifie ce choix.",
        ),
    )
}

/// Vrai si le nom du filtre désigne un filtre bi-bande connu.
pub fn is_dual_band(filter: &str) -> bool {
    let f = filter
        .to_lowercase()
        .replace('α', "a")
        .replace(['-', '_', ' ', '+', '/'], "");
    const NAMES: [&str; 12] = [
        "lextreme",
        "lenhance",
        "lultimate",
        "alpt",
        "duo",
        "dual",
        "nbz",
        "hoo",
        "haoiii",
        "oiiiha",
        "quadband",
        "triband",
    ];
    NAMES.iter().any(|n| f.contains(n))
}

/// Réduit un canal par moyenne de blocs carrés, jusqu'à `REDUCED` pixels de côté au plus.
fn reduce(plane: &[f32], w: usize, h: usize) -> Vec<f32> {
    let b = w.max(h).div_ceil(REDUCED).max(1);
    let (rw, rh) = (w / b, h / b);
    let mut out = Vec::with_capacity(rw * rh);
    for by in 0..rh {
        for bx in 0..rw {
            let mut s = 0.0f32;
            for y in by * b..(by + 1) * b {
                s += plane[y * w + bx * b..y * w + (bx + 1) * b].iter().sum::<f32>();
            }
            out.push(s / (b * b) as f32);
        }
    }
    out
}

/// Ramène les valeurs entre le 1er et le 99e centile : les étoiles brillantes ne dominent plus.
fn clip(mut v: Vec<f32>) -> Vec<f32> {
    let mut sorted = v.clone();
    sorted.sort_by(f32::total_cmp);
    let at = |p: f32| sorted[((sorted.len() - 1) as f32 * p) as usize];
    let (lo, hi) = (at(0.01), at(0.99));
    v.iter_mut().for_each(|x| *x = x.clamp(lo, hi));
    v
}

/// Coefficient de corrélation de Pearson (0 si un canal est plat).
fn pearson(a: &[f32], b: &[f32]) -> f32 {
    let n = a.len() as f64;
    if n == 0.0 {
        return 0.0;
    }
    let ma = a.iter().map(|&x| x as f64).sum::<f64>() / n;
    let mb = b.iter().map(|&x| x as f64).sum::<f64>() / n;
    let (mut sab, mut saa, mut sbb) = (0.0, 0.0, 0.0);
    for (&x, &y) in a.iter().zip(b) {
        let (dx, dy) = (x as f64 - ma, y as f64 - mb);
        sab += dx * dy;
        saa += dx * dx;
        sbb += dy * dy;
    }
    if saa == 0.0 || sbb == 0.0 {
        0.0
    } else {
        (sab / (saa * sbb).sqrt()) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pearson_cas_simples() {
        let a = [1.0, 2.0, 3.0, 4.0];
        assert!((pearson(&a, &[2.0, 4.0, 6.0, 8.0]) - 1.0).abs() < 1e-6);
        assert!((pearson(&a, &[4.0, 3.0, 2.0, 1.0]) + 1.0).abs() < 1e-6);
        assert_eq!(pearson(&a, &[5.0; 4]), 0.0);
    }

    #[test]
    fn image_couleur_classique() {
        let g = guess(&genfits::generate(600, 400), None);
        assert_eq!(g.kind, ImageType::Osc, "{g:?}");
        assert!(g.sure, "{g:?}");
    }

    #[test]
    fn image_bi_bande() {
        let g = guess(&genfits::generate_variant(600, 400, genfits::Variant::BiBand), None);
        assert_eq!(g.kind, ImageType::BiBand, "{g:?}");
    }

    #[test]
    fn image_mono() {
        let one = genfits::generate_variant(300, 200, genfits::Variant::Mono);
        assert_eq!(guess(&one, None).kind, ImageType::Mono);
        // La même couche copiée trois fois.
        let p = one.plane(0).to_vec();
        let three = Image::from_planes(300, 200, 3, [p.clone(), p.clone(), p].concat()).unwrap();
        let g = guess(&three, None);
        assert_eq!(g.kind, ImageType::Mono);
        assert!(g.reason.contains("identiques"));
    }

    #[test]
    fn le_filtre_l_emporte() {
        let sim = Similarity {
            rg: 0.95,
            rb: 0.95,
            gb: 0.96,
        };
        assert_eq!(decide(sim, None).kind, ImageType::Osc);
        let g = decide(sim, Some("Optolong L-eXtreme"));
        assert_eq!(g.kind, ImageType::BiBand);
        assert!(g.sure);
        assert!(!is_dual_band("L"));
        assert!(!is_dual_band("UV/IR cut"));
        assert!(is_dual_band("ALP-T 5nm"));
        assert!(is_dual_band("Hα + OIII"));
    }

    #[test]
    fn indices_faibles() {
        let g = decide(
            Similarity {
                rg: 0.5,
                rb: 0.4,
                gb: 0.6,
            },
            None,
        );
        assert!(!g.sure);
    }
}
