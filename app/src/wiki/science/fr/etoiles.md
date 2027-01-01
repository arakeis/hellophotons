### Ce qu’on cherche à isoler

Une étoile brillante peut cacher un filament très fin. Un logiciel de séparation estime l’aspect du ciel sans ces points lumineux. La différence avec la photo d’origine contient surtout les étoiles.

#### Pourquoi garder les deux images ?

On peut renforcer les nuages de gaz sans grossir les étoiles, puis ajuster la lumière des étoiles quand on les remet. Une partie du filament peut se retrouver dans la mauvaise couche. Examine les deux avant de doser le mélange.

---

### Une différence qui peut être négative

I désigne la photo, N l’estimation sans étoiles et E la couche des étoiles. Avec un facteur de réintégration a entre 0 et 1, sans autre modification, on obtient les relations suivantes.

```math
E=I-N
```

```math
R=N+a\times E
```

Si le logiciel a éclairci une zone en reconstituant la nébuleuse, la différence y est négative. La conserver permet de retrouver la valeur initiale lorsque a vaut 1.

---

### Séparation et recomposition

Après étirement, HelloPhotons peut appeler un moteur externe disponible, StarNet ou StarXTerminator. Il conserve l’original, la version sans étoiles et la différence signée. Les modèles de séparation sont fournis par leurs auteurs.

#### Ce que fait le curseur

Il illustre uniquement la quantité réintégrée à partir des deux aperçus. Dans l’application, la taille, la luminosité et la saturation des étoiles peuvent aussi être adaptées en finition.

---

### Articles et documentation

#### StarNet · Documentation

[About StarNet](https://starnetastro.com/about/)

Présentation du projet par son auteur.

#### RC Astro · Documentation

[StarXTerminator](https://www.rc-astro.com/software/sxt/)

Fonction et limites décrites par l’éditeur du second moteur.

#### Alard & Lupton · 1998

[A method for optimal image subtraction](https://arxiv.org/abs/astro-ph/9712287)

Pour aller plus loin sur les différences d’images en astronomie. Cet article traite de deux observations et ne décrit pas les modèles de séparation.
