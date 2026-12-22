---
rubrique: Parcours
titre: Étalonner les couleurs avec Gaia
resume: HelloPhotons compare les couleurs des étoiles de l’image à celles de Gaia pour estimer les gains des canaux rouge et bleu.
mots: [Gaia, photométrie, magnitude, indice de couleur, gains, étalonnage]
---

À l’étape Couleurs, HelloPhotons propose Gaia si le champ a été résolu et si l’image couleur est encore linéaire et à large bande. Clique sur « Prévisualiser l’étalonnage Gaia » pour comparer avant de valider. L’équilibrage intégré reste accessible et est proposé si le catalogue Gaia est inaccessible.

Une magnitude mesure la luminosité sur une échelle logarithmique. Quand la magnitude diminue d’une unité dans une même bande, le flux augmente d’un facteur d’environ 2,51. La différence de magnitude entre deux bandes décrit une couleur. Dans Gaia, BP − RP compare les bandes bleue et rouge de ses photomètres. Pour calculer les gains, HelloPhotons utilise les magnitudes synthétiques B, V et R du catalogue Gaia DR3. [Documentation Gaia DR3](https://gea.esac.esa.int/archive/documentation/GDR3/index.html)

Après la résolution astrométrique, HelloPhotons associe les étoiles mesurées à celles du catalogue. Sans profil spectral, le blanc choisi est celui du Soleil. Son indice B − R vaut environ 1,005 magnitude dans le système Johnson–Cousins, d’après les [mesures de Ramírez et al.](https://doi.org/10.1088/0004-637X/752/1/5).

Le logiciel mesure comment les rapports rouge/vert et bleu/vert de la caméra varient avec l’indice B − R du catalogue. Il ajuste une droite pour chaque rapport en échelle logarithmique et écarte les mesures atypiques. Il en déduit les deux rapports attendus pour une étoile de couleur solaire. Le vert sert de référence. Si le rapport rouge/vert prédit vaut 0,80, le gain rouge est de 1 ÷ 0,80 = 1,25. Le même gain s’applique à toute l’image, ce qui conserve les différences de couleur entre les étoiles.

Si les étoiles du champ ne permettent pas d’estimer ce blanc, l’application propose l’équilibrage intégré. Si tu rouvres un ancien étalonnage encore modifiable, « Prévisualiser le blanc solaire » permet de comparer le nouveau résultat avant de l’appliquer.

Si tu disposes des courbes de réponse de ton matériel, ouvre les options avancées et importe un profil CSV. Chaque ligne donne la longueur d’onde en nanomètres et les réponses rouge, verte et bleue de 0 à 1. Une colonne facultative donne la transmission du filtre. HelloPhotons utilise alors les spectres Gaia pour estimer la part de lumière reçue à travers ces courbes.

## Exercice

Pour une étoile de couleur solaire, le rapport bleu/vert prédit vaut 1,25. Quel gain bleu permet de le ramener à 1 ?

<details>
<summary>Vérifier</summary>
Le gain bleu vaut 1 ÷ 1,25 = 0,80.
</details>
