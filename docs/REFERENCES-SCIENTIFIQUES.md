# Références scientifiques et adaptations HelloPhotons

État vérifié dans le code le 1er janvier 2027. Ce document relie les sources aux méthodes actuelles et distingue leurs adaptations. Il ne constitue ni une validation scientifique exhaustive ni une garantie de qualité sur toute image. Les études historiques conservent leurs mesures et leurs choix datés ; les versions de recettes sont précisées ci-dessous.

## GHS

**Documentation technique des équations** : [GHS, section « Transformation equations »](https://www.ghsastro.co.uk/doc/tools/GeneralizedHyperbolicStretch/GeneralizedHyperbolicStretch.html). Selon [l'historique officiel](https://ghsastro.co.uk/information/), Dave Payne a proposé l'usage des équations hyperboliques généralisées en septembre 2021 ; Mike Cranfield l'a rejoint pour développer le script. Le [tutoriel de David Payne dans Siril](https://siril.org/fr/tutorials/ghs/) donne le contexte du réglage manuel.

Dans [ghs.rs](../crates/hp-process/src/ghs.rs), les équations et l'automatisation sont distinctes. Les cibles par objet, le décalage de SP selon le bruit, la dichotomie sur la médiane mesurée, le plafonnement du point noir au centile 0,1 % et la seconde passe éventuelle sont des choix HelloPhotons. Le moteur ne teste pas la droiture d'une pente d'histogramme ni l'absence de second pic. Le plafonnement limite la coupe ; il ne garantit pas la conservation de chaque pixel faible. Voir [LOT-03](lots/LOT-03.md).

## Déconvolution et PSF

**Sources scientifiques** :

- Richardson, W. H. (1972), [Bayesian-Based Iterative Method of Image Restoration](https://doi.org/10.1364/JOSA.62.000055).
- Lucy, L. B. (1974), [An iterative technique for the rectification of observed distributions](https://doi.org/10.1086/111605).
- Dey et al. (2006), [Richardson–Lucy algorithm with total variation regularization for 3D confocal microscope deconvolution](https://doi.org/10.1002/jemt.20294).
- Moffat, A. F. J. (1969), [A Theoretical Investigation of Focal Stellar Images in the Photographic Emulsion and Application to Photographic Photometry](https://ui.adsabs.harvard.edu/abs/1969A%26A.....3..455M/abstract).

[deconvolution.rs](../crates/hp-process/src/deconvolution.rs) utilise la base multiplicative Richardson–Lucy avec une PSF circulaire symétrique. Dey donne le contexte de RL avec variation totale en microscopie 3D, pas une spécification exacte de notre traitement. La pénalisation actuelle somme, vers les quatre voisins, les différences divisées par `sqrt(différence² + bruit²)`. Son coefficient est borné et dépend du bruit et de la luminance. Le support spatial, le seuillage doux de la correction fine à chaque tour, les bornes de correction et les protections stellaires sont des adaptations HelloPhotons. Une équation continue de RL-TV n'en décrit donc pas tous les calculs.

- `sharp.deconvolution.v2` : six itérations pour une intensité positive ; le curseur dose ensuite le résultat par rapport à l'original. Support du signal sur les différences des lissages successifs de pas 1, 2 et 4. À 0 %, aucune mesure de PSF n'est nécessaire et les pixels restent intacts.
- `sharp.deconvolution` : rejeu historique avec effort proportionnel à la force, dernière itération fractionnaire et dosage inclus dans le gain. Ce comportement est conservé pour les anciennes recettes.

Dans [hp-analyze/psf.rs](../crates/hp-analyze/src/psf.rs), le profil publié de Moffat est paramétré par FWHM et bêta. L'estimation est propre au projet : grille de FWHM de 1,2 à 6,5 px par pas de 0,1, six valeurs de bêta, score normalisé minimal de 0,95, largeur retenue de 1,3 à 6,4 px, rejet des largeurs éloignées de plus de 23 % de la médiane et au moins cinq ajustements retenus. Les médianes de FWHM et bêta donnent la PSF globale. Voir [LOT-11](lots/LOT-11.md).

La [correction optique native](../crates/hp-process/src/optics.rs) est un traitement distinct. Les [études initiales](CORRECTION-OPTIQUE-NATIVE.md), [limites des profils elliptiques V4](CORRECTION-OPTIQUE-NATIVE-V4.md) et [reconstruction V5](CORRECTION-OPTIQUE-PSF-V5.md) documentent ses sources, ses essais et ses choix écartés. La PSF empirique locale exclut l'étoile cible et exige des références qui l'entourent. Les publications consultées ne doivent pas recevoir l'attribution de ces critères internes.

## Ondelettes et débruitage

**Sources scientifiques de contexte** : Starck et Murtagh (1998), [Automatic Noise Estimation from the Multiresolution Support](https://doi.org/10.1086/316124) ; Starck et Bobin (2009), [Astronomical Data Analysis and Sparsity: from Wavelets to Compressed Sensing](https://arxiv.org/abs/0903.3383).

[local_contrast.rs](../crates/hp-process/src/local_contrast.rs) fournit le filtre B3 séparable `[1, 4, 6, 4, 1]/16`, sans décimation, avec pas dilaté et bords répétés. Les différences de lissages successifs forment les couches à trous.

[denoise.rs](../crates/hp-process/src/denoise.rs) en utilise cinq. En RVB, il traite la luminance pondérée et les différences rouge−luminance et bleu−luminance. Pour chaque composante et chaque couche, il mesure `1,4826 × médiane(|détail|)` dans chaque référence de ciel, puis prend la médiane des mesures, avec un plancher numérique. Il ne déduit donc pas tous les seuils d'un unique bruit global et ne reproduit pas l'estimateur itératif complet de 1998.

Les seuils de base valent 2,8 fois la mesure en luminance et 3,6 en chroma. La correction est pondérée selon l'échelle, s'efface pour les coefficients significatifs et diminue près des structures cohérentes. Les pixels non finis ou atteignant 0,985 dans un canal sont conservés. Ces seuils, protections et choix de mélange sont empiriques.

Depuis la version 2, un pixel très écarté de ses 25 voisins est remplacé par leur médiane avant chaque lissage. Le principe vient de la transformée médiane-ondelettes décrite par Starck, Murtagh et Bertero (2011), *Handbook of Mathematical Methods in Imaging* ; le seuil de 5 bruits et l'usage d'une seule médiane par couche sont des choix HelloPhotons. Le bruit par zone de 64 pixels, la limite des creux à 2 bruits, la recherche des traits sombres et l'image témoin de l'étirement sont des règles propres à HelloPhotons, sans publication de référence. Voir [LOT-10](lots/LOT-10.md) et [la fiche bruit](fiches/10-reduire-le-bruit.md).

## Drizzle et intégration ciel profond

**Source scientifique** : Fruchter et Hook (2002), [Drizzle: A Method for the Linear Reconstruction of Undersampled Images](https://doi.org/10.1086/338393), également [disponible sur arXiv](https://arxiv.org/abs/astro-ph/9808087).

Dans [integrate.rs](../crates/hp-stack/src/integrate.rs), `drizzle_plane` est une adaptation simplifiée : grille ×2, pixfrac fixe à 0,8, après dématriçage pour une source Bayer. Le centre de chaque pixel suit la similitude ; sa goutte reste carrée et alignée sur les axes de sortie, sans projection du polygone tourné complet ni correction générale de distorsion. Chaque projection est divisée par sa propre couverture avant l'intégration des poses. Cette organisation diffère d'une accumulation globale des surfaces et poids du Drizzle publié. Ne pas lui attribuer automatiquement ses garanties photométriques ou de résolution.

Le rejet automatique utilise des écarts normalisés par le bruit de chaque pose, des seuils selon l'effectif, un plancher lié à la quantification et une tolérance au relief stellaire. Ces règles sont propres à HelloPhotons. La [recherche multinuit](RECHERCHE-STACKING-MULTINUITS.md) compare des publications et des documentations techniques ; elle ne permet pas d'attribuer nos formules à Gruen ou de qualifier nos poids d'optimaux au sens de Zackay et Ofek.

La calibration s'applique sur la grille native avant dématriçage. La même étude décrit les contraintes des masters et les risques des substitutions ; ses propositions ne constituent pas toutes des fonctions déjà implémentées.

## Couleurs et interpolation

- **Source statistique** : Sen (1968), [Estimates of the Regression Coefficient Based on Kendall's Tau](https://doi.org/10.1080/01621459.1968.10480934). Dans [gaia_solar.rs](../app/src-tauri/src/gaia_solar.rs), la pente est de type Theil–Sen : médiane des pentes par paires. L'exclusion des paires proches en couleur, la médiane des ordonnées résiduelles et le rejet conjoint des canaux sont des choix HelloPhotons. La référence solaire de Ramírez déjà citée dans le code reste distincte.
- **Source numérique** : Fritsch et Carlson (1980), [Monotone Piecewise Cubic Interpolation](https://doi.org/10.1137/0717021). [color_boost.rs](../crates/hp-process/src/color_boost.rs) emploie la limitation des pentes pour préserver la monotonie, puis une table de correspondance et une interpolation propres au moteur.
- **Documentation technique** : Björn Ottosson, [A perceptual color space for image processing](https://bottosson.github.io/posts/oklab/), source des matrices Oklab. Les profils de saturation, masques et protections HelloPhotons sont distincts de cette transformation. Voir [la fiche finition](fiches/08-sublimer-objet.md).

## Alignement, gradient et poussières

Ces modules utilisent des opérations usuelles et des règles internes. Aucune attribution scientifique particulière n'est établie par cet audit ciblé.

- Planétaire : [global.rs](../crates/hp-planetary/src/global.rs), [local.rs](../crates/hp-planetary/src/local.rs) et [quality.rs](../crates/hp-planetary/src/quality.rs). Corrélation normalisée, ajustement parabolique, champ résiduel et mesure de gradient : méthodes et seuils expérimentaux décrits dans [P2](PLAN-PLANETAIRE-V2-P2.md). Une comparaison avec PSS ou OpenCV ne prouve pas une filiation d'implémentation. L'expérience `experimental_local_quality/automatic.rs` reste hors de cet audit.
- Alignement stellaire : [align.rs](../crates/hp-stack/src/align.rs), votes déterministes sur des paires et regroupement des similitudes quantifiées. Ne pas le nommer RANSAC sans correspondance démontrée.
- Gradient : [gradient.rs](../crates/hp-process/src/gradient.rs), ajustement polynomial, rejet MAD, validation croisée et garde-fous de sélection du ciel documentés dans [LOT-06](lots/LOT-06.md).
- Poussières : [hp-dust](../crates/hp-dust/src/lib.rs), modèle empirique ByeByeDonut avec profil logarithmique radial/harmonique, gain achromatique et plafonds. Voir [l'étude locale](../tools/dust-lab/README.md). Cette correction multiplicative estimée ne remplace pas une calibration par flats.
