# Analyse locale de PSF — M51, 21 décembre 2026

Une combinaison locale de profils stellaires prédit mieux les étoiles de M51
que les profils globaux testés. Ce résultat valide une piste d'analyse ; il ne
constitue pas encore une nouvelle correction optique dans l'application.

## Mesure réservée

FITS original : `M_51.fits`, 3002 × 2994 px, trois canaux. SHA-256 :
`d920e4beafa139e8918c543b8d96e3b4fb76d800486953e9c612ac4a8930acce`.

89 étoiles d'apprentissage, 31 de contrôle, dont les trois étoiles des captures
utilisateur. La PSF locale utilise 16 références voisines, avec pondération par
le bruit et la distance. Aucun profil de contrôle ne contribue à ces noyaux.
Translation, amplitude et fond restent des paramètres ajustés sur le contrôle,
identiquement pour chaque modèle ; les scores concernent donc la prédiction de
la forme conditionnellement à ces paramètres.

| Modèle appris | RMS médiane / bruit | RMS au 90e centile | Cœur ≤8 px | Ailes 8–14 px |
| --- | ---: | ---: | ---: | ---: |
| Gaussienne circulaire globale | 1,554 | 3,107 | 1,687 | 1,489 |
| Gaussienne elliptique globale | 1,504 | 3,040 | 1,623 | 1,490 |
| Profil empirique global | 1,525 | 2,488 | 1,511 | 1,549 |
| Profil empirique local | **1,261** | **2,180** | **1,083** | **1,353** |

Chaque score est la médiane des mesures étoile/canal, et non une mesure de
réduction de diamètre. Le score normalisé n'est pas un chi-deux réduit, car les
pixels sont corrélés par l'interpolation. Le gain est plus net dans le cœur.
Le profil local bat l'elliptique sur 27 des 31 étoiles (médiane RVB par étoile).

Réduction de l'erreur médiane, bootstrap apparié de 2 000 tirages par étoile :

- face au circulaire : 18,9 %, intervalle percentile 95 % de 9,1 à 29,2 % ;
- face à l'elliptique : 16,2 %, intervalle de 7,4 à 30,3 % ;
- face à l'empirique global : 17,3 %, intervalle de 10,3 à 22,0 %.

Ces intervalles ne couvrent pas les biais de sélection ni la généralisation à
d'autres images. Les références retenues excluent 3 candidats par largeur,
96 par faiblesse/résidu et 81 par flux couleur insuffisamment contraint.

## Les trois étoiles visibles

Coordonnées ajustées dans le FITS original, depuis zéro. Erreurs : médiane RVB.

| Centre (x, y) | Circulaire | Elliptique | Empirique global | Local | Rayon des 16 références |
| --- | ---: | ---: | ---: | ---: | ---: |
| 2587,2 ; 682,2 | 1,850 | 1,960 | 1,654 | **1,322** | 599 px |
| 2929,8 ; 799,0 | 1,186 | 1,174 | 1,215 | **1,050** | 719 px |
| 2712,2 ; 802,4 | 1,331 | 1,357 | 1,384 | **1,133** | 625 px |

Les poids correspondent à environ 11–14 références effectives par canal. Le
voisinage reste large. L'étoile (2929,8 ; 799,0) est hors de l'enveloppe convexe
de ses 16 références : la prédiction extrapole au bord du champ. Son meilleur
score dans ce contrôle ne garantit pas une bonne reconstruction ailleurs.

## Contrôle synthétique indépendant et échecs

81 étoiles générées avec forme variant dans le champ, aile asymétrique,
décalages RVB et bruit connus ; 60 références et 21 contrôles. Même méthode,
sans réglage supplémentaire après mesure.

RMS médianes : circulaire 6,862 ; elliptique 4,731 ; empirique global 5,086 ;
local 3,184. Le modèle local améliore la médiane mais échoue encore dans certains
secteurs : son 90e centile atteint 10,451, contre 9,023 pour l'elliptique. Son
intervalle de gain face à l'elliptique inclut zéro (−8,0 à +51,4 %). Il ne faut
pas présenter cet essai comme une estimation exacte de la PSF connue.

## Conséquence pour HelloPhotons

La piste utile est une PSF locale 2D et par canal, apprise sur plusieurs étoiles,
avec un diagnostic de support spatial et des résidus sur étoiles réservées.
L'analyse actuelle est meilleure sur M51, mais les bords, les variations rapides
et les ailes restent insuffisamment maîtrisés. Les ailes au-delà de 16 px sont
tronquées, pas mesurées. Aucun objectif de diamètre n'a servi au classement.

Aucune déconvolution ni correction utilisant cette PSF n'est intégrée ici. Il
reste à vérifier la stabilité du noyau et de son inversion, puis le rendu,
les halos, le bruit et la conservation du flux sur un corpus distinct. Cette
expérience ne compare pas une sortie corrigée avec BXT et ne prouve pas une
égalité de forme ou de qualité avec BXT.

## Reproduction et artefacts locaux

Outil versionnable : [README](../tools/psf-local/README.md),
[analyse](../tools/psf-local/analyze.py), [générateur](../tools/psf-local/synthetic.py).

Les rapports complets, empreinte source, centres des références et contrôles,
versions numériques et scores individuels sont conservés localement :
`target/diagnostics/psf-local/verified/report.json` et
`target/diagnostics/psf-local/synthetic-verified/report.json`.
Les NPZ des cibles contiennent observations et noyaux, sans modifier la source.
Ces sorties de diagnostic ne sont pas incluses dans le bundle de l'application.

## Suite : intégration native

L’estimation est désormais employée dans la [correction V5](CORRECTION-OPTIQUE-PSF-V5.md),
avec contrôles supplémentaires avant et après reconstruction et repli V4.
Les chiffres de prédiction de ce document restent ceux du prototype Python ;
ils ne mesurent pas la qualité de l’image corrigée par le moteur Rust.
