//! Le catalogue des 10 étapes du parcours (validé au bloc 3).

use serde::Serialize;

/// Une étape du parcours, telle que l'interface l'affiche.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Step {
    /// Identifiant stable. Les options 11 et 12 sont insérées après le recadrage.
    pub number: u8,
    /// Clé stable, utilisée pour le pictogramme et le mini-wiki. Exemple : `"stretch"`.
    pub key: &'static str,
    pub name: &'static str,
    /// 1 = Préparation (image linéaire), 2 = Révéler l'objet (image étirée).
    pub phase: u8,
    /// Étape facultative : toujours un bouton « Passer ».
    pub optional: bool,
    /// L'étape peut être passée quand elle n'est que « disponible » (décision du 16/12/2026).
    pub skippable: bool,
    /// Ce que fait le bouton principal. Exemple : « Étirer automatiquement ».
    pub action: &'static str,
    /// Phrase visible sous le titre : ce que fait l'étape, en mots simples.
    pub lead: &'static str,
}

const fn step(
    number: u8,
    key: &'static str,
    name: &'static str,
    optional: bool,
    skippable: bool,
    action: &'static str,
    lead: &'static str,
) -> Step {
    Step {
        number,
        key,
        name,
        phase: if number <= 6 { 1 } else { 2 },
        optional,
        skippable,
        action,
        lead,
    }
}

/// Les 10 étapes, dans l'ordre.
pub const STEPS: [Step; 10] = [
    step(
        1,
        "load",
        "Charger et identifier",
        false,
        false,
        "Valider l'identification",
        "Ouvre ton image empilée. L'appli l'analyse et te propose ce qu'elle a reconnu.",
    ),
    step(
        2,
        "crop",
        "Recadrer",
        false,
        true,
        "Recadrer",
        "L'[[empilement]] laisse des bords abîmés autour de l'image. On les coupe pour ne garder que la partie propre.",
    ),
    step(
        3,
        "grad",
        "Retirer le gradient",
        false,
        true,
        "Retirer le gradient",
        "Enlève la lueur de la pollution lumineuse qui éclaire un côté du ciel.",
    ),
    step(
        4,
        "color",
        "Régler les couleurs",
        false,
        true,
        "Équilibrer les couleurs",
        "Neutralise le fond du ciel et équilibre les couleurs.",
    ),
    step(
        5,
        "sharp",
        "Améliorer la netteté",
        true,
        true,
        "Améliorer la netteté",
        "Affine les détails flous par la turbulence de l'air.",
    ),
    step(
        6,
        "noise",
        "Réduire le bruit",
        true,
        true,
        "Réduire le bruit",
        "Lisse le grain du fond de ciel sans effacer les détails.",
    ),
    step(
        7,
        "stretch",
        "Étirer",
        false,
        true,
        "Étirer automatiquement",
        "Révèle l'objet : les zones sombres s'éclaircissent, sans brûler les zones claires.",
    ),
    step(
        8,
        "stars",
        "Séparer les étoiles",
        true,
        true,
        "Séparer les étoiles",
        "Met les étoiles de côté pour travailler l'objet seul.",
    ),
    step(
        9,
        "boost",
        "Sublimer l'objet",
        false,
        true,
        "Sublimer l'objet",
        "Renforce le contraste et les couleurs de l'objet.",
    ),
    step(
        10,
        "export",
        "Finaliser et exporter",
        false,
        false,
        "Exporter l'image",
        "Enregistre ton image pour la partager ou l’imprimer.",
    ),
];

/// Étape facultative insérée après le recadrage, même sans logiciel externe.
pub const OPTICS: Step = Step {
    phase: 1,
    ..step(
        11,
        "sharp",
        "Corriger les aberrations",
        true,
        true,
        "Appliquer la correction optique",
        "Corrige les déformations mesurées sur les étoiles avant d’améliorer la netteté.",
    )
};

/// Ajout sans renuméroter la correction optique dans les anciennes recettes.
pub const DUST: Step = Step {
    phase: 1,
    ..step(
        12,
        "dust",
        "Retirer les poussières",
        true,
        true,
        "Examiner les poussières",
        "Recherche les ombres et les halos clairs laissés par les poussières.",
    )
};

/// L'étape de numéro `n`, s'il existe.
pub fn by_number(n: u8) -> Option<&'static Step> {
    STEPS.iter().chain([&DUST, &OPTICS]).find(|s| s.number == n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ten_steps_in_order() {
        assert_eq!(STEPS.len(), 10);
        for (i, s) in STEPS.iter().enumerate() {
            assert_eq!(s.number as usize, i + 1);
        }
        assert_eq!(by_number(7).unwrap().key, "stretch");
        assert_eq!(by_number(7).unwrap().phase, 2);
        assert!(by_number(13).is_none());
        assert_eq!(by_number(12).unwrap().phase, 1);
        assert_eq!(by_number(11).unwrap().phase, 1);
    }

    #[test]
    fn first_and_last_cannot_be_skipped() {
        assert!(!by_number(1).unwrap().skippable);
        assert!(!by_number(10).unwrap().skippable);
        // Les étapes facultatives se passent toujours.
        for s in STEPS.iter().filter(|s| s.optional) {
            assert!(s.skippable);
        }
    }
}
