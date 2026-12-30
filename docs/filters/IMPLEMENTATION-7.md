# Mes filtres dans HelloPhotons

[Ticket #7](https://github.com/arakeis/hellophotons/issues/7) · [Volet latéral validé](MAQUETTE-44.md) · [Catalogue intégré](CATALOGUE.md)

## Utilisation

Dans « Charger et identifier » ou dans l’inventaire d’empilement, ouvrir « Préciser le filtre » ou « Modifier ». Le volet indique le nom lu dans le fichier et les modèles possibles. La recherche porte sur la marque, le modèle et les alias. Un résultat de recherche partielle n’est jamais sélectionné automatiquement.

- **Utiliser pour ce projet** conserve le choix pour l’image ou la sélection de poses. Confirmer ensuite l’étape d’identification si nécessaire. Pour un choix ponctuel de catégorie ou « Sans filtre », utiliser « Saisir pour ce projet uniquement ».
- **Enregistrer dans Mes filtres** crée une fiche locale réutilisable hors ligne. Le fabricant est facultatif. Un nom suffit si le type physique est inconnu. Ajouter explicitement les noms employés par le logiciel d’acquisition, séparés par des virgules. Enregistrer la fiche laisse le choix du projet intact.
- **Créer une copie dans Mes filtres** reprend le fabricant et le type physique du modèle intégré. La copie a son propre identifiant et ses propres alias. Les données spectrales du modèle d’origine restent sur la fiche du fabricant.
- **Modifier** conserve l’identifiant personnel et augmente la révision. **Supprimer** demande une confirmation. Les fiches intégrées restent disponibles. Échap revient à l’écran précédent.

Les alias partagés exigent une confirmation à l’enregistrement puis un choix à l’import. Les noms génériques réservés, comme L ou Sans filtre, et les compositions SHO et HOO restent distincts des produits physiques. Un filtre bi-bande personnel sans autre information ne déclenche pas automatiquement un traitement Hα/OIII.

## Fonctionnement

Le [moteur Rust](../../crates/hp-analyze/src/filter.rs) construit une table de correspondances exactes. Tauri fournit cet index aux deux écrans au démarrage et après chaque écriture. L’identité d’un modèle, son type physique et les méthodes de traitement disponibles sont distincts. Les 32 modèles intégrés conservent leurs références fabricant. Un type saisi par l’utilisateur est une déclaration personnelle.

Le [stockage](../../app/src-tauri/src/filters.rs) se trouve dans le sous-dossier `filters` des données locales de l’application. La version de `filters.json` est indépendante de la révision des fiches. Le premier [spectre enregistré](IMPLEMENTATION-9-10.md) fait passer le fichier de la version 1 à la version 2. Chaque modification est validée avant écriture dans un fichier temporaire voisin, synchronisation et remplacement atomique. Un verrou et une comparaison de l’état sur disque empêchent d’écraser la modification d’une autre instance. Dans ce cas, relancer l’application avant de réessayer.

Si le fichier principal est illisible au format attendu, l’application essaie `filters.backup.json`. En cas de récupération, le prochain enregistrement garde une copie du fichier endommagé sous un nom distinct. Sans sauvegarde valide, le catalogue intégré reste utilisable et l’écriture est désactivée. Les problèmes d’accès et les versions incompatibles interdisent également l’écriture.

Les choix explicites conservent nom source, libellé et catégorie, avec identifiant et révision pour les fiches du catalogue. Les anciens choix sans référence restent lisibles. La copie complète et autonome des définitions, la reprise entre projets et la migration des profils relèvent du [#8](https://github.com/arakeis/hellophotons/issues/8). Le ticket #7 n’ajoute ni courbes, ni nouvelle méthode Gaia, ni changement des règles d’association des flats.

## Rejouer le contrôle natif

Avec l’application compilée et un FITS RVB linéaire en trois plans float32, lancer depuis la racine du dépôt sous macOS dans une session graphique.

```sh
python3 scripts/test-antlia.py --library chemin/vers/image.fits
```

Le script fabrique une copie avec le libellé fictif « Antlia Tri-Band », puis ouvre deux processus successifs. Les rapports et la bibliothèque d’essai se trouvent dans un dossier neuf sous `target/diagnostics/filters/`. Le scénario du [#6](IMPLEMENTATION-6.md) reste disponible sans `--library`.

## Vérification du 28 décembre 2026

Essais dans la fenêtre native de développement sous macOS, sur les pixels d’une image réelle de M51. Seuls les libellés de filtre ont été simulés pour reproduire une ambiguïté. Le modèle exact de Luc reste à confirmer avec son fichier.

- Les 21 contrôles du #7 ont réussi. Création et modification en français, puis réouverture en anglais avec le même identifiant. Le nom partagé a présenté trois candidats sans sélection automatique. La fiche a été choisie dans les deux parcours, puis supprimée sans altérer le projet confirmé.
- Les 23 contrôles FITS et les 22 contrôles XISF du #6 ont réussi, avec vérification des empreintes des fichiers et comparaison des pixels de l’aperçu. Un premier essai XISF a échoué sur le focus du champ de saisie ponctuelle. L’incident ne s’est reproduit ni au second essai isolé ni en rejouant FITS puis XISF avec le même binaire.
- Les 14 tests Rust ciblés et les 234 tests d’interface ont réussi. Les compilations de l’interface et de l’application de développement ont abouti. Les rapports natifs sont conservés localement dans `target/diagnostics/filter-44/verified/`.
