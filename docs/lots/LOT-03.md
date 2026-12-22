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
   - en pointillés : la pente visée (presque droite du sommet vers la droite).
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
6. Image **bi-bande** : la case « Étirer chaque couleur séparément » est cochée par défaut (chaque canal a son propre réglage). Sinon, les trois canaux reçoivent la même courbe : les couleurs ne bougent pas.
7. Console technique : les réglages trouvés, le nombre de passes, le temps de calcul.

## Ce qui est construit

### Les équations (`hp-process`, module `ghs`)
- Codées à partir des **équations publiées** par Mike Cranfield et Dave Shelley (documentation publique GHS). **Salle blanche** : on ne lit ni le code du script GHS, ni celui de Siril ou de PixInsight.
- Une famille de courbes selon **b** : logarithmique, exponentielle, hyperbolique, intégrale.
- Autour du point de symétrie (SP), la courbe est la plus raide. LP et HP remplacent la courbe par des segments droits dans les ombres et dans les zones claires.
- Le point noir est appliqué avant la courbe.
- Calcul en parallèle sur tous les cœurs, avec progression et annulation (contrat du lot 1).

### Le réglage automatique
D'après la méthode publiée dans le tutoriel GHS (D. Payne, M. Cranfield), que l'on traduit en règles mesurables :
1. **Point noir** : juste sous le fond de ciel (médiane moins quelques fois le bruit), sans couper de vrais pixels.
2. **Histogramme en échelle log** de l'image.
3. **SP** juste à gauche du sommet de l'histogramme.
4. **Premier passage** avec b élevé. On augmente D (par dichotomie) jusqu'à obtenir une **pente presque droite** du sommet vers la droite, **sans second pic**.
5. **1 ou 2 passes de plus** si le fond reste trop sombre, avec un b plus faible.
- Les critères sont chiffrés (position du sommet, droiture de la pente, absence de second pic) et testés.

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
- Tests du réglage automatique sur trois images de synthèse (galaxie, bi-bande, mono) : sommet bien placé, pente droite, pas de second pic, couleurs gardées quand les canaux sont liés.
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
