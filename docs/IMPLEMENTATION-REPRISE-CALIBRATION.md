# Compléter la calibration depuis une image empilée

31 décembre 2026 · maquette 58 validée par Arnaud. Intégration locale, sans installation ni diffusion.

## Parcours intégré

Le bilan comporte « Compléter la calibration ». Un espace dédié montre les lights, darks, flats et bias, la combinaison des prises en masters, puis la calibration, l’alignement et l’empilement. Le détail des dark-flats reste accessible séparément. Les vignettes viennent des FITS de la personne ; un master non encore calculé reste un emplacement vide marqué « à créer ». Les poses montrées aux étapes de traitement sont explicitement des représentations faites avec les brutes, pas des aperçus recalculés.

Depuis cet espace, il est possible d’importer des prises FITS, un dossier ou un master existant. Les associations s’appliquent à tous les groupes de l’empilement affiché ou à un seul groupe. Les lots incompatibles restent visibles avec leur motif. Les avertissements existants sur les températures et la calibration des flats se lisent à côté du rôle concerné. Le montage et le filtre des nouveaux flats doivent être confirmés. Un filtre absent peut être déclaré explicitement dans le projet, sans réécriture de l’original.

« Créer un nouvel empilement » lance explicitement le moteur existant. L’image précédente et son bilan restent disponibles, et le nouveau calcul écrit dans un dossier distinct. La sélection, les exclusions manuelles et les réglages sont conservés. Une sauvegarde de projet conserve les deux bilans et leurs propres calibrations.

## Isolation et dépendances

- L’éditeur utilise une copie du projet courant. Annuler restaure l’objet de projet précédent, ses modifications non enregistrées et sa préparation en mémoire. La fermeture de l’espace annule ce brouillon.
- L’import incrémental appelle l’inventaire natif sur les nouveaux chemins uniquement, sans scanner les lights ni la bibliothèque. Une lecture ou l’ajout d’un fichier n’exécute aucun traitement sur les lights.
- Le type demandé est respecté : prises brutes et masters sont deux imports distincts. Lights, résultats et fichiers d’un autre type ne sont pas associés implicitement.
- Si l’import fournit un seul lot compatible, il est proposé dans les associations visibles. Les ambiguïtés restent à trancher. Les associations des autres rôles et des autres groupes restent intactes ; une combinaison incohérente, dont dark et bias soustraits deux fois, bloque le lancement.
- La revue compare les associations effectives à celles du bilan source. Sans changement effectif, aucun nouveau calcul ne peut être lancé.
- Le bilan distingue les poses dont la calibration change des poses effectivement reprises pour l’empilement commun. Le moteur actuel reprend l’alignement et les projections du plan modifié ; les mesures non affectées et les masters valides peuvent être réutilisés par ses caches existants.
- Le réemploi contrôlé des transformations géométriques décrit dans l’étude n’est pas implémenté par ce parcours. Les formules et le moteur de calcul sont inchangés.

## Vérification

Contrôles de modèle : import sans changement effectif, groupe isolé dans un empilement commun, durée incompatible, confirmation des flats, double retrait du bias, type d’import, master flat invalidé quand sa correction change, échappement HTML et déclaration locale d’un filtre absent.

Le scénario natif `HP_UI_FILTERS=stack-calibration`, avec `HP_FILE` pointant sur un dossier de contrôle contenant `lights`, `darks`, `flats` et `bad`, calcule une première image, importe les calibrations, vérifie les blocages et l’annulation, recalcule, réemploie un master existant puis sauvegarde et rouvre les deux bilans. Il travaille dans un dossier neuf et ignore la bibliothèque personnelle. `stack-calibration-view` laisse l’éditeur ouvert avant le nouveau calcul pour le contrôle visuel.

Contrôles natifs français et anglais réussis sur des copies réelles d’IC 5070 : quatre lights importées, une exclusion conservée, trois darks combinés, un flat préparé. Les deux langues produisent les mêmes empreintes pour le premier FITS et pour le nouveau FITS. Le filtre absent de ce flat est déclaré pour vérifier le parcours ; ce contrôle n’établit pas à lui seul la qualité scientifique du choix du flat. Aucun fichier original n’est réécrit. Le premier FITS est relu et contrôlé par son empreinte après le second calcul.

Compilation UI et native réussie ; 323 tests UI réussis dans l’espace de travail partagé ; 317 tests réussis et TypeScript vérifié dans une copie du contenu exact du commit, sans les autres travaux locaux. Les neuf contrôles ciblés du modèle de reprise passent dans les deux configurations. Les données de test, leurs empreintes, les rapports natifs et les deux projets enregistrés restent dans le dossier de preuves local.

Preuves locales : `target/diagnostics/calibration-resume/`.

## Fichiers principaux

- `app/src/ui/stack-recalibration.ts` : import incrémental, choix et revue des dépendances.
- `app/src/ui/stack-calibration-view.ts` et `stack-calibration.css` : schéma avec les images réelles et contrôles.
- `app/src/ui/stacking.ts` : brouillon, opérations natives et scénario de contrôle.
- `app/src/ui/stack-report.ts` : accès depuis le résultat.
- Catalogues FR/EN et `app/tests/stack-recalibration.test.mjs`.

Référence : [étude des dépendances](ETUDE-REPRISE-CALIBRATION-STACKING.md).
