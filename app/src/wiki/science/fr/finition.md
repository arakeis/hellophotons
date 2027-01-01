### Le contraste autour d’un filament

Une nervure ressort si elle est un peu plus claire que le gaz voisin. Le **contraste local** renforce cette différence dans une petite région. Trop fort, il crée parfois un bord sombre ou une auréole.

#### La couleur et les zones à protéger

La **saturation** rend une couleur plus ou moins vive. Un **masque** est une carte qui dose un effet selon l’endroit. La carte de l’exemple aide à repérer des structures pour éviter de renforcer tout le grain du ciel.

---

### Une correction locale

Exemple simplifié avec la clarté L, la correction proposée Δ et un poids m compris entre 0 et 1. Un poids nul protège complètement le pixel. À 0,5 il ne reçoit que la moitié de la correction.

```math
L'=L+m\times\Delta
```

Dans l’espace de couleur Oklab, a et b portent l’information colorée. Les multiplier par un même facteur positif k augmente ou diminue la force de la couleur sans changer sa direction.

```math
(a',b')=(k\times a,k\times b)
```

---

### Renforcer avec précaution

HelloPhotons compare des versions lissées à plusieurs tailles. Il pondère les détails et limite les fortes corrections. La carte blanche et noire ne représente qu’une partie du poids final. Le ciel et les cœurs d’étoiles demandent des protections supplémentaires.

#### Garder des couleurs affichables

Le moteur travaille la saturation dans Oklab et limite la poussée si une couleur dépasse la gamme disponible. La courbe de luminosité relie ses points en préservant l’ordre des tons.

---

### Articles et documentation

#### Ottosson · Documentation

[A perceptual color space for image processing](https://bottosson.github.io/posts/oklab/)

Les composantes et les conversions d’Oklab.

#### Fritsch & Carlson · 1980

[Monotone Piecewise Cubic Interpolation](https://doi.org/10.1137/0717021)

Comment relier des points en gardant une courbe monotone.

#### Starck & Bobin · 2009

[Astronomical Data Analysis and Sparsity](https://arxiv.org/abs/0903.3383)

La décomposition des structures par taille.
