---
rubrique: Dictionnaire
titre: Alignement
resume: "Superposer les étoiles de toutes les poses avant de les empiler. D’une pose à l’autre, le ciel glisse et tourne un peu sur le capteur."
mots: [stacking, empilement, alignement, étoiles, rotation, décalage, translation]
---

## L’idée

Le suivi du ciel n’est jamais parfait. D’une pose à l’autre, l’image se décale de quelques pixels et tourne parfois un peu. Après un retournement au méridien, elle fait même un demi-tour. Empiler sans corriger donnerait des étoiles dédoublées.

HelloPhotons procède en deux temps. Avec une caméra couleur, le [[debayering]] de chaque pose a lieu juste avant l’application.

- **Calcul.** Il repère les étoiles de chaque pose et les compare à celles d’une pose de référence. Il en déduit le déplacement, la rotation et l’échelle.
- **Application.** Il redresse chaque pose pour que ses étoiles tombent au même endroit. À partir de là, les poses peuvent s’additionner et ton image se forme.

Une pose sans assez d’étoiles, à cause d’un nuage par exemple, ne peut pas être alignée. Elle est mise de côté et le bilan t’en donne la raison.

## Les maths

Un point de coordonnées $(x, y)$ devient, avec l’angle $\theta$, l’échelle $s$ et le déplacement $(t_x, t_y)$ :

```math
\begin{aligned}
x' &= s\,(x \cos\theta - y \sin\theta) + t_x \\
y' &= s\,(x \sin\theta + y \cos\theta) + t_y
\end{aligned}
```

Deux étoiles communes suffisent pour trouver ces quatre nombres. HelloPhotons en utilise beaucoup plus et contrôle le résultat sur des étoiles qui n’ont pas servi au calcul.
