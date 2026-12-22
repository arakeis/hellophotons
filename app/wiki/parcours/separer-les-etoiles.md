---
rubrique: Parcours
titre: Séparer les étoiles
resume: La séparation crée une version sans étoiles pour travailler l’objet et une couche d’étoiles à réintégrer avant l’export.
mots: [étoiles, couche, recombinaison, halos]
---

Sur une nébuleuse riche en étoiles, cette étape facultative permet de travailler la couleur et le contraste du gaz séparément. La couche d’étoiles peut ensuite être dosée au moment de finaliser l’image.

La qualité de la séparation se vérifie autour des halos lumineux et sur les petits détails de l’objet qui ressemblent à des étoiles.

## Recomposer les calques

Pour chaque pixel et chaque canal, HelloPhotons calcule la couche d’étoiles en soustrayant la valeur de l’objet seul à celle de l’image initiale. À l’export, il ajoute cette différence à l’objet, en la multipliant par la quantité d’étoiles choisie.

Avec un pixel à 0,6 dans l’image et à 0,5 dans l’objet seul, la couche d’étoiles vaut 0,1. À 50 %, l’addition donne 0,5 + 0,05 = 0,55. La taille des étoiles agit sur cette couche. Une érosion utilise les valeurs voisines plus faibles pour atténuer les bords, puis le réglage dose le mélange avec la couche d’origine.

## Exercice

Dans un éditeur d’images, le mode de fusion **Écran** multiplie les compléments des deux valeurs puis inverse le résultat. Que donne-t-il pour deux calques à 0,6 et à 0,5 ?

<details>
<summary>Vérifier</summary>
1 − (1 − 0,6) × (1 − 0,5) = 0,8.
</details>
