# Ajouter une calibration après une première somme

Étude du 31 décembre 2026, sur le code local courant. Aucune modification du moteur. La réutilisation proposée des transformations reste à qualifier sur de vraies séries ; aucun gain de temps n’est mesuré ici.

## Réponse

Non, tout le travail précédent ne devient pas inutile. Il faut distinguer les fichiers d’origine, les choix de l’utilisateur, les informations géométriques et les images intermédiaires calculées.

Ajouter des fichiers ne devrait déclencher aucun calcul de pixels tant qu’ils ne sont pas associés et que l’utilisateur n’a pas lancé la reprise. Un master ajouté sans changement de calibration effective ne devrait rien invalider. Le code actuel relit néanmoins l’inventaire et efface la préparation en mémoire à chaque import.

Si une nouvelle calibration est effectivement appliquée aux lights, leurs pixels changent avant le dématriçage et le rééchantillonnage. Il faut refaire les images qui en dépendent. Les transformations d’alignement constituent une possibilité de réutilisation distincte, sous contrôle.

## Dépendances réelles du moteur

```text
Darks bruts ───────── médiane par pixel ─────────── master dark
Bias bruts ────────── médiane par pixel ─────────── master bias
Dark-flats bruts ──── médiane par pixel ─────────── master dark-flat

Flats bruts
  → soustraction du master dark-flat, sinon du master bias, si fourni
  → normalisation de chaque flat (par phase de Bayer sur une mosaïque)
  → médiane par pixel → normalisation du master flat

Lights brutes
  → soustraction du master dark, sinon du master bias
  → division par le master flat normalisé, si fourni
  ├─ mesures d’étoiles, du bruit, du fond
  │   → référence → transformations + gains photométriques + poids + champ
  └─ détection/correction des pixels défectueux si activée
      → dématriçage si mosaïque Bayer
      → application des transformations et normalisation photométrique
      → intégration, rejet des pixels, comparaisons, vérification du FITS
```

La mesure géométrique est faite sur les données calibrées, avant le dématriçage RVB complet dans ce moteur. Ne pas déduire l’ordre exact des calculs de l’ordre simplifié des écrans.

Les images de calibration ne sont pas alignées sur les étoiles et ne sont pas dématricées pour fabriquer les masters. Il faut conserver leurs coordonnées capteur. Un master existant entre directement dans la calibration ; le moteur ne le combine pas à nouveau. Un master flat est déjà préparé : pas de deuxième correction par un bias ou un dark-flat.

Sources locales : `calibration.rs`, `Calibrations::build`, `master`, `combine_masters`, `normalize_flat` ; `integrate.rs`, `Plan::compute`, `repaired`, `develop`, `project`, `Plan::stack`.

## Ce qui peut rester, ce qui doit être repris

| Élément | Après changement effectif de calibration |
|---|---|
| Lights originales, métadonnées indépendantes des pixels | À conserver. Une empreinte permet de vérifier que la source est inchangée. |
| Choix de cible, groupes, exclusions manuelles, réglages d’intégration | À conserver tant qu’ils restent compatibles. Les échecs automatiques d’alignement méritent une nouvelle tentative. |
| Première somme et son bilan | À conserver comme version précédente, avec leurs propres associations. |
| Masters de calibration inchangés | Réutilisables après vérification. Créer uniquement les masters manquants ou dont une dépendance a changé. |
| Mesures sur les images brutes originales | Réutilisables pour l’inventaire si sources et algorithme inchangés. L’inventaire actuel les refait. |
| Pixels calibrés des groupes concernés | À recalculer depuis les lights originales. |
| Mesures de bruit, fond, flux, largeur et positions stellaires sur les poses recalibrées | À réévaluer : soustraction et division changent le signal et peuvent modifier les détections et les centroïdes. |
| Transformations géométriques précédentes | Candidates à une réutilisation contrôlée. La calibration ne déplace pas physiquement le ciel, mais elle peut corriger des erreurs de mesure antérieures. |
| Gains photométriques, normalisation et poids | À réévaluer pour les dépendances concernées, même si une transformation géométrique est conservée. |
| Correction des pixels défectueux | À réévaluer : elle dépend des images calibrées et, dans ce moteur, d’une recherche commune entre plusieurs poses/groupes. |
| Images dématricées des poses modifiées | À recalculer : leur entrée est la mosaïque calibrée et corrigée. Pas de dématriçage pour une source mono ou déjà RVB. |
| Images déjà projetées/recalées des poses modifiées | À recréer avec les nouveaux pixels, même si la même transformation est réutilisée. |
| Intégration, rejets, diagnostics et FITS final | À refaire pour chaque somme affectée. Les valeurs, poids et décisions de rejet peuvent changer. |

### Pourquoi le dématriçage doit repartir de la calibration

Avec un flat spatialement variable, diviser puis interpoler n’équivaut pas à interpoler puis diviser. Exemple pédagogique sur deux voisins d’une couleur : valeurs 100 et 20, flat normalisé localement à 2 et 1. La moyenne des valeurs corrigées vaut `(100/2 + 20/1)/2 = 35`. Le rapport des moyennes vaut `((100+20)/2)/((2+1)/2) = 40`. Ce sont des valeurs illustratives, pas des mesures du moteur.

Pour une soustraction seule et une interpolation strictement linéaire à support fixe, on peut écrire une identité de linéarité. Cela ne justifie pas un raccourci général ici : réparation des pixels, valeurs invalides, normalisation et arrondis interviennent. Une éventuelle voie optimisée devrait être spécifiquement démontrée et comparée au recalcul de référence. Elle n’est pas proposée pour ce premier parcours.

### Pourquoi l’alignement est un cas différent

L’alignement recouvre le calcul d’une transformation (translation, rotation, échelle) puis son application aux pixels. La distinction existe dans le code : `Registration::transform` et `project`.

Les anciennes transformations peuvent servir de point de départ si les sources, les coordonnées capteur, la référence et le modèle géométrique sont inchangés. Il faut les contrôler sur les nouvelles étoiles détectées, avec des correspondances indépendantes et une couverture suffisante, puis réajuster ou refaire l’appariement si nécessaire. Conserver une géométrie plausible sans contrôle risquerait de conserver une erreur provoquée par des pixels chauds ou un fond mal mesuré.

Le moteur actuel regroupe dans `Registration` la transformation, le gain photométrique et les diagnostics. Il faut les séparer dans la gestion des dépendances : conserver une transformation ne permet pas de conserver automatiquement le gain, le bruit ou le poids.

Une réutilisation contrôlée peut donner un alignement scientifiquement acceptable sans reproduire exactement la transformation qu’aurait trouvée une recherche complète. Il faudra définir et vérifier le contrat souhaité avant l’implémentation. Ne pas promettre une identité des pixels avec un recalcul complet si la géométrie est différente.

## Comportement actuel des caches

- `stacking.ts::scan` relit anciennes et nouvelles sources ainsi que la bibliothèque, efface le périmètre sélectionné, puis appelle `invalidate`. Ce dernier vide `prepared` mais conserve les bilans.
- `inventory.rs::scan/inspect_bytes` relit les FITS et mesure leurs pixels sans cache d’inventaire.
- `calibration.rs::master` possède déjà un cache persistant de masters, fondé sur les sources et leur correction. Une correction des flats modifiée change leur master. Un dark des lights ajouté ne modifie pas à lui seul un master flat.
- `integrate.rs::compute` conserve les catalogues dans `.hp-stack/mesures`, avec une clé qui inclut la calibration du groupe et la description de la pose. Les catalogues d’un groupe inchangé peuvent donc rester réutilisables. Les transformations sont toutefois recalculées à chaque préparation, même quand les catalogues sont relus du cache.
- La clé des projections est celle du plan complet (`groups`, `reference`, `settings`, version du moteur). Un groupe modifié change le répertoire de toutes les projections de ce plan. Il n’existe pas de cache autonome des images dématricées.
- `Plan::run_with` appelle `compute` à nouveau après une préparation détaillée. Les catalogues peuvent être réutilisés, mais la recherche des transformations est de nouveau exécutée.
- Le mode économique libère les projections après vérification du résultat ; leur absence n’est pas une perte du FITS final ni des masters.

### Attention aux groupes non modifiés

Une nuit non recalibrée n’est pas automatiquement indépendante de la nuit modifiée. Si elles alimentent une même somme, la référence, les gains, le champ maximal et la recherche commune des défauts peuvent créer des dépendances partagées. Conserver des pixels projetés d’un groupe inchangé exige que ces dépendances soient également inchangées. En revanche, des sommes indépendantes dont aucun entrant effectif n’a changé devraient être conservées sans nouveau calcul.

## Proposition de reprise

1. Importer les nouvelles calibrations sans perdre la sélection ni les choix existants. Séparer « fichiers ajoutés » et « calibration effective modifiée ».
2. Construire/charger les masters nécessaires. Pour les flats bruts, montrer aussi leur éventuel bias ou dark-flat, leur normalisation et leur combinaison.
3. Calculer les dépendances par groupe et par somme avant de lancer les calculs de lights. Afficher « conservé », « à créer », « à refaire » ; ne pas annoncer un alignement conservé avant un contrôle réel.
4. Première intégration possible avec les mécanismes actuels : réutiliser les masters et les catalogues non affectés, refaire explicitement les opérations du plan modifié, conserver l’ancienne somme. Éviter la réanalyse de l’inventaire inchangé constitue une optimisation distincte.
5. Optimisation ultérieure : cache géométrique séparé et contrôle des transformations précédentes sur les images recalibrées. Recréer ensuite dématriçage et projections nécessaires ; recalculer gains, normalisation et poids concernés.

Libellé actuel honnête dans la maquette : « Calibration et dématriçage à refaire ; alignement recalculé par le moteur actuel ; nouvelle somme. » Une future réutilisation de la géométrie doit rester présentée comme une piste tant qu’elle n’est pas intégrée et contrôlée.

## Qualification à réaliser avant une optimisation

Deux vérifications natives ciblées effectuées pendant l’étude réussissent : `tests::dark_flat_bias_and_master_reuse` et `integrate::tests::bayer_matches_the_full_window_at_every_phase_and_border`. Elles couvrent la préparation/correction des masters et leur relecture, ainsi que le dématriçage aux différentes phases et bordures, pas une réutilisation de la géométrie après nouvelle calibration.

Comparer à un recalcul complet : lights seules puis darks, puis flats préparés, puis flats bruts avec bias ou dark-flats. Inclure une référence recalibrée, une seule nuit modifiée, plusieurs sommes indépendantes, une pose précédemment refusée, des pixels chauds, des valeurs invalides et une mosaïque Bayer. Vérifier les correspondances de contrôle, le champ, les gains, les poids, les rejets et les pixels finaux. Tester avec et sans temporaires conservés. Les seuils de la réutilisation géométrique restent à définir à partir de ces essais.

## Documentation publique consultée

Documentation uniquement, aucun code tiers consulté :

- [Siril — Calibration](https://siril.readthedocs.io/en/stable/preprocessing/calibration.html) : préparation des masters, calibration et dématriçage.
- [Siril — Registration](https://siril.readthedocs.io/en/stable/preprocessing/registration.html) : détection, calcul des transformations et application aux pixels sont des opérations distinctes.

Ces références étayent les principes ; les observations sur les caches et les possibilités non encore implémentées viennent de l’audit du code HelloPhotons.
