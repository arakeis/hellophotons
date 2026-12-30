# Consulter les caractéristiques d’un filtre

[Ticket #11](https://github.com/arakeis/hellophotons/issues/11) · [Maquette 47 validée](MAQUETTE-47.md) · [Couverture et sources par modèle](CATALOGUE.md) · [Audit initial](AUDIT-11.md)

## Parcours

Depuis l’identification d’une image ou l’inventaire d’empilement, ouvrir « Mes filtres » puis la fiche d’un modèle. « Sources et conditions » indique la date de revue et donne accès aux documents consultés. La lecture fonctionne hors ligne. Seule l’ouverture des liens externes nécessite une connexion.

Les 32 références auditées donnent 33 fiches après séparation des deux formats du SV240. Un nom ambigu laisse le choix ouvert. On peut comparer les diamètres du SV240 ou les générations de l’Antlia Triband RGB Ultra avant de choisir. Une fiche incomplète reste sélectionnable.

Dans un [projet déjà enregistré](IMPLEMENTATION-8.md), « Caractéristiques » présente d’abord la révision sauvegardée. Si une version plus récente du même modèle existe, on peut la consulter et revenir à la copie du projet. Ce changement de vue laisse intacts la définition sauvegardée, le choix du filtre et les pixels.

## Lecture des repères

- **CLS-CCD**. Deux points reliés sur la règle délimitent chaque plage publiée, de 450 à 520 nm et de 640 à 690 nm. Seule la position horizontale a une valeur numérique.
- **Askar Super D1**. « Position » situe les centres. « Largeur » compare les deux bandes à la même échelle. La remarque sur Hα et les tableaux sources expliquent l’écart de 0,3 nm.
- **L-eNhance**. Deux cadres en pointillés regroupent trois raies. Les dimensions des cadres ne codent aucune largeur. Les anciennes largeurs restent consultables avec leur avertissement dans un projet en révision 1.
- **Antlia Triband RGB Ultra**. La première génération est décrite à partir d’un exemplaire testé. Les spécifications fabricant de la deuxième restent sur sa fiche.
- **SV240**. Les disques comparent les diamètres nominaux. Chaque référence garde son triplet de largeurs en note, faute de correspondance certaine avec les fenêtres.

Le [catalogue](../../crates/hp-analyze/src/filter-catalogue.json) distingue les raies de référence des centres et les largeurs de bande des FWHM explicites. Aucune série de transmission avec autorisation de redistribution établie n’a été trouvée dans les sources examinées. Aucune courbe n’est reconstituée. Les [spectres personnels importés](IMPLEMENTATION-9-10.md) restent disponibles. La calibration Gaia reste inchangée.

## Contrôles reproductibles

Depuis la racine du dépôt, avec un exécutable local à jour pour les scénarios natifs.

```sh
(cd app && npm test)
cargo test --locked -p hp-analyze --lib
python3 scripts/test-antlia.py --library CHEMIN_D_UN_FITS_RVB_FLOTTANT
python3 scripts/test-antlia.py CHEMIN_D_UN_FITS_RVB_FLOTTANT
python3 scripts/test-filter-projects.py DOSSIER_DE_BRUTES_FITS --legacy CHEMIN_D_UN_ANCIEN_Filtre.hpstack
```

Le premier scénario natif parcourt les 33 fiches en français puis en anglais après redémarrage. Il contrôle les sources, les bornes, les largeurs et le changement de diamètre. Le deuxième simule le nom ambigu « Antlia Tri-Band » sur des copies FITS et XISF. Le troisième vérifie les projets d’empilement et de traitement après déplacement et réouverture hors ligne. L’option `--legacy` nécessite aussi le fichier `Filtre.hellophotons` voisin.
