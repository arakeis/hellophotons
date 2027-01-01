### Le flou laisse une empreinte

À l’échelle de cette photo, une étoile lointaine se comporte comme un point. La diffraction, la turbulence et la mise au point répartissent sa lumière sur plusieurs pixels. Cette empreinte porte un nom, la **fonction d’étalement du point (PSF)**.

#### De l’étoile à la nébuleuse

Imagine le filament comme une multitude de petits points. Chaque point laisse une empreinte qui déborde sur ses voisins. Toutes ces empreintes se superposent. C’est la **convolution**. Des étoiles isolées nous aident à estimer le flou qui a aussi touché le filament.

#### Comment remonter au détail ?

1. On part d’une première estimation de l’image nette.
1. On lui applique le flou mesuré. Retrouve-t-on la photo observée ?
1. Les écarts indiquent où corriger l’estimation avant de recommencer.

Plusieurs images peuvent expliquer presque aussi bien la même photo. À trop insister, on renforce aussi le bruit. Sur ton image, compare un filament et le fond juste à côté.

---

### Mesurer la largeur à mi-hauteur

Prends la luminosité du ciel comme niveau zéro. Si le sommet dépasse le ciel de 100 unités, coupe à 50. La distance entre les deux bords donne la **FWHM**. Sur le modèle de cette étoile, les bords sont à 1,7 pixel du centre de chaque côté.

```math
1{,}7 + 1{,}7 = 3{,}4\ \text{pixels}
```

#### La forme du profil

Le modèle de Moffat décrit la luminosité à une distance *r* du centre. Le sommet vaut 1. Le paramètre *α* règle l’échelle et *β* agit sur les ailes.

```math
P(r)=\left[1+\left(\frac{r}{\alpha}\right)^2\right]^{-\beta}
```

```math
\mathrm{FWHM}=2\alpha\sqrt{2^{1/\beta}-1}
```

Ici, β vaut 8 et α vaut environ 5,65 pixels. Pour répartir la lumière, on normalise ensuite le noyau afin que la somme de ses poids vaille 1.

#### Un tour de Richardson–Lucy

Soit *f* l’estimation actuelle, *g* la photo et *h* le noyau de flou. Le signe ∗ applique le flou. La division et la multiplication se font pixel par pixel.

```math
f_{\text{suivante}}=f\times\left[h^{\circlearrowleft}\ast\frac{g}{h\ast f}\right]
```

Si la photo vaut 12 et la prédiction 10, leur rapport vaut 1,2. Le noyau tourné de 180° répartit ce signal de correction entre les pixels qui ont contribué à la mesure. Avec un noyau circulaire, le retournement conserve sa forme.

Cette équation décrit la méthode de base. Le moteur intégré ajoute des protections.

---

### Ce que fait HelloPhotons

Sur cet empilement de **53 poses de NGC 6960**, le moteur intégré a retenu **58 étoiles**. Leur largeur médiane à mi-hauteur est de **3,4 pixels**.

#### 1. Estimer le flou sur plusieurs étoiles

Le moteur essaie des profils circulaires de Moffat sur des étoiles isolées. Il écarte les mauvais ajustements et les largeurs atypiques. Il lui faut au moins cinq profils fiables. Il retient les médianes de la largeur et de β pour l’image entière. Un flou qui varie dans les coins peut donc être moins bien décrit.

#### 2. Corriger la luminosité avec prudence

Sur l’image linéaire, HelloPhotons effectue six tours de Richardson–Lucy pour une force positive. Il limite les corrections en tenant compte du bruit, des pixels voisins et des détails présents à plusieurs échelles. Ici, les étoiles sont protégées.

#### 3. Doser le résultat

Avec le traitement actuel, à 50 % tu obtiens la moitié de la correction calculée en six tours. À 0 %, l’image reste intacte. La comparaison montre le résultat à 100 % pour rendre l’effet plus facile à voir.

La simulation des deux étoiles permet d’aller jusqu’à 120 tours sans ces protections. Elle illustre un risque de la méthode de base.

---

### Les travaux à l’origine de la méthode

#### A. F. J. Moffat · 1969

[A Theoretical Investigation of Focal Stellar Images in the Photographic Emulsion and Application to Photographic Photometry](https://ui.adsabs.harvard.edu/abs/1969A%26A.....3..455M/abstract)

Le profil utilisé pour décrire le centre et les ailes d’une étoile.

#### W. H. Richardson · 1972

[Bayesian-Based Iterative Method of Image Restoration](https://doi.org/10.1364/JOSA.62.000055)

Une méthode itérative de restauration fondée sur le théorème de Bayes.

#### L. B. Lucy · 1974

[An iterative technique for the rectification of observed distributions](https://doi.org/10.1086/111605)

La déconvolution itérative appliquée à des observations astronomiques.

#### N. Dey et al. · 2006

[Richardson–Lucy algorithm with total variation regularization for 3D confocal microscope deconvolution](https://doi.org/10.1002/jemt.20294)

Une stratégie pour limiter les oscillations en microscopie. HelloPhotons adapte la régularisation à ses images en deux dimensions.
