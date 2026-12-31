# Planétaire V2 — corpus et conception P0

31 décembre 2026 · Branche `planetary` · P0 en cours

Ce dossier accompagne le [plan V2](PLAN-PLANETAIRE-V2.md). Le premier raccordement porte sur l’ouverture, l’inspection et la navigation dans un SER de Jupiter. Les résultats d’alignement et d’empilement suivront en P2.

## Manifeste du corpus

| Cas | Acquisition | Usage | État |
|---|---|---|---|
| JUP-01 | Jupiter, Robin Glover, SER Bayer RGGB 8 bits, 640 × 480. Source de 107 965 images avec horodatages | Premier lecteur, aperçu, tri et comparaisons d’empilement | En-tête et extrait local de 1 200 images contiguës, du début de la capture. Images et horodatages recopiés sans transformation |
| JUP-02 | Jupiter couleur dans un SER d’origine, seconde caméra ou conditions de turbulence différentes | Vérifier le classement au-delà de JUP-01 et la conservation des détails | À collecter avec les réglages de capture |
| SAT-01 | Saturne, Borodog, ZWO ASI183MC, SER Bayer RGGB 8 bits, 640 × 640. Source de 8 984 images du 25 octobre 2022 | Vérifier le globe, le limbe et les anneaux inclinés | Extrait local de 1 200 images contiguës, 40,07 s, avec horodatages. PNG 16 bits de l’empilement publié conservé comme référence séparée |
| MARS-01 | Mars, Borodog, ZWO ASI678MC selon l’en-tête du SER, Bayer RGGB 8 bits, 352 × 352. Source de 32 282 images du 10 décembre 2022 | Tester un disque plus petit et ses variations d’albédo | Extrait local de 1 200 images contiguës, 20,07 s, avec horodatages. PNG 16 bits de l’empilement publié conservé comme référence séparée |
| MONO-01 | Série mono R, V, B avec heures vérifiables et au moins un fichier sur deux octets par échantillon | Préserver le signal et préparer l’assemblage RVB | À collecter |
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

### Cas AVI et fichiers incomplets

AVI-01 est le fichier Jupiter et Ganymède du défi Slooh, conservé sous `jupiter-slooh.avi`. Le fichier complet fait 192 872 648 octets, empreinte SHA-256 `b8c4528f38617839f8ec037441cbc39c2215b58b84a190850f4b9261ffe2590f`. FFprobe 8.1 décode 418 images. La lecture des blocs vidéo et de l’index AVI confirme 418 blocs de 460 800 octets et 202 blocs de longueur nulle. P1 devra distinguer les positions de la cadence des images contenant réellement des pixels. Conserver la cadence de lecture déclarée et signaler les entrées vides. Les conditions de Slooh sur l’attribution de ses images restent attachées à ce jeu. [Source et attribution Slooh](https://images.slooh.com/files/Lucky_Imaging_Challenge/index.htm)

Dans `corpus/EDGE-01/`, les variantes locales reprennent les huit premières images de MARS-01. Le fichier `expected.json` décrit les comptes structurels attendus pour un SER complet, sans table de temps, avec table partielle, avec huit images déclarées et sept entières, ou avec un en-tête tronqué. Ces fichiers préparent les tests de P1. Une valeur de temps entière dans une table partielle n’est pas à elle seule une validation de cette table.

## Formats et temps à vérifier en P1

| Entrée | Premier contrôle | Étendue de la vérification |
|---|---|---|
| SER mono ou Bayer, un octet par échantillon | Comparer les pixels et les dimensions aux indices choisis. Préserver la mosaïque jusqu’au rendu d’aperçu ou au dématriçage explicite | Bayer RGGB 8 bits pour JUP-01, SAT-01 et MARS-01. Mono et autres matrices à ajouter au corpus |
| SER mono ou Bayer, deux octets par échantillon | Vérifier indépendamment l’ordre des octets, la profondeur utile et une rampe de valeurs connue | À qualifier. Le sens du champ d’ordre des octets est inversé par rapport à la spécification dans plusieurs implémentations. Fixer la convention sur des fichiers de producteurs identifiés, conserver le champ brut et tracer toute dérogation |
| SER RGB/BGR | Vérifier le nombre de canaux et leur permutation sur des pixels connus | Selon les variantes du corpus |
| AVI non compressé | Identifier codec ou FourCC, dimensions, disposition des pixels, ordre des lignes et précision conservée par le décodeur | `I420` confirmé sur AVI-01. Identifier aussi des AVI de caméras modernes avant de figer les variantes de P1 |
| SER incomplet | Détecter un en-tête tronqué, une image partielle ou une table des temps incomplète. Contrôler les multiplications et positions avant lecture | Présenter séparément les nombres déclaré et lisible. Signaler les données récupérées et l’absence de temps utilisables |

Conserver l’indice entier de chaque image et les horodatages bruts. Distinguer heure UTC par image, UTC d’en-tête, heure locale, estimation à partir d’une cadence et saisie manuelle. Une absence reste inconnue. Un intervalle entre images se déduit des temps disponibles. Un écart de cadence ou un ordre invalide reste visible dans la recette. [Spécification SER v3](https://grischa-hahn.hier-im-netz.de/astro/ser/SER%20Doc%20V3b.pdf) · [Conventions d’ordre des octets documentées par Siril](https://siril.readthedocs.io/en/stable/file-formats/SER.html#specification-issue-with-endianness)

## Contrats de travail

- **Lecture.** Le lecteur produit des métadonnées de séquence et des images brutes indexées. Il garde l’ordre des canaux et la profondeur utiles et ne charge en mémoire que les images nécessaires. Le rendu d’aperçu reçoit une image déjà extraite et gère le dématriçage d’affichage à part.
- **Analyse et sélection.** L’analyse mesure un jeu d’images et porte les motifs d’exclusion. La sélection conserve les indices d’origine, les exclusions manuelles, la quantité retenue et la règle de classement. Changer cette sélection réutilise les mesures compatibles.
- **Alignement et empilement.** La stabilisation calcule des déplacements globaux. L’alignement local produit les transformations et leur confiance à partir d’une référence explicitement identifiée. L’empilement consomme la sélection et les transformations, et produit des pixels bruts accompagnés de leur provenance. Les modules restent exécutables indépendamment de l’interface.
- **Séance et reprise.** La séance identifie les sources par empreinte, les règles de lecture et les opérations par identifiant et révision. Chaque résultat réutilisable dépend de paramètres et d’entrées identifiés. Le résultat brut conservé permet de reprendre la finition même avec les vidéos débranchées. Le format physique de séance reste à valider à partir du premier raccordement.

## Protocole de comparaison

1. **Décodage.** Comparer l’en-tête et les pixels bruts de quelques indices fixes. Pour l’aperçu, comparer séparément après dématriçage, avec même orientation, même cadrage et réglages d’affichage consignés. Couvrir premier, milieu, dernier et indice hors limites.
2. **Empilement.** Établir deux références à partir de la même vidéo. Lancer d’abord un témoin sans alignement pour repérer l’effet de la dérive. Produire ensuite un empilement aligné avec un outil de référence. AutoStakkert! reste le comparatif spécialisé prévu. Siril sur le Mac peut fournir un contrôle indépendant, notamment pour l’alignement global. Conserver version, paramètres, échelle native, images retenues ou nombre réellement utilisé et sortie sans accentuation. [AutoStakkert!](https://www.autostakkert.com/wp/download/) · [Alignement sur motif de Siril](https://siril.readthedocs.io/en/stable/preprocessing/registration.html#image-pattern-alignment-planetary-full-disk)
3. **Sélection.** Pour isoler l’alignement, utiliser les mêmes indices lorsqu’un outil permet de les imposer. Mesurer séparément la chaîne complète avec le classement propre à chaque outil, en comparant plusieurs fractions, par exemple 10 %, 25 % et 50 %. Consigner les nombres effectifs et les désaccords.
4. **Détails.** Examiner bandes et limbe de Jupiter, globe, bords et anneaux de Saturne, disque et détails clairs de Mars et un fond de référence sur chaque série. Consigner le bruit, les liserés, l’écrêtage et les discontinuités de raccord. Comparer à l’échelle native et avec des niveaux comparables. Sur des sous-ensembles disjoints, vérifier si les détails reviennent au même endroit.
5. **Ressources.** Noter machine, logiciel et version, stockage, taille de l’entrée, réglages, temps écoulé, mémoire maximale et espace temporaire. Séparer lecture, calcul et export si l’outil le permet. Le Mac de départ est un Apple Silicon avec 32 Gio de RAM. Les mesures sur d’autres machines et les budgets restent à établir.

### Références locales

Siril 1.4.1 a confirmé les 1 200 images et l’ordre des horodatages des trois extraits. Pour JUP-01, `stack jupiter-robin-1200 sum -32b -out=reference-siril-non-alignee.fit` a produit un FITS flottant de 640 × 480 sur un canal Bayer, sans alignement ni dématriçage. Sur le stockage de travail SD, ce témoin a pris 4,30 s avec environ 49 Mio de mémoire résidente maximale.

Pour isoler l’effet du déplacement, le banc OpenCV 5.1.0 produit deux moyennes RVB pour chaque SER, sur les mêmes images et le même champ commun. La conversion RGGB est suivie d’une mesure par corrélation normalisée sur la luminance lissée à σ = 2 px. Le gabarit prend le centre de la première image, avec une recherche de ±32 px puis un ajustement sous-pixel autour du maximum. La moyenne alignée utilise des translations et une interpolation bilinéaire. Le banc vérifie les canaux sur une matrice connue et le sens des déplacements sur une translation de +7 et −3 pixels. Il a retenu 1 200 images dans les trois cas. Les déplacements et résultats flottants sont conservés dans le dossier local `corpus/` avec le script `reference_translation.py`. [Documentation OpenCV sur la comparaison de gabarits](https://docs.opencv.org/4.x/de/da9/tutorial_template_matching.html)

| Cas | Déplacement horizontal, min à max | Déplacement vertical, min à max | Champ commun |
|---|---:|---:|---:|
| JUP-01 | −6,4 à +18,2 px | −6,6 à +8,3 px | 614 × 464 |
| SAT-01 | −6,3 à +13,3 px | −4,3 à +28,9 px | 619 × 606 |
| MARS-01 | −1,3 à +2,9 px | −4,0 à +0,1 px | 347 × 347 |

Les TIFF flottants ont été relus sans écart. Cet essai fournit une référence de translation globale. Les mesures d’alignement local et le comparatif spécialisé à sélection égale restent à produire.

## Choix d’interface à valider

L’entrée « Empiler des vidéos planétaires… » peut cohabiter avec « Empiler des prises… ». Une fois la vidéo ouverte, afficher en priorité une image réellement décodée, le nombre d’images lisibles, le format et une navigation dans le temps. Placer l’origine des dates et les détails du capteur dans un volet. Afficher l’alerte sur le fichier concerné lorsque la vidéo est incomplète ou que les temps manquent. La suite proposée est « Analyser les images », puis « Empiler » une fois la sélection relue.

La maquette locale `mockups/planetary-p0-inspection.html` permet de parcourir cinq images décodées par FFmpeg, avec leurs temps réels. Elle montre l’inspection d’une acquisition et reste à valider sur les acquisitions d’Arnaud avant intégration. Les acquisitions mono et celles à deux octets par échantillon restent à collecter.
