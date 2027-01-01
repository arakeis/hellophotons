### Ce que la caméra ajoute

Prends plusieurs photos avec le bouchon, dans les mêmes conditions que les photos du ciel. Les motifs qui reviennent au même endroit révèlent ce que le capteur ajoute. Leur combinaison donne un **dark de référence**.

#### Ce que l’instrument laisse passer

Les coins de la photo peuvent recevoir moins de lumière que le centre. Une poussière peut laisser une ombre ronde. Un **flat** mesure cette différence sur une source uniforme. Si tu tournes la caméra ou déplaces la poussière, la correction risque de tomber au mauvais endroit.

---

### Une addition et une multiplication

Dans ce modèle, S est la lumière recherchée, F la part transmise par l’instrument et D le signal ajouté. On appelle B la mesure brute.

```math
B=F\times S+D\qquad S=\frac{B-D}{F}
```

L’ordre compte. Au bord, (85 − 5) ÷ 0,80 redonne 100. Inverser les deux corrections donnerait 101,25. Ce modèle omet le bruit aléatoire de chaque mesure.

---

### Sur les pixels du capteur

HelloPhotons calibre avant de reconstruire les couleurs de la mosaïque du capteur. Il soustrait le dark ou, à défaut et si disponible, l’offset, qui mesure le niveau de base de la caméra.

#### Une référence pour le flat

Le logiciel peut corriger les flats avec leurs propres darks courts ou avec des offsets. Il ramène ensuite la réponse autour de 1. Une réponse de 0,05 ou moins rend la mesure inutilisable pour éviter une division excessive.

---

### Articles et documentation

#### Marshall & DePoy · 2005

[Flattening Scientific CCD Imaging Data with a Dome Flat Field System](https://arxiv.org/abs/astro-ph/0510233)

Pourquoi une bonne source uniforme est importante pour les flats.

#### Astropy · Guide

[Calibrating the flats](https://www.astropy.org/ccd-reduction-and-photometry-guide/v/2.0.0/notebooks/05-03-Calibrating-the-flats.html)

Exemples pratiques de correction des flats avant de les combiner.
