# Parcours post-stacking en images et versions

Maquette 56 validée par Arnaud le 31 décembre 2026. Intégration locale sur `main` ; sans installation ni publication.

## Parcours retenu

- La colonne conserve ses dimensions. Les étapes appliquées précédentes montrent leur JPEG enregistré, entier, à la place du pictogramme. L'étape active garde son pictogramme, même lorsqu'on consulte un autre résultat.
- Un ancien projet sans JPEG garde ses pictogrammes. Une étape passée ou à faire ne reçoit aucune image fictive.
- Consulter une étape antérieure recharge les paramètres utilisés depuis son instantané disponible. Les curseurs modifient un brouillon ; ils ne changent ni les pixels actifs ni la recette, et ne déclenchent aucun aperçu avant confirmation.
- « Prévisualiser » présente les résultats suivants concernés et trois choix : créer une variante, reprendre ce parcours, annuler. Échap et la fermeture de l'alerte annulent.
- La variante écrit d'abord les projets complets. La reprise n'intervient qu'après la réussite des écritures. Le parcours de départ reste accessible.
- La reprise sur place retire les actions suivantes de l'historique actif et du rétablissement. Les exports déjà écrits ne sont pas supprimés. Les paramètres modifiés restent en attente jusqu'à leur application.
- L'annulation laisse les pixels et la recette intacts, et conserve le brouillon pour pouvoir le retoucher.

## Versions

Chaque version est un projet `.hellophotons` autonome. Les liens de famille et les brouillons sont enregistrés dans l'espace de travail du projet ; une liste locale complète les liens d'un fichier plus ancien lorsqu'une nouvelle variante est connue sur ce Mac.

Le sélecteur reste absent tant qu'il n'y a pas de variante. Il apparaît dans la barre du haut dès la première variante. Changer de version sauvegarde celle que l'on quitte, puis ouvre celle que l'on a choisie. Un échec de sauvegarde arrête le changement.

Les liens désignent les chemins enregistrés sur l'ordinateur. Déplacer un projet seul ne transporte pas ses fichiers voisins. L'image et les paramètres appliqués restent autonomes dans chaque projet.

## Limites de reprise

Les JPEG restent des images de consultation et ne servent jamais d'entrée au moteur. La reprise exige encore l'instantané pleine résolution de l'étape, soumis à la limite de l'historique existante. Les anciennes étapes dont l'instantané a été évincé restent consultables selon les possibilités antérieures ; aucune image de travail n'est reconstruite depuis un JPEG.

Pour les poussières, les réglages des zones appliquées sont consultables sans rouvrir l'établi actif. Les nouveaux points et recherches sont disponibles après la reprise confirmée.

## Vérification

Le scénario natif `HP_UI_CONTRACT=versions`, avec `HP_FILE` désignant le FITS de contrôle, calcule un parcours réel (recadrage, netteté, débruitage, étirement). Il vérifie l'édition sans modification de pixels, l'annulation, la variante, les deux réouvertures, la reprise sur place et la conservation du brouillon après sauvegarde. Les fichiers d'essai et la sauvegarde de secours restent dans le dossier du rapport ; le profil WebKit est isolé.

Les tests UI ciblés couvrent aussi l'absence initiale du sélecteur, les liens de famille, les moteurs et nombres importés dans les brouillons, les vignettes et la conservation de l'icône active.

Validation du 31 décembre : 308 tests UI, compilation UI et native, Clippy strict et format réussis. Les 21 contrôles natifs M51 passent dans le dernier binaire. La vraie fenêtre a été contrôlée à 300 px, avec les paramètres d’un recadrage précédent, les trois choix et le sélecteur. Captures et journaux locaux : `target/diagnostics/post-stacking-versions-20261231/`.
