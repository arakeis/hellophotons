# Étape 2 bis · Forme des étoiles en bord de champ

## Constat sur NGC 7023

La capture du 21 décembre 2026 correspond au coin inférieur droit du master RGB
de 180 s. Le recadrage automatique commence à (3, 6) et conserve 4 122 × 2 793
pixels. La V5 retrouve les 1 877 références et les 17 profils affinés affichés
à l’écran. Aucun profil n’est admis pour la reconstruction par PSF locale.
Sur plusieurs étoiles isolées, une extension latérale reste visible.

## Correction

La recette `optics.integrated.v6` mesure la déformation qui reste après la V5.
La règle de sélection exige au moins huit étoiles voisines à moins de 192 pixels,
une direction d’allongement commune et un accord de la cible avec cette direction.
La cible est exclue du calcul de l’accord local.

Sur chaque profil admissible, le moteur mesure le signal dans 16 directions à
distance égale du barycentre. Il redistribue une partie des excès vers les
déficits en équilibrant les flux retirés et ajoutés séparément pour chaque
canal. La zone corrigée s’arrête à sept pixels au maximum. Le bord est progressif.
Un deuxième pic significatif dans une seule couleur suffit à refuser la correction.
Deux disques d’écriture ne se recouvrent pas. Les fenêtres avec un pixel
invalide ou saturé sont exclues.

Le moteur contrôle les moments du signal au-dessus du fond. Il exige une baisse
d’au moins 10 % de l’allongement du canal de référence. Sur chaque canal il
limite le déplacement du barycentre à 0,3 pixel et la hausse de la somme des
variances à 7 %. Ces contrôles ne garantissent pas une largeur à mi-hauteur
constante. Les recettes V5 gardent leur ancien calcul au rejeu.

## Contrôle sur la zone signalée

La passe supplémentaire retient 1 148 étoiles sur le champ. Elle modifie
1,14 % des positions de l’image. Pour évaluer le cœur indépendamment des moments
du moteur, on ajuste une gaussienne elliptique robuste sur la moyenne RVB dans
un rayon de sept pixels. L’ellipticité vaut 1 − petit axe / grand axe.
Les positions sont données dans le FITS avant recadrage, depuis zéro.

| Étoile | Ellipticité V5 | Ellipticité V6 | Diamètre équivalent V5 puis V6 |
|---|---:|---:|---:|
| Haute (4004, 2695) | 0,151 | 0,045 | 4,89 puis 5,13 px |
| Basse (4022, 2723) | 0,249 | 0,079 | 5,24 puis 5,15 px |

Sur onze étoiles repérées dans la capture, dix présentent une ellipticité
ajustée plus faible et une reste inchangée. L’étoile haute s’élargit d’environ
5 %. Dans les deux fenêtres isolées de 19 × 19 pixels, la différence de flux
sommé reste inférieure à 10⁻⁶ par canal en unités linéaires normalisées.
Sur des étoiles rapprochées, une fenêtre fixe peut couper la correction
d’une voisine. Ces deux mesures de flux ne s’étendent donc pas à tout le champ.

## Reproduction

Les tests synthétiques du moteur couvrent l’accord entre voisines, le flux,
la position, les compagnons colorés, les masques et la saturation.
Le test sur le master réel compare directement les moments des deux profils
entre la V5 et la V6 avec la même ouverture. Il utilise un indicateur différent
de l’ajustement gaussien du tableau.

```sh
cargo test -p hp-process optics
HP_OPTICS_NGC7023="/chemin/vers/le/master.fit" cargo test -p hellophotons --lib ngc7023_corner_stars -- --ignored
```

## Installation locale du 21 décembre 2026

La version signée localement a été installée dans `/Applications/HelloPhotons.app`.
Seul l’exécutable principal a changé. La signature et les deux contrôles suivants
ont été vérifiés avant et après installation.

- **NGC 7023 recadré** — La recette V6 reproduit à l’identique les 34 538 238
  valeurs RVB du FITS de référence de 4 122 × 2 793 pixels.
- **NGC 7023 entier** — Le test d’interface compare cinq zones de 512 × 512 pixels.
  La zone centrale reste intacte et les quatre coins changent. Les vues avant
  et après restent identiques à celles de l’aperçu après application, sauvegarde
  et réouverture. Sur ce champ entier, la passe de forme retient 1 149 étoiles.

La sauvegarde de la version précédente a été décompressée et vérifiée.
Elle se trouve dans `/Volumes/SD Orange/HP-deploiement-V6-QUYnmF/HelloPhotons-avant-V6.zip`,
avec les rapports `installed.json`, `installe-comparaison.json` et `installe.json` dans le même dossier.
