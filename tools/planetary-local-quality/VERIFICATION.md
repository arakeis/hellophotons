# Vérifications — 1 janvier 2027

Résultats obtenus sur la branche expérimentale avant fusion.

- 41 tests `hp-planetary` réussis avec la fonctionnalité expérimentale ; trois
  essais de corpus et un microbenchmark ignorés par défaut. Les quinze scénarios
  réels ont été calculés explicitement dans le banc de comparaison.
- 353 tests d’interface réussis, dont préférence absente/invalide, activation,
  désactivation, réouverture et refus de stockage. Catalogues FR/EN vérifiés.
- Test natif ciblé du raccordement réussi : vraies piles et PNG décodables,
  exclusions et annulation. Aucun remplacement du cache de la pile enregistrable.
- Compilation web et binaire natif réussies. Clippy Rust 1.101 strict réussi
  pour l’app et le moteur, toutes cibles de compilation/tests locales.
- Deux parcours dans la vraie WebView Tauri : Jupiter en français, Saturne en
  anglais, chacun sur son extrait réel de 1 200 images. Profils WebKit neufs ;
  aucune préférence de l’utilisateur modifiée.

Les deux parcours vérifient l’absence d’action multizone au départ, l’activation
par la case des réglages, un calcul réel, les contours aux dimensions retournées,
la sélection au clavier et sa mise au premier plan, puis la désactivation.
Ils vérifient ensuite la conservation du résultat global épinglé, son
**enregistrement, sa lecture hors vidéo et sa reprise avec les réglages**.
Jupiter : 97 zones de 24/40/64 px après exclusion manuelle de la première image.
Saturne : 46 zones de 24/40 px. Les 95 zones Jupiter du banc sans exclusion ne
sont pas attendues dans le scénario qui modifie la référence.

Rapports locaux exclus de Git :
`experiments/local-quality/native-checks/{fr,en}.json` et journaux associés.
Les projets de contrôle restent dans les sous-dossiers de cette expérience.
Le test final ciblé confirme aussi qu’une exclusion ne promeut pas des images
globales supplémentaires et que le témoin global reste identique bit à bit.

## Limites de livraison

Le grand écran d’inspection détaillée des sélections reste une **maquette à
valider**. L’app expérimentale expose une comparaison plus petite dans son
parcours existant. L’essai multizone n’est ni exportable comme pile finale ni
reprenable dans une séance v1 ; cette limite est affichée près de l’action et
dans les réglages. La qualification des cinq
captures indépendantes [requise pour le défaut](ACTIVATION.md) reste à réaliser.
