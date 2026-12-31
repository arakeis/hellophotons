# Planétaire V2 — corpus et conception P0

31 décembre 2026 · Branche `planetary` · P0 en cours

Ce dossier accompagne le [plan V2](PLAN-PLANETAIRE-V2.md). Le premier raccordement porte sur l’ouverture, l’inspection et la navigation dans un SER de Jupiter. Les résultats d’alignement et d’empilement suivront en P2.

## Manifeste du corpus

| Cas | Acquisition | Usage | État |
|---|---|---|---|
| JUP-01 | Jupiter, Robin Glover, SER Bayer RGGB 8 bits, 640 × 480. Source de 107 965 images avec horodatages | Premier lecteur, aperçu, tri et comparaisons d’empilement | En-tête et extrait local de 1 200 images contiguës, du début de la capture. Images et horodatages recopiés sans transformation |
| JUP-02 | Jupiter couleur dans un SER d’origine, seconde caméra ou conditions de turbulence différentes | Vérifier le classement au-delà de JUP-01 et la conservation des détails | À collecter avec les réglages de capture |
| SAT-01 | Saturne, disque et anneaux dans une même région d’intérêt | Vérifier le limbe, les divisions, les faibles contrastes et les raccords | Candidat de référence sur la [page d’exemples Strata](https://macobservatory.com/strata-sample-data/). Fichier à contrôler |
| MARS-01 | Mars, disque et détails contrastés | Tester une géométrie différente et la conservation des détails | À collecter |
| MONO-01 | Série mono R, V, B avec heures vérifiables et au moins un fichier sur deux octets par échantillon | Préserver le signal et préparer l’assemblage RVB | À collecter |
| AVI-01 | AVI d’acquisition non compressé avec codec et disposition des pixels identifiés | Décider le premier sous-ensemble AVI de P1 | À collecter. Trois fichiers AVI personnels trouvés par extension ne constituent pas une référence planétaire identifiée |
| EDGE-01 | Dérive, disque coupé, saturation, en-tête ou horodatages manquants, fichier interrompu | Vérifier le diagnostic, le repli et les exclusions | Cas physiques à collecter. Copies à contenu contrôlé prévues pour les défauts de structure |

JUP-01 vient d’une capture que son auteur a publiée pour les essais. L’extrait et les aperçus sont réservés au travail local, hors Git. Une maquette destinée à la diffusion devra utiliser des images dont la redistribution est autorisée. [Mise à disposition par Robin Glover](https://forums.sharpcap.co.uk/viewtopic.php?t=8367)

### Reproduire JUP-01

Sur la source de 33 167 711 898 octets, prendre l’en-tête aux octets 0–177, les images aux octets 178–368 640 177 et leurs temps aux octets 33 166 848 178–33 166 857 777. Les bornes sont inclusives. Remplacer le nombre d’images de l’en-tête par 1 200 et réunir les trois blocs. L’extrait obtenu fait 368 649 778 octets. Son empreinte SHA-256 est `48b090d70b83f3830d574d68f24938cd2236df5658f616fce5d427b62b89501d`. Les horodatages vont du 1er janvier 2025 à 23:17:04,256177 UTC à 23:17:24,238834 UTC et sont strictement croissants. Les fichiers de travail sont conservés sous `target/diagnostics/planetary-p0/`.

L’heure déclarée en tête est 23:17:04,274710 UTC, environ 18,5 ms après l’horodatage de la première image. La maquette affiche l’horodatage de l’image sélectionnée. Ce cas servira à vérifier que P1 conserve les deux valeurs et leur provenance.

## Formats et temps à vérifier en P1

| Entrée | Premier contrôle | Étendue de la vérification |
|---|---|---|
| SER mono ou Bayer, un octet par échantillon | Comparer les pixels et les dimensions aux indices choisis. Préserver la mosaïque jusqu’au rendu d’aperçu ou au dématriçage explicite | Bayer RGGB 8 bits pour JUP-01. Mono et autres matrices à ajouter au corpus |
| SER mono ou Bayer, deux octets par échantillon | Vérifier indépendamment l’ordre des octets, la profondeur utile et une rampe de valeurs connue | À qualifier. Le sens du champ d’ordre des octets est inversé par rapport à la spécification dans plusieurs implémentations. Fixer la convention sur des fichiers de producteurs identifiés, conserver le champ brut et tracer toute dérogation |
| SER RGB/BGR | Vérifier le nombre de canaux et leur permutation sur des pixels connus | Selon les variantes du corpus |
| AVI non compressé | Identifier codec ou FourCC, dimensions, disposition des pixels, ordre des lignes et précision conservée par le décodeur | Premier sous-ensemble à fixer à partir des acquisitions |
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

### Premier résultat local

Siril 1.4.1 a confirmé les 1 200 images et l’ordre des horodatages. La commande `stack jupiter-robin-1200 sum -32b -out=reference-siril-non-alignee.fit` a produit un FITS flottant de 640 × 480 sur un canal Bayer, sans alignement ni dématriçage. Sur le stockage de travail SD, le processus a pris 4,30 s avec environ 49 Mio de mémoire résidente maximale. C’est un témoin brut pour le banc, dont les chiffres ne fixent pas un budget de traitement complet. La prochaine référence doit inclure dématriçage, alignement, puis export non accentué avec réglages conservés.

## Choix d’interface à valider

L’entrée « Empiler des vidéos planétaires… » peut cohabiter avec « Empiler des prises… ». Une fois la vidéo ouverte, afficher en priorité une image réellement décodée, le nombre d’images lisibles, le format et une navigation dans le temps. Placer l’origine des dates et les détails du capteur dans un volet. Afficher l’alerte sur le fichier concerné lorsque la vidéo est incomplète ou que les temps manquent. La suite proposée est « Analyser les images », puis « Empiler » une fois la sélection relue.

La maquette locale `mockups/planetary-p0-inspection.html` permet de parcourir cinq images décodées par FFmpeg, avec leurs temps réels. Elle montre l’inspection d’une acquisition et reste à valider sur les acquisitions d’Arnaud avant intégration. Le corpus manquant et la référence alignée restent à compléter.
