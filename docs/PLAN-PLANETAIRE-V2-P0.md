# Planétaire V2 — corpus et conception P0

31 décembre 2026 · Branche `planetary` · Conception P0.1 à P0.4 livrée · Validation visuelle en attente

Ce dossier accompagne le [plan V2](PLAN-PLANETAIRE-V2.md). Le premier raccordement porte sur l’ouverture, l’inspection et la navigation dans un SER de Jupiter. Les résultats d’alignement et d’empilement suivront en P2.

## Bilan de passage vers P1

| Lot | Livrable | Preuve |
|---|---|---|
| [P0.1 · Références](planetary-p0/references.md) | Comparaison spécialisée, sélections et budgets | Trois séries de 1 200 images, témoins OpenCV et PlanetarySystemStacker, quatre fractions par série |
| [P0.2 · Architecture](planetary-p0/architecture.md) | Contrats F22 à F25 et périmètre du lecteur | Séparation des modules Rust, des échanges Tauri, du contrôleur et de la finition |
| [P0.3 · Séance](planetary-p0/seance.md) | Schéma versionné et dépendances de recalcul | Exemple Jupiter contrôlé sur les fichiers, deux cas valides et dix rejets attendus |
| [P0.4 · Parcours](planetary-p0/parcours.md) | Maquette interactive et états d’erreur | Trois planètes, mono 16 bits, fichier tronqué, 243 états vérifiés. Avis d’Arnaud attendu |

**Prêt pour le lecteur P1 côté moteur.** L’intégration visuelle est suspendue à la validation de la maquette. La première preuve attendue dans HelloPhotons est la lecture indexée de JUP-01. Aucun lecteur planétaire n’a encore été ajouté à l’application.

La collecte continue en parallèle. Il manque notamment une véritable série de filtres R, V, B, un SER de planète sur deux octets, des captures saturées ou coupées, des conditions de turbulence documentées et des AVI modernes. Les formats non vérifiés restent hors du périmètre initial. Les performances mesurées concernent le banc sur Mac. Les cibles Windows et Linux et la réouverture native restent à vérifier lors des phases prévues.

## Manifeste du corpus

| Cas | Acquisition | Usage | État |
|---|---|---|---|
| JUP-01 | Jupiter, Robin Glover, SER Bayer RGGB 8 bits, 640 × 480. Source de 107 965 images avec horodatages | Premier lecteur, aperçu, tri et comparaisons d’empilement | En-tête et extrait local de 1 200 images contiguës, du début de la capture. Images et horodatages recopiés sans transformation |
| JUP-02 | Jupiter, ASI224MC, Bayer RGGB 8 bits, 656 × 424, gain 247, pose indiquée 20 ms | Seconde caméra et absence de table de temps | 30 images du jeu AstroSharper. Heure UTC en tête seulement. Trop court pour qualifier le classement sur une longue capture |
| JUP-03 | Jupiter, ASI585MC Pro, BGR 8 bits par canal, 500 × 500 | Vérifier les trois canaux entrelacés et leur ordre | 50 images horodatées |
| SAT-01 | Saturne, Borodog, ZWO ASI183MC, SER Bayer RGGB 8 bits, 640 × 640. Source de 8 984 images du 25 octobre 2022 | Vérifier le globe, le limbe et les anneaux inclinés | Extrait local de 1 200 images contiguës, 40,07 s, avec horodatages. PNG 16 bits de l’empilement publié conservé comme référence séparée |
| MARS-01 | Mars, Borodog, ZWO ASI678MC selon l’en-tête du SER, Bayer RGGB 8 bits, 352 × 352. Source de 32 282 images du 10 décembre 2022 | Tester un disque plus petit et ses variations d’albédo | Extrait local de 1 200 images contiguës, 20,07 s, avec horodatages. PNG 16 bits de l’empilement publié conservé comme référence séparée |
| MARS-02 | Mars, ASI120MC, Bayer GRBG 8 bits, 512 × 440 | Distinguer GRBG de RGGB | 125 images horodatées |
| MONO-01 | Jupiter, Chris Garry, ASI174MM, mono 8 bits, 640 × 480 | Aligner un disque sans dématriçage | 100 images horodatées. Filtre R suggéré par le nom seul |
| LUNE-16 | Lune, ASI174MM-Cool, mono 16 bits, 432 × 650 | Vérifier l’ordre des octets et la conservation des valeurs brutes | 20 images horodatées, 3 758 valeurs distinctes |
| LUNE-08 | Lune, ASI174MM-Cool, mono 8 bits, 968 × 608 | Contrôler les écarts de cadence | 20 images horodatées, intervalles de 7 à 196 ms |
| SOL-01 | Soleil, ASI678MM, mono 8 bits, 2 100 × 2 100 | Contrôler une grande région de lecture mono | 10 images horodatées |
| MONO-RVB | Série planétaire mono R, V, B d’une même séance, avec filtres et heures vérifiables et au moins un fichier sur deux octets par échantillon | Préparer l’assemblage RVB | À collecter. Le partage de douze SER de Jupiter repéré sur Cloudy Nights a expiré |
| AVI-01 | Jupiter et Ganymède, Slooh, AVI non compressé `I420` (`yuv420p`), 640 × 480 à 10 i/s | Vérifier la lecture des couleurs et le traitement des entrées vidéo vides | Source complète locale. 620 entrées dans le conteneur, 418 images décodées et 202 blocs vidéo vides |
| EDGE-01 | Défauts du conteneur et de la capture | Vérifier le diagnostic, le repli et les exclusions | Cinq variantes SER locales à structure connue. Dérive réelle couverte par SAT-01. Disques coupés et saturation à collecter |

JUP-01 vient d’une capture que son auteur a publiée pour les essais. L’extrait et les aperçus sont réservés au travail local, hors Git. Une maquette destinée à la diffusion devra utiliser des images dont la redistribution est autorisée. [Mise à disposition par Robin Glover](https://forums.sharpcap.co.uk/viewtopic.php?t=8367)

### Reproduire JUP-01

Sur la source de 33 167 711 898 octets, prendre l’en-tête aux octets 0–177, les images aux octets 178–368 640 177 et leurs temps aux octets 33 166 848 178–33 166 857 777. Les bornes sont inclusives. Remplacer le nombre d’images de l’en-tête par 1 200 et réunir les trois blocs. L’extrait obtenu fait 368 649 778 octets. Son empreinte SHA-256 est `48b090d70b83f3830d574d68f24938cd2236df5658f616fce5d427b62b89501d`. Les horodatages vont du 1er janvier 2025 à 23:17:04,256177 UTC à 23:17:24,238834 UTC et sont strictement croissants. Les fichiers de travail sont conservés sous `target/diagnostics/planetary-p0/`.

L’heure déclarée en tête est 23:17:04,274710 UTC, environ 18,5 ms après l’horodatage de la première image. La maquette affiche l’horodatage de l’image sélectionnée. Ce cas servira à vérifier que P1 conserve les deux valeurs et leur provenance.

### Reproduire SAT-01 et MARS-01

Borodog a partagé les deux SER pour les essais de traitement, avec des empilements sans accentuation. La caméra de Mars est renseignée comme ASI678MC dans le fichier, qui prévaut sur le modèle donné de mémoire dans le message. Les extraits et les images de l’auteur restent dans le corpus local sous `target/diagnostics/planetary-p0/corpus/`. [Publication des acquisitions et des empilements](https://www.cloudynights.com/forums/topic/903741-the-planetary-imaging-free-ser-file-thread/)

| Cas | Source complète | Octets des 1 200 images | Octets des 1 200 temps UTC | Extrait local et empreinte SHA-256 |
|---|---|---|---|---|
| SAT-01 | [SER de Saturne](https://drive.google.com/file/d/1eJuzH-mWsrG_CxSEDY6RneTGWfVP9Xza/view), 3 679 918 450 octets | 178–491 520 177 | 3 679 846 578–3 679 856 177 | `saturn-borodog-1200.ser`, 491 529 778 octets, `477797aa5a878bb3a0d9bea1a189dba0e7c9a3bae2fab293f80b39668dd59237` |
| MARS-01 | [SER de Mars](https://drive.google.com/file/d/1NXz2j2vs4hA3oiarE8h48QJiTvsuyQZK/view), 4 000 127 362 octets | 178–148 684 977 | 3 999 869 106–3 999 878 705 | `mars-borodog-1200.ser`, 148 694 578 octets, `59fa436631f71a33da9d3521a36e9bf3a4ea7a591541431ae58487acda4bb5e0` |

Comme pour JUP-01, seules les premières images contiguës sont prises. La reconstruction change le nombre d’images de l’en-tête et conserve les pixels Bayer et les dates binaires. Les réponses HTTP par plages, la taille et la croissance stricte des 1 200 horodatages ont été vérifiées. Le premier temps est 00:55:17,730840 UTC pour Saturne et 02:49:49,462797 UTC pour Mars. L’ouverture des premières images a confirmé le globe et les anneaux de Saturne dans le cadre, et le disque de Mars.

Les empilements PNG 16 bits de l’auteur portent sur 75 % des images de la capture pour Saturne et 67 % pour Mars. Ils servent de repères visuels. Une comparaison mesurée de méthodes part des mêmes 1 200 images et de la même sélection.

### Sept SER courts pour vérifier le décodage

Les sept fichiers complets sont conservés sans transformation dans `corpus/ser-tests/`, hors Git. Les quatre captures mono représentent 150 images sur 355. La Lune et le Soleil servent au contrôle technique du lecteur et de l’empilement. Les comparaisons de qualité planétaire portent sur les planètes.

Le [manifeste des SER courts](PLAN-PLANETAIRE-V2-SER.json) donne les URL figées sur les révisions d’origine, les tailles, les empreintes SHA-256 des fichiers et des pixels seuls, les temps UTC et les valeurs centrales attendues. Pour reproduire le contrôle, conserver le nom en fin d’URL et vérifier `sha256` avant lecture. `raw_sha256` couvre les images concaténées dans l’ordre du fichier, sans en-tête ni dates. `center_samples` donne les valeurs au point (largeur ÷ 2, hauteur ÷ 2) pour les indices 0, ⌊N/2⌋ et N−1, origine en haut à gauche, canaux dans l’ordre de stockage. Tester aussi le refus de l’indice N.

| Source | Cas | Attendu pour P1 |
|---|---|---|
| [Fichiers de test d’astro4j, Chris Garry](https://github.com/melix/astro4j/tree/4f0d08c8e61a9146ce06a3f8ea99a8dcd3ffc447/jserfile/src/testFixtures/resources) | MONO-01, MARS-02 | Les noms finissent par `0300` et `0500`. L’en-tête, les pixels et les temps concordent sur 100 et 125 images. Lire le texte des métadonnées jusqu’au premier octet nul dans chaque champ de 40 octets, sans afficher les octets résiduels |
| [Vidéos de PlanetarySystemStacker, Rolf Hempel](https://github.com/Rolf-Hempel/PlanetarySystemStacker/tree/26e94be05612fce012d1bc0b25930d57232aab17/planetary_system_stacker/Videos) | LUNE-16, LUNE-08 | Conserver les valeurs et les temps de chaque capture. Deux dates et cadrages différents empêchent de déduire un gain de qualité du passage à 16 bits |
| [Jeux de test de SwiftSER](https://github.com/macmade/SwiftSER/tree/421d2219bdb624aa37969998660d1316ccc25760/Test%20Files) | SOL-01, JUP-03 | Pour JUP-03, les octets centraux de la première image sont B 70, V 67, R 69. Aucun dématriçage |
| [Exemple d’AstroSharper](https://github.com/joergs-git/AstroSharper/blob/cc0f3366ec4420e694db9b291b0878599499c2ac/appstore/sample/AstroSharper-Sample-Jupiter.ser) | JUP-02 | Les 8 344 498 octets correspondent exactement à l’en-tête et aux 30 images. Garder la cadence annoncée séparée de toute date mesurée |

**Précision de LUNE-16.** Le champ de profondeur annonce 16 bits et le champ d’ordre des octets vaut 0. En petit-boutiste, les 5 616 000 échantillons vont de 16 à 65 504 par multiples de 16. Ce codage est compatible avec 12 bits décalés de quatre positions. Il ne prouve ni la précision du convertisseur ni un réglage de caméra. Préserver les mots de 16 bits tels quels. Au centre, les valeurs attendues sont 22 720, 22 352 et 23 680 aux indices 0, 10 et 19.

Deux rampes synthétiques dans `corpus/EDGE-16/` complètent la capture réelle. Chacune comporte une image mono 256 × 256, sans temps, avec la valeur `256 × y + x`. Les fichiers utilisent le drapeau 0 en petit-boutiste et 1 en grand-boutiste suivant la convention de lecture testée. FFmpeg retrouve les 65 536 valeurs à l’identique dans les deux cas. Ces témoins exercent aussi les quatre bits de poids faible absents de LUNE-16.

### Cas AVI et fichiers incomplets

AVI-01 est le fichier Jupiter et Ganymède du défi Slooh, conservé sous `jupiter-slooh.avi`. Le fichier complet fait 192 872 648 octets, empreinte SHA-256 `b8c4528f38617839f8ec037441cbc39c2215b58b84a190850f4b9261ffe2590f`. FFprobe 8.1 décode 418 images. La lecture des blocs vidéo et de l’index AVI confirme 418 blocs de 460 800 octets et 202 blocs de longueur nulle. P1 devra distinguer les positions de la cadence des images contenant réellement des pixels. Conserver la cadence de lecture déclarée et signaler les entrées vides. Les conditions de Slooh sur l’attribution de ses images restent attachées à ce jeu. [Source et attribution Slooh](https://images.slooh.com/files/Lucky_Imaging_Challenge/index.htm)

Dans `corpus/EDGE-01/`, les variantes locales reprennent les huit premières images de MARS-01. Le fichier `expected.json` décrit les comptes structurels attendus pour un SER complet, sans table de temps, avec table partielle, avec huit images déclarées et sept entières, ou avec un en-tête tronqué. Ces fichiers préparent les tests de P1. Une valeur de temps entière dans une table partielle n’est pas à elle seule une validation de cette table.

## Formats et temps à vérifier en P1

| Entrée | Premier contrôle | Étendue de la vérification |
|---|---|---|
| SER mono ou Bayer, un octet par échantillon | Comparer les pixels et les dimensions aux indices choisis. Préserver la mosaïque jusqu’au rendu d’aperçu ou au dématriçage explicite | Mono, RGGB et GRBG disponibles. Autres matrices à collecter |
| SER mono ou Bayer, deux octets par échantillon | Conserver le champ brut, l’ordre interprété, la profondeur déclarée et toute dérogation. Ne pas corriger automatiquement le signal à partir de son histogramme | Mono petit-boutiste confirmé sur LUNE-16. Rampes dans les deux ordres. Un SER planétaire et un Bayer sur deux octets restent à trouver |
| SER RGB/BGR | Vérifier le nombre de canaux et leur permutation sur des pixels connus | BGR 8 bits confirmé sur JUP-03. RGB à collecter |
| AVI non compressé | Identifier codec ou FourCC, dimensions, disposition des pixels, ordre des lignes et précision conservée par le décodeur | `I420` confirmé sur AVI-01. P1 commence par cette variante. Ajouter les AVI de caméras modernes après collecte et contrôle |
| SER incomplet | Détecter un en-tête tronqué, une image partielle ou une table des temps incomplète. Contrôler les multiplications et positions avant lecture | Présenter séparément les nombres déclaré et lisible. Signaler les données récupérées et l’absence de temps utilisables |

Conserver l’indice entier de chaque image et les horodatages bruts. Distinguer heure UTC par image, UTC d’en-tête, heure locale, estimation à partir d’une cadence et saisie manuelle. Une absence reste inconnue. Un intervalle entre images se déduit des temps disponibles. Un écart de cadence ou un ordre invalide reste visible dans la recette. [Spécification SER v3](https://grischa-hahn.hier-im-netz.de/astro/ser/SER%20Doc%20V3b.pdf) · [Conventions d’ordre des octets documentées par Siril](https://siril.readthedocs.io/en/stable/file-formats/SER.html#specification-issue-with-endianness)

## Contrats de travail

- **Lecture.** Le lecteur produit des métadonnées de séquence et des images brutes indexées. Il garde l’ordre des canaux et la profondeur utiles et ne charge en mémoire que les images nécessaires. Le rendu d’aperçu reçoit une image déjà extraite et gère le dématriçage d’affichage à part.
- **Analyse et sélection.** L’analyse mesure un jeu d’images et porte les motifs d’exclusion. La sélection conserve les indices d’origine, les exclusions manuelles, la quantité retenue et la règle de classement. Changer cette sélection réutilise les mesures compatibles.
- **Alignement et empilement.** La stabilisation calcule des déplacements globaux. L’alignement local produit les transformations et leur confiance à partir d’une référence explicitement identifiée. L’empilement consomme la sélection et les transformations, et produit des pixels bruts accompagnés de leur provenance. Les modules restent exécutables indépendamment de l’interface.
- **Séance et reprise.** La séance identifie les sources par empreinte, les règles de lecture et les opérations par identifiant et révision. Chaque résultat réutilisable dépend de paramètres et d’entrées identifiés. Le résultat brut conservé permet de reprendre la finition même avec les vidéos débranchées. Le [schéma v1](planetary-p0/session.schema.json) sera confronté au raccordement natif.

## Protocole de comparaison

1. **Décodage.** Comparer l’en-tête et les pixels bruts de quelques indices fixes. Pour l’aperçu, comparer séparément après dématriçage, avec même orientation, même cadrage et réglages d’affichage consignés. Couvrir premier, milieu, dernier et indice hors limites.
2. **Empilement.** Établir deux références à partir de la même vidéo. Lancer d’abord un témoin sans alignement pour repérer l’effet de la dérive. Produire ensuite un empilement aligné avec un outil de référence. PlanetarySystemStacker sert de comparatif spécialisé. AutoStakkert! pourra compléter les essais Windows. Siril sur le Mac peut fournir un contrôle indépendant, notamment pour l’alignement global. Conserver version, paramètres, échelle native, images retenues ou nombre réellement utilisé et sortie sans accentuation. [AutoStakkert!](https://www.autostakkert.com/wp/download/) · [Alignement sur motif de Siril](https://siril.readthedocs.io/en/stable/preprocessing/registration.html#image-pattern-alignment-planetary-full-disk)
3. **Sélection.** Pour isoler l’alignement, utiliser les mêmes indices lorsqu’un outil permet de les imposer. Mesurer séparément la chaîne complète avec le classement propre à chaque outil, en comparant plusieurs fractions, par exemple 10 %, 25 % et 50 %. Consigner les nombres effectifs et les désaccords.
4. **Détails.** Examiner bandes et limbe de Jupiter, globe, bords et anneaux de Saturne, disque et détails clairs de Mars et un fond de référence sur chaque série. Consigner le bruit, les liserés, l’écrêtage et les discontinuités de raccord. Comparer à l’échelle native et avec des niveaux comparables. Sur des sous-ensembles disjoints, vérifier si les détails reviennent au même endroit.
5. **Ressources.** Noter machine, logiciel et version, stockage, taille de l’entrée, réglages, temps écoulé, mémoire maximale et espace temporaire. Séparer lecture, calcul et export si l’outil le permet. Le Mac de départ est un Apple Silicon avec 32 Gio de RAM. Les [budgets provisoires](planetary-p0/references.md) devront être vérifiés sur les autres plateformes.

### Références locales

Siril 1.4.1 a confirmé les 1 200 images et l’ordre des horodatages des trois extraits. Pour JUP-01, `stack jupiter-robin-1200 sum -32b -out=reference-siril-non-alignee.fit` a produit un FITS flottant de 640 × 480 sur un canal Bayer, sans alignement ni dématriçage. Sur le stockage de travail SD, ce témoin a pris 4,30 s avec environ 49 Mio de mémoire résidente maximale.

Pour isoler l’effet du déplacement, le banc OpenCV 5.1.0 produit deux moyennes RVB pour chaque SER, sur les mêmes images et le même champ commun. La conversion RGGB est suivie d’une mesure par corrélation normalisée sur la luminance lissée à σ = 2 px. Le gabarit prend le centre de la première image, avec une recherche de ±32 px puis un ajustement sous-pixel autour du maximum. La moyenne alignée utilise des translations et une interpolation bilinéaire. Le banc vérifie les canaux sur une matrice connue et le sens des déplacements sur une translation de +7 et −3 pixels. Il a retenu 1 200 images dans les trois cas. Les déplacements et résultats flottants sont conservés dans le dossier local `corpus/` avec le script `reference_translation.py`. [Documentation OpenCV sur la comparaison de gabarits](https://docs.opencv.org/4.x/de/da9/tutorial_template_matching.html)

| Cas | Déplacement horizontal, min à max | Déplacement vertical, min à max | Champ commun |
|---|---:|---:|---:|
| JUP-01 | −6,4 à +18,2 px | −6,6 à +8,3 px | 614 × 464 |
| SAT-01 | −6,3 à +13,3 px | −4,3 à +28,9 px | 619 × 606 |
| MARS-01 | −1,3 à +2,9 px | −4,0 à +0,1 px | 347 × 347 |

Les TIFF flottants ont été relus sans écart. Cet essai fournit une référence de translation globale. Le [comparatif spécialisé](planetary-p0/references.md) utilise les mêmes 1 200 images par planète.

### Contrôles sur les sept SER courts

FFmpeg 8.1 a restitué les octets des 355 images à l’identique. Les six tables de temps sont strictement croissantes. Siril 1.4.1 a empilé toutes les images de chaque fichier en somme normalisée flottante sans alignement. Pour vérifier les FITS, la moyenne indépendante de chaque série est divisée par son maximum global, avec inversion verticale pour l’ordre des lignes FITS et permutation BGR vers RVB pour JUP-03. L’écart absolu maximal sur les sept sorties est inférieur à 3 × 10⁻⁸ sur [0, 1]. Inverser les octets de LUNE-16 porte cet écart à 0,949. Ce contrôle valide la référence de lecture du corpus avant l’écriture du lecteur HelloPhotons.

Le banc local `ser-tests/reference_mono.py` reprend la comparaison OpenCV avec et sans translation, sur un canal, sans dématriçage. La moyenne non alignée sur le champ commun a été contrôlée directement contre les mots source divisés par 255 ou 65 535 selon la profondeur. Écart maximal inférieur à 10⁻⁷. Mesures sur le Mac de départ, une exécution par fichier, lecture et exports inclus.

| Cas | Images communes | Champ commun | Durée | Mémoire résidente maximale |
|---|---:|---:|---:|---:|
| MONO-01 | 100/100 | 618 × 451 | 0,64 s | 77 Mio |
| LUNE-16 | 20/20 | 430 × 647 | 0,36 s | 77 Mio |
| LUNE-08 | 20/20 | 962 × 604 | 0,48 s | 93 Mio |
| SOL-01 | 10/10 | 2 094 × 2 096 | 2,22 s | 325 Mio |

## Choix d’interface à valider

La première maquette locale `mockups/planetary-p0-inspection.html` montrait cinq images de Jupiter. La [maquette du parcours complet](planetary-p0/parcours.md) la prolonge avec le tri, la comparaison et le passage de la pile vers la finition. Sa validation visuelle reste à faire avant intégration.
