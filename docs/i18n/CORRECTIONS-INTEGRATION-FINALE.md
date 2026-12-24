# Corrections de la relecture et gel d’intégration

24 décembre 2026. Coordinateur. Ce document qualifie les corrections apportées après les relevés indépendants A2/A8 ; il ne remplace pas leur recette native. Les sources produit sont figées pour le paquet final. Les rapports historiques conservent leurs observations d’origine.

## Relecture A2

Le [rapport linguistique](RELECTURE-LINGUISTIQUE.md) couvre 5 142 entrées au relevé, 77 paires d’articles et 88 constellations. Une clé de contexte d’inventaire a été ajoutée depuis ; les empreintes du relevé ne représentent donc pas le paquet final.

| Observation | Correction intégrée |
|---|---|
| Écriture d’un ou plusieurs en-têtes FITS originaux | Confirmation singulière explicite, résultat 0/1/plusieurs, décompte des écritures réussies inchangé. L’inventaire explique qu’une écriture confirmée modifie les en-têtes ; la garantie sur les originaux pendant l’empilement demeure distincte. |
| FITS présenté comme « archive brute » | « archiver le résultat » / « archive the result » ; format, pixels et action inchangés. |
| Réglages d’empilement présentés comme résultats certains | Quatre titres décrivent les options de correction/rejet activées ou désactivées. La légende invite à comparer le grain, sans promettre une baisse mesurée. |
| Chemins d’aide et précisions pédagogiques | Corrigés par A7 dans les deux corpus : voir [corrections de l’aide](CORRECTIONS-AIDE-RELECTURE.md), avec vérifications et six synonymes de recherche. |
| Fichiers lus | Anglais « Files read · n of total », sans accord sur le mauvais compteur. |
| Nom accessible de série, groupes, mesures, candidats dark et darks classés | Pluriels numériques 0/1/plusieurs. Les formes françaises à zéro restent plurielles, avec variantes exactes lorsque nécessaire. |
| Étoiles fiables et projections | Catalogues et textes de repli Rust accordés, sans toucher les seuils ni les étoiles sélectionnées. |
| Lignes/colonnes, nombre de poses, PSF, étoiles et références Gaia/gradient | Singulier français corrigé, compte des poses transmis comme nombre plutôt que texte. |
| Canaux d’image et réglages par canal | Formulations sans « (s) »/« (aux) » ; détail de repli Rust GHS aligné. |
| Tuile sélectionnée avant calcul | Nom accessible et infobulle « étape actuelle » / « current step ». L’état de calcul réel conserve son intitulé propre. |
| Contributions rejetées | Anglais « rejected samples » ; distinction avec les poses entières écartées. |
| Masters associés et durée écoulée | Anglais sans accord erroné du nom de calibration ; durée française exprimée sans adjectif accordé sur une unité inconnue. |
| Températures | Espace avant °C en anglais, conversions d’affichage de l’inventaire/des darks adaptées à la session ; précision disponible préservée. Aucun nombre machine réécrit. |
| Loupe / protection de zone | Références de l’aide alignées sur les commandes existantes par A7. |

Les corrections précédentes restent actives : distinction échec de copie/échec après copie de variante, variante sans promesse de rejeu, consentement par point de la liste complète, B/V/R photométrique, filtres/noms connus du catalogue localisés uniquement à l’affichage, noms utilisateur et détails historiques conservés. Une désignation libre identique exactement à un nom connu ne peut pas être distinguée de celui-ci dans les anciens paramètres ; la recette reste intacte.

## Recette native A8 : corrections avant paquet final

- Déclinaison, ascension droite, échelle et rotation de l’identification affichées avec le séparateur de la session et la même précision.
- Latitude/déclinaison des constellations : virgule française, point anglais ; données et calcul de hauteur identiques.
- Aide / À propos hors écran à 760 × 540 et texte 130 % : limite de hauteur tenant compte du zoom étendue à tous les dialogues `.external-dialog`. Recontrôle natif confié à A8.
- En-tête d’un seul original FITS : correction du singulier après observation dans le vrai dialogue anglais. Recontrôle final confié à A8 sur copies jetables.
- Mini-wiki inutilisable à 760 × 540 / 130 % : la fiche est désormais positionnée dans la fenêtre sous 1 100 px, avec ses marges et son défilement existants, plutôt que comprimée dans la colonne image. Gel frontend repris après ce correctif CSS ; recontrôle FR/EN et relink demandés à A8.

Avant gel, A8 rapporte déjà : arrêt/reprise réel IC5070 avec FITS historique identique ; passage HelloPhotons → véritable helper Qt FR/EN sur M51 ; refus de sauvegarde éprouvés avec erreur OS ; PNG/FITS NGC et neuf instantanés XISF identiques aux références après réouverture. Seul son rapport final précisera la couverture du paquet reconstruit.

## Vérification du coordinateur

- `npm --prefix app test` : **203 tests réussis**, aucun échec ni test ignoré, après les corrections d’aide et les régressions ciblées.
- `./app/node_modules/.bin/tsc -p app/tsconfig.json --noEmit` : réussi.
- `app/tests/i18n-review-regressions.test.mjs` éprouve la portée et le décompte des écritures FITS, les singuliers/zéros et l’identité numérique des coordonnées dans les deux langues.
- Tests antérieurs de sauvegarde de variante : exécution de la fonction réelle avec refus de première puis seconde écriture.
- Contrôles Rust, construction/signature et essais natifs du paquet final : A8, sans compilation native concurrente du coordinateur.

Aucune installation ni publication autorisée par cette intégration. Les limites de plateformes, dialogues système et lecteurs d’écran devront rester explicites dans le verdict final.

## Recontrôle natif du mini-wiki reçu

A8 ferme le P1 après les quatre combinaisons FR/EN et 100/130 % dans la fenêtre native de 760 × 540 : lecteur de 732 × 512 px, 165 titres et 200 sections sans débordement horizontal. Les photos, formules et solutions, la conservation de la recherche au retour, Tab, Échap/Fermer et la restitution du focus sont contrôlés. Empreintes du projet et de l’image XISF identiques avant/après. Les données des six copies FITS restent identiques et les sauvegardes correspondent aux en-têtes originaux. Le rapport final A8 fera foi pour le paquet exact et les autres limites de recette.

## Clôture de l’intégration

Remise A8 confirmée terminée le 24/12/2026 : [rapport final](REVUE-ET-RECETTE-FINALE.md). Aucun défaut bloquant ouvert sur macOS arm64 testé. Après lecture du rapport, le coordinateur a exécuté `check-final.py`, `compare.py` et `proof.py` : tous réussissent. Les 417 empreintes des sources correspondent au gel et la signature stricte du paquet passe. Le SHA-256 de l’exécutable est `700b6421abce123b48e223110d83055ebb03f866cc8ef8167e03b85e3b4abed2`.

Les lots du plan sont clos pour l’intégration locale, avec les limites documentées par A8 : autres plateformes, VoiceOver non écouté, sélecteurs système non exhaustifs et diffusion non qualifiée. Les commandes applicatives suivent la session ; les ajouts de macOS suivent sa langue. Le MCP est un client séparé en lecture seule : descriptions humaines françaises inchangées, aucune propagation de langue de la fenêtre, protocole et schémas préservés ; aucune couverture anglaise de cette interface séparée n’est revendiquée. Le site et les documents internes restent hors périmètre selon le plan.

Aucune installation, publication, association système, commit ou push effectué pour livrer cette intégration. Les dossiers de preuves sous `target` sont locaux et susceptibles d’être nettoyés ; les rapports et le suivi restent dans le projet.
