# Plan — améliorer la finition après étirement

18 décembre 2026. Plan demandé par Arnaud à partir de la recherche sur la finition narrowband. Palettes HOO/SHO, normalisation des émissions, mélanges Ha/OIII/SII et import de bandes séparées sont reportés. Travaux réalisés le 18 décembre 2026. Voir le [rapport de validation et les décisions](VALIDATION-FINITION-POST-ETIREMENT.md).

## Objectif et périmètre

Améliorer la lisibilité des détails, la propreté des couleurs et le rendu des étoiles en conservant le parcours simple. Les améliorations travaillent sur les images couleur ou monochromes déjà prises en charge, sans supposer la disponibilité de bandes spectrales séparées.

Conserver le réglage de luminosité du ciel de l’étape 7. Ne pas assombrir automatiquement une seconde fois le fond à la finition. Maintenir les choix de moteurs existants, la séparation facultative et le fonctionnement sans moteur stellaire installé.

Le seul travail en amont de l’étirement est un essai technique de séparation des étoiles : il détermine si deux branches indépendantes améliorent la finition et si notre CLI sait les traiter correctement.

## Lot 0 — établir les références

### Travaux

- Conserver les versions actuelles de dirty-helene et NGC 7000 avec leurs recettes, réglages d’affichage, sources et moteurs. Ajouter un cas couleur large bande et un cas monochrome, réels s’ils sont disponibles, synthétiques sinon.
- Définir les mêmes zones de comparaison : ciel, structure diffuse faible, filament, zone lumineuse, étoile brillante et ses ailes.
- Enregistrer les images flottantes utiles ; distinguer mesures sur ces images et rendu d’aperçu quantifié.
- Mesurer le temps de préparation, le coût d’un changement de curseur, la mémoire et la taille des projets.

### Livrable et critères

Un jeu de références reproductible et un rapport avant/après. Une baisse du bruit ne suffit pas à valider un résultat : inspecter les détails et les couleurs, à la même luminosité et au même grossissement. Les anciens fichiers restent intacts.

## Lot 1 — tester l’ordre de séparation des étoiles

### Travaux

Sur une préparation linéaire identique, comparer :

1. GHS puis StarXTerminator, notre parcours actuel.
2. StarXTerminator avant GHS, puis étirements distincts de l’objet et des étoiles.

Vérifier le comportement réel du CLI installé et les métadonnées des échanges XISF ; ne pas supposer que sa prise en charge du linéaire est identique à l’intégration PixInsight. Examiner étoiles résiduelles, petits détails de nébuleuse retirés par erreur, halos, couleurs et hautes lumières.

### Décision à l’issue de l’essai

- Si le fonctionnement et le bénéfice sont confirmés : adopter deux branches pour les nouveaux traitements avec séparation.
- Si le résultat est équivalent ou moins bon : conserver l’ordre actuel et poursuivre les améliorations de finition communes.
- Préserver dans tous les cas l’ancien chemin pour les projets existants et les moteurs non validés sur le linéaire.

### Interface si le nouvel ordre est retenu

Présenter explicitement « Séparer les étoiles » avant « Étirer » dans la phase de révélation. Adapter la progression visuelle ; conserver les identifiants internes des étapes pour les recettes et projets. Étirer expose un réglage simple pour l’objet et, en avancé, celui des étoiles. La séparation reste facultative ; le calcul externe long démarre sur une action explicite.

### Livrable et critères

Un comparatif sur les références et une décision documentée. Ne pas changer le défaut avant d’avoir établi la compatibilité du CLI et un bénéfice observable. La suite doit toujours fonctionner sans séparation.

## Lot 2 — séparer les protections du ciel, des structures et des couleurs

### Travaux

Préparer trois cartes progressives :

- **Ciel à préserver** : limiter les interventions dans les zones sans structure fiable ; permettre à l’utilisateur de protéger une nébulosité diffuse prise pour du ciel.
- **Structures crédibles** : mesurer leur présence à plusieurs échelles, au-delà d’un simple seuil de luminosité.
- **Couleurs crédibles** : limiter le renforcement de chroma là où les variations semblent dominées par le bruit. Cette confiance est une estimation, pas une identification des gaz.

Réutiliser le checkpoint linéaire quand il est disponible et aligné ; prévoir une estimation sur l’image étirée sinon. Séparer les mesures des modifications de pixels. Produire des cartes continues, avec marges suffisantes et coordonnées communes à l’image entière, pour éviter des raccords de tuiles.

### Interface

Conserver le curseur principal Saturation. Ajouter en avancé « Protection du bruit coloré » et une vue de diagnostic des zones protégées. Proposition prudente et protection désactivable pour comparer. Aucun nouveau débruitage global imposé.

### Livrable et critères

La saturation ne renforce pas sensiblement les taches colorées du ciel ; les structures faibles connues restent visibles. Tester les masques sur des structures synthétiques connues pour vérifier qu’ils ne confondent pas systématiquement faible signal et bruit. Pas de rectangles ou de transitions brusques ajoutés.

## Lot 3 — améliorer le contraste des structures

### Travaux

- Conserver le moteur multiéchelle existant.
- Utiliser la confiance structurelle du lot 2 pour doser les corrections à chaque échelle.
- Distinguer filaments et grandes structures, avec limites sur les corrections pour réduire les liserés sombres et les halos.
- Adapter la proposition à la présence de détails et au bruit mesuré, en conservant une possibilité de régler librement l’intensité.
- Garder le fonctionnement monochrome et la cohérence aperçu/calcul pleine résolution.

### Interface

Un seul curseur de contraste local dans le parcours simple. Deux dosages avancés, « Filaments » et « Structures larges », définissent son action. Ne pas cumuler un nouveau contraste par défaut avec l’ancien : remplacer le réglage appliqué depuis sa source conservée.

### Livrable et critères

Les filaments gagnent en lisibilité sans rendre le ciel granuleux ni créer de contours sombres. Comparaisons à petite et grande échelle, avec et sans étoiles. À paramètres neutres, les pixels de l’image source restent inchangés.

## Lot 4 — finir et réintégrer les étoiles

### Travaux

- Conserver le réglage simple « Quantité d’étoiles » et le réglage de taille existant.
- Ajouter en avancé luminosité et saturation propres aux étoiles, appliquées uniquement à leur branche.
- Remplacer la réduction de taille en croix par une réduction progressive adaptée aux profils, protégeant ailes, petites étoiles et couleurs. Le traitement ne doit pas créer de nouvelles étoiles.
- Étudier ensuite une atténuation locale modérée des halos, désactivée par défaut jusqu’à validation. Les zones de nébulosité voisines ne doivent pas être effacées.
- Conserver la recomposition additive avec résidus signés pour les projets existants. Toute autre méthode exige ses propres calques, sa recette et ses tests ; ne pas substituer directement un mode écran aux calques actuels.

### Interface et emplacement

Regrouper les réglages d’étoiles dans une rubrique accessible depuis la finition et la finalisation. Une seule source de paramètres alimente les deux vues, l’aperçu et l’export ; aucun réglage divergent entre les étapes 9 et 10.

### Livrable et critères

Aperçu automatique de la recomposition dès qu’un réglage change. Export conforme aux paramètres affichés. À quantité/taille 100 % et réglages neutres, retrouver la référence selon le contrat du mode de recomposition ; conserver notamment le retour exact actuel pour les anciennes recettes. Les étoiles écrêtées ne sont pas présentées comme réparées par une hausse de saturation.

## Lot 5 — intégration, compatibilité et validation

### Parcours commun

Aperçu → comparer/ajuster → Appliquer → Étape suivante. Le résultat reste affiché après application, et la coche verte signifie « appliqué ». Aucun passage automatique après un traitement d’image. Une navigation avec brouillon suit le choix explicite déjà prévu, et conserve le brouillon.

### Données et performances

- Versionner les nouveaux réglages. L’absence de ces réglages dans une ancienne recette conserve le chemin et le rendu antérieurs.
- Repartir de la source de l’étape pour chaque ajustement ; éviter les applications cumulatives accidentelles.
- Partager les images et cartes communes plutôt que multiplier les copies pleine résolution.
- Indexer les caches par source, version du traitement, moteur et paramètres. Respecter les limites mémoire ; conserver les réglages quand un aperçu doit être évincé.
- Garder les caches d’aperçu pendant la session. Enregistrer dans le projet les données nécessaires à son résultat appliqué et à sa réouverture ; ne pas ajouter tous les aperçus expérimentés.
- Annulation et réponses périmées : un ancien calcul ne remplace jamais le dernier réglage demandé.

### Vérifications finales

Tests ciblés sur masques, profils stellaires, recomposition et sérialisation ; parcours natif avec réglage, aperçu, application, navigation, ajustement d’ancienne étape en variante et réouverture du projet. Vérifier les exports PNG et flottants, sans signature ou annotation qui gênerait les comparaisons. Contrôler les cas sans SXT/StarNet et les projets avec séparation déjà enregistrée.

Fournir un résultat et un comparatif sur dirty-helene et NGC 7000 avant la mise à jour locale. Publier ou distribuer reste hors du périmètre de ce plan.

## Ordre d’exécution

Références → essai de séparation → protections distinctes → contraste → finition des étoiles → intégration et validation finale.

L’essai de séparation détermine l’architecture des branches, mais les lots protections et contraste restent applicables quel que soit son résultat. La correction spécifique des halos et une nouvelle recomposition sont des extensions conditionnelles ; elles ne doivent pas retarder la livraison des améliorations déjà démontrées.

## Hors périmètre

Palettes et remappages HOO/SHO, normalisation entre émissions, création d’une luminance à partir des gaz, import de masters séparés ou d’étoiles RGB, restitution supposée de couleurs physiques absentes des données. Recherche complémentaire et détails des constats : [étude initiale](NARROWBAND-POST-ETIREMENT.md).
