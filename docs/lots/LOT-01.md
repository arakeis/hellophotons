# Lot 1 · Socle de l'appli

> Jalon A · mini-plan **validé** le 16/12/2026 · **codé** · démo du 16/12/2026 : étapes 1 et 7 OK, retour pris en compte · **validé** le 17/12/2026.

## But

Transformer le prototype en vraie appli : l'écran validé dans les mockups, et la mécanique commune à toutes les étapes (lancer un traitement, voir la progression, annuler, passer, historique).

Aucun vrai traitement dans ce lot. Pour tester la mécanique, l'étape 7 utilise provisoirement l'étirement d'affichage du prototype. Il sera remplacé par le GHS au lot 3.

## Ce que tu verras à la démo

1. L'écran en trois colonnes, fidèle aux mockups (thème sombre).
2. À gauche : les deux phases, les 10 tuiles d'étapes avec leur état, l'historique (le plus récent en haut).
3. Au centre : la visionneuse du prototype, le comparateur à curseur, l'image ajustée à la zone.
4. À droite : le panneau de l'étape choisie (titre, phrase, diagnostic, bouton principal, « Passer », options avancées repliées).
5. Ouvrir un FITS. Aller à l'étape 7. Cliquer : le bouton passe « en cours » avec la progression, puis « appliqué ». Une ligne s'ajoute à l'historique.
6. Bouton « Annuler » pendant le calcul. « Passer » sur une étape : tuile en pointillés et ligne dans l'historique.
7. Panneau de gauche redimensionnable (taille mémorisée). Touche **F** : image en plein écran.

## Ce qui est construit

### Moteur (Rust)
- `hp-core` :
  - contrat `Process` (identifiant, conseil, réglages par défaut, calcul) ;
  - `Advice` : recommandé, disponible ou indisponible, avec la phrase et le diagnostic ;
  - `Job` : progression en pourcentage et annulation ;
  - `Recipe` : la liste des actions (appliquée ou passée, réglages, heure), enregistrable en JSON.
- `hp-process` (nouveau) : le registre des traitements et l'étirement provisoire.

### Application (Tauri)
- État du projet : image d'origine, image courante, recette.
- Commandes : ouvrir, conseil d'une étape, lancer, annuler, passer.
- Progression envoyée à l'interface pendant le calcul, sans bloquer l'écran.

### Interface (TypeScript)
- Composants web, un par élément des mockups : tuile d'étape, bouton à états, panneau d'étape, historique, visionneuse.
- Une seule feuille de couleurs, reprise des mockups : une couleur et une icône par état.

## Hors du lot
- Les vrais traitements (lots 2 à 11).
- Le mini-wiki et les infobulles (lot 9).
- « Revenir ici » dans l'historique et l'enregistrement du projet (lot 18).

## Comment on vérifie
- Tests du moteur : recette (ajout, passage, JSON), annulation d'un calcul, registre des étapes.
- Intégration continue verte sur macOS, Windows et Linux.
- Mesure : le prototype reste aussi fluide (test automatique conservé).
- Démo sur ton Mac.

## Fiche pédagogique du lot
« Comment l'appli lance un traitement » : le contrat `Process` comme une interface PHP, le calcul dans un fil séparé, la progression et l'annulation. Avec un petit exercice : écrire un traitement « inverser l'image ».

## Taille
L (le plus gros lot du jalon A).

## Bilan (16/12/2026)

- Fait : tout le contenu prévu. 34 tests du moteur, intégration continue, licences vérifiées.
- Fiche pédagogique : [docs/fiches/01-lancer-un-traitement.md](../fiches/01-lancer-un-traitement.md).
- Comparateur : après l'étirement, le côté « Avant » montre l'image linéaire telle quelle (presque noire), pour voir ce que l'étape a révélé.
- Test automatique : il joue maintenant aussi l'étape 7 (mesure « clic → image à l'écran »).
- Mesures dans le conteneur (sans carte graphique, version de développement) : 53 images/s, étape 7 en 0,85 s, 990 Mo (deux images gardées en mémoire pour le comparateur).

## Retour de démo (16/12/2026)

- Constat d'Arnaud : à l'ouverture, l'image était éclaircie à l'écran sans le dire. Le comparateur de l'étape 7 donnait alors l'impression que l'étirement assombrissait l'image.
- Correction : en phase 1, un badge « Prévisualisation » est affiché sur l'image. Un clic montre l'image réelle (presque noire), un second clic revient à l'aperçu. Le badge disparaît une fois l'image étirée.
- Le diagnostic de l'étape 7 le rappelle : « jusqu'ici, tu voyais une prévisualisation éclaircie ».
- Comparateur de l'étape 7 : libellés « Avant : non étirée » et « Après : étirée ».
