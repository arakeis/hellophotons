# Correction optique des champs peu denses

## Constat sur M51

Le 30 décembre 2026, reprise des pixels linéaires de la session de 3 002 × 2 994 pixels, après correction des poussières. La [V6](CORRECTION-OPTIQUE-FORMES-V6.md) reproduit exactement l’image sauvegardée. Les premières passes affinent déjà 187 profils et la reconstruction par PSF en corrige 20. Ces compteurs ne s’additionnent pas.

La dernière passe reconnaît 93 profils, dont 31 encore allongés. Aucun ne dispose des huit voisines requises à moins de 192 pixels. Le meilleur candidat en a cinq. Cette passe ne corrige donc aucune forme résiduelle.

## Voisinage adaptatif

La recette `optics.integrated.v7` garde la décision initiale dès que huit voisines sont disponibles, même si elles se contredisent. Elle laisse aussi intacte une étoile sans aucune voisine proche.

Avec une à sept voisines, chacune doit confirmer l’axe d’allongement à moins de 30°. La recherche peut alors s’étendre jusqu’à un cinquième du petit côté de l’image, dans la limite de 512 pixels. Il faut toujours au moins huit voisines distinctes de la cible. Au moins trois quarts doivent confirmer son axe. Les contrôles de déformation moyenne, de proximité des compagnons, de flux et de déplacement restent ceux de la V6. Seule la recherche de références s’élargit. Le rayon des pixels corrigés reste limité à sept pixels.

L’aperçu et l’application utilisent la même opération. Le laboratoire conserve le voisinage fixe pour le rejeu de `optics.integrated.v6`.

## Contrôle sur trois champs

Sur M51, la dernière passe corrige cinq étoiles. Sur leurs fenêtres de 19 × 19 pixels, l’écart absolu de flux intégré entre V6 et V7 reste inférieur à 0,000001 par canal et le déplacement du barycentre inférieur à 0,28 pixel. Aucun pixel ne change hors de ces fenêtres. Le champ entier reste donc visuellement proche de la V6. Les résultats V6 et V7 sont identiques sur les deux FITS de contrôle, NGC 6960 et NGC 7000.

## Vérification des autres étapes

- **Gradient.** Sur NGC 6960, la dispersion des médianes de zones de 96 × 96 pixels dans le vert, mesurée entre les centiles 10 et 90 et rapportée à la médiane, passe de 9,1 % à 2,4 %. Sur M51, le gradient intégré est passé dans la session. En le testant séparément, l’erreur de validation dépasse encore 5 % avec un échantillonnage dense, au-delà du seuil de 3,5 %. Le refus automatique est conservé. Avec GraXpert et un lissage de 10 %, l’écart maximal entre le vert médian des coins et celui du champ passe de 15,5 % à 6,6 % en soustraction et en division.
- **Couleurs.** Les 256 références sur M51 donnent des gains RVB de 0,990, 1 et 1,033 avec le moteur intégré. Il reproduit exactement le résultat de la session. Sur NGC 6960, le gain rouge atteint 1,574. Ces contrôles ne couvrent pas la calibration Gaia.
- **Bruit.** À 80 % avec une protection de 70 %, l’écart absolu médian des différences entre pixels voisins en luminance baisse de 78 % sur une zone de ciel de M51 et de 51 % sur un extrait contenant le centre de la galaxie. La baisse médiane dans les références de ciel atteint 76,7 % sur NGC 6960 et 77,5 % sur NGC 7000. Les zones de loupe contrôlées reproduisent les pixels de l’image traitée.
