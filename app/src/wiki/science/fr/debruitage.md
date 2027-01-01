### Comparer plusieurs tailles

Imagine deux copies de la photo, dont une légèrement floue. En les soustrayant, on isole ce que le flou a effacé. On répète le geste avec des flous de plus en plus larges. On appelle ces couches des **ondelettes**.

#### Le piège des détails fins

Une étoile et un point de grain peuvent avoir la même taille. Pour décider quoi atténuer, on regarde aussi les variations typiques dans le ciel et la présence de structures. Une protection trop faible risque de lisser les filaments.

---

### La différence de deux lissages

On note L₀ la photo de départ, puis L₁ à L₅ les images de plus en plus lissées. La couche j contient le détail qui disparaît à cette étape.

```math
D_j=L_{j-1}-L_j
```

```math
L_0=L_5+D_1+D_2+D_3+D_4+D_5
```

On peut reconstruire la photo en additionnant les couches au dernier lissage. Le débruitage modifie au préalable certains petits écarts selon le bruit mesuré et la protection des détails.

---

### Cinq couches de même dimension

Le moteur espace progressivement les points d’un filtre B3, sans réduire la taille de l’image. Il traite la luminosité et deux différences de couleur. Il estime le bruit séparément pour chaque couche de chaque composante.

#### Lire les chiffres de cette photo

Dans la zone de ciel de l’exemple, le réglage de 35 % a réduit le grain mesuré de 34 %. À 75 %, la baisse est de 73 %. Ces chiffres dépendent de la zone et de la photo.

---

### Articles et documentation

#### Starck & Murtagh · 1998

[Automatic Noise Estimation from the Multiresolution Support](https://doi.org/10.1086/316124)

Comment distinguer le bruit des structures à plusieurs tailles. Le moteur utilise son propre estimateur.

#### Starck & Bobin · 2009

[Astronomical Data Analysis and Sparsity](https://arxiv.org/abs/0903.3383)

Une introduction aux ondelettes et à leur usage en astronomie.
