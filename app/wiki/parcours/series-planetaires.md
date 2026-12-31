---
rubrique: Parcours
titre: Lire et animer une série planétaire
resume: Suis une planète au fil des prises, vérifie les heures et choisis les piles à faire défiler.
mots: [planète, série, chronologie, vidéo, SER, APNG, UTC, rotation]
---

Dans le menu **Fichier**, choisis **Séries planétaires**. Sélectionne plusieurs vidéos SER, des séances session.json ou des projets planétaires issus de vidéos. Pour retrouver un lot, ouvre son fichier series.json seul.

## Préparer le lot

Indique la planète, le montage et le filtre. Avec une caméra couleur sans filtre ajouté, indique « Couleur ». Déplie une ligne pour préciser une exception. Chaque vidéo est classée séparément. Si tu gardes 25 % des images, le logiciel retient le meilleur quart de chaque vidéo.

Le lot crée un dossier avec un projet par capture réussie. Garde ces projets avec series.json. Tu peux examiner une pile en finition et sauvegarder une variante sous un nouveau nom.

Si le traitement s’arrête, ouvre **series.json** dans le dossier du lot. Tu retrouves les prises déjà enregistrées dans la chronologie. Si le disque est plein, libère de la place. Lance un nouveau lot avec les prises manquantes. La reprise n’est pas automatique.

## Lire les heures

Clique sur une barre pour voir la pile. La barre va de la première à la dernière image retenue. Le point marque leur heure moyenne, pondérée comme la pile. Une longue interruption laisse donc un espace vide. Une fois sur une barre, utilise **←** et **→** pour parcourir les piles datées. **Début** et **Fin** vont à la première et à la dernière.

Une heure manquante empêche d’inclure la pile dans l’animation. Si l’horloge de la caméra était décalée, corrige les heures du SER en secondes lors de la préparation et note pourquoi. Un décalage ne peut pas recréer une table horaire absente.

## Choisir le rythme

Décoche les piles à écarter. À trois images par seconde, six piles défilent en deux secondes, même si les prises couvrent quarante secondes. Aucune image intermédiaire n’est inventée.

Vérifie les heures UTC, le montage, l’échelle et l’orientation avant d’exporter. Les annotations visibles sont facultatives. Le PNG animé conserve les dates dans ses métadonnées. Un lecteur qui ne prend pas en charge l’APNG peut afficher seulement la première vue.

## Qu’est-ce qui tourne ?

La rotation du champ fait pivoter toute la scène. La rotation de la planète déplace les détails sur son disque. Ici, les images sont recentrées. Sur quelques secondes, une bande qui semble changer peut simplement être plus nette sur une prise.

## Comparer les corrections

Dans le lecteur, choisis **Comparer les corrections**. Tu travailles sur les piles brutes. Chaque image reste dans son projet. Le film conserve ses prises recentrées dans l’ordre réel.

- **Rotation du champ** redresse toute la scène. Si la caméra a tourné, les anneaux de Saturne retrouvent la même orientation que le reste de l’image.
- **Globe de Jupiter** ramène les détails des piles retenues à l’heure de la prise de référence avant de les moyenner. Garde au moins deux piles courtes. Écarte les prises avec un satellite sur le disque, une ombre ou un changement rapide. Cette correction ne s’applique ni aux anneaux ni à l’intérieur d’une vidéo.
- **Assemblage RVB** réunit trois piles monochromes. Vérifie le filtre affecté à chaque couleur. Sur Jupiter, tu peux aussi corriger le déplacement des nuages entre les trois prises.

### Quels nombres indiquer ?

Vérifie le centre et le rayon équatorial du disque en pixels. Dans une image non inversée, le nord en haut vaut 0°, à droite +90° et à gauche −90°. Le champ seul suffit si tu veux redresser le cadrage.

Pour le globe, consulte des éphémérides pour ton lieu d’observation à l’heure UTC indiquée pour chaque pile. Dans JPL Horizons, utilise la longitude ouest du méridien central de Jupiter en système III et la latitude planétographique de l’observateur (ObsSub-LON et ObsSub-LAT). La direction du pôle sur le ciel ne donne pas à elle seule l’orientation de ta caméra. Si ces valeurs ou l’heure sont incertaines, renonce à la dérotation.

### Comment décider ?

Compare **Centre × 3** puis **Bord × 3**. Si les détails se dédoublent ou si des couleurs se séparent, essaie des prises plus rapprochées ou conserve la meilleure pile seule. La durée utilisable dépend de tes images. Une mise à l’échelle ne récupère pas les détails perdus par un filtre moins net.

Le FITS flottant contient la recette et les dates. Il garde les pixels communs à toutes les prises. Une zone absente peut apparaître noire dans l’aperçu. Chaque modification des mesures demande un nouveau calcul avant l’enregistrement.
