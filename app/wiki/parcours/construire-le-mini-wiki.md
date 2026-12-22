---
rubrique: Parcours
titre: Comment le mini-wiki est construit
resume: Chaque fiche est un fichier Markdown. Son en-tête fournit le titre et le résumé à l’index, à la recherche et aux infobulles.
mots: [documentation, Markdown, infobulle, gabarit, PHP, hors ligne]
---

## L’idée

Chaque fichier commence par un en-tête avec un titre, un résumé et une rubrique. Le reste contient les explications. Quand l’interface rencontre un lien comme [[histogramme]], elle cherche l’identifiant de la fiche et affiche son résumé.

En PHP, pense à un gabarit qui reçoit une ligne de la base de données. Le même champ peut servir dans une liste et dans une page de détail. Ici, les données viennent des fichiers Markdown intégrés à l’application.

## Exercice

Cherche « grain » dans l’index, ouvre **Réduire le bruit** et suis le terme [[MAD|mad]]. Le bouton **Retour** ramène à la fiche sur le bruit, puis aux résultats de la recherche.
