### Une dominante entre les étoiles

Le fond du ciel est la lumière diffuse qui reste dans les zones sans étoile ni objet visible. Si la caméra y mesure plus de bleu que de rouge, une teinte bleue envahit la photo. On peut choisir de rendre cette lueur neutre.

#### Une deuxième question pour la nébuleuse

Le capteur et le filtre ne répondent pas également à toutes les couleurs. Une fois la lueur du ciel prise en compte, on peut amplifier différemment chaque couleur. Un filtre qui bloque une partie du spectre limite ce que l’on peut retrouver.

---

### Décaler puis multiplier

Pour un canal, C est la mesure, S son niveau de ciel, g son gain et V le niveau du ciel dans le vert. Si la neutralisation est activée, le moteur calcule pour chaque pixel la valeur suivante.

```math
C'=(C-S)\times g+V
```

Quand C vaut S, la sortie vaut V pour les trois canaux. Le gain change la distance des autres mesures à ce niveau de ciel. Avec un gain de 1, seule la dominante du ciel change.

---

### L’exemple des Dentelles du Cygne

Le filtre L Extreme ne transmet que des bandes étroites. HelloPhotons s’appuie ici sur les niveaux du signal de chaque canal. Les gains mesurés sont de 1,447 pour le rouge, 1 pour le vert et 0,926 pour le bleu.

#### Avec d’autres filtres

En large bande, des étoiles isolées et non saturées peuvent servir de référence. Une option distincte exploite le catalogue Gaia. Ces références stellaires ne sont pas intervenues dans cet exemple.

---

### Articles et documentation

#### High et al. · 2009

[Stellar Locus Regression](https://arxiv.org/abs/0903.5302)

Contexte pour la calibration à large bande par les étoiles. Le cas à bandes étroites suit une autre méthode.

#### Ramírez et al. · 2012

[The UBV(RI)c colors of the Sun](https://arxiv.org/abs/1204.0828)

La couleur solaire comme référence pour la voie stellaire.

#### Sen · 1968

[Estimates of the Regression Coefficient Based on Kendall’s Tau](https://doi.org/10.1080/01621459.1968.10480934)

Le principe de la pente robuste utilisée dans la voie Gaia.
