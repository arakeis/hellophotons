# Lot 3 · Étape 7 · Étirer (GHS automatique)

> Jalon A · mini-plan **validé** le 17/12/2026 · **validé** en démo le 17/12/2026.

## But

Remplacer l'étirement provisoire du lot 1 par le vrai **étirement hyperbolique généralisé (GHS)**, réglé automatiquement.
L'utilisateur clique sur « Étirer automatiquement » et obtient une image bien étirée du premier coup.
Les réglages GHS restent visibles et modifiables dans les options avancées (mockup 7).

## Ce que tu verras à la démo

1. À l'étape 7, un **histogramme en échelle logarithmique** sous la phrase d'explication :
   - en gris : l'image avant (linéaire) ;
   - en bleu : l'image après ;
   - en orange : la courbe appliquée ;
   - en pointillés : un repère de pente ; il ne pilote pas le réglage automatique.
2. « Étirer automatiquement » : l'appli trouve les réglages, étire, et le comparateur montre « non étirée » / « étirée ».
3. Options avancées, avec les noms en français et la lettre GHS entre parenthèses :
   - Force de l'étirement (D) ;
   - Point de symétrie (SP) ;
   - Concentration autour du point (b) ;
   - Protection des ombres (LP) ;
   - Protection des zones claires (HP) ;
   - Point noir.
4. Quand tu bouges un curseur, l'image et l'histogramme se mettent à jour **en direct** sur l'aperçu. Le calcul en pleine taille se fait au clic sur « Appliquer ».
5. Le **type d'objet** (lot 2) change les réglages de départ :
   - galaxie : on protège le cœur brillant (HP plus bas) ;
   - nébuleuse : on pousse davantage les zones faibles ;
   - amas : on garde les étoiles fines (étirement plus doux).
6. Image **bi-bande** : la case « Étirer chaque couleur séparément » est cochée par défaut (chaque canal a son propre réglage). Sinon, la courbe GHS est commune mais les points noirs peuvent différer par canal pour neutraliser le fond ; ne pas promettre une conservation exacte des rapports de couleur.
7. Console technique : les réglages trouvés, le nombre de passes, le temps de calcul.

## Ce qui est construit

### Les équations (`hp-process`, module `ghs`)
- Codées à partir des **équations de la documentation publique GHS**, section [Transformation equations](https://www.ghsastro.co.uk/doc/tools/GeneralizedHyperbolicStretch/GeneralizedHyperbolicStretch.html). Dave Payne a proposé la méthode ; Mike Cranfield l’a rejoint pour développer le script. [Historique officiel](https://ghsastro.co.uk/information/). **Salle blanche** : on ne lit ni le code du script GHS, ni celui de Siril ou de PixInsight.
- Une famille de courbes selon **b** : logarithmique, exponentielle, hyperbolique, intégrale.
- Autour du point de symétrie (SP), la courbe est la plus raide. LP et HP remplacent la courbe par des segments droits dans les ombres et dans les zones claires.
- Le point noir est appliqué avant la courbe.
- Calcul en parallèle sur tous les cœurs, avec progression et annulation (contrat du lot 1).

### Le réglage automatique
Automatisation HelloPhotons inspirée du [tutoriel GHS de David Payne](https://siril.org/fr/tutorials/ghs/), distincte des équations publiées. État du code au 1er janvier 2027 :
1. **Mesure** : médiane et dispersion absolue médiane sur un échantillon régulier des pixels. Cette médiane peut appartenir à l’objet ; elle n’est pas une mesure garantie du ciel.
2. **Point noir** : médiane moins 2,8 fois la dispersion estimée, plafonné strictement sous le centile 0,1 % des valeurs finies ; nul si la dispersion est nulle. Cela limite la coupe sans garantir la conservation de chaque pixel faible.
3. **SP** : médiane après point noir moins un multiple de la dispersion, selon le type d’objet.
4. **Force** : recherche par 60 dichotomies pour amener le niveau mesuré à une cible interne : 0,18 galaxie, 0,22 nébuleuse, 0,15 amas, 0,20 objet inconnu. `b` et HP sont également choisis selon l’objet.
5. **Seconde passe éventuelle** : si le niveau atteint reste sous 80 % de la cible, ajout d’une seule passe avec `b = 2`. Il n’y a pas de recherche de pente droite ni de détection de second pic.
6. **Canaux liés** : la courbe GHS est commune, mais les points noirs peuvent différer par canal pour neutraliser le fond. Leur plafonnement utilise un décalage commun. Sans liaison, le réglage est calculé par canal.

**Image témoin, depuis le 2 janvier 2027.** Après le débruitage HelloPhotons version 2, les réglages proposés se mesurent sur l’image d’avant l’étape 6, passée dans le débruitage version 1 à l’intensité choisie, sans dépasser l’intensité proposée. La courbe est ensuite appliquée à l’image nettoyée. Sans cela, moins il reste de grain, plus le point noir remonte et plus l’image durcit. NoiseXTerminator, GraXpert, les anciens projets et une image importée déjà débruitée gardent la mesure directe. Les réglages enregistrés dans une recette ne changent pas. Voir le [plan des points noirs](../PLAN-POINTS-NOIRS.md).

L’ajustement de luminosité du ciel vient ensuite et reste distinct du réglage GHS. Voir les [sources et adaptations](../REFERENCES-SCIENTIFIQUES.md#ghs).

### L'histogramme (`hp-analyze`)
- Histogramme rapide (1 pixel sur N), 512 cases, en échelle log, par canal et pour la luminance.
- Renvoyé à l'interface en octets bruts, dessiné dans un petit canvas.

### Application
- Le traitement `ghs` remplace `stretch.provisoire` dans le registre de l'étape 7.
- Aperçu en direct : la courbe est appliquée à l'image réduite déjà affichée (pyramide), sans recalculer la pleine taille.
- Les réglages appliqués sont enregistrés dans la recette (on pourra rejouer le traitement).

## Hors du lot
- « Modifier la courbe à la main » (points sur la courbe) : plus tard.
- Étirement par masque ou par zones : étape 9.
- Séparation des étoiles avant l'étirement : lot 14.

## Comment on vérifie
- Tests des équations : la courbe vaut 0 en 0 et 1 en 1, elle monte toujours, elle est la plus raide en SP, chaque valeur de b donne la bonne forme, LP et HP donnent des segments droits.
- Tests du réglage automatique : cibles par objet, plafonnement du point noir, canaux liés ou indépendants et comportement des fonds nuls. Un test contrôle aussi la forme de l’histogramme après traitement sur trois synthèses ; ces mesures ne pilotent pas le réglage et ne garantissent pas la même forme sur tout champ.
- Temps de calcul : moins de 2 s pour une image de 6 000 × 4 000 sur ton Mac.
- Intégration continue verte, licences vérifiées.
- Démo sur ton Mac avec ton vrai FITS, comparée à ce que tu obtiens d'habitude.

## Fiche pédagogique du lot
« L'étirement hyperbolique généralisé (GHS) » :
- intuition : pourquoi une image astro sort presque noire, et pourquoi on éclaircit surtout les zones sombres ;
- visuel : la courbe et l'histogramme, avant et après ;
- maths pas à pas : la fonction logarithme et l'hyperbole, le rôle de D, b, SP, LP, HP, calculés à la main sur quelques valeurs ;
- pseudo-code, code commenté, parallèle PHP ;
- exercice : prévoir l'effet d'un SP mal placé.

## Ce qu'il me faut
- L'accès au site de documentation GHS (ghsastro.co.uk) depuis mon environnement, pour lire les équations publiées. Je te le demanderai au moment de coder.

## Taille
L.

## Bilan du codage (17/12/2026)
- **Équations** (`hp-process/src/ghs.rs`) : `GhsCurve` (D = e^force − 1, cinq formes selon b, symétrie autour de SP, droites sous LP et au-dessus de HP, normalisation), calculs en `f64`. L'étirement provisoire du lot 1 est supprimé.
- **Réglage auto** : point noir = fond − 2,8 × bruit, SP juste à gauche du sommet, b élevé, D trouvé par dichotomie pour amener le fond à la cible du type d'objet (galaxie 0,18, nébuleuse 0,22, amas 0,15), second passage si besoin. Canaux liés en couleur classique, séparés en bi-bande.
- **Histogramme** (`hp-analyze/src/histogram.rs`) : comptage, forme (sommet, rectitude de la pente en échelle log, second pic).
- **Aperçu en direct** : le moteur renvoie la courbe (65 536 points) ; l'écran l'utilise comme table de correspondance, sans recalculer l'image. Commandes `preview_step` et `clear_preview`.
- **Panneau de l'étape 7** : histogramme avant/après en échelle log avec la courbe et la pente visée, phrase sur la forme ; options avancées avec les six curseurs (D, SP, b, LP, HP, point noir), case « Étirer chaque couleur séparément », bouton « Revenir aux réglages automatiques ». Termes ajoutés au dictionnaire : histogramme, échelle logarithmique, GHS.
- **Tests** : 18 tests GHS (forme des courbes, continuité, symétrie, cible atteinte par type d'objet, histogramme sans second pic sur les trois images de test, bi-bande, aperçu = calcul réel, annulation), 3 tests d'histogramme.
- **Fiche** : [03-etirement-ghs.md](../fiches/03-etirement-ghs.md).

## Retour de démo (17/12/2026)
- Sur un vrai fichier (NGC 7023), l'aperçu GHS et le résultat viraient au bleu, alors que la prévisualisation de départ était neutre.
- Cause : en canaux liés, un seul point noir pour les trois canaux. La dominante du fond, petite avant l'étirement, devient très visible après.
- Correction : un point noir par canal, qui amène les trois fonds au même niveau (neutralisation du fond) ; la courbe reste commune. Le curseur « Point noir » décale les trois ensemble. Tests ajoutés : fond neutre après étirement sur une image à dominante bleue, même courbe au-dessus du fond.
- Image ajustée à la zone : quand la zone change de taille (fenêtre agrandie, grand écran, panneau déplacé), l'image s'y réajuste tant que l'utilisateur n'a ni zoomé ni déplacé l'image. Sinon, le même point reste au centre.
- Étape 7 faite : l'histogramme et les réglages GHS restent visibles (mockup 7). Un changement de réglage montre l'aperçu, et le bouton devient « Appliquer les nouveaux réglages ». L'étape repart alors de l'image d'avant (non étirée) et remplace l'étirement ; l'historique note « réglages ajustés ». Possible tant que l'étape 7 est la dernière action. Test ajouté côté projet.
- Avant / après à la demande : après un traitement, l'image traitée s'affiche seule. Le bouton « Avant / après » (touche C) ouvre le comparateur à curseur.
- Comparaison de l’étirement. Les titres « Avant » et « Après » restent sur l’image. À l’étirement automatique, les sous-titres opposent « Image avant étirement » et « Étirement automatique ». Dès qu’un réglage avancé est modifié, le comparateur affiche « Étirement automatique » à gauche et « Étirement personnalisé » à droite, sur la même image de départ. Le bouton « Revenir aux réglages automatiques » remet la comparaison initiale.
- Icône validée par Arnaud (vue dans le Dock avec `npx tauri build --bundles app`).
