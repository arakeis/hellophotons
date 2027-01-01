# Lot 11 · Étape 5 · Netteté

> Jalon B · mini-plan validé et moteur intégré implémenté et lot accepté par Arnaud le 17/12/2026.

## Netteté multi-échelle · 30/12/2026

La recette `sharp.deconvolution.v2` utilise six itérations pour toute intensité positive. À 0 %, l’image reste intacte, même sans mesure du flou. À 50 %, chaque pixel reçoit la moitié de la correction obtenue à 100 %. Le réglage proposé reste à 50 % avec protection des étoiles. La loupe conserve la dernière carte de gain sur la source, pour la même zone et la même protection. Changer l’intensité réutilise cette carte.

Le masque de signal compare les lissages B3 successifs de pas 1, 2 et 4 pixels. Pour chaque pixel, il garde la plus forte des deux réponses après atténuation selon le bruit et la luminosité du fond. Les étoiles brillantes et leurs ailes restent protégées après cette combinaison. Le même gain s’applique aux trois canaux.

Les anciennes recettes `sharp.deconvolution` se rejouent avec le calcul initial. La modification et l’application de nouveaux réglages créent une opération V2. BlurXTerminator reste indépendant.

Sur M51, le contraste des détails des bras à 81 % augmente de 17,2 % par rapport à l’entrée de l’étape, contre 4,8 % avec le premier calcul. Le bruit fin sur la zone de ciel augmente de 0,24 % dans les deux cas. Ces mesures concernent cette image uniquement. Le contraste quantifie l’amplitude RMS de la différence entre les deux derniers lissages de luminance linéaire, hors noyau et principales étoiles. Le bruit est estimé par l’écart absolu médian des différences entre pixels horizontaux voisins.

## Deux passes avec BlurXTerminator · 18/12/2026

L’étape 2 bis conserve `--correct-only`. L’étape 5 propose HelloPhotons par défaut ou le CLI RC Astro activé en mode complet, indépendamment de la première passe. Les curseurs commandent `--sharpen-stars` de 0 à 0,70 et `--sharpen-nonstellar` de 0 à 1, avec 0,50 par défaut et PSF automatique. L’aperçu à la demande alimente le comparateur et la loupe. Seul un résultat calculé sur la même source avec le même CLI, le même mode et les mêmes réglages est réutilisable. La recette distingue `sharp.rc-astro.bxt` de `optics.rc-astro.bxt`.

Le test sur NGC 7000 avec le CLI 2.7.0 a vérifié la correction seule puis le mode complet, le réemploi de l’aperçu et l’effet indépendant des deux curseurs. [Manuel RC Astro](https://www.rc-astro.com/blurxterminator-technical-manual/)

## But

Amélioration historique du 18/12/2026, conservée pour le rejeu V1 : force continue par fraction d’itération, support spatial du signal sur deux échelles, atténuation des corrections fines proches du bruit à chaque tour et protection radiale des étoiles brillantes/saturées. Huit tests de netteté couvrent aussi les fonds bruités, les filaments à FWHM 1,8 et 3,4 pixels, les rapports RGB, le flux et la concordance de la loupe sur une frontière de tuiles. Les 63 tests du moteur passent. Les deux réglages de l’interface restent identiques. [Diagnostic et mesures](../NETTETE-RECHERCHE.md)

Rendre les détails plus nets et les étoiles plus fines, par **déconvolution**, sans créer d'anneaux sombres autour des étoiles.
L'étape est **facultative**, recommandée pour les galaxies.

## L'idée

- L'atmosphère (turbulence) et l'optique étalent chaque point lumineux en une petite tache. Cette tache s'appelle la **fonction d'étalement du point (PSF)**. Les étoiles la montrent directement : une étoile est un point, ce qu'on voit est sa tache.
- L'image floue = l'image nette « étalée » par la PSF.
- La **déconvolution** fait le chemin inverse : elle cherche l'image nette qui, une fois étalée, redonne l'image observée.
- La méthode de **Richardson-Lucy** (Richardson 1972, Lucy 1974) le fait par petites corrections successives. Trop de tours amplifient le bruit et créent des anneaux : il faut la freiner.

## Ce que tu verras à la démo

1. Diagnostic avec la largeur des étoiles (FWHM) en pixels et le nombre d’étoiles mesurées. Si la mesure est trop incertaine, le diagnostic explique pourquoi et propose de passer l’étape.
2. **Loupe avant/après** du lot 10, déplaçable à la souris ou au clavier et réglable de 50 % à 400 %, avec un départ à 100 % et le même éclaircissement d’affichage des deux côtés.
3. Actions **Améliorer la netteté** et **Passer**. Le résultat s’affiche seul après application et le bouton « Avant / après » permet de rouvrir le comparateur.
4. Options avancées avec une **force proposée de 50 %** et la **protection des étoiles** activée par défaut pour limiter les anneaux sombres.
5. Progression du calcul et bouton « Annuler ». L’objectif est de rester sous 30 s pour une image de 26 mégapixels sur le Mac de test.
6. « Passer » marque l’étape comme ignorée et l’inscrit dans l’historique.

## Ce qui est construit

### Mesure de la PSF (`hp-analyze`, module `psf.rs`)
- À partir des étoiles détectées au lot 7 : on garde des étoiles isolées, ni saturées ni trop faibles.
- On ajuste sur chacune un **profil de Moffat** (Moffat 1969, la forme standard d'une étoile en astronomie) : largeur et forme des ailes, avec un profil circulaire.
- La PSF de l’image est établie à partir des médianes de largeur et de forme des profils cohérents. Elle donne la FWHM affichée. La grille de paramètres, le score de sélection et les rejets sont propres à HelloPhotons ; ils ne sont pas attribués à Moffat. Les références bibliographiques et les critères actuels figurent dans [Sources et adaptations](../REFERENCES-SCIENTIFIQUES.md#déconvolution-et-psf).

### Le traitement `deconv` (`hp-process`, module `deconvolution.rs`)
1. Richardson-Lucy sur la luminance de l'image **linéaire** (avant l'étirement, là où le modèle physique est vrai).
2. Convolutions rapides par **transformée de Fourier** (crate `rustfft`, MIT ou Apache).
3. La régularisation est apparentée à Richardson–Lucy avec variation totale ([Dey et al. 2006](https://doi.org/10.1002/jemt.20294), contexte microscopie 3D), sans reproduire exactement cet algorithme. Ici, la pénalisation somme des différences régularisées vers les quatre voisins, avec un coefficient borné selon le bruit et la luminance. La correction fine subit aussi un seuillage doux à chaque tour. En V2, la force dose le résultat après six tours fixes ; seul le rejeu V1 utilise un effort proportionnel à la force et une dernière itération fractionnaire.
4. **Protection des étoiles** : un masque progressif inspiré du lot 8 atténue la correction sur les cœurs brillants et à leur voisinage pour limiter les anneaux.
5. **Protection du fond** : le masque de signal évite d'amplifier le bruit du ciel.
6. Annulation vérifiée à chaque tour, progression envoyée à l'interface.

### Application
- Aperçu calculé sur la zone de la loupe avec une marge autour, puis recadré à l’affichage.
- Conseil adapté à l’objet et à la fiabilité des mesures. Une galaxie dont les étoiles indiquent un flou mesurable peut bénéficier d’une recommandation.

## Hors du lot
- PSF intégrée elliptique ou variable dans le champ : backlog.
- La première partie du lot 13.5, implémentée en parallèle, ajoute une étape facultative de correction des aberrations après le recadrage et avant le gradient, accessible si BlurXTerminator est disponible et activé. Elle utilise `rc-astro bxt` avec `--correct-only` sur l’image linéaire recadrée. L’intégration reprend celle de NoiseXTerminator : CLI externe, vérification de la licence, échange en XISF temporaire, aperçu et application explicite. L’étape Netteté intégrée reste disponible ensuite. [Documentation officielle du CLI RC Astro](https://www.rc-astro.com/stand-alone-rc-astro-tools-installation-instructions/)

## Comment on vérifie
- Image de synthèse floutée par une PSF connue : la FWHM retrouvée est juste à 5 % près, et la déconvolution réduit la FWHM des étoiles.
- Pas d'anneau sombre autour des étoiles avec la protection (mesure du minimum autour de chaque étoile).
- Force 0 : image identique.
- Vérification du bruit de fond, de la cohérence entre l’aperçu et le résultat appliqué et de l’annulation sans modification de l’image.
- Temps mesuré sur une image d’environ 26 mégapixels.
- Test synthétique passé : mesure de FWHM à 5 % près, largeur réduite, fond uniforme préservé, aperçu identique au résultat et annulation. Calcul de 26 MP en 2,2 s avec le réglage proposé sur le Mac de test.
- BlurXTerminator activé vérifié en mode « Correct Only » sur le FITS recadré de NGC 7000.
- Le moteur a aussi été vérifié sur M51, dans une image FITS de 1 024 × 1 024 pixels en bande r du SDSS. Il a mesuré la PSF sur 25 étoiles (1,9 px), puis appliqué la force proposée de 50 % avec protection des étoiles. La netteté est disponible à cette largeur. [Données SDSS via NASA SkyView](https://skyview.gsfc.nasa.gov/current/cgi/runquery.pl?Position=202.4696%2C47.1952&Survey=SDSSr&Pixels=1024&Size=0.18&Return=FITS)
- Parmi 183 étoiles appariées avant et après, 174 ont une largeur d’ouverture plus faible. La baisse médiane appariée vaut 0,106 px. L’écart de bruit estimé dans 40 zones de ciel est nul à la précision affichée (0,01 %). L’examen visuel montre un effet discret dans les bras et autour des étoiles. La zone d’aperçu de 320 × 320 pixels correspond pixel par pixel à la zone du résultat complet.
- Une seconde coupe de M51 à pas plus fin (1 536 × 1 536 pixels, environ 0,40 seconde d’arc par pixel) déclenche la recommandation avec une PSF à 3,2 px mesurée sur 29 étoiles. Après traitement, la PSF mesurée vaut 3,1 px. La baisse médiane de largeur d’ouverture sur 203 étoiles appariées est de 0,165 px. L’aperçu centré sur la galaxie correspond pixel par pixel au résultat complet. [Coupe SDSS à 1 536 pixels](https://skyview.gsfc.nasa.gov/current/cgi/runquery.pl?Position=202.4696%2C47.1952&Survey=SDSSr&Pixels=1536&Size=0.17&Return=FITS)

## Fiche pédagogique du lot
« La netteté par déconvolution » :
- intuition : une photo floue, c'est chaque point remplacé par une tache ; on devine le point à partir de la tache ;
- maths pas à pas : la convolution sur une ligne de 5 pixels, puis la boucle de Richardson-Lucy (un rapport, une correction), un mot sur Fourier pour aller vite ;
- pseudo-code, code commenté, parallèle PHP ;
- exercice : flouter à la main une ligne de pixels avec une tache [0,25 · 0,5 · 0,25].

## Support de démo visuelle
Le FITS de M51 et son comparatif à éclaircissement identique sont conservés dans `target/verified-sharpening-m51/`. La figure a été produite à partir des sorties du moteur, hors de la fenêtre de l’application.

## Taille
L.
