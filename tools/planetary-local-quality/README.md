# Prototype d'empilement par qualité locale

Expérience du 1er janvier 2027, commencée sur `experiment/local-quality-stacking`
à partir de `4456909`.
Le moteur expérimental est compilé uniquement avec la fonctionnalité Cargo
`experimental-local-quality`. L’app compile ce moteur
pour une comparaison volontaire, via un réglage désactivé par défaut.
Aucune modification du format des projets ni installation.
Voir la [condition d’activation et ses limites](ACTIVATION.md) et les
[vérifications finales](VERIFICATION.md).

## Fonctionnement

1. Réutiliser les lectures SER, le suivi global, le dématriçage et l'échantillonnage
   flottant du moteur. Chaque vidéo source est ouverte en lecture seule.
2. Construire une référence moyenne avec les 10 % les mieux classées. Chaque
   demi-pile forme sa propre référence à partir d'indices source disjoints.
3. Le [placement automatique](AUTOMATIQUE.md) adapte la taille et la position
   des fenêtres à la structure de la référence. Le banc permet aussi de définir
   une ou deux grilles fixes. Les zones sans structure, sombres ou sans
   support complet gardent la sélection globale.
4. Mesurer le gradient normalisé sur une luminance filtrée pour supprimer la
   mosaïque Bayer, avant déformation locale. Chaque zone classe toutes les images
   admissibles et conserve la fraction choisie (25 % dans le banc). Les rejets
   techniques restent exclus.
5. Suivre les zones par corrélation, avec les protections conservatrices du moteur
   actuel : confiance minimale 0,85, résidu maximal 1,5 px, rejet des pics en bord.
6. Interpoler les déplacements et les poids de sélection entre centres voisins.
   Avec deux maillages, chacun a ses sélections et ses déplacements ; leurs champs
   et leurs poids sont moyennés. Une seule interpolation des pixels source.

Il s'agit d'une approximation continue de l'empilement par zones, **pas d'une
reproduction d'AutoStakkert**, ni d'une déconvolution. En particulier, les grandes
zones ne pilotent pas hiérarchiquement les petites dans cette version.

## Reproduire sur ce Mac

```sh
export CARGO_TARGET_DIR=/private/tmp/hp-local-quality-target
cargo build -p hp-planetary --features experimental-local-quality --example local_quality_ser
cargo test -p hp-planetary --features experimental-local-quality
cargo +1.101 clippy -p hp-planetary --features experimental-local-quality --all-targets -- -D warnings
```

Utiliser un Python avec NumPy et OpenCV, disponible pendant l'expérience à
`/private/tmp/hellophotons-planetary-p0-venv/bin/python`. Aucun autre module requis.

```sh
python tools/planetary-local-quality/run.py \
  /private/tmp/hp-local-quality-target/debug/examples/local_quality_ser \
  '/Volumes/SD Tiny/HelloPhotons/target/diagnostics/planetary-p0' \
  experiments/local-quality
```

Relancer avec des destinations distinctes et les options suivantes :

| Destination | Taille des fenêtres | Espacement | Intention |
|---|---|---|---|
| `experiments/local-quality` | 40 px | 32 px | Premier témoin |
| `experiments/local-quality/sparse` | 40 px | 48 px | Effet de la densité à taille constante |
| `experiments/local-quality/wide` | 64 px | 48 px | Effet de la taille à espacement constant |
| `experiments/local-quality/mixed` | 40 et 80 px | 32 et 64 px | Deux tailles simultanées |
| `experiments/local-quality/auto` | 24, 40, 64 ou 96 px | Adaptatif | Placement automatique |

Options : `--step 48 --radius 20` pour sparse, `--step 48 --radius 32` pour wide,
`--extra 64:40` pour mixed et `--auto` pour auto. Le rayon est la moitié de la taille de fenêtre.
Le nombre effectif de zones dépend des dimensions et de la texture : il est
mesuré, enregistré et affiché. La grille de fusion et la fenêtre de corrélation
sont des supports distincts ; leur espacement n'est pas la taille de fenêtre.

```sh
python tools/planetary-local-quality/compare.py experiments/local-quality \
  '/Volumes/SD Tiny/HelloPhotons/target/diagnostics/planetary-p0'
# Même commande pour sparse, wide, mixed et auto.
python tools/planetary-local-quality/report.py experiments/local-quality
```

Témoin synthétique reproductible :

```sh
python tools/planetary-local-quality/synthetic.py experiments/local-quality
/private/tmp/hp-local-quality-target/debug/examples/local_quality_ser \
  experiments/local-quality/synthetic.ser experiments/local-quality/SYNTH
python tools/planetary-local-quality/compare.py experiments/local-quality \
  '/Volumes/SD Tiny/HelloPhotons/target/diagnostics/planetary-p0' --cases SYNTH
```

## Mesures et contrôles

Quatre variantes : global/global, sélection globale/alignement local,
sélection locale/alignement global, sélection locale/alignement local.
Toutes utilisent le même dématriçage, le même repère et la même fraction d'images.
L'empilement global du prototype est vérifié identique pixel par pixel au moteur
actuel. Le mode local du moteur actuel est aussi calculé pour la revue visuelle.
Son image n'entre pas dans les mesures de demi-piles : le témoin local mesuré
utilise la référence moyenne du prototype, ce qui doit rester explicite.

Les indices pairs et impairs forment deux groupes disjoints ; leurs sélections
et leurs références locales sont indépendantes. Le suivi global initial et le
choix du repère restent communs : ce n'est pas une indépendance de calibration
complète, ni une validation « gold standard » de résolution. La succession des
images conserve aussi une turbulence temporellement corrélée.

Le détail reproductible est la racine du produit moyen des deux demi-images
filtrées par différence de gaussiennes, normalisée par la lumière moyenne. Trois
bandes sont conservées : fine (sigma 0,6–1,4 px), moyenne (1,4–3) et large (3–6).
Le résidu passe-haut entre moitiés contient bruit, sélection et instabilité du
suivi. Une baisse n'est pas forcément du détail gagné : le mélange des sélections
voisines peut réunir plus d'images distinctes par pixel et diminuer le bruit.

Trois régions fixes : surface centrale sans limbe, objet lumineux érodé et zone
témoin P0 définie avant l'expérience. Aucun réglage d'affichage n'entre dans les
mesures ; même exposition d'affichage pour tous les rendus d'une planète, avec
accentuation facultative identique. Les crops TIFF 16 bits restent linéaires.

Le contrôle synthétique impose un flou alterné à gauche et à droite d'un globe
texturé, avec bruit indépendant et vérité connue. Il vérifie le mécanisme ; il ne
simule pas toute la physique atmosphérique. Les tests vérifient la sélection
distincte des zones, le repli global, la partition des poids, l'absence de raccord
sur un signal constant et l'équivalence à 100 %, y compris avec deux maillages.

## Limites de conclusion

Seulement trois extraits RGGB8 de 1 200 images, pas les acquisitions complètes.
Le placement adaptatif choisit une géométrie sans en garantir l’optimalité.
Le score local reste
expérimental. Beaucoup de suivis locaux se replient vers le global sur Jupiter
et Saturne. Une absence de gain ici ne réfute pas l'empilement local en général.
Les durées du prototype comprennent quatre rendus et ne doivent pas être comparées
directement à une seule pile du moteur actuel ; certains essais se chevauchent.

Sources, distinctions entre articles et documentation logicielle, et lecture de
la présentation transmise par Arnaud : [RECHERCHE.md](RECHERCHE.md).
Les résultats, images et vidéos restent hors Git dans `experiments/local-quality/`.

## Maquette de consultation des zones

Le nouveau mode **Automatique** choisit tailles, centres et nombre de zones
sur la référence. [Méthode, temps mesurés et limites](AUTOMATIQUE.md).

La demande de visualisation est traitée par une maquette autonome reliée aux
sélections réelles : `experiments/local-quality/multizone.html`. Elle réemploie
la croix, le zoom et le comparateur du produit. Voir [UI.md](UI.md) pour l'intention,
les interactions, les contrôles et ce qui reste à valider avant intégration.
