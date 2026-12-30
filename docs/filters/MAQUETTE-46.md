# Mes filtres · Spectre · Maquette 46

[Catalogue spectral #1](https://github.com/arakeis/hellophotons/issues/1) · [Bandes #9](https://github.com/arakeis/hellophotons/issues/9) · [Import CSV #10](https://github.com/arakeis/hellophotons/issues/10)

[Maquette validée et intégrée](IMPLEMENTATION-9-10.md) dans la continuité du [volet « Mes filtres »](MAQUETTE-44.md). Le prototype autonome se trouve sur le Mac dans `mockups/46-spectre-des-filtres.html`. Il ouvre directement l’éditeur spectral, en français. L’enregistrement concerne la session de la maquette. Réinitialiser ou recharger rétablit les fiches de départ. Le projet en cours, les fichiers et la bibliothèque de HelloPhotons restent intacts.

## Parcours à essayer

- **Rubin LSST · Bande g** — Survoler ou toucher la courbe, puis essayer les flèches et les boutons de zoom. Revenir au spectre complet. Le trait ambré représente la largeur renseignée dans la fiche. Modifier la largeur déplace le repère sans déformer la courbe.
- **Optolong L-eXtreme** — Ouvrir la liste depuis le nom du filtre. Les centres et largeurs des deux fenêtres viennent du [catalogue](CATALOGUE.md). Les repères se lisent sur l’axe des longueurs d’onde. Aucun pourcentage de transmission ne peut en être déduit.
- **Antlia Triband RGB Ultra II** — Les trois fenêtres sont connues, leurs centres et largeurs restent vides. Plusieurs raies peuvent partager une fenêtre. Cette fiche d’essai ne préjuge pas du modèle utilisé par Luc.
- **Mon filtre** — Ajouter une bande, préciser l’origine des valeurs et les conditions disponibles. Essayer un CSV avec une erreur, puis un fichier valide. Vérifier l’aperçu, ajouter la courbe au brouillon et enregistrer. Changer de fiche et revenir. Tester aussi le remplacement, le retrait et l’annulation.

## Données et limites

L’image de la nébuleuse de l’Iris provient de 148 poses prises avec un filtre L par Arnaud de Villèle (CC BY 4.0). Changer la fiche d’essai ne recalcule aucun pixel. Les fiches de cette maquette sont des exemplaires de travail, distincts des fiches intégrées.

Le premier exemple reprend les 8 501 échantillons de [Rubin / LSST, filter_g.dat v1.9](https://github.com/lsst/throughputs/blob/0bcec2a6bec62e442a094df738ec2a9fdff844c5/baseline/filter_g.dat). Les [notes de référence](https://github.com/lsst/throughputs/blob/0bcec2a6bec62e442a094df738ec2a9fdff844c5/baseline/README.md) distinguent le filtre seul du système complet. La maquette reformate les points en CSV avec un pas de 0,1 nm et montre d’abord 350 à 650 nm. Le centre de 475 nm et la largeur de 151,9 nm sont des valeurs calculées pour cet exemple, à partir des deux franchissements à mi-hauteur du maximum, par interpolation linéaire. Elles ne constituent pas une mesure du filtre d’un utilisateur.

Le CSV d’essai attend deux colonnes `nm,transmission`. Le choix de l’unité est obligatoire. La virgule décimale est acceptée avec les séparateurs point-virgule et tabulation. La maquette limite les entrées à 2 Mo et 20 000 points. Elle affiche des segments entre les échantillons et coupe le tracé au-delà de cinq fois le pas médian inférieur. Cette convention d’affichage reste à évaluer pour les échantillonnages irréguliers. Les couleurs servent de repères visuels.

Le prototype traite les centres et largeurs à mi-hauteur. La saisie indépendante de bornes de fenêtre, la persistance dans les projets et la traduction anglaise sont disponibles dans l’application. Les données constructeur relèvent du [#11](https://github.com/arakeis/hellophotons/issues/11), la validation scientifique et les limites Gaia du [#12](https://github.com/arakeis/hellophotons/issues/12).

## Vérifications

39 contrôles réussis à chacune des largeurs 360, 728 et 1 280 px. Ils incluent la lecture au clavier, le zoom, les quatre exemples, les valeurs inconnues, la correction de saisie, le chargement d’un CSV local, les erreurs, le retrait, l’annulation et la sauvegarde en mémoire. Le téléchargement HTML a été comparé octet par octet au prototype, puis rouvert hors ligne avec la photo et la courbe.
