# Correction optique V5 : intégration d'une PSF locale

21 décembre 2026. La [meilleure analyse multi-étoiles](ANALYSE-PSF-LOCALE-M51.md)
est maintenant utilisée par l'étape 2 bis HelloPhotons. L'application conserve
la correction V4 lorsqu'elle ne peut pas démontrer un résultat suffisamment
fiable avec la nouvelle méthode. Aucun code de moteur tiers n'a été consulté
ou repris ; le calcul est natif en Rust, sans dépendance Python à l'exécution.

## Calcul et conditions d'admission

La source pleine résolution reste immuable pendant l'analyse. Le modèle optique
V4 fournit d'abord un résultat de repli. La nouvelle passe :

1. Détecte au plus 300 profils assez séparés dans le canal central, puis ajuste
   un profil elliptique pour le centroïde, l'admission et le contrôle de forme.
2. Estime un fond incliné robuste par canal dans une couronne de 16–20 px.
   Rejette les profils faibles, trop larges ou trop allongés, les cœurs invalides
   et les canaux dont le flux n'est pas mesurable. Quelques trous périphériques
   sont admis et masqués, sans être employés comme signal.
3. Recentre des fenêtres de 41 × 41 px sur le même centroïde vert, en conservant
   les décalages chromatiques. Le flux signé dans un rayon de 12 px normalise
   les références. L'interpolation cubique native est indépendante du prototype
   Python ; les deux implémentations ne sont pas annoncées identiques.
4. Pour chaque étoile, combine jusqu'à 16 voisines, **sans inclure cette étoile**,
   avec pondération par distance et bruit, plafonnement du poids dominant et
   rejet des pixels discordants. Il faut au moins 12 voisines, un effectif
   pondéré d'au moins 8 par canal et un rayon inférieur à 768 px. Un trou
   angulaire supérieur à 180° refuse l'extrapolation en bord de champ.
5. Vérifie la prédiction du profil réservé : ajustement amplitude/fond seulement,
   amplitude comprise entre 0,5 et 1,5 et RMS/bruit ≤2 dans chaque canal jusqu'au
   rayon 14 px. Ces tests sont des critères de confiance, pas une certification
   de la PSF physique.
6. Reconstruit un signal positif par 32 itérations de Richardson–Lucy amorti
   par le bruit. Les mises à jour multiplicatives sont bornées. Une PSF cible
   circulaire, calculée depuis la largeur du cœur et commune aux couleurs,
   sert à calculer la **différence entre deux convolutions** du signal estimé.
   Cette différence est ajoutée à la source ; l'observation n'est pas remplacée
   par un dessin de la PSF ni par une étoile synthétique.
7. Ramène la différence sur la grille d'origine, avec une transition spatiale,
   un bilan positif/négatif nul par canal, un gain commun évitant la saturation
   et une borne empêchant de creuser le fond estimé. Les pixels invalides,
   saturés et leur voisinage 3 × 3 sont conservés.
8. Contrôle le résultat effectif après ces bornes : centroïde stable à 0,3 px,
   taille n'augmentant pas de plus de 3 %, ellipticité n'augmentant pas de plus
   de 0,01, et amélioration mesurée de rondeur ou de concentration. Sinon la V4
   reste affichée. La comparaison porte sur la moyenne des canaux et ne garantit
   pas l'amélioration de tous les indicateurs morphologiques.

Les ailes de la PSF au-delà de 16 px ne sont pas estimées. Les régions acceptées
remplacent localement le résultat V4 ; on n'applique pas une seconde inversion
au profil déjà resserré par V4. Les modifications finales gardent le flux de la
V4 dans leur fenêtre à la précision flottante.

## M51 : résultat réellement retenu

Même recadrage que le retour utilisateur : origine (339,72), 2663 × 2721 px.
112 profils admissibles ; **19 corrections PSF retenues**, 93 profils conservant
la V4 après les contrôles de voisinage, prédiction ou résultat. Ces nombres ne
signifient pas que 93 profils sont défectueux.

Mesure indépendante par ajustement gaussien elliptique robuste sur la moyenne
RVB, mêmes pixels, ouverture et fond pour chaque variante. Ellipticité =
1 − petit axe / grand axe ; une valeur nulle correspond à un cœur rond.

| Étoile des captures | Source | V4 | V5 | Décision |
| --- | ---: | ---: | ---: | --- |
| Haute, source ≈(2589,683) | 0,129 | 0,044 | 0,044 | V4 conservée |
| Basse à gauche, ≈(2714,803) | 0,148 | 0,116 | **0,075** | PSF locale retenue |
| Droite, ≈(2927,798) | 0,162 | 0,171 | 0,171 | V4 conservée au bord |

Le gain de rondeur du cœur est donc vérifié sur la deuxième étoile, pas annoncé
sur les trois. Son diamètre gaussien équivalent évolue de 5,56 à 5,48 px ; il
ne s'agit pas d'une forte réduction supplémentaire de diamètre. La nouvelle
passe change le flux de sa fenêtre de moins de 2 × 10⁻⁶ unité de pixel sommée
par canal par rapport à V4. Aucun nouveau pixel saturé ou non fini n'apparaît
sur le recadrage vérifié.

Le moment radial normalisé d'ordre trois sur ce disque bruité ne s'améliore
pas sur cette étoile. Il est sensible au fond, au bruit des ailes et à la taille
utilisée pour sa normalisation. On ne déduit donc pas de la meilleure ellipse
une amélioration démontrée de toute l'asymétrie ou de toute la PSF. Aucune
équivalence avec la forme obtenue par BXT n'est revendiquée.

Un premier filtre de transfert fréquentiel rendait certaines étoiles plus
petites sans améliorer suffisamment leur forme ; il a été écarté. Des essais
moins concentrés élargissaient aussi le premier cœur par rapport à V4. Le
contrôle final évite précisément de conserver ce résultat.

## Compatibilité et interface

La recette et le laboratoire enregistrent `optics.integrated.v5`, version 5.
Les pixels déjà appliqués dans un ancien projet restent inchangés. Un rejeu
réalise le calcul actuel et inscrit sa révision. Le cache d'aperçu conserve
ensemble la pyramide et le rapport ; appliquer réutilise ces mêmes pixels.
Le panneau indique le nombre d'étoiles effectivement corrigées par PSF locale,
y compris après sauvegarde/réouverture. Ce compteur est distinct des références
et des profils affinés par la passe V4.

La progression réserve une portion à chaque passe et partage l'annulation,
y compris depuis un `&Job` emprunté. Le lancement du scénario automatique attend
la détection initiale des moteurs afin qu'elle n'invalide pas l'étape en cours
de vérification.

## Vérification

- Suite générale : 10 tests `hp-core`, 92 tests `hp-process` exécutés avec succès
  (un conditionnel ignoré), puis quatre tests PSF dédiés réussis après ajout du
  contrôle des masques. Ils couvrent l'exclusion de la cible, le refus des
  extrapolations/profils incohérents, rondeur, concentration, moment de queue en
  pixels à échelle commune, flux RVB, fond extérieur inchangé et annulation.
- 59 tests applicatifs réussis, 19 essais externes/locaux conditionnels ignorés.
  Les deux essais M51 natifs sont exécutés séparément et réussissent : cache,
  réduction visible des trois étoiles face à la source avec une courbe commune,
  et contrôle de flux dans l'ouverture définie par ces tests.
- Build TypeScript/Vite et 22 tests UI réussis.
- NGC 6960, M8, NGC 7000 et SH2-108 : **pixels identiques à V4**, assertion sur
  chaque flottant, aucun profil PSF retenu. Le nouveau modèle ne force pas de
  correction sur ces champs.
- Le champ synthétique à variations rapides de PSF conserve également V4 : les
  conditions de confiance refusent la nouvelle reconstruction. Ce repli protège
  cet essai ; il ne démontre pas une meilleure reconstruction du champ variable.

Les diagnostics sont conservés dans `target/diagnostics/psf-integration/`,
notamment `m51-verified/`, `corpus-final.json`, `psf-final-tests.log`,
`m51-targeted-tests.log` et `app-tests.log`. Les mesures du diamètre gaussien
ci-dessus sont distinctes du diamètre apparent étiré des documents V3/V4.

## Bundle et installation vérifiés

Parcours natif M51 complet réussi dans le bundle puis dans l'application
installée : aperçu, application depuis le cache, sauvegarde et réouverture,
rendus avant/après identiques après chaque transition, recette version 5.
Sur le FITS entier, le rapport retient 20 corrections PSF sur 124 profils
admissibles (le recadrage précédent en retient 19 sur 112). L'aperçu installé
prend 1,893 s dans ce contrôle isolé ; ce temps n'est pas un benchmark.

La dispersion robuste des différences entre pixels adjacents dans la couronne
12–20 px autour de la deuxième étoile est égale à 0,990–0,992 fois celle de V4,
selon le canal : pas d'amplification détectée par cet indicateur local. Cette
mesure ne prouve pas l'absence de tout artefact dans chaque profil.

Le bundle est signé localement et installé dans `/Applications/HelloPhotons.app`.
Son inventaire de ressources est identique à la version précédente : seul
l'exécutable diffère. Il a été remplacé atomiquement, avec copie de secours,
sans fermer une application utilisateur ni modifier le FITS source. La signature
stricte du bundle installé et son identité avec le binaire testé sont vérifiées.
Version active au prochain lancement. SHA-256 du binaire :
`bde4ed663b92afc17e3d032807ad031165d3b183627cde4aafb61bc72712defd`.

Rapports complémentaires : `native-ui-verified.json`, `installed-ui.json`,
`installed.json` et `m51-verified/noise-ring.json`. Le premier échec du scénario
UI au démarrage et les essais de filtres écartés restent dans les diagnostics.
