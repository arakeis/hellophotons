### Regarder entre les cases

Si une étoile n’occupe que quelques pixels, sa forme est mal décrite. On parle de **sous-échantillonnage**. De petits déplacements de la caméra entre les poses permettent de mesurer la lumière à des positions complémentaires.

#### Le rôle de la goutte

Après alignement, on représente chaque mesure par un petit carré, la **goutte**. Elle partage sa valeur entre les cases fines qu’elle touche. Des gouttes petites laissent parfois des trous. Des gouttes larges mélangent davantage les détails voisins.

---

### Une moyenne par surface

Pour une case de sortie, Aᵢ est sa surface commune avec la goutte i. La mesure de ce pixel est Iᵢ. Ici on normalise pour chaque pose lorsque la somme des surfaces est positive.

```math
I=\frac{\sum_i A_i\, I_i}{\sum_i A_i}
```

Deux mesures de 10 et 30 couvrant respectivement trois quarts et un quart de la surface utilisée donnent 15. Une case sans contribution reste inconnue. Une image deux fois plus large ne garantit pas deux fois plus de détails.

---

### Les choix du moteur

HelloPhotons utilise une grille double et une largeur de goutte de 0,8 pixel. Pour une caméra couleur à matrice de Bayer, les couleurs sont reconstruites avant la projection. Le curseur de largeur de la fiche sert uniquement à l’explication.

#### Les limites de cette adaptation

Le centre de chaque goutte suit le recalage. Le carré reste parallèle à la grille. Chaque pose est normalisée par sa propre couverture, puis les poses sont combinées. Le moteur ne modélise pas ici toutes les déformations de l’optique.

---

### Articles et documentation

#### Fruchter & Hook · 2002

[Drizzle](https://arxiv.org/abs/astro-ph/9808087)

L’article fondateur sur la reconstruction à partir de photos décalées et sous-échantillonnées.

#### Space Telescope Science Institute · Guide

[The DrizzlePac Handbook](https://www.stsci.edu/files/live/sites/www/files/home/scientific-community/software/drizzlepac/_documents/drizzlepac-handbook.pdf#page=42)

Le rôle de la taille des gouttes et des décalages entre poses sur Hubble.
