# Empilement sur plusieurs nuits dans HelloPhotons

**Étude préalable du 21 décembre 2026 · Support de discussion pour la V2**

La demande part d’un dossier de prises de vue et aboutit à un FITS linéaire prêt pour le traitement. La [feuille de route](ROADMAP.md) situe cet empilement en V2. L’étape 2 ter concerne la correction optique d’une image déjà empilée. Elle reste indépendante.

Cette note confronte des parcours publics au besoin exprimé. Les références décrivent des versions et des exemples précis. Aucun logiciel tiers n’a été exécuté, aucun de ses fichiers source n’a été consulté. Les propositions restent à discuter. Aucun seuil, écran ou lot de développement n’est validé ici.

## Le point qui change la conception

Une nuit décrit **quand** on a photographié. Un groupe de calibration décrit **avec quelles corrections** on peut préparer les images. Un groupe d’intégration décrit **quelles images préparées** pourront contribuer au même résultat.

Ces trois découpages se croisent. Une seule nuit peut contenir des poses de 180 et 300 s, avec deux darks différents. Deux nuits peuvent employer le même dark et des flats distincts. Inversement, des flats pris à l’aube peuvent appartenir à la nuit qui vient de finir. Après calibration, plusieurs groupes peuvent rejoindre le même champ et la même bande. [Exemple illustré avec trois sessions dans WBPP](https://deepskyastro.com/en/articles/multi-session-astrophotography/).

Le premier bénéfice pour le photographe serait de voir **ce qui est utilisable, ce qui demande son avis et combien de temps de pose dépend de chaque choix**, avant de lancer les calculs longs.

## Ce que montrent les interfaces

| Référence publique | Interaction observée ou documentée | Ce qui mérite d’être repris dans la discussion |
|---|---|---|
| PixInsight, WBPP · [schémas p. 4, 6 et 10](https://astrobasics.de/wp-content/uploads/2022/08/Stacking_PixInsight.pdf#page=10) et [exemple multi-nuits](https://deepskyastro.com/en/articles/multi-session-astrophotography/) | Un tableau affecte les masters aux groupes. Un schéma explique la calibration du groupe choisi. Les critères de regroupement peuvent changer après calibration. | Montrer aussi le trajet inverse, depuis un dark partagé jusqu’à toutes les images concernées. L’exemple p. 6 illustre le risque de confondre deux durées très proches. |
| [ASTAP, manuel de l’auteur](https://www.hnsky.org/astap.htm) | Dépôt de répertoires avec sous-dossiers, répartition par type d’image, critères de compatibilité, colonnes triables et inspection par double-clic. | Accepter un dossier tel quel. Rendre consultable la raison précise pour laquelle un master a été écarté. |
| Astro Pixel Processor · [panneau de chargement](https://www.astropixelprocessor.com/wp-content/uploads/wpforo/attachments/2120/1521-APP-IntroTutorial.pdf#page=15) et [explication de l’auteur](https://www.astropixelprocessor.com/community/rfcs-request-for-changes/ease-workflow-for-mono-filter-subs/) | Distinction entre sessions et filtres. Un lot de calibration peut s’appliquer à plusieurs sessions. | Autoriser une bibliothèque commune sans copier les fichiers dans chaque nuit. Afficher la portée d’une correction manuelle. |
| DeepSkyStacker · [captures p. 5](https://astrobasics.de/wp-content/uploads/2022/08/Stacking_DeepSkyStacker.pdf#page=5) et [guide de l’interface](https://www.astropix.com/books/BGAIP/chapter2/207a3.html) | Liste cochable, aperçu, correction du type, choix de la référence et récapitulatif avant lancement. | Garder une synthèse lisible sans devoir explorer tout le graphe. |
| Siril · [graphique de tri](https://siril.readthedocs.io/fr/stable/Plot.html) et [empilement](https://siril.readthedocs.io/fr/stable/preprocessing/stacking.html) | Un point ouvre l’image ou permet de l’exclure. Une zone sélectionne un ensemble. Pondération des images et cartes de rejet des pixels sont distinctes. | Lier mesures, images, sélection et durée conservée. Montrer ce que le rejet a enlevé. |
| [Seti Astro Suite Pro, présentation de Quick Stack](https://www.setiastro.com/seti-astro-suite-pro) | L’éditeur présente un mode guidé qui affiche les darks et flats choisis avant exécution, avec des outils avancés séparés. | Une action simple peut laisser toutes les associations vérifiables. Les performances annoncées par l’éditeur ne sont pas évaluées ici. |

Pour HelloPhotons, une piste serait de proposer **Empiler des prises de vue** à côté de l’ouverture d’une image déjà intégrée. Le résultat rejoindrait « Charger et identifier ». Dans cet espace de préparation, le résumé guiderait la décision et le graphe détaillé resterait accessible à la demande. L’image centrale conserverait son rôle pour examiner une pose, un flat, un résidu ou une carte de couverture. La place du graphe et les maquettes restent à décider ensemble.

## Un cas pour éprouver le graphe

Exemple fictif, même caméra couleur, même champ, même filtre, gain, offset, mode et géométrie compatibles. Les flats sont propres à chaque nuit. Aucun bias de substitution ni flat maître déjà calibré n’est fourni.

| Nuit | Brutes | Dark des brutes | Flats et dark-flats | Avant le tri |
|---|---|---|---|---|
| A | 30 × 180 s à −10 °C | D1 · 180 s à −10 °C | Flats A de 0,8 s et dark-flats de 0,8 s à −10 °C | 1 h 30 prêtes |
| B | 24 × 300 s à −15 °C | D2 · 300 s à −15 °C | Flats B de 2 s et dark-flats de 2 s à −15 °C | 2 h prêtes |
| C | 20 × 180 s à −10 °C | D1 partagé avec A | Flats C de 1,2 s à −10 °C, dark-flat correspondant absent | 1 h à clarifier |

**Lecture depuis les brutes.** Pour la nuit A, les dark-flats de 0,8 s servent à corriger les flats A. Une fois normalisés et combinés, ces flats donnent le master flat A. Les brutes A utilisent D1 et ce master flat. Le dark-flat intervient donc indirectement sur les 30 brutes.

**Lecture depuis une correction.** Changer D1 concerne 50 brutes, soit 2 h 30, réparties sur A et C. Remplacer le lot de dark-flats de 0,8 s concerne le master flat A puis 30 brutes. B conserve sa calibration. Si une référence d’alignement ou de normalisation commune change, les calculs en aval peuvent toucher aussi B.

**Lecture depuis le résultat.** Sur 4 h 30 acquises, 3 h 30 ont une chaîne complète. Pour C, proposer de chercher le lot manquant, d’indiquer un master flat approprié, d’examiner une autre méthode justifiée ou de laisser cette nuit de côté. Le dark-flat de 0,8 s reste distinct de celui de 1,2 s. Les autres branches restent utilisables. Une fois C résolue, le gain potentiel est de 1 h avant contrôle de qualité.

**Exemple de tri.** Sur A et B, retirer deux poses de 180 s et trois de 300 s enlève 21 minutes. Il reste 49 poses et 3 h 09. Une pose dont seuls les pixels d’une traînée sont écartés compte encore dans le temps nominal. La couverture locale précise où sa contribution manque.

## Comment comprendre un dossier sans imposer de renommage

La documentation de N.I.N.A. distingue [les modèles de noms configurables par type](https://nighttime-imaging.eu/docs/master/site/tabs/options/imaging.html) et [les champs FITS réellement renseignés selon le matériel](https://nighttime-imaging.eu/docs/master/site/advanced/file_formats/fits/). Cela suggère les règles de travail suivantes.

- **Inventaire en lecture seule.** Parcourir les sous-dossiers, identifier les originaux, masters, fichiers déjà calibrés, résultats antérieurs et fichiers illisibles. Signaler les doublons confirmés par contenu. Deux fichiers de même nom peuvent être distincts. Ne jamais déplacer ni effacer les originaux.
- **Conserver les indices.** Pour chaque valeur, garder sa forme d’origine, son unité, sa provenance et toute correction de l’utilisateur. Lire les métadonnées FITS et XISF disponibles, puis les noms et dossiers comme indices complémentaires. Si le nom annonce 300 s et l’en-tête 180 s, montrer les deux et proposer une correction par lot avec aperçu de sa portée.
- **Reconnaître les variantes.** Par exemple, `FlatDark_800ms`, `DF_0,8s` et un `DARK` de 0,800 s peuvent désigner le même usage. Harmoniser les unités sans arrondir à la seconde. Un dark court est candidat pour un flat compatible. La durée seule ne suffit pas pour lui attribuer un rôle.
- **Reconstruire les nuits.** Croiser dates, heure locale ou UTC, dossier, continuité et configuration. Ne pas couper à minuit. Permettre de fusionner ou scinder une session et de rattacher les flats du matin. Une rotation du champ sur le ciel ne prouve pas une rotation de la caméra dans le train optique.
- **Exprimer le doute.** Valeur absente, valeur contradictoire et incompatibilité certaine ont des conséquences différentes. Une température inconnue ne vaut ni 0 °C ni la consigne. Si deux lots restent plausibles, expliquer le choix à faire une seule fois pour les fichiers concernés.

### Quelles données déterminent une association ?

| Relation | Vérifications envisagées | Erreur à prévenir |
|---|---|---|
| Dark → brute | Capteur et mode de lecture, gain ou ISO, offset, binning, fenêtre et origine du capteur, durée et température mesurée | Affecter un 300 s à −15 °C à une pose de 300 s à −10 °C au seul motif que la durée correspond |
| Dark-flat → flat | Mêmes vérifications électroniques et géométriques, durée précise et température **du flat** | Utiliser la durée de la brute ou exiger le même filtre pour une exposition obturateur fermé |
| Flat calibré → brute | Géométrie, matrice couleur, filtre, orientation relative caméra/optique, poussières, vignettage et état du montage | Déduire la compatibilité du seul nom du filtre ou exiger que le flat dure aussi longtemps que la brute |
| Brute calibrée → intégration | Cible, champ commun, échantillonnage, bande, canaux, niveaux exploitables, qualité du recalage et possibilité de normaliser | Fusionner deux panneaux voisins, des filtres distincts ou des poses courtes destinées à préserver un cœur saturé |

On distinguerait la température réellement mesurée (`CCD-TEMP`) de la consigne (`SET-TEMP`), le gain réglé (`GAIN`) du facteur de conversion (`EGAIN`). Les écarts acceptables dépendent de la caméra, de la précision enregistrée et de la stabilité thermique. **Aucune tolérance universelle en degrés ou en secondes ne ressort de cette étude.**

Pour un master importé, vérifier ce qu’il contient déjà. Avec un dark incluant le biais électronique, soustraire une nouvelle fois le bias serait une erreur. Même précaution pour le couple flat et dark-flat. Un bias seul pour les flats est envisageable selon le comportement du capteur et le signal thermique. Un changement d’échelle du dark peut laisser une lueur d’amplificateur résiduelle si elle varie de façon non linéaire. Garder cette possibilité sous contrôle explicite. Voir [calibration dans Siril](https://siril.readthedocs.io/en/stable/preprocessing/calibration.html) et [essai d’Alessio Beltrame sur la QHY163M, p. 24](https://www.qhyccd.com/file/fits/Manual/QHY163M_review_EN-1.pdf#page=24).

## Du graphe au meilleur FITS exploitable

**Avant l’alignement.** Contrôler aussi les images de calibration. Un flat saturé, une fuite de lumière dans un dark ou un master inadapté contaminent un lot entier. Vérifier une brute calibrée représentative par groupe, notamment les angles, les poussières et le fond. Pour une caméra couleur à matrice de Bayer, calibrer sur la grille native en préservant son motif et ses décalages avant dématriçage classique.

**Alignement.** Proposer une référence nette couvrant bien le champ commun, avec possibilité de la changer. Contrôler les étoiles appariées, les écarts résiduels et le recouvrement jusque dans les coins, y compris après un retournement au méridien. Calculer les transformations avant le rééchantillonnage définitif permettrait de revoir la sélection. [Principes et options d’alignement illustrés dans Siril](https://siril.readthedocs.io/fr/stable/preprocessing/registration.html).

**Trois décisions différentes pour les mauvaises images**

| Décision | Exemple | Retour utile à l’écran |
|---|---|---|
| Écarter une pose | Suivi perdu, champ étranger ou recalage impossible | Motif, aperçu à 100 %, temps enlevé et réintégration manuelle si possible |
| Réduire son poids | Ciel plus bruité ou transparence un peu moindre, image encore exploitable | Mesures comparées aux poses semblables, poids avant et après |
| Rejeter des pixels | Satellite ou rayon cosmique dans une bonne pose | Carte de rejet et détail de la zone corrigée |

Observer largeur des étoiles à mi-hauteur (FWHM), allongement, nombre d’étoiles, fond du ciel, bruit, transparence, saturation et qualité d’alignement. Comparer les séries de même filtre, durée et échelle, puis vérifier les écarts entre nuits pour repérer une nuit entièrement dégradée. Prévoir un examen visuel quand trop peu d’étoiles sont mesurables. Un pourcentage fixe de mauvaises poses risque de jeter du temps utile.

**Réglages d’intégration à comparer.** Pour des poses de 180 et 300 s, mesurer l’échelle relative du signal sur les étoiles non saturées et le niveau du ciel, puis estimer le bruit sur une échelle commune. Comparer une moyenne pondérée de toutes les poses compatibles à des intégrations séparées par durée quand la dynamique ou la saturation le justifie. Ne pas donner par principe le même poids à chaque nuit. Un assemblage à grande dynamique demande un traitement propre.

Comparer les modes de normalisation globale et locale en surveillant les nébulosités faibles. Examiner la moyenne sans rejet, la médiane comme témoin robuste et une moyenne avec rejet sigma ou sigma winsorisé selon le nombre d’échantillons disponibles **à chaque pixel**. Prévoir des seuils bas et haut distincts. Sur les bords peu couverts, un rejet agressif est difficile à justifier. Vérifier les cœurs d’étoiles sur la carte de rejet. Le drizzle resterait à évaluer pour les séries sous-échantillonnées présentant suffisamment de décalages entre poses.

La finesse des étoiles et la détection des extensions faibles ne conduisent pas toujours au même choix. Pour arbitrer, comparer deux intégrations sur les mêmes zones avec le même éclaircissement d’écran. Mesurer largeur et forme des étoiles, bruit du fond, signal d’une extension faible, saturation, résidus et couverture. Voir [Zackay et Ofek sur la pondération et les objectifs de mesure](https://arxiv.org/abs/1512.06872), [Gruen et coll. sur le rejet des artefacts](https://arxiv.org/abs/1401.4169) et [manuel DrizzlePac du STScI](https://www.stsci.edu/files/live/sites/www/files/home/scientific-community/software/drizzlepac/_documents/drizzlepac-handbook.pdf#page=47).

**Résultat à discuter.** FITS linéaire flottant 32 bits, sans étirement incorporé, avec cible, filtre, nombre de poses, somme réelle des durées retenues et astrométrie valide si disponible. Un résultat couleur pour une série couleur homogène, des masters distincts pour les filtres mono avant composition. Cartes de couverture, poids et rejets consultables séparément. Conserver la liste des sources, les associations, les exceptions et réglages pour refaire le calcul en ajoutant une nuit. Avant lancement, indiquer l’espace temporaire nécessaire, permettre l’annulation et identifier les calculs réutilisables.

## Ce que HelloPhotons peut déjà fournir

Lecture ciblée du projet au 21 décembre, sans modification de l’application.

- [Analyse des en-têtes](../crates/hp-analyze/src/header.rs) · cible, caméra, filtre, durée, motif de Bayer et temps cumulé existent. Pour des durées mixtes, le lecteur sait privilégier `LIVETIME`. Multiplier la durée d’une seule pose par le nombre d’images donnerait ici un total erroné.
- [Lecture FITS](../crates/hp-io/src/fits_read.rs) et [lecture XISF](../crates/hp-io/src/xisf_read.rs) · les entrées actuelles lisent tout le fichier. L’inventaire d’un dossier gagnerait à lire d’abord les en-têtes. Le lecteur FITS adapte certaines échelles au maximum de l’image, borne les valeurs entre 0 et 1 et remplace les invalides par zéro. Pour calibrer et pour rouvrir le résultat sans perte, vérifier une voie conservant l’échelle commune, les valeurs négatives et les pixels invalides.
- [Écriture FITS](../crates/hp-io/src/fits_write.rs) · la sortie flottante 32 bits existe. Un essai aller-retour sur une série connue devra contrôler les pixels et les métadonnées, en particulier après changement de géométrie.

## Retour sur les deux collections réelles · 21 décembre 2026

L’exemple des nuits A à C reste fictif. La première étude réelle porte sur 447 poses uniques de deux collections. Les fichiers de mesure et de revue restent sur le volume externe.

**Orientation demandée par Arnaud.** Faire une première analyse rapide des brutes dès l’inventaire. L’utilisateur tranche les ambiguïtés de filtre et de montage. Pour chaque anomalie, lui proposer explicitement d’écarter la pose avec une explication, la possibilité de la garder et le temps de pose en jeu. Le choix reste réversible et ne supprime aucun fichier.

- Un filtre générique peut cacher un changement de filtre physique. Présenter les indices par série, demander la confirmation une seule fois pour le groupe sélectionné et afficher les liens de calibration et d’intégration qui changeraient.
- Pendant la lecture, mesurer le nombre d’étoiles détectées, leur largeur et rondeur, le fond de ciel et ses variations spatiales. Repérer traînées, perte de transparence, défauts de suivi et éclaircissements diffus. Montrer la zone concernée et une pose comparable. Distinguer une mesure de la cause supposée. Une mesure impossible doit être signalée.
- Pour la Lune, confronter le fond du ciel aux prises voisines, à la hauteur de la Lune, à sa phase et à sa distance au champ si l’heure et le site sont fiables. Un voile, une nébuleuse, l’aube ou un reflet peuvent aussi éclaircir l’image. Ne pas conclure à un halo lunaire sur un seul indicateur.
- Pour une traînée, localiser le segment et vérifier les poses voisines. Offrir aussi le rejet local lorsque l’empilement le permet. Pour les défauts plus étendus, proposer de réduire le poids ou d’écarter. Toute exclusion reste à confirmer. Regrouper les alertes répétées et montrer le cumul sans compter deux fois une pose.
- Distinguer le diagnostic avant calibration et la réévaluation après calibration et alignement. Garder les choix humains visibles, signaler si de nouvelles mesures les remettent en question et présenter l’effet sur le graphe avant recalcul.

L’essai exploratoire a signalé 74 poses, dont 17 à proposer en priorité pour exclusion, 26 à examiner et 31 dont le seul signal est une traînée possible. Aucun rejet appliqué. Ces résultats ne valident ni des seuils universels ni un taux de détection. La détection spécifique de halos reste à étudier.

## Apprendre sur ses propres images

**Principe validé le 21 décembre 2026.** Aider l’utilisateur à comprendre et à décider sans interrompre son parcours. Il garde la main sur les associations ambiguës et les exclusions. Les formulations ci-dessous sont des propositions pour les maquettes.

1. **À l’écran**, une phrase relie ce qu’on observe à la décision proposée. Le bouton nomme l’action et, pour une exclusion, le temps de pose perdu. L’image indique où regarder.
2. **« Pourquoi ? »** ouvre une comparaison avec une pose de la même série ou montre la branche concernée du graphe. Le mini-wiki explique le phénomène, les autres causes possibles et la façon de vérifier. Les mesures proviennent du dossier ouvert.
3. **Dans le détail technique**, rendre consultables les en-têtes, mesures, références de comparaison et limites du diagnostic. La fiche du mini-wiki permet d’approfondir la méthode.

| Cas réel | Phrase visible proposée | Ce qu’on apprend en ouvrant « Pourquoi ? » |
|---|---|---|
| IC 5070, fichier 111 | « Les étoiles sont plus étalées et on en détecte beaucoup moins que dans le reste de la série. » | Montrer le même champ à la même échelle. On détecte 345 étoiles contre environ 2 460 dans la série. La largeur estimée passe de 3,68 à 5,49 px. Un voile ou un défaut de suivi restent à vérifier. Proposer « Écarter cette pose · −2 min ». |
| NGC 7023, fichier 134 | « Une traînée traverse le haut du champ. On peut essayer de garder les 3 minutes de pose. » | Superposer le segment à la demande. Les autres poses peuvent fournir les pixels manquants si elles couvrent cette zone. Après intégration, vérifier sur la carte de rejet puis sur l’image que la traînée a disparu. L’exclusion de la pose reste possible. |
| Flats de 1,7 s | « Ces flats sont presque entièrement saturés. Ils risquent de mal corriger les bords de l’image. » | Montrer le profil du centre au bord. Quand les deux atteignent le plafond, on ne peut plus mesurer correctement la différence d’éclairement. Le graphe indique les brutes touchées si ce lot est retenu. |
| Filtre indiqué « L » | « Le fichier indique L. Confirme le filtre utilisé avant de réunir ces deux nuits. » | Montrer la provenance du libellé et les groupes qui seraient réunis. Permettre de laisser le filtre indéterminé et les groupes séparés. |

Regrouper les alertes répétées sous une explication commune avec accès aux exceptions. Garder les explications facultatives et accessibles au clavier, sans fenêtre obligatoire pour chaque fichier. Dans le graphe, un lien correct doit aussi pouvoir s’expliquer, par exemple « Ce dark de 120 s est proposé pour les deux nuits car les réglages du capteur et les températures concordent. »

**Critère de revue des maquettes.** Sans ouvrir l’aide, le photographe peut dire ce qui a été observé, ce que l’action changera et comment garder l’image. En ouvrant l’aide, il peut vérifier la recommandation sur ses propres données puis retrouver sa sélection intacte.
