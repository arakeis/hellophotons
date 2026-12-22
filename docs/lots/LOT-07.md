# Lot 7 · Étape 4 · Équilibrer les couleurs

> Jalon B · mini-plan **validé** le 17/12/2026 · **codé** · démo **validée** le 17/12/2026.

## But

Corriger une dominante et obtenir un équilibre visuel à partir de l’image, sans astrométrie ni Gaia.
Deux opérations, dans cet ordre :
1. **Neutraliser le fond** : le ciel vide devient gris neutre.
2. **Équilibrer sur les étoiles** à partir de la médiane des rapports de flux dans le champ.

En bande étroite (bi-bande, SHO, HOO), on fait un simple **équilibrage des canaux**.

## L'idée

- Chaque caméra et chaque filtre voient les couleurs à leur façon. Le rouge peut être deux fois plus fort que le bleu, sans raison astronomique.
- Pour le traitement, on utilise les zones de ciel calmes comme référence de fond neutre.
- Les étoiles d’un champ ont des couleurs variées. Leur couleur médiane constitue une référence approximative pour équilibrer l’image.
- La version avec Gaia (lot 16) fera mieux : elle comparera chaque étoile à sa vraie couleur mesurée par le satellite.

## Ce que tu verras à la démo

1. Le diagnostic : « Dominante verte détectée · fond : R 0,82 · V 1,00 · B 0,91 ».
2. « Équilibrage des couleurs » est sélectionné. « Étalonnage avec Gaia » est grisé et indique « Disponible après l’astrométrie ».
3. Le bouton « Équilibrer les couleurs », recommandé si la dominante dépasse un seuil.
4. Un onglet **Étoiles de référence** : les étoiles retenues, entourées sur l'image.
5. Options avancées :
   - « Neutraliser le fond du ciel » (coché) ;
   - **Filtre** : aucun (large bande), UV/IR cut, anti-pollution large, bi-bande (Hα + OIII) ;
   - **Profil de la caméra** : lu dans le fichier, affiché pour information (il servira avec Gaia).
6. En bande étroite, le panneau change : « Équilibrage des canaux » et une phrase qui explique pourquoi on ne cherche pas des étoiles blanches.
7. L'historique note « Couleurs équilibrées (R × 1,18 · B × 1,07) ».

## Ce qui est construit

### Détection des étoiles (`hp-analyze`, nouveau module `stars.rs`)
Brique réutilisée plus tard par la netteté (11), les étoiles (14), l'astrométrie (15) et Gaia (16).
1. On cherche les **maxima locaux** à plus de cinq fois le bruit du fond estimé dans leur zone.
2. Un anneau autour du candidat donne le fond local, soustrait au calcul de son flux dans le disque central.
3. Pour chaque candidat : **centroïde** (centre de gravité), **flux** dans un petit cercle (photométrie d'ouverture), largeur à mi-hauteur (FWHM).
4. On écarte les étoiles **saturées**, trop proches d'un bord ou d'une autre étoile, et les objets étendus (trop larges).
5. Résultat : une liste d'étoiles triées par flux. Le diagnostic gagne la largeur des étoiles (FWHM).

### Le traitement `color` (`hp-process`, nouveau module `color.rs`)
- **Fond** : médiane de ciel par canal (échantillons du lot 6), puis décalage pour que les trois fonds soient égaux.
- **Étoiles** : pour chaque étoile non saturée, le flux par canal. On calcule le rapport R/V et B/V de chaque étoile, puis la **médiane** de ces rapports (une étoile très rouge ou très bleue ne fausse pas tout).
- Facteurs : V reste à 1, R et B sont multipliés pour ramener la médiane à 1.
- **Bande étroite** : un percentile haut (98ᵉ percentile des pixels non saturés) donne le niveau du signal de chaque canal au-dessus du fond. Les gains sont limités à ×0,5–×2. Si le signal d’un canal est trop faible, son gain reste à 1. Les étoiles ne servent pas à fixer le blanc.
- Réglages : neutraliser le fond, méthode, filtre. Le profil de caméra est noté dans la recette, pour le lot 16.
- Conseil « recommandé » au-delà de 5 % d’écart dans le fond ou les gains. Sans six étoiles fiables en large bande, la neutralisation du fond reste disponible si le fond est mesurable. L’étape est indisponible en monochrome.

### Application
- Onglet « Étoiles de référence » : petits cercles sur les étoiles retenues ; au survol, la couleur mesurée.
- Le composant d’onglets du lot 6 est réutilisé. L’image et son comparateur utilisent une même courbe d’affichage pour les trois canaux afin de rendre la correction visible.

## Hors du lot
- Étalonnage avec Gaia (lot 16).
- Profils de caméra et de filtres détaillés (courbes de réponse) : lot 16.

## Comment on vérifie
- Images de synthèse avec une dominante connue (fond vert, étoiles trop rouges) : les facteurs retrouvés sont exacts à 1 % près.
- Des étoiles saturées sont bien écartées.
- Une image en bande étroite n'est pas « blanchie ».
- Démo sur tes vrais FITS.
- Intégration continue verte.

### Résultats sur macOS du 17/12/2026

- FITS de synthèse avec 20 étoiles. Gains mesurés R × 0,758 et B × 1,389 pour des valeurs attendues de 0,758 et 1,389.
- FITS public de la Lagune (M8). 256 étoiles de référence, gains R × 0,947 et B × 1,059.
- XISF bi-bande de NGC 6960. Équilibrage des canaux sélectionné automatiquement, gains R × 1,450 et B × 0,986.
- La recette conserve le filtre, la caméra identifiée, la méthode, les gains, le niveau du ciel et le nombre de références. L’avant/après et la réapplication depuis l’image de départ ont été vérifiés.

## Fiche pédagogique du lot
La [fiche « Équilibrer les couleurs »](../fiches/07-equilibrer-couleurs.md) explique comment neutraliser le ciel et utiliser les étoiles brillantes comme référence.

- intuition : la balance des blancs d'un appareil photo, en astronomie ;
- maths : médiane, rapports de flux, pourquoi on multiplie (gain) et pourquoi on décale (fond) ;
- pseudo-code, code commenté, parallèle PHP (tableau associatif `['r' => …, 'v' => …, 'b' => …]`) ;
- exercice : une étoile mesure R = 120, V = 100, B = 80. Quels facteurs la rendent blanche ?

## Ce qu'il me faut
Rien de particulier. Une image en bande étroite (si tu en as une) aidera la démo.

## Taille
M (la détection d'étoiles est une brique de base, à soigner).
