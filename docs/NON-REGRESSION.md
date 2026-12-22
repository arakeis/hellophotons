# Vérifier une évolution avec une recette

Les nouvelles recettes contiennent les mesures des actions validées. Pour comparer deux versions de HelloPhotons, garder la source et la recette, créer une référence avec la version de confiance, puis lancer la vérification avec la version candidate. Les mesures portent sur les pixels de travail. Le zoom, l’éclaircissement d’écran et la position du séparateur n'interviennent jamais.

## Aperçus SD

Dans **Console technique → Aperçus SD**, les flèches ← et → permettent de parcourir les résultats du projet. **Ouvrir une recette…** accepte aussi un fichier `.recette.json` ou le `mesures.json` du laboratoire, sans relancer les traitements ni ouvrir le FITS.

Chaque entrée qui produit une image peut contenir un objet `previewSd` avec `width`, `height`, `screenStretch` et `dataUrl` (JPEG en Base64, qualité 88, grand côté limité à 960 px sans agrandissement). Les images linéaires utilisent l’éclaircissement d’écran. L’export reprend le rendu avec les étoiles et les annotations éventuelles, avant encodage du fichier. L’identification et les étapes passées ne créent aucune image. Les anciennes recettes restent lisibles et les aperçus manquants ne sont pas inventés.

Ces images servent au contrôle visuel. Le laboratoire recalcule les mesures sur les pixels de travail et ignore les JPEG fournis en entrée. Une recette partagée contient désormais des vues de la source et des rendus, y compris les signatures visibles.

## Rejouer localement

Depuis la racine du dépôt, après compilation du bundle macOS, adapter les chemins des deux entrées. Chaque dossier de résultat doit être nouveau. Les fichiers d’origine et les destinations d’export inscrites dans la recette restent intacts.

```sh
HP="$PWD/target/release/bundle/macos/HelloPhotons.app/Contents/MacOS/hellophotons"
FITS="$HOME/Downloads/M8_460x10s_77min.fits"
RECETTE="$HOME/Downloads/M8.recette.json"
DOSSIER="$(mktemp -d)"
"$HP" --laboratoire reference "$FITS" "$RECETTE" "$DOSSIER/reference" --repetitions 3
# Avec la version à contrôler, en conservant le même dossier de référence
"$HP" --laboratoire verifier "$FITS" "$DOSSIER/reference" "$DOSSIER/parcours" --repetitions 3
"$HP" --laboratoire verifier "$FITS" "$DOSSIER/reference" "$DOSSIER/finition" --isoler 9
```

Le raccourci suivant crée une référence de correction optique native sur le champ complet, sans recette préalable. L’étape 2 bis porte le numéro interne 11.

```sh
"$HP" --laboratoire optique "$FITS" "$DOSSIER/optique" --repetitions 5
"$HP" --laboratoire verifier "$FITS" "$DOSSIER/optique" "$DOSSIER/controle" --isoler 11 --repetitions 5
```

Sur les autres plateformes, utiliser l'exécutable `hellophotons` compilé pour la plateforme. L'option `--isoler` retient la dernière application de l'étape demandée. Elle recharge les résultats précédents, vérifie leurs empreintes et reconstitue le contexte, y compris les calques. Un ajustement repart de la source initiale de l'étape. Le parcours complet recalcule chaque action dans l’ordre.

Pour une recette ancienne, le premier contrôle de la source se limite au nom du fichier. Vérifier visuellement le résultat avant de l’adopter. L'ancien code de calcul n’est pas embarqué. Une correction native V1, V2 ou V3 rejouée aujourd’hui utilise la V4, avec la révision actualisée dans le résultat. Une recette récente permet déjà de vérifier les empreintes des actions lors de la création de la référence. Un écart à ce stade doit être expliqué avant d'utiliser cette référence.

### Moteurs externes

Le rejeu s’arrête si un moteur externe est nécessaire. Ajouter `--externes` pour autoriser les logiciels locaux. RC Astro et GraXpert utilisent la détection automatique. Une différence de version du CLI par rapport à la version enregistrée bloque la comparaison. StarNet nécessite `HP_STARNET_PATH` et `HP_STARNET_LICENSE` correspondant à la licence déjà acceptée. Aucun programme n'est choisi à partir d’un chemin de la recette. Le rejeu de Gaia reprend les gains et le ciel enregistrés, sans requête réseau. Il ne teste donc pas une nouvelle résolution du catalogue.

## Lire les résultats

- `rapport.json` donne le premier écart de pixels ou de fichiers (`firstDivergence`) et la première action dont le verdict change (`firstOutOfTolerance`). Les indices commencent à 1 et incluent les décisions dans la recette. La propriété `step` désigne l'étape. Un changement d'entrée en aval est signalé par `inputChanged`. Isoler cette étape avant de lui attribuer une régression.
- `mesures.json` regroupe la recette rejouée, les positions stellaires de référence, les mesures, les temps de calcul triés en millisecondes et les empreintes des exports. `seuils.json` contient les règles effectives. Seule une référence complète peut servir à une autre vérification.
- Pour chaque image modifiée de même géométrie, jusqu'à trois PNG montrent côte à côte la référence à gauche et le résultat à droite, avec la même courbe d’affichage. Les coordonnées et l’écart quadratique moyen (RMSE) des zones de 128 × 128 px au maximum figurent dans le rapport.
- Chaque instantané de référence `.f32` prend quatre octets par canal et par pixel. Prévoir environ 371 Mo **par action** sur un champ RVB de 5 577 × 5 549. Seul le laboratoire crée ces fichiers. Conserver les références validées en dehors du dossier de compilation pour les garder après un nettoyage.

| Code de sortie | Interprétation |
| --- | --- |
| 0 | Référence créée ou contrôle stable ou amélioré |
| 1 | Vérification impossible, par exemple source différente ou moteur manquant |
| 2 | À examiner, y compris une variation de durée ou des pixels différents sans explication par les indicateurs |
| 3 | Au moins une régression selon les règles de comparaison |

Les temps sont comparés à partir de trois répétitions des deux côtés, avec un maximum de 25. Utiliser la même machine au repos, la même configuration et une compilation optimisée. La durée du laboratoire comprend l'encodage et la lecture de contrôle à l’export. Les autres étapes excluent le calcul des mesures, les instantanés et l'affichage.

## Indicateurs et versionnement

Chaque action contient `params`, l'horodatage UTC `at` et la durée de commande `duration_ms`. Dans `quality`, `algorithm` identifie le traitement, `algorithmVersion` sa révision et `metricsVersion` les formules de mesure. Le champ `computeMs` reprend le temps de préparation de l'aperçu si `previewReused` vaut vrai. Il vaut `null` pour une décision sans calcul. Les versions du logiciel, du moteur et du modèle sont distinctes. Les versions externes inconnues restent à `null`.

Les empreintes `sha256-tree-v1` couvrent toute la géométrie et les plans flottants en blocs ordonnés de 262 144 valeurs. Les statistiques courantes utilisent au plus 16 384 pixels répartis sur l’image et 144 zones candidates pour les étoiles. Un petit défaut peut donc changer l'empreinte sans dépasser un seuil. Le laboratoire suit jusqu'à 256 positions fixes par action, avec neuf secteurs numérotés de 0 à 8 de gauche à droite et de haut en bas. Le centre porte le numéro 4. Une mesure impossible reste absente. Contrôler le nombre d’étoiles mesurables, surtout après séparation.

| Étape | Indicateurs utiles |
| --- | --- |
| Ouverture et recadrage | Dimensions, canaux, surface conservée, pixels invalides, dynamique P99 − P1 |
| Correction optique | Ellipticité, asymétrie, largeur équivalente gaussienne, écart rouge-bleu, déplacement et variation de flux |
| Gradient et couleurs | Dispersion des médianes de ciel sur 25 cases, écart des médianes des canaux |
| Netteté et bruit | Largeur, fraction de pixels sombres autour des étoiles, bruit par canal, rapport pic/bruit local, détails à 1 et 5 px |
| Étirement | Médiane, dynamique et fractions au noir et au blanc |
| Séparation | Pics résiduels et RMSE de recomposition de l'objet et des étoiles |
| Finition | Détails, saturation, ailes sombres et état des étoiles si présentes |
| Export | Dimensions du rendu, profondeur par format, empreinte du rendu et, dans le laboratoire, des fichiers encodés |

Les indicateurs sont des diagnostics. Par exemple, la largeur dérivée des moments n’est qu’une approximation de la FWHM. Les nébulosités peuvent aussi contribuer à la dispersion du ciel. Comparer les zones avant d’accepter un changement de référence.

### Personnaliser les tolérances

Une mesure est stable si l’écart absolu reste inférieur ou égal à `absolute + relative × |référence|`. Les sens `lower`, `higher` et `review` signifient respectivement qu’une baisse est préférable, qu’une hausse est préférable ou que les deux sens appellent une inspection. Le vérificateur hérite des seuils de la référence. Ajouter `--seuils fichier.json` pour remplacer certaines règles, par exemple pour l’ellipticité au centre à l’étape 2 bis.

```json
{
  "11.zone4.ellipticity": {"absolute": 0.002, "relative": 0.03, "direction": "lower"},
  "timeMs": {"absolute": 20, "relative": 0.25, "direction": "review"}
}
```

Lorsqu'un calcul évolue, augmenter sa révision dans `app/src-tauri/src/quality.rs` et conserver l’identifiant stable. Une modification de la définition des indicateurs impose d’augmenter `METRICS_VERSION` et de recréer séparément les références. Le format de recette possède sa propre version `schema_version`, actuellement 2.
