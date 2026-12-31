# P0.1 · Références de mesure

[Retour au dossier P0](../PLAN-PLANETAIRE-V2-P0.md) · 31 décembre 2026

**Décision pour le premier essai.** Garder la moyenne avec translation comme témoin. Évaluer le gain de l’alignement local sur chaque objet. Aucune fraction universelle de « bonnes » images ne se dégage de ces essais. Le futur lecteur doit permettre de retrouver les images et les temps avant de chercher à les classer.

## Trois empilements, les mêmes 1 200 images par planète

Les deux premières colonnes de mesure utilisent le [banc OpenCV](../../tools/planetary-p0/reference_translation.py). La troisième vient de [PlanetarySystemStacker](https://github.com/Rolf-Hempel/PlanetarySystemStacker/releases) (PSS), utilisé séparément en ligne de commande. Il apporte le comparatif spécialisé prévu en P0. Aucun composant de cet outil n’entre dans l’application. Les versions, les paramètres et les données de départ sont fixés ci-dessous. Les sorties sont brutes, à taille native, sans accentuation.

| Série | Sans alignement | Translation | PSS local | Points PSS | Mesures de déplacement en échec | Temps interne PSS |
|---|---:|---:|---:|---:|---:|---:|
| Jupiter | 33,61 | 41,53 | 41,07 | 34 | 2,806 % | 10,535 s |
| Saturne | 100,66 | 104,44 | 105,68 | 15 | 1,856 % | 8,103 s |
| Mars | 76,34 | 83,03 | 83,83 | 15 | 0,006 % | 4,531 s |

L’indicateur de contraste est la racine de la moyenne des carrés de la norme du gradient de la luminance lissée (gaussienne σ = 1,5 px), divisée par la luminance moyenne, puis multipliée par 1 000. Il est sensible au bruit, à la position du bord et au dématriçage. Comparer les colonnes d’une même ligne. Sur Jupiter, la correction globale rend le limbe plus marqué. L’écart entre les deux méthodes alignées est faible sur les trois objets. Leurs références, leur interpolation et leur traitement des bords peuvent différer. Ces trois captures ne suffisent pas à les départager. Les échecs PSS concernent des mesures locales, pas un décompte d’images perdues.

Fenêtres dans le champ commun OpenCV, origine en haut à gauche, coordonnées (x, y, largeur, hauteur) en pixels. Le classement suit la première fenêtre au pixel près sur les images individuelles avant rééchantillonnage. La seconde sert au contrôle indépendant du classement. La position des fenêtres PSS est corrigée par corrélation ECC en translation, arrondie au pixel pour les mesures. Les copies d’affichage sont recalées au sous-pixel. Fond commun de contrôle (24, 24, 48, 48).

| Cas | Tri | Contrôle | Décalage de la fenêtre vers PSS en px | Témoins de contraste haut / bas, numérotation depuis 1 |
|---|---|---|---|---|
| JUP-01 | Bandes (229, 198, 140, 84) | Limbe droit (374, 202, 62, 64) | +0,44 / +0,28 | 585 / 849 |
| SAT-01 | Globe (299, 249, 70, 54) | Anneau supérieur (260, 164, 96, 80) | +0,41 / +0,64 | 430 / 1 087 |
| MARS-01 | Disque (145, 145, 60, 60) | Limbe droit (209, 137, 40, 74) | +0,94 / −0,33 | 581 / 371 |

## Que change le tri ?

Classement décroissant par le même indicateur dans la zone de tri, égalités départagées par l’indice d’origine. Moyennes uniformes avec les mêmes translations que le témoin. Chaque cellule donne le contraste sur la zone de contrôle puis l’écart RMS entre les moyennes des rangs pairs et impairs dans cette zone, tous canaux confondus, multiplié par 1 000 sur l’échelle [0, 1].

| Cas | 10 % · 120 | 25 % · 300 | 50 % · 600 | 100 % · 1 200 |
|---|---:|---:|---:|---:|
| JUP-01 | 42,09 / 2,26 | 41,98 / 1,44 | 41,84 / 1,00 | 41,53 / 0,70 |
| SAT-01 | 110,59 / 2,29 | 109,16 / 1,86 | 107,47 / 1,36 | 104,44 / 0,84 |
| MARS-01 | 84,26 / 1,72 | 83,86 / 0,81 | 83,54 / 0,72 | 83,03 / 0,59 |

Sur Saturne, passer de 100 % à 10 % augmente le contraste mesuré sur l’anneau d’environ 6 %, avec un écart entre moitiés multiplié par 2,7. Le classement sert de témoin reproductible. Il ne mesure pas directement la turbulence atmosphérique. Il faudra encore des acquisitions documentées par bon et mauvais seeing. La comparaison PSS porte uniquement sur 100 %.

### Critères pour les essais suivants

- **P1.** Tous les octets, indices et temps connus doivent être retrouvés. Aucun accès hors limites. Toute récupération signale son étendue. Un aperçu modifié ne change jamais les mots lus.
- **P2.** Pour reproduire le témoin avec les mêmes translations et le même interpolateur, écart absolu maximal visé de 10⁻⁶ sur [0, 1]. Les trois recompositions à 100 % du banc sont sous 10⁻⁷. Un autre algorithme se compare séparément sur le même champ et à sélection égale. Examiner les deux moitiés, le fond, les limbes, les raccords et les anneaux. Signaler les pertes de couverture. Refuser un gain apparent dû à un double bord, à une zone sans données ou à un détail qui disparaît dans une moitié. Vérifier les déplacements sur des translations connues avant toute conclusion sur une vraie planète.
- **Calibration et finition.** Pas de dark, flat, correction de pixel chaud, PSF ni balance des blancs implicites dans les références. Introduire chaque correction sur une paire avec et sans intervention, sur un défaut documenté. Pour la PSF, exiger étoile, montage, filtre, échantillonnage et orientation tracés. Garder la pile intacte pour vérifier les liserés au limbe et l’intégrité des anneaux. Comparer les imports TIFF et FITS flottants en vérifiant le sens vertical et les canaux.
- **P4.** Séparer rotation du champ (repères externes, angle connu) et rotation du globe (temps UTC indépendants, orientation, méridien et détails communs). Comparer sans correction puis avec chacune isolément et les deux ensemble. Contrôler satellites, ombres et anneaux à part. Conserver les sorties fixes et la chronologie de chaque animation, le texte et les annotations dans un rendu distinct. Ces tests restent à exécuter sur des séries adaptées.

## Ressources et budgets de départ

Mac M1 Pro 32 Gio, stockage SD de travail, un passage par série, caches du système non purgés. Les temps OpenCV incluent le démarrage et les écritures. Le classement et les quatre piles réutilisent les translations déjà calculées. La taille de travail indique les quatre TIFF et les deux fichiers de mesure conservés, hors sources et références. Le banc n’écrit aucun fichier intermédiaire par image.

| Cas | Translation et témoin, temps / RSS | Tri et quatre piles, temps / RSS | Sorties du tri | Lecture aléatoire p95 |
|---|---:|---:|---:|---:|
| JUP-01 | 11,74 s / 112 Mio | 5,25 s / 138 Mio | 13,08 Mio | 0,16 ms |
| SAT-01 | 8,83 s / 133 Mio | 6,91 s / 166 Mio | 17,22 Mio | 0,17 ms |
| MARS-01 | 31,30 s / 93 Mio | 2,36 s / 96 Mio | 5,55 Mio | 0,07 ms |

Lecture aléatoire sur 100 indices distincts par vidéo, générateur NumPy initialisé à 42, lecture et dématriçage sans interface, après ouverture et première image. Temps à chaud seulement. Le temps atypique du premier passage de Mars reste inexpliqué. Le lot complet PSS sous Rosetta a pris 25,29 s avec 3,14 Gio de mémoire résidente maximale. Les temps internes PSS excluent le lancement. Ne pas extrapoler ces chiffres à un autre matériel.

**Budgets proposés à vérifier**, sur ces extraits et ce Mac. En P1, première image visible en moins de 1 s à chaud, navigation p95 sous 100 ms avec Tauri, mémoire supplémentaire du lecteur sous 128 Mio et zéro copie vidéo sur disque. En P2, viser moins de 45 s pour le témoin global de 1 200 images, 256 Mio de mémoire supplémentaire et 32 Mio pour quatre piles et leur index hors cache facultatif. Pour le local, mesurer d’abord avec un plafond configurable de 4 Gio et repli par blocs. Les valeurs sont des cibles de conception. Vérifier ensuite une vidéo dépassant la RAM, stockage froid, annulation et faible espace libre. Prévoir un PC Windows x64 16 Gio et un Linux x64 8 Gio pour mesurer les écarts avant diffusion.

## Reproduction

Depuis la racine du dépôt, avec Python ≥ 3.11, NumPy 2.6.0 et OpenCV headless 5.1.0.95. Travailler dans un dossier de diagnostic distinct. La structure sous `D` reprend celle du [corpus](../PLAN-PLANETAIRE-V2-P0.md). Répéter pour SAT et MARS avec leurs extraits. Les trois scripts servent aux mesures hors application. Exécuter avec les assertions activées.

```sh
D=target/diagnostics/planetary-p0
T=tools/planetary-p0
python3 "$T/reference_translation.py" "$D/jupiter-robin-1200.ser" "$D/corpus/JUP-01-reference"
python3 "$T/selection.py" JUP-01 "$D/jupiter-robin-1200.ser" "$D/corpus/JUP-01-reference" "$D/bench/JUP"
```

Dans `D/pss`, préparer trois liens locaux `JUP.ser`, `SAT.ser`, `MARS.ser` vers les mêmes extraits. PSS 0.9.8 (paquet macOS Intel 0.9.8.3, Python 3.10, NumPy 1.22.4, OpenCV 4.9.0.80, environnement distinct), lissage 7 par défaut, normalisation de luminosité désactivée. Conserver les journaux et les PNG 16 bits. Le script de comparaison attend une sortie à 1 200 images par planète.

```sh
PlanetarySystemStacker -p --protocol_detail 2 -r 4 --out_format png --name_add_f --name_add_apn \
  --debayering 'Force Bayer RGGB' --debayer_method Bilinear -m Planet --rf_percent 10 \
  -a 40 -w 10 -s 100 --drizzle Off "$D/pss/JUP.ser" "$D/pss/SAT.ser" "$D/pss/MARS.ser"
python3 "$T/compare.py" "$D"
```

Dans chaque dossier de mesure, `rank.csv` conserve le classement et les indices, `selection.json` les mesures par fraction et `comparison.json` le recalage et l’empreinte de la pile spécialisée. Pour la consommation, utiliser `/usr/bin/time -lp` sur macOS. Les résultats restent locaux.
