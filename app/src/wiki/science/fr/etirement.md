### Une photo riche, mais sombre

Dans une image **linéaire**, deux fois plus de lumière donne environ deux fois plus de signal utile. Les étoiles brillantes occupent le haut de cette échelle. Le ciel et les filaments faibles restent serrés près du noir.

#### Donner plus de place aux faibles lumières

L’étirement redistribue les niveaux de luminosité. Une petite différence sombre devient plus visible. L’**histogramme** est le graphique qui compte les pixels dans chaque intervalle de luminosité.

---

### Un cas simple du GHS

Dans le deuxième chapitre, la force s pilote une courbe hyperbolique. On prend une entrée x entre 0 et 1. Ici b vaut 1, le point de symétrie et la protection basse valent 0, la protection haute vaut 1.

```math
D=\exp(s)-1
```

```math
y=\frac{x(1+D)}{1+D\,x}
```

À force nulle, y vaut x. Quand s augmente, les faibles valeurs remontent. Si la force est excessive, les deux tons de l’exemple finissent près du blanc.

---

### Du GHS à la proposition automatique

GHS signifie Generalized Hyperbolic Stretch. HelloPhotons reprend les équations documentées. Le choix de la luminosité visée selon l’objet, la prise en compte du bruit et la recherche d’une force adaptée font partie de son automatisation.

#### Sur cette nébuleuse

Les vues à 5,2 et 6,25 sont deux calculs réels. Le moteur peut protéger les extrêmes, limiter la coupe du noir et proposer une seconde passe. La courbe des deux gris isole un seul réglage pour expliquer son effet.

---

### Articles et documentation

#### Payne & Cranfield · Documentation

[Generalized Hyperbolic Stretch](https://www.ghsastro.co.uk/doc/tools/GeneralizedHyperbolicStretch/GeneralizedHyperbolicStretch.html)

Les équations complètes, avec les paramètres de protection.

#### GHS · Historique

[GHS Information](https://ghsastro.co.uk/information/)

Origine de la méthode et développement de l’outil.

#### Lupton et al. · 2004

[Preparing Red-Green-Blue Images from CCD Data](https://arxiv.org/abs/astro-ph/0312483)

Une autre famille d’étirements, fondée sur le sinus hyperbolique inverse.
