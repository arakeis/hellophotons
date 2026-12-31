# Planétaire V2 — P4 · Séries, rotations et assemblage RVB

31 décembre 2026 · [Plan V2](PLAN-PLANETAIRE-V2.md) · [Finition P3](PLAN-PLANETAIRE-V2-P3.md)

**Terminé sur Mac pour le périmètre décrit ci-dessous.** Arnaud a validé la chronologie et les commandes de lecture de la [maquette interactive](../tools/planetary-p4/review.html). Il a aussi validé la [comparaison des corrections](../tools/planetary-p4/projection.html) avec le zoom commun au centre et au bord. Le [parcours](../app/src/ui/planetary/series.ts) est intégré en français et en anglais, avec un [mini-wiki](../app/wiki/parcours/series-planetaires.md). Les résultats d’essai restent dans `target/diagnostics/planetary-p4`.

## Lire une série

Ouvrir **Fichier → Séries planétaires…** ou sélectionner plusieurs captures depuis le traitement planétaire. Le [formulaire du lot](../app/src/ui/planetary/series-batch.ts) regroupe les réglages communs et les exceptions par capture. Ouvrir `series.json` seul pour retrouver le lot. La sélection de lecture et la cadence restent temporaires.

La barre représente le temps écoulé de la première à la dernière image retenue dans une pile. Le point marque leur heure moyenne, pondérée comme la pile. Cliquer sur une barre ou utiliser les flèches du clavier pour examiner les détails. Décocher une pile permet de l’écarter de la lecture tout en la gardant disponible pour inspection. Déplier le lot pour contrôler les horaires et les choix.

La cadence règle la vitesse de lecture. À trois images par seconde, six piles défilent en deux secondes, même si les prises couvrent quarante secondes. Aucune image temporelle intermédiaire n’est ajoutée. Les intervalles entre prises restent visibles dans la chronologie et les heures UTC restent celles des observations.

Le [lecteur](../app/src/ui/planetary/series-player.ts) permet de zoomer et de revenir en finition sur une pile. Il précharge les vues sélectionnées avec un budget de 128 Mio de pixels décodés et suspend la lecture quand la fenêtre passe en arrière-plan et devient masquée. Pour une grande série, le chargement à la demande peut ralentir la prévisualisation. La cadence demandée reste celle du fichier.

## Traitement natif

La [commande Tauri](../app/src-tauri/src/planetary/tasks/session/finish/series.rs) `planetary_series` utilise le verrou, la progression et l’annulation de la finition. Une demande contient un `requestId`, un canal `progress` et une action. Les erreurs d’une capture sont localisées par son indice d’entrée.

- **batch** accepte de 1 à 128 SER complets, séances P2 ou projets P3 issus d’une vidéo. Il crée un nouveau dossier, une archive P3 par réussite et un index `series.json`. Les vidéos ne sont pas copiées. L’annulation conserve les résultats terminés. Les taux P2, le recalage local et la pondération sont mutualisables. Les sélections manuelles restent locales. Les piles existantes gardent leur sélection.
- **Réglages**. Le profil de netteté local prime sur le profil du lot. Les quatre gains, la réduction du bruit et le contraste sont les seuls paramètres de finition partagés. L’option `suggestRgb` estime les décalages et teintes sur chaque nouvelle pile couleur. Un projet P3 conserve ses corrections RVB et sa PSF. Les corrections documentées de la caméra, du filtre, de l’ordre des octets et des heures restent dans chaque archive.
- **open** relit l’index. Objet, montage et filtre sont déclarés explicitement. Les groupes distinguent aussi caméra, dimensions et nombre de canaux. L’index ordonne les captures par groupe puis par heure. Seule une table de temps SER complète et ordonnée permet de dater une pile. Les dates absentes restent inconnues. L’heure de l’en-tête et le nom du fichier ne servent jamais de secours.
- **preview** recalcule une vue centrée depuis le projet choisi. L’identité de l’archive et les données de capture sont vérifiées avant rendu. Une pile sans heure peut être examinée seule. Le [moteur](../crates/hp-planetary/src/series.rs) conserve la taille des pixels et recadre autour du centre mesuré. Les absences apparaissent en noir dans les vues de présentation.
- **export** écrit une [animation APNG](../app/src-tauri/src/planetary/tasks/session/finish/series/animation.rs) RVB 8 bits, de 1 à 30 images par seconde. La demande exige au moins deux prises, une cadence, un auteur et la confirmation des heures et de la géométrie. Un doublon de source, des intervalles retenus qui se chevauchent, une inversion chronologique, des groupes différents ou un écart de rayon supérieur à 10 % par rapport à la première pile bloquent la sortie. Cette tolérance détecte les écarts grossiers. Elle ne prouve pas l’égalité des échantillonnages.
- **Présentation**. Le cartouche facultatif avec UTC, objet, filtre, montage, caméra et auteur occupe une marge séparée. Masquer le cartouche conserve les dates dans le fichier. Le bloc iTXt contient les dates à sept décimales, les identités, les paramètres de lecture et les angles du champ. Il est placé après les images pour que FFmpeg identifie l’animation dès les premiers octets. L’écriture temporaire refuse tout remplacement. Les piles flottantes et les recettes restent disponibles dans les projets.

## Ce qui a été vérifié

Les trois SER de P0 sont chacun découpés en six extraits consécutifs de 200 images, sans modification des pixels ni des horodatages. Le test fournit les extraits dans l’ordre inverse, empile les meilleurs 25 % de chaque extrait, puis supprime les extraits avant de calculer les vues et l’animation. Chaque ligne représente donc une seule acquisition réelle. Ce test ne permet pas de mesurer une rotation planétaire entre vidéos.

| Série | Début et fin des images retenues en UTC | Résultat |
|---|---|---|
| Jupiter · Robin Glover | 01/01/2025 · 23:17:04,275 – 23:17:24,222 | 6 × 50 images |
| Saturne · Borodog | 25/10/2022 · 00:55:17,764 – 00:55:57,799 | 6 × 50 images |
| Mars · Borodog | 10/12/2022 · 02:49:49,563 – 02:50:09,428 | 6 × 50 images |

Le [contrôle indépendant](../tools/planetary-p4/review.py) lit les tables des fichiers SER originaux, recalcule les trois dates de chaque pile avec le calendrier de Python, contrôle les empreintes des archives et les métadonnées APNG, puis compare les pixels des 18 vues décodées par FFmpeg aux aperçus du moteur. Il vérifie la conversion des temps enregistrés. La justesse des horloges des observateurs demeure inconnue.

Un second lot reprend six entrées P2/P3 des mêmes captures. Il contrôle les dates, les recettes des projets et le refus de compter deux fois une même acquisition. Les [tests synthétiques](../app/src-tauri/src/planetary/tasks/session/finish/series/tests.rs) couvrent entre autres une source absente, des horaires corrigés avant 1970, des piles mono, la relecture hors ligne, l’annulation, les doublons, les heures manquantes et l’altération d’une archive.

Le [scénario Tauri](../app/src/ui/planetary/series-autotest.ts) a réussi sur les trois séries dans l’application Mac. Il vérifie la réouverture, le zoom, le clic et les flèches, puis la lecture à six images par seconde en écartant la quatrième pile. Il recrée un lot avec six projets et une vidéo absente, exclut la deuxième pile, contrôle l’annotation et les confirmations avant export, puis ouvre et referme la finition. Le contrôle indépendant retrouve les cinq vues attendues dans chacun des trois APNG, dans l’ordre prévu, à trois images par seconde, avec leurs dates et les mêmes pixels que les aperçus. Les chemins de test remplacent les sélecteurs de fichiers. Le contrôle automatisé en fenêtre masquée ne mesure pas la fluidité à l’écran.

### Reproduire sur Mac

Conserver le corpus P0 et les trois rapports `native-*.json` de P3 avec leurs archives. Installer FFmpeg pour le contrôle indépendant.

```sh
cargo test -p hp-planetary --lib
cargo test -p hellophotons --lib planetary::
cargo test -p hellophotons --lib planetary_p4_review -- --ignored --nocapture
python3 tools/planetary-p4/review.py
open target/diagnostics/planetary-p4/review.html
```

Pour rejouer les contrôles de l’application depuis la racine du dépôt, après génération du corpus ci-dessus, utiliser une session graphique macOS.

```sh
(cd app && npm run build)
cargo build -p hellophotons
p4="$PWD/target/diagnostics/planetary-p4"
for id in jup sat mars; do
  src=$(node -p "require('$p4/cases.json').find(c=>c.id==='$id').folder")
  HP_FILE="$p4/$src/series.json" HP_UI_CONTRACT=planetary-p4 \
    HP_AUTOTEST="$p4/native-$id.json" target/debug/hellophotons
done
python3 tools/planetary-p4/review.py --native
```

## Comparer les corrections

Dans le lecteur, **Comparer les corrections** travaille sur les piles brutes des projets sélectionnés. La [vue de comparaison](../app/src/ui/planetary/series-comparison.ts) propose les cadrages **Vue entière**, **Centre × 3** et **Bord × 3**. Changer une mesure invalide la comparaison et impose une nouvelle confirmation avant calcul. Le retour au lecteur conserve la sélection. Les corrections de la vue fixe ne changent pas le film.

La [commande native](../app/src-tauri/src/planetary/tasks/session/finish/series/composition.rs) fournit deux actions supplémentaires. `measure` vérifie les archives, restitue l’UTC, le centre et une estimation du rayon. L’utilisateur vérifie ces repères, indique l’angle du nord mesuré depuis le haut vers la droite et documente la source de sa calibration. Les images doivent être non inversées. `compose` produit un aperçu ou un FITS. Les dates, empreintes, filtres, dimensions, groupes et déclarations de compatibilité sont contrôlés de nouveau. Des intervalles qui se chevauchent ou une mesure liée à un autre projet sont refusés.

- **Champ.** Le [moteur](../crates/hp-planetary/src/series/projection.rs) recadre et oriente chaque prise vers le nord. L’échelle de sortie est celle de la référence. À rayon constant, la rotation est rigide. La vue de gauche conserve les orientations initiales.
- **Globe de Jupiter.** La comparaison oppose le champ aligné à la projection du globe à une heure de référence. Les entrées sont les longitudes ouest du méridien central en système III et les latitudes planétographiques à l’heure moyenne de chaque pile. Le calcul convertit la latitude en direction du centre, intersecte le rayon de visée avec un ellipsoïde de rayons 71 492 et 66 854 km, applique l’écart de longitude, puis teste la visibilité dans la prise source. Le champ et le globe utilisent une seule interpolation bilinéaire. La moyenne arithmétique donne le même poids à chaque pile.
- **RVB.** Les trois piles monochromes utilisent des filtres distincts du même montage et de la même caméra. L’affectation des canaux est explicite et indépendante de leur ordre temporel. La compensation du globe est facultative sur Jupiter. Il n’y a ni égalisation automatique des PSF ni reconstruction des détails d’un canal moins résolu. L’utilisateur vérifie la compatibilité des résolutions.
- **FITS.** Sortie flottante 32 bits par plans, sans accentuation. La combinaison garde le support commun des prises. Une valeur absente reste NaN, affichée en noir. L’en-tête contient `HPREFUTC`, `TIMESYS`, `HPGLOBE` et `HPRGB`. Concaténer les `HPNREC` valeurs de `HP000000` à la dernière, puis décoder le Base64 pour retrouver la recette JSON, les géométries, les dates et les identités des prises. Les vues projetées sont limitées à 256 Mio. La sauvegarde vérifie le fichier temporaire avant publication sans écrasement.

## Contrôle sur observations indépendantes

Les [prises WFC3 de Hubble](https://mast.stsci.edu/) sont téléchargées localement depuis MAST, sans inclusion dans le dépôt. Le [script de préparation](../tools/planetary-p4/hubble.py) lit les heures et la matrice du ciel dans les FITS DRZ. Il interroge [JPL Horizons](https://ssd.jpl.nasa.gov/horizons/manual.html) pour l’observateur Hubble (`500@-48`) au milieu de chaque exposition et vérifie l’accord des heures à 2 ms près. Les angles et diamètres sont indépendants du mouvement mesuré sur les images. Pour Jupiter, le centre est ajusté au limbe. Les pixels sont moyennés par blocs de 4 × 4 et les intensités normalisées par filtre pour ce banc uniquement. Il s’agit d’expositions individuelles, distinctes des essais de piles SER.

**Jupiter, programme 17495, 10 décembre 2023.** Les deux prises F631N `if9i04kbq` et `if9i04kjq` sont séparées de 28 min 26 s. Le méridien passe de 31,752° à 48,942° ouest. Le [contrôle](../tools/planetary-p4/check_projection.py) soustrait un flou gaussien de 3 px et compare les détails par corrélation sur les mêmes pixels, à distance des valeurs absentes. Une valeur proche de 1 indique des détails qui se ressemblent. Cet indicateur ne mesure ni la fidélité photométrique ni le gain de résolution.

| Zone du disque | Pixels | Champ seul | Champ et globe |
|---|---:|---:|---:|
| Centre, jusqu’à 60 % du rayon | 23 162 | 0,214 | 0,956 |
| De 60 à 90 % | 28 968 | 0,199 | 0,848 |
| Bord, de 90 à 98 % | 6 855 | 0,414 | 0,307 |

La corrélation se dégrade au bord. La projection ne corrige ni le changement d’éclairage et d’assombrissement au limbe ni l’évolution des nuages. Aucune durée universelle de dérotation ne se déduit de cet essai. La comparaison au bord et l’avertissement restent accessibles avant de sauvegarder.

**Assemblage de trois filtres.** Les prises successives F631N, F502N et F395N (`if9i04kbq`, `if9i04kcq`, `if9i04kdq`) couvrent 6 min 55 s. Dans les 112 × 112 pixels centraux, le maximum de corrélation avec le rouge passe de 6 à 0 pixel de décalage pour le vert et de 11 à 1 pixel pour le bleu-violet. Les couleurs de ce test représentent les filtres, sans prétention de couleur naturelle.

**Saturne, programme 16995, 22 octobre 2023.** Pour la prise F631N `iew634f2q`, l’axe des anneaux mesuré par les moments des pixels extérieurs au globe passe de −66,232° à −0,016° après correction du champ. Ce test contrôle l’orientation sur une seule image. Aucune compensation du mouvement des anneaux n’est proposée.

**Fenêtre Mac.** Le scénario Tauri contrôle aussi la préparation des mesures, les confirmations, les trois cadrages communs, le retour au lecteur et l’invalidation d’un résultat après modification. Les séries SER de P0 utilisent des angles de test. Trois SER mono synthétiques indépendants vérifient l’affectation des filtres et le chemin RVB avec dérotation. Le contrôle Python relit les FITS, vérifie les dates, les identités, le masque et l’ordre des canaux. Les angles synthétiques ne constituent pas une validation astronomique.

### Reproduire les mesures Hubble

Exécuter à la racine du dépôt avec un environnement Python disposant de NumPy, SciPy, Astropy et Pillow. Le premier appel nécessite le réseau. Les expositions et les éphémérides sont ensuite réutilisées localement.

```sh
python3 tools/planetary-p4/hubble.py
cargo test -p hp-planetary --test projection -- --include-ignored
python3 tools/planetary-p4/check_projection.py
```

Le contrôle produit `target/diagnostics/planetary-p4/projection.html`. Les fichiers de ce répertoire sont des diagnostics locaux.

## Limites de P4

Seule la dérotation du globe de Jupiter entre piles courtes est activée. Saturne et Mars conservent le champ et l’assemblage simple. Les satellites, ombres et phénomènes évolutifs nécessitent une exclusion manuelle des prises concernées. L’application exige cette confirmation pour le globe et ne détecte pas les transits. Les champs d’éphémérides nécessitent des mesures externes fiables. Le banc scientifique consulte Horizons, l’application reste locale. Aucun export certifié pour une base externe, aucun envoi automatique ni dérotation à l’intérieur d’une vidéo.
