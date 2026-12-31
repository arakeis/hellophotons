---
rubrique: Parcours
titre: Affiner une planète avec quatre échelles
resume: Choisis la taille des détails à renforcer, vérifie les contours et compare deux groupes d’images du même film.
mots: [planète, ondelettes, multiéchelle, SER, Jupiter, Saturne, Mars, RVB]
---

Après l’empilement, choisis **Passer à la finition**. Observe un détail à l’intérieur du disque, par exemple une irrégularité dans une bande de Jupiter. Déplace la séparation pour voir si tu en lis mieux la forme.

## Quelle échelle régler ?

Ouvre **Régler les 4 échelles**. Chaque curseur renforce une taille de détail. Commence par les détails moyens. Les plus fins peuvent révéler une petite structure, mais aussi faire ressortir le grain. Les plus larges accentuent les grandes bandes et peuvent créer un liseré au bord du disque. Modifie un seul curseur à la fois.

Un profil mémorise ces quatre réglages, la réduction du bruit et le contraste. Tu décides quand le réutiliser. Les décalages et les teintes restent propres à la prise de vue.

## Pourquoi la couleur change-t-elle ?

L’alignement rapproche le rouge et le bleu du vert. Il ne restitue pas les détails brouillés par l’atmosphère. L’ajustement des teintes s’appuie sur les zones claires. Une planète peut être naturellement colorée. Désactive cette option pour comparer ou ajuste chaque gain.

Par défaut, les deux côtés partagent les mêmes réglages de couleur. Coche **Comparer au brut** pour voir l’empilement d’origine à gauche.

## Le détail se répète-t-il ?

**Vérifier un détail** répartit les images retenues par ordre de netteté, une sur deux. Compare A et B au même endroit. Une forme qui persiste est un indice utile. Un défaut de l’instrument peut persister lui aussi.

Le projet conserve la pile et la recette. Tu peux reprendre la finition sans le film. Pour reformer les deux groupes, il faut la vidéo d’origine. L’export FITS conserve le champ complet même quand la vue est agrandie.

## Reprendre une pile externe

Dans **Traitement planétaire**, ouvre un FITS ou TIFF, indique son origine et précise si sa netteté ou son contraste ont déjà été modifiés. En cas de doute, garde **État inconnu**. La pile s’ouvre sans renfort. Le FITS conserve les valeurs flottantes et les pixels manquants. Pour le partage, le TIFF 16 bits remplace les pixels manquants par du noir et ne reprend pas les métadonnées.

## Quand utiliser une PSF ?

Une étoile photographiée avec le même montage donne une estimation du flou, appelée PSF. Le filtre, la mise au point et la turbulence comptent. Une mesure faite dans d’autres conditions peut créer de faux détails.

Sur une pile linéaire sans accentuation, ouvre **Déconvolution avec une PSF**. Indique les conditions et les deux échelles en secondes d’arc par pixel, en tenant compte des redimensionnements. Importe une étoile isolée dans un carré monochrome de côté impair de 5 à 31 pixels. Soustrais le fond, centre le pic et conserve une marge sombre. Un sommet plat ou au maximum du format est refusé.

Commence avec deux itérations, sans renfort des quatre échelles. Regarde le bord du disque, les anneaux et les petites ombres. Ramène le curseur à zéro pour comparer. Si un contour se double, réduis le nombre d’itérations ou désactive la correction. Le projet enregistre la PSF active avec sa recette. Les profils de netteté ne la transmettent pas à une autre capture.
