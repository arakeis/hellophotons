# P0.4 · De la vidéo au projet planétaire

[Retour au dossier P0](../PLAN-PLANETAIRE-V2-P0.md) · Proposition à valider avant intégration

## Parcours retenu pour la maquette

**Fichier → Empiler des vidéos planétaires…** ouvre la même commande qu’à l’accueil, près d’« Empiler des images… ». Le sélecteur propose les formats pris en charge. La première mise en œuvre porte sur une seule capture. L’ouverture directe d’une pile TIFF ou FITS entrera en P3 au niveau de la finition, avec une provenance externe explicite.

| Écran | Ce que l’on voit | Action principale dans l’application | Détail à la demande |
|---|---|---|---|
| 1 · Vidéo, P1 | Image décodée, position et UTC si disponible, nombre lisible, format, dimensions, anomalie éventuelle | Parcourir la vidéo. « Analyser les images » apparaîtra en P2 | Caméra, heure d’en-tête, provenance et correction des temps, profondeur et interprétation |
| 2 · Tri, P2 | Classement, deux images témoins et nombre retenu. Les exclusions techniques sont comptées à part | Choisir le nombre puis « Empiler » | Motifs d’exclusion, référence, zone suivie, réglages d’alignement et estimation des ressources |
| 3 · Pile, P2 | Image calculée et comparaison à stretching identique. Indiquer les deux effectifs et les replis locaux | Revoir la sélection ou, en P3, « Traiter cette pile » | Couverture, paramètres, durée, export du brut et sauvegarde de séance |
| 4 · Finition, P3 | Pile brute et aperçu de l’opération active | Appliquer une étape puis exporter et enregistrer le projet | Réglages, historique, comparaison à la pile brute et provenance |

Réutiliser le mini-wiki à côté des décisions. Expliquer pourquoi l’heure peut manquer, ce que gagne et perd une sélection courte et comment reconnaître un liseré. Les mêmes composants servent à comparer et ajuster dans les deux parcours. Les réglages exploratoires n’altèrent jamais le brut.

**Cas à traiter avant intégration.** En-tête illisible, proposer un autre fichier. Dernière image partielle, afficher « 7 images lisibles sur 8 » et demander l’ouverture partielle. Temps absents, afficher « Heure inconnue » et permettre l’inspection. Un fichier sans heure fiable ne participe pas à une dérotation automatique. Une tâche ne signale que des progrès mesurés. Après annulation, garder l’état validé précédent.

## Maquette locale et vérification

Générer `mockups/planetary-p0-parcours.html` depuis la racine avec `python3 tools/planetary-p0/mockup.py` après les [mesures](references.md). Le [gabarit](../../tools/planetary-p0/parcours.html) et le [générateur](../../tools/planetary-p0/mockup.py) sont versionnés. Le HTML autonome contient les aperçus des auteurs et reste hors Git.

- Jupiter, Saturne et Mars proposent cinq images datées, les deux extrêmes du classement, quatre fractions et les piles correspondantes. La sélection initiale de 25 % est un exemple. Les références à 100 % isolent le recentrage et permettent la comparaison avec PSS. La pile destinée à la finition reprend le nombre choisi et la translation globale.
- La Lune illustre le mono 16 bits. Le cas tronqué reprend un extrait volontairement coupé de Mars. Ces deux cas se limitent à l’inspection. Les aperçus sont des JPEG d’affichage, sans balance des blancs automatique. Toutes les mesures sont faites sur les données numériques originales ou les piles non compressées.
- Les commandes « Voir » ouvrent des résultats précalculés. La maquette ne lit pas de nouveau fichier et ne lance pas un calcul. Le dernier écran montre la pile transmise, sans simuler un traitement de finition.
- Contrôle local dans Chrome à 360, 728 et 1 140 px, 243 états vérifiés. Ouverture via Fichier, cinq positions, alertes, témoins, fractions, comparaisons, séparation au clavier, touche C, grossissement et retour au tri. Aucune erreur de page ni débordement horizontal constaté.

**Validation encore attendue.** Arnaud examine le libellé et l’accès, la lisibilité des temps et alertes, le choix des images et le passage de la pile au projet. Les captures sont celles du corpus public. Revoir sur ses propres acquisitions avant intégration de l’écran concerné. Le contrôle dans la fenêtre Tauri aura lieu après développement. Les écrans détaillés de P2 et P3 auront leur propre validation.
