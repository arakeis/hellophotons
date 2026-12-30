# Conserver le filtre avec le projet

[Ticket #8](https://github.com/arakeis/hellophotons/issues/8) · [Reconnaissance](IMPLEMENTATION-6.md) · [Mes filtres](IMPLEMENTATION-7.md)

Quand tu rouvres un projet, le filtre garde la définition utilisée à l’époque. Tu peux renommer ou supprimer une fiche personnelle, ou ouvrir le projet sur un autre ordinateur. Le catalogue de cet ordinateur reste intact.

## Changer de filtre

Dans l’inventaire ou dans « Charger et identifier », utilise le [volet validé](MAQUETTE-44.md) pour choisir une autre fiche. Le champ de regroupement et le nom de la prise de vue restent distincts. Aucune écriture d’en-tête ne se fait par cette action.

- **Empilement.** Après un changement de modèle, vérifie les associations de calibration. Deux modèles différents qui portent le même nom de groupe restent séparés. En cas d’alias ambigu, précise le modèle des poses et des flats concernés. Le choix d’une catégorie de traitement ne résout pas une ambiguïté physique.
- **Traitement.** Le choix modifie les propositions de couleur. Si des traitements ont déjà été appliqués, la confirmation de variante indique les étapes à refaire et garde la version précédente. Annuler laisse l’image intacte. Si le retour à l’identification n’est plus disponible dans l’historique, l’application indique qu’il faut repartir de l’image d’origine.
- **Transfert.** Utilise « Poursuivre le traitement » depuis le bilan. L’ouverture du FITS seul donne accès aux informations inscrites dans l’en-tête. Le détail de la fiche voyage dans les projets et le bilan.

## Données conservées

Le [choix du filtre](../../crates/hp-analyze/src/filter.rs) garde le nom brut, le nom retenu, la catégorie de traitement et, le cas échéant, l’identifiant et la révision. La copie versionnée `snapshot` précise l’origine du choix (métadonnées, sélection ou saisie), son état de résolution et la définition connue. Une fiche intégrée conserve ses bandes, ses références et ses notes. Une [fiche personnelle avec spectre](IMPLEMENTATION-9-10.md) conserve les bandes, les points importés, les unités et les sources. Les données inconnues restent inconnues.

- Dans un [projet d’empilement](../../app/src/ui/stack-model.ts), les associations sont indexées par empreinte. Les poses et les flats du plan calculé gardent leur propre copie dans le bilan. Modifier l’inventaire ne réécrit pas les anciens bilans.
- Dans un [projet de traitement](../../app/src-tauri/src/project_file.rs), la proposition survit à un enregistrement avant confirmation. L’identification validée et la recette conservent le choix effectif. Le lien avec l’empilement garde aussi les noms sources. Les anciens formats restent lisibles. Une ancienne révision absente du projet et de la bibliothèque ne peut pas être reconstituée.
- Les [profils couleur](../../app/src/ui/filter-profile.ts) restent associés à la caméra, au nom acquis et à la catégorie. Les nouvelles clés distinguent la fiche et sa révision. Les anciennes clés restent disponibles pour les anciens projets et les correspondances non ambiguës compatibles. Une suppression dans le nouveau format empêche le profil historique de réapparaître sans effacer l’ancienne clé. Un profil déjà appliqué reste dans la recette.

La copie d’une définition ne remplace ni les poses sources pour un nouvel empilement, ni un profil de réponse de caméra. Les restrictions Gaia et les contrôles du capteur, de la focale, du gain, de l’offset et de l’exposition restent en vigueur.

## Contrôle reproductible

Après compilation de l’interface et de l’application de développement, lancer depuis la racine du dépôt avec un dossier contenant uniquement des brutes FITS d’une même série. L’option `--legacy` accepte le couple de projets « Filtre » produit par le [scénario Antlia](../../scripts/test-antlia.py).

```sh
python3 scripts/test-filter-projects.py chemin/vers/brutes --legacy chemin/vers/Filtre.hpstack
```

Le [scénario natif](../../scripts/test-filter-projects.py) utilise des copies temporaires, une fiche de contrôle et deux bibliothèques d’essai indépendantes. Il masque les chemins des poses et du résultat pendant la réouverture des copies. Les rapports et les fichiers de travail restent dans le dossier temporaire annoncé au démarrage.

## Vérification du 28 décembre 2026

L’application macOS a empilé six poses réelles de 120 s d’IC 5070. Le nom acquis `L` a été associé à une fiche fictive « Filtre de contrôle ». Après le passage au traitement, l’essai a enregistré la proposition puis l’identification confirmée, modifié la fiche et supprimé celle-ci.

La réouverture en anglais avec une bibliothèque vide a restitué la proposition, le nom source, la fiche à sa première révision et le choix inscrit dans la recette. Le rendu brut de 256 × 192 pixels a gardé la même empreinte SHA-256. Les fichiers sources sont restés identiques. Ce transfert entre deux processus sur le même Mac simule un second poste. Il ne couvre pas un autre système d’exploitation.

Les deux anciens projets Antlia du scénario #6 se rouvrent. Les 241 tests d’interface et les 23 tests Rust ciblés passent. Le test Rust de restauration compare aussi tous les pixels de son image de référence. La compilation de l’interface et de l’application, Clippy avec avertissements bloquants et le contrôle de formatage Rust ont réussi.

Les scénarios de régression Antlia totalisent 23 contrôles FITS, 22 contrôles XISF et 21 contrôles de la bibliothèque personnelle. L’essai XISF a dépassé le délai initial de 180 secondes, puis a réussi seul sur la même copie avec un délai plus long. Les empreintes des fichiers FITS et XISF sont inchangées.
