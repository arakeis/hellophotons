# Décrire le spectre d’un filtre personnel

[Bandes #9](https://github.com/arakeis/hellophotons/issues/9) · [Courbes #10](https://github.com/arakeis/hellophotons/issues/10) · [Maquette validée](MAQUETTE-46.md) · [Projets autonomes](IMPLEMENTATION-8.md)

Dans l’identification d’une image ou dans l’inventaire d’empilement, ouvre le choix du filtre puis **Mes filtres**. Crée une fiche ou choisis **Modifier le filtre**. Les modèles intégrés restent en lecture seule. La copie d’un modèle te permet de décrire ton propre exemplaire.

## Renseigner les bandes

Une ligne correspond à une fenêtre de transmission. Donne-lui un nom, par exemple « Hα + [S II] » si les deux raies passent dans la même fenêtre. Tu peux renseigner le centre, la largeur à mi-hauteur (FWHM) et les bornes, en nanomètres. Laisse les valeurs inconnues vides. Les bornes vont par deux et doivent encadrer le centre s’il est renseigné. Une fiche accepte jusqu’à 32 fenêtres.

Sous les bandes, indique si les valeurs viennent du fabricant, d’une mesure ou d’une estimation. Elles sont indiquées comme non vérifiées par défaut. Précise la référence et les conditions disponibles, par exemple le rapport d’ouverture utilisé lors de la mesure. La courbe possède ses propres champs d’origine et de conditions.

## Importer une courbe

Choisis **Importer un CSV**, puis un fichier UTF-8 ou colle les deux colonnes. Exemple de syntaxe avec des valeurs fictives en fraction.

```csv
nm;transmission
655,0;0,03
656,3;0,94
658,0;0,18
```

- L’en-tête est obligatoire. Sépare les deux colonnes par une virgule, un point-virgule ou une tabulation. Le point décimal fonctionne partout. Pour la virgule décimale, choisis le point-virgule ou la tabulation.
- Sélectionne explicitement la fraction de 0 à 1 ou le pourcentage de 0 à 100. Le fichier est limité à 2 000 000 octets et doit contenir 2 à 20 000 points. Les longueurs d’onde sont positives, en ordre strictement croissant. Corrige la ligne indiquée en cas d’erreur.
- Vérifie le nom, l’unité, le nombre de points et l’étendue avant d’accepter la courbe. **Échap** revient au brouillon sans remplacer la courbe. Le retrait d’une courbe demande une confirmation et conserve les bandes. Seul l’enregistrement de la fiche met à jour la bibliothèque.

## Lire le tracé

Le graphique affiche des pourcentages. Survole-le ou touche-le pour lire l’échantillon le plus proche. Au clavier, utilise les flèches gauche et droite pour avancer d’un point, haut et bas pour dix points, Début et Fin pour atteindre les extrémités, + et − pour zoomer autour du point. Le bouton de cadrage rétablit le domaine complet.

Les segments relient les échantillons. Le tracé s’interrompt dès qu’un intervalle dépasse cinq fois la médiane inférieure des pas du fichier. C’est une convention d’affichage. La couleur aide à situer les longueurs d’onde. Les repères ambrés superposés à la courbe représentent les bandes déclarées. Une barre de largeur est centrée sur la valeur saisie et les bornes connues apparaissent en pointillés sur l’axe. Sans CSV, seules les indications disponibles sont tracées.

## Conservation des données

La [bibliothèque](../../app/src-tauri/src/filters.rs) lit les anciennes fiches et passe en version 2 au premier enregistrement d’un spectre. Sa limite est de 32 Mio. Le [spectre](../../crates/hp-analyze/src/filter_spectrum.rs) contient les données numériques dans l’unité choisie, le nom du fichier sans chemin et les indications de provenance. Le CSV original n’est plus nécessaire après enregistrement.

Un [projet d’empilement](../../app/src/ui/stack-spectra.ts) regroupe les points par identifiant et révision dans l’inventaire et dans chaque groupe du bilan. La réouverture restaure les définitions à partir des données du projet. Les modifications de la bibliothèque ne changent ni les projets précédents ni les en-têtes des acquisitions.

Les projets de traitement `.hellophotons` gardent leur format habituel tant que le manifeste JSON tient dans 16 Mio. Si l’historique contenant un spectre dépasse cette limite, l’application essaie de compresser le manifeste avec zlib. Ce format de projet version 2 nécessite un lecteur à jour. Les blocs d’images et les aperçus restent inchangés. La limite est de 16 Mio compressés et 64 Mio décompressés. Si le projet dépasse encore ces limites, l’enregistrement échoue avant de remplacer le fichier existant.

Ces données décrivent le filtre seul. Elles ne servent ni de profil RVB de caméra ni de réponse photométrique pour Gaia. Les références du catalogue et l’évaluation scientifique sont suivies dans les tickets [#11](https://github.com/arakeis/hellophotons/issues/11) et [#12](https://github.com/arakeis/hellophotons/issues/12).

## Contrôles reproductibles

Avec un exécutable local à jour, les deux scénarios utilisent des dossiers de test isolés.

```sh
python3 scripts/test-antlia.py --library CHEMIN_D_UN_FITS_RVB_FLOTTANT
python3 scripts/test-filter-projects.py DOSSIER_DE_BRUTES_FITS --legacy CHEMIN_D_UN_ANCIEN_Filtre.hpstack
```

Le premier exerce les deux points d’entrée de l’éditeur, l’import, l’annulation et le redémarrage. Le second crée une pile et des projets de traitement, modifie puis supprime la fiche et rouvre les projets hors ligne. L’option `--legacy` nécessite aussi le fichier `Filtre.hellophotons` voisin.
