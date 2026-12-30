# Montage optique et Gaia · Maquette 49

[Ticket #12](https://github.com/arakeis/hellophotons/issues/12) · [Audit scientifique](AUDIT-12.md) · [Cohérence et transmission](IMPLEMENTATION-12.md)

Maquette validée par Arnaud le 30 décembre 2026. [Intégration à l’étape Couleurs](IMPLEMENTATION-12.md#déclaration-du-montage). Le prototype autonome reste disponible dans `mockups/49-montage-optique-gaia.html`. La photo de l’Iris provient de [l’empilement de 148 poses](../../app/public/stack/CREDITS.md) d’Arnaud de Villèle (NGC 7023, filtre L, ASI294MC Pro, CC BY 4.0). Le JPEG est intégré tel quel et recadré à l’affichage. La caméra et le filtre sont schématisés. Le menu Simulation fait varier les hypothèses pour cette même image. Aucun fichier de Luc, import CSV, accès Gaia, étalonnage ou enregistrement de projet.

## Déclarer ce que contient le profil

L’accolade repère les éléments décrits par le profil. Le cas d’ouverture illustre un montage déjà déclaré. Changer de filtre ou de fichier remet la réponse à « Je ne sais pas ». Le nombre de colonnes ne décide jamais de l’inclusion du filtre. La compatibilité du profil spectral suppose ici une réponse du montage documentée et complète, une image couleur linéaire et un champ résolu. Les conditions détaillées rappellent que les étoiles disponibles comptent aussi.

- **Filtre compté deux fois** affiche « 2× » quand le filtre figure dans les canaux et dans une colonne supplémentaire. Changer de profil et déclarer les canaux du montage complet. Aucune colonne n’est supprimée automatiquement.
- **Transmission séparée** suppose la caméra seule dans les canaux et la transmission du filtre dans le même CSV. Seule cette colonne intervient. La courbe de la fiche reste documentaire.
- **Luc · Antlia Tri-Band** laisse le modèle à préciser. Comparer les deux générations. Le blanc solaire reste une estimation et le profil spectral ne peut pas être choisi.
- **Courbe du filtre seule**, **Profil de la caméra seule**, **Ancien profil RVB** et **Couverture incomplète** expliquent les données manquantes pour un nouvel étalonnage. La réapplication d’une recette historique reste hors de ce parcours.
- **Bi-bande**, **Conflit entre deux nuits** et **Champ non résolu** montrent les restrictions et la marche à suivre.

Le choix d’une méthode ouvre un récapitulatif temporaire. « Modifier le montage » puis « Annuler » restaure le choix. La maquette ne valide aucune nouvelle combinaison scientifique.

## Contrôle local

Le 30 décembre 2026, parcours des onze scénarios à 320, 360, 728 et 1 150 px dans Chrome. Vérification des actions, des détails dépliés, des deux générations Antlia, du retour à une déclaration inconnue, de l’annulation et de l’absence de débordement horizontal. Contrôle visuel dans T3 en thème clair et sombre.
