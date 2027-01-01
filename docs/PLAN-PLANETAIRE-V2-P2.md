# Planétaire V2 — P2 · Sélection et empilement

31 décembre 2026 · P2 validé sur Mac dans le périmètre SER du [plan V2](PLAN-PLANETAIRE-V2.md) · [Inspection P1](PLAN-PLANETAIRE-V2-P1.md)

Arnaud a validé la [maquette du tri et des courbes](../tools/planetary-p2/review.html). Les [écrans intégrés](../app/src/ui/planetary/workflow.ts) se trouvent dans « Inspecter une vidéo planétaire… ». À l’ouverture d’un SER complet, [l’inspection](../app/src/ui/planetary/live.ts) suit le disque sur cinq images au maximum, puis lance le tri automatiquement. Un fichier tronqué demande toujours une confirmation avant récupération.

La courbe de déplacement laisse place aux mesures de netteté. Chaque point haut indique des détails plus nets. Le repère doré suit la meilleure mesure. Les aperçus proviennent des images en cours de traitement, à raison de dix par seconde au maximum. Le tri peut être mis en pause. À la fin, l’étiquette sur le zoom indique le numéro d’origine et le rang. Passer de « Par instant » à « Par netteté » conserve l’image affichée. Sélectionner un pourcentage puis cliquer sur « Empiler » lance directement le calcul en plein champ. Le bouton indique le nombre d’images retenues après les exclusions manuelles. Pour comparer les six taux avant de se décider, cliquer sur « M’aider à choisir ». La suggestion conserve le taux choisi tant qu’on ne sélectionne pas un autre essai.

## Enregistrer et reprendre

Une fois le calcul terminé, cliquer sur « Enregistrer la séance et le FITS… » et choisir le dossier parent. Chaque sauvegarde crée un nouveau sous-dossier. L’original et les séances précédentes sont conservés.

- `stack.fits` contient le plein champ mono ou RVB par plans en flottants 32 bits linéaires, sans accentuation. Les pixels sans contribution sont des NaN. Les cartes HPSTACK, NCOMBINE, HPKEEP, HPREF et HPSHA256 identifient le type, le nombre effectif, le taux demandé, l’indice de référence depuis zéro et la source.
- `coverage.u32` donne le nombre de contributions par pixel en entiers non signés de 32 bits petit-boutistes, ligne par ligne.
- `provenance.json` conserve le décodage, les corrections appliquées avec leurs motifs, le classement, les rejets, les exclusions manuelles, les paramètres, les indices réellement utilisés, leurs temps UTC bruts, leurs poids et les transformations. Une inversion des octets exige un motif à l’enregistrement.
- `session.json` suit le [schéma v1](planetary-p0/session.schema.json). La [couche native](../app/src-tauri/src/planetary/tasks/session.rs) vérifie les empreintes, la structure, les dimensions, les indices, les poids et la couverture. Les noms des pièces sont fixes. Les liens symboliques sont refusés. Elle relit le dossier temporaire avant son renommage sur le même volume.

Depuis le sélecteur planétaire, ouvrir `session.json` pour voir la pile même sans vidéo. « Retrouver la vidéo et reprendre le tri… » vérifie le SER avant de réutiliser le classement, les options, le taux et les corrections. Le chemin de la vidéo peut changer. Décision d’Arnaud du 01/01/2027 : l’empreinte rapide lit seulement trois extraits de 1 % (arrondi inférieur), au début, au milieu et à la fin du fichier. Le SHA-256 porte sur un marqueur de méthode, la taille et ces extraits ; `source.hashMode: "sampled-3pct-v1"` distingue cette méthode du SHA complet des anciennes séances. Aucune lecture intégrale n’est effectuée pour une empreinte, y compris avant les essais, l’empilement ou la sauvegarde. Ces contrôles internes ne créent ni étape ni message dans l’interface ; la progression du tri provient des images analysées. Une modification hors des extraits peut ne pas être détectée. Les anciennes séances restent lisibles ; leur reprise vérifie les métadonnées et établit une nouvelle empreinte échantillonnée, sans comparer l’ancien SHA complet. Les empreintes des pièces du projet restent intégrales. L’inspection P1 reste disponible avant le tri. Les six aperçus sont recalculés à la demande. L’ouverture hors ligne donne accès au résultat et au fichier FITS. Le projet de finition relève de P3.

## Comprendre le conseil

Les [six essais](../crates/hp-planetary/src/trials.rs) utilisent les 5, 10, 25, 50, 75 et 100 % d’images les mieux classées. Chaque image utilisable est décodée une fois après le classement. Les six aperçus partagent la référence, l’alignement global, le cadrage et la moyenne simple. Le cadrage tient compte de l’étendue de la composante lumineuse, anneaux compris lorsqu’ils sont reliés au globe. Sa largeur est plafonnée à 1 024 pixels. Les deux comparaisons avancées restent indépendantes du taux choisi.

L’application sépare les rangs pairs et impairs pour calculer deux moyennes. Elle mesure sur un carré central de demi-côté égal à 60 % du rayon équivalent, dans la limite du cadrage et du support du filtre.

- La netteté est estimée par les gradients communs aux deux moitiés après lissage binomial. Le meilleur contraste observé vaut 100 %.
- Le grain est estimé par la partie fine de l’écart entre les deux moitiés, ramenée à la taille de l’empilement. Sa réduction est mesurée par rapport à l’essai à 5 %. Les variations atmosphériques et les erreurs d’alignement contribuent aussi à cet écart.
- Pour chaque courbe, le bas et le haut représentent ses propres extrêmes. Le [conseil](../app/src/ui/planetary/balance.ts) choisit l’essai qui maximise la plus faible de ces deux positions relatives. Un critère constant ne pénalise aucun essai. Les égalités sont départagées par la somme des deux positions, puis par le grain, la netteté et le taux. Cette règle donne la même importance aux deux critères, même quand les écarts sont faibles. Le croisement dépend des échelles. Il ne prouve aucun gain de résolution.

« Écarter cette image » retire le rang affiché après application du taux. La liste ne se décale pas pour le remplacer. Une modification invalide les six aperçus. Si la meilleure image est écartée, la suivante devient la référence et l’échelle reste fixe. Les rejets techniques sont regroupés par motif dans les détails du tri.

La comparaison demande au moins 21 images utilisables pour obtenir six sélections distinctes avec deux groupes non vides. Si le signal ou la couverture sont insuffisants, le tri permet d’empiler directement sans conseil.

## Calcul disponible

- [Analyse](../crates/hp-planetary/src/quality.rs) et [suivi global](../crates/hp-planetary/src/global.rs). Un lissage binomial séparable précède la recherche de la plus grande composante lumineuse. Le contraste des gradients est mesuré au centre du globe, avant interpolation géométrique. La première image exploitable fixe le repère du suivi. Le centre détecté initialise une corrélation normalisée avec recherche à ±3 px et ajustement parabolique. Les lectures impossibles, disques absents ou coupés, saturations et échecs de suivi sont signalés séparément. Le seuil de saturation est expérimental, environ 1 % de la surface détectée en pixels au maximum du codage, avec un minimum de quatre pixels.
- [Sélection](../crates/hp-planetary/src/selection.rs). Classement par score décroissant puis indice source croissant. Le pourcentage entier de 1 à 100 porte sur les images admissibles avec arrondi supérieur. Les exclusions et ajouts manuels modifient ensuite cette liste. Aucune réintégration d’un rejet technique. Une sélection vide ne produit pas de pile.
- [Empilement](../crates/hp-planetary/src/stack.rs). Référence finale au meilleur rang retenu. Le déplacement indique où échantillonner la source pour un point de sortie, soit `(x + dx, y + dy)`. L’ordre d’accumulation suit les indices d’origine. Moyenne simple ou poids égal au rapport des scores au meilleur, avec plancher à 0,1. Sur une série sans contraste mesurable, les poids valent 1. Dématriçage explicite en flottant puis une interpolation bilinéaire des positions composées. Sommes en f64, sortie `hp_core::Image` f32 par plans, sans accentuation, accompagnée de la couverture, des indices, poids et transformations.
- [Option locale](../crates/hp-planetary/src/local.rs). Grille de 32 px et fenêtres de 40 px près du disque. Retour au suivi global hors zone, sur texture insuffisante, maximum en bord de recherche, corrélation inférieure à 0,85 ou écart au suivi global supérieur à 1,5 px. Les positions hors zone, notamment le fond, sont incluses dans le compteur de replis. Le champ varie continûment entre les nœuds. Les anneaux les plus éloignés et les satellites ne disposent pas de suivi dédié.
- [Tauri](../app/src-tauri/src/planetary/tasks.rs). Une tâche par capture, progression et annulation par identifiant, résultats de classement par pages de 256. La confirmation de récupération reste requise sur un SER incomplet. Le classement, les six aperçus et le dernier résultat à enregistrer et les deux dernières autres piles restent disponibles en mémoire pour l’analyse courante. L’arrêt ou l’échec d’une tâche préserve les résultats validés. La fermeture annule le calcul et libère la séance. Taille et date de modification du fichier ouvert sont vérifiées avant et après le calcul.

## Résultats sur le corpus P0

Mac M1 Pro 32 Gio, compilation de développement optimisée, un passage par capture. Les trois extraits RGGB8 de 1 200 images ont chacun fourni 1 200 mesures admissibles. Les temps de lecture font partie des durées. Le pic résident a été mesuré avant l’ajout des taux de 5 et 75 %, sur six piles successives. Les écarts de déplacement sont les distances euclidiennes au suivi OpenCV P0 dans le repère de la première image. Les algorithmes et les régions de recherche diffèrent.

| Série | Analyse | Pile globale 100 % | Pile locale 25 % | Pic résident | Écart médian / p95 | Référence, indice depuis 0 |
|---|---:|---:|---:|---:|---:|---:|
| Jupiter | 5,09 s | 6,70 s | 3,92 s | 38,2 Mio | 0,044 / 0,087 px | 584 |
| Saturne | 17,27 s | 13,41 s | 4,90 s | 43,2 Mio | 0,100 / 0,431 px | 1 023 |
| Mars | 11,30 s | 2,64 s | 1,53 s | 20,1 Mio | 0,014 / 0,030 px | 635 |

Le banc produit désormais six piles globales à 5, 10, 25, 50, 75 et 100 %. Les deux piles locales utilisent les mêmes 300 images que la pile globale à 25 %. Les [contrôles indépendants](../tools/planetary-p2/check_halves.py) recomposent les zones de contrôle P0 à partir des pixels SER et des transformations du moteur. L’écart maximal aux neuf piles à 25 % est de 3,4 × 10⁻⁸ sur [0, 1]. Cette mesure contrôle le calcul pour les transformations données. La précision des déplacements s’évalue séparément.

| Écart RMS entre les rangs pairs et impairs, 150 images par moitié | Global | Local | Local pondéré |
|---|---:|---:|---:|
| Jupiter | 0,001421 | 0,001324 | 0,001323 |
| Saturne | 0,001545 | 0,001493 | 0,001496 |
| Mars | 0,000733 | 0,000994 | 0,000989 |

Sur Mars, l’écart entre moitiés augmente et le contraste de la zone de contrôle baisse de 0,08487 à 0,08386 avec l’option locale. La translation globale reste le choix initial proposé. L’alignement local et la pondération sont expérimentaux. La référence et les mesures de suivi sont communes aux deux moitiés. Ces essais ne suffisent pas à établir un gain de détail astrophysique.

## Comparaison aux références et calibration

Le [contrôle à 100 %](../tools/planetary-p2/check_reference.py) recale les trois images P2 sur les références OpenCV P0. La corrélation de luminance dépasse 0,99999 dans les trois cas. Sur les pixels du globe et des anneaux dépassant 30 % du pic de luminance de référence, l’écart relatif des moyennes de canal est au plus de 0,242 %. Le contraste est mesuré sans réinterpoler les images, sur la fenêtre P0 déplacée au pixel le plus proche.

| Capture | Contraste P0 | Contraste P2 |
|---|---:|---:|
| Jupiter | 0,04154 | 0,04188 |
| Saturne | 0,10443 | 0,10370 |
| Mars | 0,08305 | 0,08411 |

À même échelle, les bandes de Jupiter, les anses de Saturne et la tache sombre de Mars restent visibles. Le rendu vert de Jupiter est commun aux deux résultats bruts. Aucun gain de résolution n’est établi. Un test de champ synthétique vérifie la continuité des raccords entre les nœuds locaux et le repli global.

Aucun jeu de darks ou de flats apparié aux trois captures ne justifie une calibration automatique. Un [essai synthétique](../tools/planetary-p2/check_calibration.py) vérifie l’ordre sur deux photosites. Soustraire le signal d’obscurité puis diviser par la réponse normalisée avant déplacement donne une erreur inférieure à 10⁻¹². L’ordre inverse donne 0,0225 et une carte décalée 0,25. Un futur essai sur données réelles devra identifier les pixels chauds dans le repère du capteur et respecter la phase Bayer avant toute interpolation. Aucune correction de capteur n’est appliquée dans P2.

## Reproduire

Les fichiers du [corpus P0](PLAN-PLANETAIRE-V2-P0.md) et les rendus restent locaux, hors Git. Depuis la racine avec NumPy et OpenCV disponibles :

```sh
cargo test -p hp-planetary -- --include-ignored
cargo build -p hp-planetary --example stack_ser
p0=target/diagnostics/planetary-p0
p2=target/diagnostics/planetary-p2
probe="${CARGO_TARGET_DIR:-target}/debug/examples/stack_ser"
"$probe" "$p0/jupiter-robin-1200.ser" "$p2/JUP"
"$probe" "$p0/corpus/saturn-borodog-1200.ser" "$p2/SAT"
"$probe" "$p0/corpus/mars-borodog-1200.ser" "$p2/MARS"
python3 tools/planetary-p2/check_halves.py
python3 tools/planetary-p2/check_reference.py
python3 tools/planetary-p2/check_calibration.py
python3 tools/planetary-p2/review.py
```

Ouvrir ensuite `target/diagnostics/planetary-p2/review.html`. La maquette autonome embarque les 1 200 aperçus de chaque planète, recentrés et encodés en JPEG pour l’affichage uniquement. Les piles précalculées utilisent les pixels SER d’origine.

Un clic ou un glissement sur la courbe affiche l’image du rang choisi. Les flèches permettent un déplacement rang par rang. Le zoom ×2 et le cadrage déplacé à la main persistent pendant la navigation. La zone bleue indique les images retenues et seuls les boutons de pourcentage modifient cette sélection. Un indice sous l’image attire l’attention sur les bandes de Jupiter, les anneaux de Saturne ou les taches de Mars. Le conseil de sélection évolue avec la fraction choisie.

La maquette s’appuie sur les zones de contrôle prédéfinies du corpus P0. La [recomposition indépendante](../tools/planetary-p2/measurements.py) vérifie que les moyennes des six taux sur ces zones correspondent aux piles complètes à moins de 10⁻⁶. Les mesures de la maquette peuvent différer de celles du cadrage central automatique de l’application. Les contrôles à 360, 728 et 1 140 px ont couvert les trois planètes et les six taux, avec vérification du clavier, du tactile et du retour au tri.

Le [scénario natif](../app/src/ui/planetary/stack-autotest.ts) utilise les commandes réelles. Après compilation de l’interface et de l’application, le lancer sur chacun des trois extraits avec le dossier de rapport créé :

```sh
HP_UI_CONTRACT=planetary-balance HP_AUTOTEST="$PWD/$p2/session-jup.json" \
HP_FILE="$PWD/$p0/jupiter-robin-1200.ser" "${CARGO_TARGET_DIR:-target}/debug/hellophotons"
HP_UI_CONTRACT=planetary-p2 HP_AUTOTEST="$PWD/$p2/jupiter.json" \
HP_FILE="$PWD/$p0/jupiter-robin-1200.ser" "${CARGO_TARGET_DIR:-target}/debug/hellophotons"
```

Les essais de commande avec `planetary-p2` ont confirmé la progression, les pages du classement, la pile globale à 10 %, l’annulation du calcul à 100 %, la pile locale à 25 % et la conservation à l’octet près du premier aperçu. Les tests synthétiques vérifient les translations connues à moins de 0,1 px, les motifs de refus, les choix manuels, la répétabilité, les plans couleur et la conservation des bits faibles en mono 16 bits.

### Contrôle dans la fenêtre Tauri

Le scénario `planetary-balance` a parcouru les six points et vérifié la visibilité des courbes, le changement de photo, le zoom, le choix conseillé, le calcul plein champ et la conservation du rang et du taux au retour. Vérification sur Mac en français pour Jupiter et Saturne, en anglais pour Mars. Les deux comparaisons avancées ont aussi été exécutées sur Saturne. Le cadrage de 256 px inclut les extrémités des anneaux sur cette capture.

| Extrait de 1 200 images | Taux conseillé | Netteté relative | Grain en moins par rapport à 5 % |
|---|---:|---:|---:|
| Jupiter | 25 % | 97,4 % | 55,1 % |
| Saturne | 25 % | 97,6 % | 55,3 % |
| Mars | 25 % | 98,9 % | 58,9 % |

Ces taux correspondent uniquement à ces extraits et à la zone automatique. Sur Mars, la zone de contrôle de la maquette donnait 10 %. Les rapports locaux sont dans `target/diagnostics/planetary-p2/balance-{jup,sat,mars}.json`.

### Reprise contrôlée

Le scénario `planetary-balance` vérifie également l’enregistrement, la réouverture hors ligne, le retour au SER et la restauration du filtre. La série de clôture utilise une exclusion du premier rang sur Jupiter (299 images), le résultat global sur Saturne après les deux comparaisons avancées (300 images) et le résultat local pondéré sur Mars (300 images). Les mesures du tableau précédent décrivent le cas sans exclusion. Chaque rapport contient le chemin de son manifeste.

```sh
cargo test -p hellophotons --lib planetary::tasks::session
python3 tools/planetary-p2/check_saved.py "$p2"/session-{jup,sat,mars}.json
```

Le [contrôle indépendant](../tools/planetary-p2/check_saved.py) avec jsonschema valide les trois manifestes, les empreintes du SER et des pièces, les sélections et le FITS. Le test Rust synthétique vérifie une pile mono 16 bits bit à bit, les corrections d’heure et d’ordre des octets, le déplacement de la vidéo et l’annulation. Le même nom avec un contenu modifié, les pièces altérées, les chemins détournés et les révisions inconnues sont refusés.

## Limites de validation

Le calcul accepte des côtés d’au moins 24 px, au plus 2 121 856 pixels par image, 200 000 images et quatre millions de nœuds cumulés pour l’option locale. Ces limites de travail ne changent pas celles de l’inspection P1. L’analyse suppose une planète entière sur fond sombre. Les validations de terrain de cette étape concernent les trois extraits RGGB8.

La sauvegarde P2 porte sur un résultat complet. Les fichiers f32 du banc restent réservés au diagnostic. Les autres systèmes, les longues captures, les petits disques, les satellites et les cas réels de rejet restent à qualifier avant diffusion.
