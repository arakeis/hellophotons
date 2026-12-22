# Correction native V4 : couverture des étoiles et concentration du flux

21 décembre 2026. La demande porte sur les trois étoiles des dernières captures M51, pas seulement sur les deux étoiles centrales du comparatif V3. La [prévisualisation avait été vérifiée](AUDIT-APERCU-M51.md) : le faible effet venait du traitement.

## Modification

Le mode renforcé concerne les champs à faible densité de références fiables. Les champs denses gardent le calcul antérieur, y compris ses seuils et sa redistribution. Il n’y a pas de sélection par nom d’objet ou de fichier.

- Les pics secondaires doivent dépasser à la fois 10 % du pic et cinq fois le bruit local dans le mode renforcé. La mesure exige un rapport pic/bruit d’au moins dix dans le canal de référence et six dans les autres canaux. Un canal sans signal suffisant reste bloquant.
- La couronne de fond tolère quelques pixels invalides, avec au moins 36 échantillons valides sur 48. Les pixels masqués dans le profil et les voisinages saturés restent protégés.
- Le champ optique utilise une échelle principale. Les profils admissibles des échelles 1, 2 et 3 sont ensuite réunis, en donnant priorité aux fenêtres plus larges et sans chevauchement ni double traitement de la même étoile. Le compteur indique les profils réellement modifiés à la résolution finale.
- La redistribution est normalisée par le flux admissible de chaque canal. Sa cible radiale est plus étroite, avec une variance minimale de 0,65² pixel à l’échelle de mesure. Une asymétrie cohérente forte conserve la correction moins concentrée pour ne pas aggraver la traînée.
- Un gain commun aux couleurs empêche une saturation à la résolution finale. Après protection du fond, les variations positives et négatives sont rééquilibrées par canal. Le grain et la source ne sont pas remplacés par une image réduite.

La recette et le laboratoire enregistrent `optics.integrated.v4`. Les pixels appliqués dans les anciens projets sont conservés ; un rejeu emploie la révision actuelle et l’annonce dans sa recette.

## Résultat sur la zone signalée

Recadrage (339, 72), taille 2 663 × 2 721, courbes d’affichage de la sauvegarde de secours. La zone du zoom est reproduite à partir de cette sauvegarde. Les trois étoiles correspondent approximativement aux positions source (2 589, 683), (2 714, 803) et (2 927, 798). Même rendu et même méthode de mesure entre les variantes : aire au-dessus de la mi-hauteur, convertie en diamètre de disque équivalent.

| Étoile | Source | HP V4 | BXT conservé du contrôle |
|---|---:|---:|---:|
| Haute | 32,35 | 24,33 | 22,05 |
| Basse à gauche | 27,62 | 21,62 | 16,47 |
| Droite | 25,43 | 22,34 | 15,43 |

Unités : pixels du rendu agrandi reproduit, et non pixels du FITS. Les réductions natives sont d’environ 25 %, 22 % et 12 %, contre un effet nul ou très faible de la V3. BXT reste plus concentré, particulièrement sur les deux dernières étoiles. Ce diamètre apparent ne certifie ni la forme entière de la PSF ni la qualité de toutes les étoiles du champ.

## Vérification

- 14 tests optiques réussis : voisinage sensible au bruit, fond partiellement masqué, compagnons réels, formes et orientations, coma, flux, canaux, saturation, bordures et annulation. Les tests de concentration faible sur les champs denses sont conservés.
- Deux tests applicatifs locaux M51 réussis. L’un conserve les deux étoiles centrales du retour précédent ; l’autre exige une réduction visible sur les trois nouvelles étoiles avec la même courbe d’affichage, et une variation de flux inférieure à 2 % dans une ouverture de rayon 22 pixels, par canal. Le cache est réutilisé sans recalcul.
- 59 tests applicatifs réussis ; 19 essais conditionnels ignorés lors de cette suite générale.
- NGC 6960, M8, NGC 7000 et SH2-108 : rejeu isolé comparé aux références existantes, quatre codes de sortie 0, pixels identiques et indicateurs stables. Un premier essai modifiait aussi les champs denses et signalait une régression locale ; il a été écarté avant installation. Les deux séries sont conservées dans les journaux.
- Parcours natif aperçu/application/sauvegarde/réouverture réussi. Aperçu complet de M51 en 670 ms pendant les contrôles du corpus ; ce temps isolé n’est pas un benchmark. Les rendus avant/après sont conservés après application et réouverture.

Le bundle est signé localement et installé dans `/Applications/HelloPhotons.app`, sans fermeture de la session utilisateur. Signature, identité du binaire copié et réouverture d’un projet de contrôle vérifiées. Version active au prochain lancement. Empreinte du binaire installé : `1840f6b0d7c3664916a0beafcbf8a955d093f31a6022b3be8f74ee5680fd8cfd`.

Journaux et images : `target/diagnostics/optics-v4/`, dont `corpus-final/bilan.json`, `tests.log`, `cache-test.log`, `native-ui.json` et `installed.json`.

## Limite restante : la PSF complète

La V4 reste une redistribution guidée par des mesures de forme, pas une reconstruction complète d’une PSF locale. Le [manuel public de RC Astro](https://www.rc-astro.com/blurxterminator-technical-manual/) décrit une estimation locale de la PSF à partir des étoiles, exploitée par un réseau entraîné. Une concentration radiale plus forte ne reproduit pas à elle seule ce comportement.

Un essai séparé ajuste un Moffat elliptique intégré sur le pixel, avec fond incliné, sur les trois étoiles et les trois canaux. Les fits convergent et identifient des profils non circulaires, mais huit paramètres bêta sur neuf sont proches de la borne haute choisie : les ailes sont mal contraintes sur une étoile isolée. L’estimateur circulaire global déjà présent à l’étape 5 retient cinq étoiles avec une largeur de 6,4 px et bêta 8, à la limite de sa grille ; il ne décrit pas à lui seul ces trois profils.

Pour améliorer la forme, la piste est donc une PSF 2D locale et par canal, construite à partir de plusieurs étoiles recentrées et normalisées, avec une composante empirique pour les asymétries, puis une reconstruction régularisée vers une PSF cible contrôlée. Cette étape n’est pas implémentée par la V4 et aucune équivalence visuelle avec BXT n’est revendiquée. Essai local et paramètres : `psf-fits.json` et `fit_psf.py` dans le dossier des diagnostics.
