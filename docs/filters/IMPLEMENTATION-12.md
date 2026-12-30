# Filtres et Gaia · Cohérence des fiches et transmission

[Ticket #12](https://github.com/arakeis/hellophotons/issues/12) · [Audit scientifique](AUDIT-12.md) · [Projets et bilans](IMPLEMENTATION-8.md) · [Spectres personnels](IMPLEMENTATION-9-10.md)

## Deux copies d’une fiche

Un identifiant et une révision peuvent désigner deux copies modifiées séparément. La comparaison porte aussi sur la définition sauvegardée, notamment les bandes, chaque point, l’unité, la provenance et les conditions. Elle tolère les changements d’ordre des propriétés JSON. Deux noms d’acquisition différents peuvent toujours désigner la même définition.

- Les clés de regroupement historiques restent lisibles. Un conflit de définitions empêche de valider la pile ou de rapprocher un flat et une brute. Remplacer la fiche par une copie divergente annule la confirmation de calibration et conserve les liens à revoir.
- Dans un plan compact, le moteur compare les spectres conservés dans chaque groupe. Il rattache les points à la fiche du master flat avant de calculer sa clé de cache et d’enregistrer sa définition.
- Un bilan relit les poses retenues du plan calculé. Si leurs fiches divergent, le passage au traitement transmet un filtre à préciser. Aucune des deux copies ne l’emporte et le libellé du FITS ne déclenche pas une nouvelle attribution automatique.
- Le rappel local d’un profil utilise une empreinte SHA-256 de la fiche personnelle complète. Les clés anciennes sans empreinte restent en place. Pour une fiche personnelle, réimporter le CSV si le profil n’existe que dans cet ancien cache. Les profils enregistrés dans une recette restent utilisables. Les règles de rappel des modèles intégrés conformes au catalogue et des catégories génériques sont conservées.

## Une seule transmission au calcul

Le profil RVB importé reste l’unique source de pondération instrumentale de Gaia. Une courbe attachée à la fiche du filtre reste disponible à la consultation. Elle ne s’ajoute à aucun de ces profils.

| Entrée | Valeur enregistrée dans le profil | Traitement |
|---|---|---|
| CSV `nm,r,v,b` | `transmissionSource = rgb` | Canaux tels quels. La valeur de remplissage de la cinquième colonne interne doit rester à 1. |
| CSV `nm,r,v,b,transmission` | `transmissionSource = csvColumn` | Interpoler les colonnes séparément puis appliquer une seule fois la transmission du CSV. |
| Ancienne recette sans indication | Champ absent | Reprendre les valeurs historiques à l’identique, y compris les facteurs à 1. |

Une demande d’aperçu ou d’application de Gaia qui fournit une transmission supplémentaire est rejetée avant le calcul. Un CSV à quatre colonnes peut déjà inclure tout le montage. Le nombre de colonnes ne permet pas de le déterminer. Si les trois canaux intègrent déjà le filtre, importer uniquement les quatre colonnes. Un CSV contenant à la fois des canaux préfiltrés et le même filtre en cinquième colonne reste physiquement indétectable à partir des seuls nombres.

## Déclaration du montage

À l’étape **Couleurs**, ouvrir **Montage optique**. Le schéma de la [maquette 49](MAQUETTE-49.md) reprend un extrait central de l’image ouverte. Les rayons et les composants sont schématiques. La caméra vient de l’acquisition et le filtre de la définition conservée avec le projet. Le bouton du filtre ramène à l’identification de l’étape 1, où les modèles, catégories génériques et fiches personnelles sont déjà disponibles.

Un fichier du cache local est proposé sans reprendre sa déclaration pour une nouvelle image. Un nouvel import remet la question sur « Je ne sais pas ». Le choix reste local au volet jusqu’à la validation. Le bouton Annuler ou Échap laisse le réglage intact. Le choix du montage ne déclenche aucun téléchargement Gaia. L’aperçu puis l’application utilisent la méthode retenue. Un échec de Gaia laisse le choix de la suite à l’utilisateur.

| Montage pour un nouveau calcul | Proposition |
|---|---|
| Large bande ou coupe UV/IR, RVB mesuré avec le filtre, quatre colonnes | Gaia XP avec les canaux tels quels, `filterInRgb = true`. |
| Même montage, caméra seule dans les canaux, transmission du filtre dans le CSV | Gaia XP avec une multiplication, `filterInRgb = false`. |
| Canaux déjà filtrés et cinquième colonne | Double comptage signalé. Changer de fichier ou équilibrer sans Gaia. Aucun retrait de colonne automatique. |
| Caméra seule sans la transmission, courbe de fiche seule, déclaration ou couverture incertaine | Écarter le profil, demander un autre fichier ou utiliser le blanc solaire. |
| Filtre antipollution identifié, dont les deux Antlia Triband RGB Ultra | Estimation du blanc solaire ou équilibrage intégré. La catégorie ne garantit pas la fiabilité des couleurs avec des fenêtres multiples. Pas de nouveau calcul XP pour cette catégorie. |
| Filtre ambigu, inconnu ou conflit de fiches | Préciser le filtre dans l’identification. Aucun choix selon l’ordre des poses. |
| Bi-bande, HOO, SHO | Équilibrage des canaux sans Gaia. |
| Champ non résolu | Résoudre le champ ou équilibrer sans Gaia. |

Pour Gaia, le moteur vérifie l’image couleur linéaire, l’identité OSC, l’astrométrie et la concordance avec le filtre du projet. Les conditions de mesure du CSV et la réalité de son association au matériel restent à vérifier par l’utilisateur. Les contrôles de forme ne permettent pas de les établir.

## Couverture et reproductibilité

Le [moteur](../../crates/hp-process/src/color_profile.rs) conserve le lecteur CSV et le calcul des poids. Le volet appelle la vérification native avant de proposer le profil. Pour un nouvel aperçu ou une nouvelle application, Gaia refait les mêmes contrôles avant toute consultation réseau ou réutilisation d’aperçu.

- Une réponse effective non nulle à une borne intérieure à 336–1 020 nm signale une coupure possible. Un profil plus court avec des extrémités nulles peut rester admissible.
- Un intervalle supérieur au double du pas médian inférieur, avec un pas de référence minimal de 2 nm, signale une lacune possible. Ce critère prudent peut écarter un échantillonnage irrégulier légitime. Il ne prouve ni la résolution ni la complétude d’un fichier régulier. Conserver les mesures et demander une source mieux documentée. Ne pas combler artificiellement les lacunes.
- La [recette Gaia](../../app/src-tauri/src/gaia.rs) conserve la méthode et sa version, le blanc, la caméra, la catégorie et la fiche du projet lorsqu’elle existe. Pour XP, elle contient les valeurs du CSV normalisées en fractions, son nom, la déclaration, la grille en nm, l’interpolation et l’empreinte SHA-256 du profil sérialisé avec sa déclaration. Les gains, le ciel et le nombre de références restent enregistrés. Le rapport du projet conserve les étoiles retenues et les couleurs Gaia.
- Une ancienne recette reste lisible hors ligne. Les contrôles de nouvelle acquisition ne s’appliquent pas à son rejeu. Si la provenance des colonnes manque, réimporter le CSV avant de refaire un étalonnage spectral.

## Vérification

```sh
node --import ./app/tests/locale-fixture.mjs scripts/audit-gaia-filters.mjs
(cd app && npm run build && npm test)
cargo test --locked -p hp-stack -p hp-process --lib -- filter dark_flat_bias_and_master_reuse color_profile:: color::
cargo test --locked -p hellophotons --lib gaia
cargo run --locked -p hp-process --example audit_gaia | diff -u docs/filters/AUDIT-12.csv -
```

Le [diagnostic](../../scripts/audit-gaia-filters.mjs) doit trouver deux clés distinctes pour les courbes à 90 % et 20 % à 500 nm, une proposition commune pour les copies identiques et aucune proposition pour les deux ordres divergents. Le [banc numérique](../../crates/hp-process/examples/audit_gaia.rs) inclut volontairement un fichier déjà doublé pour mesurer son effet. Les 13 résultats de référence restent applicables.

### Parcours dans l’application de développement

Après la compilation de l’interface et de l’exécutable de développement, utiliser un dossier de brutes de la même série pour le transfert. Le test du montage attend une copie d’un projet couleur résolu ouvert sur l’étape 4 avec un blanc solaire déjà appliqué. Les CSV d’essai sont synthétiques. Le stockage de session isole le test du cache de profils de l’utilisateur.

```sh
python3 scripts/test-filter-projects.py DOSSIER_DE_BRUTES_FITS
controle=$(mktemp -d)
for langue in fr en; do
  HP_AUTOTEST="$controle/$langue.json" HP_UI_FILTERS=optical \
  HP_FILE="$PWD/target/diagnostics/gaia-iris/iris.hellophotons" \
  target/debug/hellophotons -AppleLanguages "($langue)"
done
HP_GAIA_IRIS="$PWD/target/diagnostics/gaia-iris/iris.hellophotons" \
cargo test --locked -p hellophotons --lib gaia::tests::iris_gaia_display -- --ignored --exact
```

Le transfert sur six poses d’IC 5070 retrouve la même empreinte du rendu brut 256 × 192 lors de la création en français et à la réouverture en anglais. La bibliothèque de contrôle est vide et les poses sont hors ligne à la réouverture. Les fichiers sources restent identiques.

### Résultats du 30 décembre 2026

- Compilation de l’interface et de l’application de développement réussie. 272 tests d’interface réussis, puis 37 tests ciblés après les dernières retouches.
- 8 tests du moteur et 30 tests natifs ciblés réussis. Sur les quatre scénarios à données externes exclus par défaut, celui de l’Iris a été lancé séparément. Les deux tests Gaia en ligne et celui de l’ancien projet M51 n’ont pas été exécutés.
- NGC 7023 dans la fenêtre Tauri en français et en anglais. Le parcours vérifie l’extrait d’image, les deux formats CSV, la remise à zéro de la déclaration, l’avertissement de double transmission, l’annulation, le refus du profil tronqué à 480–700 nm et le retour au blanc solaire. Les 196 608 octets du rendu brut de contrôle sont identiques avant et après le parcours.
- Le test Rust retrouve 196 références sur la même image. Réappliquer le réglage historique produit exactement les mêmes pixels sur toute l’image. Les 13 résultats du banc numérique sont identiques au CSV de référence.

## Limites scientifiques

Aucune combinaison d’une courbe indépendante avec une réponse caméra n’est activée. La qualification de nouvelles combinaisons nécessiterait le jeu de spectres indépendants et les contrôles de l’[audit](AUDIT-12.md#critères-proposés-pour-la-suite-du-ticket). Les données disponibles ne valident pas la réponse de l’équipement de Luc.
