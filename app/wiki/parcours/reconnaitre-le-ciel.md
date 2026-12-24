---
rubrique: Parcours
titre: Reconnaître le ciel
resume: L’astrométrie associe des positions dans l’image à des coordonnées dans le ciel.
mots: [astrométrie, ASTAP, ascension droite, déclinaison, échelle, WCS]
---

L’ascension droite repère une position le long de l’équateur céleste. La déclinaison indique à quelle distance angulaire elle se trouve au nord ou au sud de cet équateur. L’échelle de l’image indique l’angle couvert par un pixel, souvent en secondes d’arc par pixel.

Quand le fichier contient les coordonnées de son champ, HelloPhotons les lit à l’ouverture. Sinon, HelloPhotons utilise ASTAP pour retrouver la position du champ. Tu peux interrompre la recherche et identifier l’objet à la main.

ASTAP est fourni avec HelloPhotons. Si tu as déjà installé ASTAP, l’application peut aussi utiliser ton installation. Au premier besoin, tu peux télécharger un catalogue d’étoiles. La fenêtre indique sa taille. Le catalogue reste ensuite disponible hors ligne sur cet ordinateur. L’image reste sur ta machine.

Pour choisir le catalogue, HelloPhotons estime la hauteur du champ à partir de la focale, de la taille des pixels et du nombre de pixels en hauteur. À capteur identique, une longue focale montre une portion de ciel plus petite. Il faut alors davantage d’étoiles de référence par degré carré. Si le champ reste non résolu et que l’échelle manque, saisis sa hauteur dans **Étape 1 → Options avancées → Hauteur du champ en degrés**, puis relance la recherche. Tu peux aussi laisser ASTAP chercher automatiquement.

ASTAP cherche des groupes de quatre étoiles et compare leurs formes à celles de son catalogue. Les rapports entre les distances restent les mêmes lorsque l’on tourne ou agrandit uniformément un motif. Les correspondances permettent de calculer la position, la rotation et l’échelle de l’image. HelloPhotons utilise ensuite la projection WCS pour placer les annotations sur les pixels correspondants. [Documentation ASTAP](https://www.hnsky.org/astap.htm)

## Exercice

Une image fait 6 000 pixels de large et son échelle est de 1,05″ par pixel. Quelle est la largeur approximative du champ en degrés ?

<details>
<summary>Vérifier</summary>
6 000 × 1,05″ = 6 300″. Comme un degré contient 3 600 secondes d’arc, le champ mesure environ 1,75°.
</details>
