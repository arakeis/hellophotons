# Narrowband : améliorer le traitement après étirement

Recherche du 18 décembre 2026. Audit du code HelloPhotons, de la dernière recette dirty-helene et de documentations publiques. Aucun code tiers GPL consulté. Aucune modification du moteur ni nouveau traitement d’image pendant cette étude. Les gains proposés restent à mesurer sur des images communes.

## Diagnostic

La base existe : traitement de l’objet séparé des étoiles lorsque SXT est utilisé, contraste multiéchelle à trous, saturation Oklab par teinte et clarté, limitation des hautes lumières et du gamut, protection du fond, recomposition et aperçu à l’export.

Le narrowband utilise cependant encore une finition essentiellement générique :

- `BoostParams::suggested` propose contraste 52 %, saturation 40 %, profil large pour toute nébuleuse, indépendamment de HOO/SHO/RGB et de la qualité des bandes (`crates/hp-process/src/boost.rs:90`). Ces pourcentages ne prouvent pas à eux seuls un excès de traitement.
- `palette()` conserve le RGB pour Natural, moyenne G/B pour estimer OIII en HOO, et applique `[R, 0.72 G, B]` au rendu SHO. Le dernier est une atténuation du vert sur une image déclarée SHO, pas une normalisation adaptative des trois émissions (`boost.rs:163`).
- Le contraste utilise une luminance RGB Rec.709 (`local_contrast.rs:7`). Dans un HOO idéal R=Ha, G=B=OIII, cela donne `L=0.2126 Ha+0.7874 OIII`. À amplitude numérique identique, la contribution OIII vaut environ 3,70 fois celle de Ha. Ce calcul illustre le comportement du code, pas une mesure du flux réel des gaz ou la preuve d’un défaut visible sur dirty-helene.
- Contraste, saturation et mélange de palette partagent le même masque de ciel/étoiles (`boost.rs:268`). Celui-ci dépend de la luminance, de sa texture et d’un seuil de fond, sans confiance indépendante sur chaque bande/couleur (`local_contrast.rs:208`). Une structure Ha faible ou une couleur OIII bruitée peuvent donc être mal distinguées du fond ou du signal fiable.
- Les couches de détail ont déjà plusieurs tailles, mais leurs poids relatifs restent fixes par profil large/normal. Il manque un dosage indépendant « filaments » / « structures larges ».
- Les étoiles sont séparées après GHS. La recomposition est additive avec résidu signé, quantité et taille ; la réduction de taille mélange avec un minimum en croix à un pixel (`app/src-tauri/src/star_layers.rs:33`). Il n’y a pas d’étirement, de chroma ou de correction de halo propres aux étoiles.

La dernière recette réelle confirme : GHS séparé par canal, cible du ciel 14 %, SXT après étirement, puis `boost.objet` HOO/Natural, contraste 52 %, saturation 40 %. Aucun diagnostic photométrique nouveau n’a été effectué ici.

## Ce que les outils documentés apportent

### Normalisation et mélange des couleurs

[NarrowbandNormalization, Cosmic Photons](https://cosmicphotons.com/scripts/) traite l’équilibre des intensités des canaux ; NBColourMapper permet un mélange contrôlé des bandes et un aperçu. Le [guide d’utilisation NBN](https://astroguide.starlust.de/html/NBN-NarrowBandwidthNormalization.html) distingue le niveau des canaux, le mélange du vert et la conservation de la clarté, avec une préférence pour l’image sans étoiles après étirement. Il ne transforme pas des données HOO en mesures SHO.

**Proposition HelloPhotons :** un module couleur narrowband dans l’étape 9, distinct de la saturation globale :

1. Conserver le rendu d’entrée comme référence.
2. Proposer HOO rouge/cyan, une variante HOO plus équilibrée et éventuellement une interprétation or/bleu explicitement esthétique.
3. Régler la présence relative de l’oxygène et le mélange de couleur intermédiaire, avec conservation de la clarté activée par défaut pour comparer les couleurs à luminosité proche.
4. Ne modifier que les régions significatives, avec transition douce et plafond de renforcement lié au bruit.
5. Mémoriser palette, paramètres et aperçu indépendamment pour chaque variante pendant la session.

Il ne faut pas égaliser systématiquement les émissions : leur différence peut être réelle. Renforcer une bande augmente aussi son bruit ; cela ne crée pas de signal supplémentaire.

### Couleur fiable et contraste adapté aux structures

La [documentation de saturation de Siril](https://siril.readthedocs.io/en/latest/processing/colors.html) décrit une protection du fond pour éviter de saturer son bruit. Notre protection existe déjà : l’amélioration utile est de la rendre spécifique à la chroma et aux bandes, plutôt que d’ajouter un second simple seuil de luminosité.

**Proposition :** trois supports distincts : ciel à conserver, structures diffuses crédibles, couleur crédible. Utiliser si possible le checkpoint linéaire pour estimer la confiance avant les transformations non linéaires ; sinon annoncer une estimation sur le composite étiré. Une nébulosité sombre peut être significative à grande échelle malgré sa faible luminosité. Une zone claire peut avoir une couleur incertaine.

Pour le contraste, conserver nos ondelettes et exposer en avancé deux dosages : filaments et grandes structures. Ajouter une confiance par bande et par échelle, ainsi qu’une limite sur les corrections pour réduire les liserés sombres et les halos. Une luminance de travail combinant les émissions selon leur qualité est une piste ; il faut préserver les structures propres à chaque gaz plutôt que remplacer automatiquement toute la luminance par Ha. Le [SyntheticLuminance de Cosmic Photons](https://cosmicphotons.com/scripts/) illustre l’intérêt de combiner les canaux selon leur rapport signal/bruit ; sa présentation concerne les données linéaires.

L’égalisation locale d’histogramme est une alternative documentée en [traitement PixInsight](https://skyandtelescope.org/astronomy-resources/astrophotography-primer-for-pixinsight/). Je la placerais après l’amélioration de nos masques, pas comme nouveau défaut : elle peut également renforcer le bruit et demander des limites de contraste.

### Étoiles : séparation, couleur, réintégration

[RC Astro](https://www.rc-astro.com/starxterminator-usage-notes/) recommande une séparation précoce sur données linéaires et signale que certains profils produits par GHS peuvent compliquer le retrait des étoiles. Sa documentation distingue l’extraction linéaire par différence et la recomposition après étirements séparés. Cela justifie un essai avant GHS, sans garantir un gain sur notre fichier.

**Limite technique vérifiée :** le CLI installé 2.7.0 expose `--stars` et `--unscreen`, mais pas de commutateur `--linear` dans son aide SXT. La recommandation officielle est présentée pour l’intégration PixInsight. Il faut vérifier le comportement du CLI sur notre échange XISF linéaire avant de déplacer le calcul par défaut.

**Proposition :** comparer SXT avant/après GHS sur la même préparation ; si le premier fonctionne mieux, conserver deux branches linéaires et les étirer séparément. La séparation reste facultative et le calcul long explicite. Le parcours doit rendre ce changement d’ordre compréhensible.

La [recomposition Siril](https://siril.readthedocs.io/en/stable/processing/stars/star-recomp.html) et [Star Stretch de Seti Astro](https://www.setiastro.com/pjsr-scripts) montrent l’intérêt de régler les étoiles indépendamment. Ajouter luminosité, couleur et traitement doux des halos serait plus utile qu’un seul curseur de quantité. Pour la taille, remplacer à terme le minimum en croix par une réduction progressive adaptée à la PSF, protégeant ailes et couleurs.

Notre addition signée actuelle a un avantage : elle restaure l’original à quantité/taille 100 % lorsque l’objet n’est pas modifié. La conserver pour les anciens projets. Ne pas remplacer simplement l’addition par un mode écran : les calques doivent être extraits pour le mode choisi. Une nouvelle branche peut expérimenter `écran(A,B)=1-(1-A)(1-B)`, avec validation du flux, des profils, des hautes lumières et du retour à la référence.

Les couleurs d’étoiles issues de bandes étroites peuvent être rendues plus plausibles, mais ne reconstituent pas une véritable mesure RGB. Des étoiles RGB importées, alignées et normalisées seraient une option plus fidèle si ces données existent. Le [NB to RGB Star Combination de Seti Astro](https://www.setiastro.com/pjsr-scripts) est un exemple de rendu à étudier, pas une preuve de restitution physique.

## Distinguer les données disponibles

| Entrée | Amélioration possible | Limite |
|---|---|---|
| Composite OSC bi-bande, comme notre projet | Rendu HOO, équilibre rouge/cyan, masques, contraste et étoiles | R/G/B ne sont pas automatiquement trois mesures spectrales pures ; OIII depuis G/B reste une estimation dépendant de l’acquisition |
| HOO avec Ha/OIII séparés et linéaires conservés | Confiance/bruit par émission, pondération de la luminance, mélange plus contrôlé | Les rapports après étirements indépendants ne sont plus les rapports de flux initiaux |
| Vrai SHO, SII/Ha/OIII identifiés | Normalisation trois bandes, palettes SHO et variantes adaptées | Nécessite le soufre mesuré ; un HOO ne permet pas de le retrouver |
| Narrowband plus RGB séparé | Nébuleuse narrowband avec étoiles RGB | Nécessite alignement, normalisation et contrôles des profils ; les filtres peuvent donner des halos différents |

Une palette or/bleu issue du bi-bande peut être proposée comme « interprétation », jamais comme vrai SHO. Éviter la suppression globale du vert en SHO : il peut représenter Ha. Notre suggestion automatique de réduction du vert est déjà désactivée pour une identité bi-bande (`project.rs:917`) ; préserver cette protection et préciser la sémantique pour les futures entrées SHO.

## Ordre recommandé des développements

1. **Premier lot, applicable au fichier actuel :** vrai module couleur HOO, conservation de la clarté, présence OIII dosée, masque chromatique distinct, préservation des émissions diffuses et contrôle du ciel. Comparer les palettes à paramètres de luminosité identiques.
2. **Essai technique prioritaire en parallèle du cadrage, sans changer le défaut avant validation :** SXT linéaire versus après GHS. Si bénéfice confirmé, étirements séparés des étoiles/objet et contrôles de couleur/halos, avec anciens projets compatibles.
3. **Contraste par structures :** confiance multiéchelle et par bande, dosages filaments/grandes structures, tests sur émissions rouges faibles et oxygène diffus.
4. **Extension des entrées :** masters Ha/OIII/SII et étoiles RGB, provenance explicite des canaux. C’est une évolution du modèle de données, pas un simple bouton post-étirement.

Interface débutant : choix de rendu, équilibre rouge/cyan et relief ; proposition modérée. Les contrôles fins restent en options avancées. Ne pas imposer une esthétique unique, ni ajouter systématiquement un nouveau débruitage global ou un second assombrissement du ciel à 14 % après celui de l’étape 7.

## Validation avant activation

Sur dirty-helene et NGC 7000, puis un vrai SHO indépendant et une image avec étoiles brillantes :

- Comparaisons à taille et luminosité identiques, avec paramètres complets, avant/après sur le même champ et à 100 %.
- Zones connues de Ha faible, OIII faible, ciel, cœur brillant et ailes d’étoiles. Mesurer bruit chromatique et contraste par bande ; les compléter par inspection des structures, pas par la seule baisse du bruit.
- Champs synthétiques avec émissions connues : aucune structure inventée, aucune bande absente présentée comme mesurée.
- Continuité des masques ; aucun damier/rectangle introduit par des mesures locales ; halos et halos sombres contrôlés autour des étoiles et des filaments.
- Contrôle des noirs, du gamut, des couleurs saturées et des profils stellaires ; compression de hautes lumières facultative, sans prétendre récupérer un canal écrêté.
- Cohérence aperçu/application/export ; remplacements non cumulatifs, réglages propres aux variantes, états appliqué/brouillon distincts.
- Retour exact aux anciennes recettes quand les nouveaux réglages sont désactivés ; conservation des résidus signés pour les projets existants.

Ce rapport est une proposition de développement, pas une nouvelle recette validée ni un classement mesuré des logiciels.
