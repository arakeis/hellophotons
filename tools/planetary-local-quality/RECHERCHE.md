# Empilement planétaire par zones — références consultées le 1 janvier 2027

## Complément pour le choix automatique des zones

- **Shi et Tomasi, 1994, Good Features to Track** :
  [DOI](https://doi.org/10.1109/CVPR.1994.323794),
  [article](https://cecas.clemson.edu/~stb/klt/shi-tomasi-good-features-cvpr1994.pdf).
  Critère retenu : information de déplacement dans deux directions à partir de
  la plus petite valeur propre de la matrice des gradients. Le corrélateur NCC
  du prototype ne devient pas pour autant leur tracker KLT/affine.
- **Bretzner et Lindeberg, 1998, Feature Tracking with Automatic Selection of
  Spatial Scales** : [DOI](https://doi.org/10.1006/cviu.1998.0650),
  [manuscrit KTH](https://people.kth.se/~tony/papers/BreLin98-CVIU.pdf).
  Détection et fenêtres de suivi adaptées aux échelles locales. Source directe
  pour le problème posé ; le prototype rapide utilise une approximation par
  supports carrés et fiabilité minimale, pas leur sélection complète par extrema.
- **Löfdahl, 2010, Evaluation of image-shift measurement algorithms for solar
  Shack–Hartmann wavefront sensors** : [article](https://arxiv.org/abs/1009.3401).
  Taille, bruit et flou influencent les erreurs. Ses mesures sur sous-pupilles
  solaires ne valident pas automatiquement nos critères sur des planètes.
- **An adaptive lucky imaging method for turbulence-degraded image restoration,
  2024/25** : [article](https://doi.org/10.1049/ipr2.13312).
  Approche consultée de classification locale de turbulence, lucky imaging et
  restauration apprise. Classification et GAN écartés de ce placement rapide.
- **Mackay, 2013, High-Efficiency Lucky Imaging** :
  [article](https://arxiv.org/abs/1303.5108). Sélection dans le domaine de Fourier,
  différée car elle change le problème de reconstruction.

Les décisions et limites figurent aussi près des fonctions dans
`crates/hp-planetary/src/experimental_local_quality/automatic.rs`.
Voir [les temps, le protocole et les résultats](AUTOMATIQUE.md).

## Base physique et limites

Une turbulence peut produire une déformation et un flou variables dans le champ.
Une région suffisamment petite peut être approximée par une réponse optique
commune : domaine isoplanétique. Cela justifie un traitement local, mais ne fixe
pas une taille universelle en pixels. L'échantillonnage, le signal, les structures
et les conditions de turbulence interviennent. Un rayon de Fried en centimètres
n'est pas directement une taille de carré sur le capteur.

**Hirsch, Harmeling, Sra & Schölkopf (2011)**, *Online multi-frame blind
deconvolution with super-resolution and saturation correction*, A&A 531, A9.
[DOI](https://doi.org/10.1051/0004-6361/200913955),
[manuscrit intégral](https://optml.mit.edu/papers/aaFinalDraft.pdf).
Le §1 explique l'hypothèse isoplanétique. Le §5 et la figure 7 décrivent AviStack :
zones de tailles variables, qualité et sélection locales, alignement, puis
empilement. Les comparaisons distinguent cet empilement de la restauration par
déconvolution ou speckle. Leurs gains ne doivent pas être attribués à la seule
sélection des images. Pour notre essai : mesurer les résultats sans accentuation
et garder une scène synthétique à vérité connue.

## Choisir une mesure de netteté

**Popowicz, Radlak, Bernacki & Orlov (2017)**, *Review of Image Quality Measures
for Solar Imaging*, Solar Physics 292, 187.
[DOI et article ouvert](https://doi.org/10.1007/s11207-017-1211-3),
[prépublication](https://arxiv.org/abs/1709.09458).
36 mesures et 105 configurations comparées sur des scènes Hinode soumises à une
turbulence simulée. La pertinence d'un score varie avec le seeing et le contenu.
Les auteurs retiennent notamment Helmli–Scherer, MFGS et un rapport d'énergie DCT
selon les conditions. La corrélation de rang avec la qualité connue sert à juger
la sélection. Les résultats solaires ne prouvent pas le meilleur score pour nos
SER planétaires. Le gradient normalisé du prototype reste donc une hypothèse à
tester, et non une mesure scientifique validée sur nos vidéos.

**Denker et al. (2018)**, *Image Quality in High-resolution and High-cadence
Solar Imaging*. [Résumé et article](https://arxiv.org/abs/1802.00760).
Complément sur l'évaluation de qualité et le compromis des séquences solaires,
dans un contexte riche en photons et avec optique adaptative. Ce contexte ne se
transpose pas directement à une petite planète peu contrastée.

**Bian et al. (2024)**, *Lucky Imaging Based Blind Deconvolution Algorithm for
Wide Field-of-view Solar GLAO Image*, PASP 136, 124505.
[DOI](https://doi.org/10.1088/1538-3873/ad96e3).
Résumé et sections accessibles consultés : reconstruction de sous-images dans
plusieurs directions du champ et fusion, en associant lucky imaging et
déconvolution aveugle. Référence pour une étape ultérieure ; ce prototype
n'implémente pas leur déconvolution ni leurs résultats annoncés.

## Sources techniques, distinctes des articles scientifiques

- [Manuel d'AutoStakkert](https://astrokraai.nl/software/manual/as2_planet.html) :
  listes d'images indépendantes par AP, recouvrement, petites zones moins fiables
  avec bruit ou faible texture, mélange possible de tailles ; pas de valeur
  universelle d'AP. [Note de version Multi-Scale](https://www.astrokraai.nl/software/secret_2018.php).
- [Présentation de PlanetarySystemStacker](https://github.com/Rolf-Hempel/PlanetarySystemStacker) :
  algorithme général documenté, référence moyenne, contraste local, sélection
  indépendante et fusion avec fond global. Aucun code tiers repris dans le prototype.
- [Manuel de Planet Engine](https://planetengine.app/manual) : documentation
  d'un autre moteur et de ses choix produit ; ce n'est pas une validation
  indépendante de sa supériorité.

## Présentation transmise par Arnaud

**Jean-Luc Dauvergne, RCE 2026**, *Les nouveautés en imagerie planétaire 2026*.
[PDF original](https://media.afastronomie.fr/RCE/RCE2026/S02-J1_DAUVERGNE.pdf).
Les 19 diapositives ont été rendues localement et parcourues visuellement car
le PDF contient essentiellement des captures, peu de texte extractible.

La présentation montre des évolutions matérielles, puis Lucky Stack Worker
(p.8), Planet Derotator et des résultats de dérotation (p.9–11), le live stacking
PEAANUTS (p.12), et Planet Engine comme concurrent possible d'AS4 (p.13–15).
Elle ouvre aussi sur les instruments et les prévisions de seeing. Elle apporte
des pistes et des résultats visuels de terrain, sans détailler un algorithme
multi-échelle ni fournir un protocole comparatif contrôlé de taille/densité des AP.

## Conséquences pour notre protocole

1. Séparer **taille de fenêtre**, **espacement/nombre des zones** et **fraction
   d'images conservées**. Une grille plus dense ne garantit pas une meilleure image.
2. Autoriser plusieurs tailles dans une même passe. Ici : maillage fin de fenêtres
   de 40 px et maillage plus espacé de fenêtres de 80 px. Chaque AP a sa sélection.
3. Séparer sélection locale et alignement local dans les témoins.
4. Mesurer des structures communes à deux demi-piles disjointes, avec références
   formées de pixels disjoints. Un résidu entre moitiés contient bruit ET instabilité.
5. Ne pas appeler ce score une résolution optique, ni une preuve de nouveaux détails
   astrophysiques. Ajouter vérité connue, mesures sur zones fixées à l'avance et
   inspection des raccords. Les comparaisons utilisent la même finition d'affichage.
