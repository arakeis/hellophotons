---
rubrique: Dictionnaire
titre: Debayering
resume: "Retrouver les trois couleurs de chaque pixel. Sur un capteur couleur, un pixel n’en mesure qu’une : rouge, vert ou bleu."
mots: [debayer, dématriçage, matrice de Bayer, OSC, couleur, RGGB, empilement]
---

## L’idée

Un capteur couleur est couvert de petits filtres rouges, verts et bleus, un par pixel : c’est la matrice de Bayer. Chaque pixel ne mesure donc qu’une couleur. Le debayering, ou dématriçage, estime les deux autres à partir des pixels voisins.

Dans HelloPhotons, il a lieu pose par pose, après les darks, les flats et la correction des pixels défectueux. Un pixel chaud est ainsi corrigé avant de pouvoir déborder sur ses voisins. La pose est ensuite alignée, puis les poses sont empilées couleur par couleur.

Une caméra [[mono]] n’a pas de matrice de Bayer : il n’y a rien à reconstituer.

## Les maths

Dans chaque carré de quatre pixels, il y a un rouge, deux verts et un bleu. Pour une couleur manquante, HelloPhotons fait la moyenne des pixels de cette couleur parmi les huit voisins. Un pixel qui a déjà mesuré cette couleur garde sa valeur.

## Exercice

Autour d’un pixel vert, les deux voisins rouges valent 100 et 140. Quelle valeur rouge reçoit-il ?

<details>
<summary>Vérifier</summary>
La moyenne de 100 et 140, soit 120.
</details>
