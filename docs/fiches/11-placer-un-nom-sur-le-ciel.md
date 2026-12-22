---
rubrique: Traitements
titre: Placer un nom sur le ciel
resume: La solution astrométrique convertit les coordonnées d’un objet en pixels pour annoter la photo.
mots:
  - champ
  - declinaison
  - echelle
  - ngc
---

Une image astrométrée contient une correspondance entre le capteur et le ciel. HelloPhotons s’en sert pour afficher les noms des objets du champ. La position des objets et la forme de leurs contours viennent du catalogue. Le logiciel place ensuite les noms autour des repères pour limiter les chevauchements.

## Les maths

La projection tangente ramène une petite partie de la sphère céleste sur un plan. À proximité du centre du champ, on peut estimer le déplacement en divisant l’écart angulaire par l’échelle. Une matrice tient ensuite compte de l’orientation du capteur et de l’échelle sur chaque axe.

Pour une ellipse, le catalogue donne les dimensions des deux axes et parfois leur orientation. On projette des points le long du contour, puis on les relie dans l’image.

## Exercice

À 1,05 seconde d’arc par pixel, à combien de pixels du centre se trouve un objet séparé de 0,1° dans le plan du capteur ?

<details>
<summary>Vérifier</summary>
0,1° donne 360 secondes d’arc. En divisant 360 par 1,05, on obtient environ 343 pixels.
</details>
