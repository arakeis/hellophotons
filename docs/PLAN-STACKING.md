# Empilement multi-nuits · Plan de travail V2

Les maquettes citées dans ce document sont des références de travail conservées localement, hors du dépôt.

La revue des neuf blocs, fondée sur [l’étude des interfaces et des acquisitions réelles](RECHERCHE-STACKING-MULTINUITS.md), s’est achevée le 21 décembre 2026. Chaque rubrique distingue les décisions validées des propositions encore ouvertes. Les décisions effectivement intégrées et les contrôles du moteur sont résumés ci-dessous. Les maquettes qui suivent gardent leurs données et limites de démonstration.

## Revue des écrans autour du récapitulatif · 22 décembre 2026

Maquette 32 · comparer les écrans validée et intégrée. La maquette s’ouvre sur le récapitulatif simplifié. Le menu change d’étape. « Actuel » affiche la capture du rendu antérieur, « Proposition » la vue interactive et « Récapitulatif » la sélection en cours.

**Récapitulatif.** La durée, les nuits et le filtre figurent sous la cible. Chaque pile ouvre son détail. Le pied de page regroupe les actions secondaires dans « Détails et réglages » et donne la priorité à « Empiler » avec le nombre de poses retenues.

**Tri.** Écarter une pose conserve le bouton « Vérifier les associations ». La sélection et les durées par nuit suivent la navigation, y compris au retour. Seule une réintégration explicite remet une pose dans la pile. En dessous de deux poses, la suite est désactivée et le motif est affiché.

**Calcul.** La maquette montre un seul aperçu enregistré par série, sans boutons de relecture. Dans l’application, l’aperçu suit la progression du moteur automatiquement.

Le parcours guidé donne déjà la priorité aux images. Garder la photo de l’Iris à l’accueil, les brutes par cible et par nuit, les vignettes à côté des filtres et la comparaison avec le même stretching pour les darks possibles. Garder la pile et les aperçus du moteur pendant le calcul, puis le champ empilé seul au bilan. La comparaison de la calibration concerne une brute témoin, jamais le bilan.

Dans l’ancienne présentation de « Régler chaque étape », la revue des brutes dépassait de 500 px et les associations de 610 px à 1 024 × 680 sur la série d’essai. Les six vues disposent maintenant du même espace que le récapitulatif. Le menu des étapes remplace la barre latérale. Consulter une étape conserve les choix déjà faits.

| Vue | Constat initial | Choix retenu |
| --- | --- | --- |
| Import après lecture | Les nombres seuls ne permettent pas de reconnaître chaque lot. | Montrer les piles de brutes, darks et flats. Garder les sources, ajouts et bibliothèque accessibles. |
| Vérifier les fichiers | Les lots suspects sont illustrés, la référence manque. | Réserver les questions aux cas ambigus. Rendre les motifs d’exclusion consultables depuis l’import et les calibrations. Garder le détail par fichier et les confirmations d’écriture. |
| Examiner les brutes | Le graphique et la note précèdent la photo, à charger au clic. | Afficher la pose sélectionnée, situer la traînée, séparer les nuits et actualiser la durée au retrait. Garder la chronologie détaillée et les critères de notation à la demande. |
| Relier les calibrations | Les menus séparent les alertes des lots et repoussent le témoin sous le pli. | Reprendre la pile par groupe. Montrer les éléments manquants en pointillés, les associations sous chaque lot et le témoin calculé quand il existe. Préserver les choix manuels, les confirmations et les contrôles de compatibilité. |
| Aligner les étoiles | La légende apparaît même quand aucune superposition n’est chargée. | Montrer les deux vues du même secteur avec leurs écarts, ou proposer de les calculer. Garder référence, contrôles et poses mises à l’écart accessibles. |
| Préparer l’empilement | Nuits, pondération et destination forment une liste sans image. | Une pile par nuit, durée et alerte locale, résultat futur flou, place estimée et action chiffrée. Garder les réglages avancés et les blocages de lancement. |

**Comparaison.** Le traitement, la loupe, l’accueil de l’empilement, la calibration et l’alignement partagent la poignée de comparaison de `app/src/ui/comparison.ts`. Elle se déplace sur la photo. Les flèches la déplacent de 2 %, Début et Fin montrent un seul côté. En calibration et en alignement, la touche C bascule entre la comparaison et l’image après traitement.

**Flats écartés automatiquement · décision d’Arnaud.** Écarter sans confirmation les flats dont la focale est hors plage pour les brutes du groupe et les flats saturés. Conserver les fichiers dans l’inventaire et indiquer le motif. Une focale absente ou un filtre inconnu ne prouvent pas à eux seuls une incompatibilité. Évaluer la focale pour chaque groupe. Un lot compatible avec une autre série doit rester disponible pour elle.

Sur IC 5070, les flats 034 à 039 ont une focale de 120 mm pour des brutes à 800 mm. Les flats 094 à 099 sont saturés à 100 %. Compter chaque fichier une seule fois, en donnant priorité à la saturation. Il ne reste aucune décision sur les flats. Passer directement de l’import aux brutes, avec le détail des 12 exclusions à la demande. L’absence de flat reste signalée en calibration.

**Traînée.** Sur la pose 208, les triangles placés à l’extérieur du champ désignent le passage suspect sans le couvrir. « Voir à 100 % » ouvre trois extraits sans annotation le long du trajet. On peut écarter ou réintégrer la pose depuis le détail. La durée passe de 24 à 22 min puis revient à 24 min.

**Calibration.** Sur les copies FITS vérifiées, la médiane de la soustraction du master dark est de 2 ADU. Sur la pose 058, les deux aperçus recalculés sont chacun identiques à leur version précédente. La réduction du champ masque les corrections ponctuelles. La maquette ouvre donc un extrait à 600 % autour d’un pixel chaud. Les valeurs sont mesurées avant dématriçage. Sur la pose 058, le signal passe de 1 208 à 52 ADU. Sur la pose 204, il passe de 2 612 à 150 ADU. Ces exemples ciblent des corrections fortes. Ils ne représentent pas la baisse moyenne sur le champ. Les deux côtés partagent le stretching de la brute, sans amplification de l’écart. « Ajuster » revient au champ entier. « 100 % » affiche le détail à sa résolution native. En l’absence de correction visible, l’indiquer et garder la brute seule.

**Données et limites.** Le moteur a empilé des copies vérifiées de 12 brutes d’IC 5070 en L, 6 par nuit les 10 et 11 septembre, avec 6 darks communs et sans flat. Les 12 flats proviennent de l’inventaire de test de la carte SD Orange. FITS de 4 162 × 2 839 px et 24 min, empreinte vérifiée contre le bilan. L’aperçu de calibration de la pose 058 et les cinq superpositions avec la référence 207 viennent du moteur. Au centre, l’écart passe de 9,51 à 0,12 px sur 63 étoiles de contrôle.

Un deuxième calcul sans la pose 208 conserve 6 puis 5 brutes, soit 22 min. La référence devient la pose 061. Les cinq superpositions et le bilan correspondent à ce calcul. Le FITS de 4 166 × 2 841 px a été vérifié par empreinte.

La maquette est autonome. Le tri est conservé pendant la session. Seules la série complète et la série sans la pose 208 disposent de résultats enregistrés. Pour tout autre tri, les compteurs évoluent et la maquette signale l’absence de calcul. Les comparaisons de pondérations restent locales à leur vue. Les vues de calcul et les bilans sont des instantanés consultables. La maquette ne lance ni calcul ni écriture. Les captures actuelles proviennent du rendu Chromium des composants avec des données enregistrées. Les réglages exhaustifs, l’ouverture des fichiers, la validation des groupes et la réécriture des en-têtes restent dans l’application.

**Intégration et contrôles.** Le moteur choisit le détail de calibration dans chaque image d’après la correction mesurée. Sur la pose 058, il a retenu un autre pixel que la maquette, de 2 048 à 258 ADU. Les deux vues partagent le même stretching. Les extraits servent uniquement à l’affichage.

Le parcours automatique et le parcours détaillé ont été vérifiés dans la fenêtre macOS sur les copies de 30 FITS d’IC 5070. Les deux lots de flats sont écartés sans question. Le retrait de la pose 208, le retour au tri, la comparaison, le calcul, la réouverture et le passage au traitement ont été contrôlés. Les empreintes SHA-256 des FITS de 12 et 11 poses correspondent aux deux références. Les six vues et le récapitulatif tiennent sans défilement à 1 024 × 680 et 1 400 × 900 sur cet exemple. Les 141 tests d’interface et 47 tests du moteur passent. Contrôles locaux dans `target/diagnostics/stacking/revue32`.

## Lecture automatique des poses alignées

Le moteur identifie le disque du dossier de travail au début de l’empilement final. Les brutes et les résultats restent aux emplacements choisis. Le plafond de lecture par pose est de 8 Mio sur disque mécanique, 2 Mio sur SSD et 4 Mio quand le support est inconnu. Les bandes de calcul restent indépendantes de la taille des lectures.

Le moteur réserve 512 Mio sur la mémoire disponible estimée, puis affecte un quart du reste aux tampons de lecture, entre 16 Mio et 2,5 Gio au total. Si la mémoire disponible est inconnue, il utilise un seul jeu de tampons avec un budget de 64 Mio. Quand la place le permet, un lecteur prépare la bande suivante pendant le calcul. Sur disque mécanique ou inconnu, il privilégie un seul jeu si le dédoublement réduirait les lectures sous la taille habituelle des blocs de calcul.

Les douze lignes par canal servant à mesurer le bruit sont prélevées sur l’image déjà en mémoire. Après interruption, les images alignées réutilisables sont contrôlées par empreinte avant relecture. L’ordre des poses, les calculs de rejet et la vérification des résultats restent inchangés.

Pour le champ RVB de NGC 7023 de 4 267 × 3 003 pixels et 148 poses, le profil HDD avec assez de mémoire prévoit 2 812 lectures de bandes contre 17 908 auparavant. Ce décompte logique ne mesure ni les déplacements physiques ni le temps gagné sur disque mécanique.

## Bilan d’empilement · 22 décembre 2026

Maquette 31 validée. Le bilan s’ouvre sur le champ empilé seul, agrandissable, sans curseur avant/après. La durée totale compte les poses intégrées. Les barres répartissent ce temps entre les nuits, y compris si les poses ont des durées différentes. Les poses écartées se consultent par motif.

Les vignettes ouvrent les extraits enregistrés du résultat. On examine les étoiles au centre et dans les coins, le fond du ciel et, si elle a été détectée, la zone d’une traînée avec sa carte de rejet à la demande. Les aperçus restent disponibles hors ligne dans les bilans existants. Le format des rapports et les pixels du FITS restent inchangés.

« Poursuivre le traitement » est l’action principale. On peut aussi enregistrer le FITS, revoir l’empilement ou choisir un autre bilan. « Détails du calcul » donne accès aux mesures, aux masters, à la localisation du FITS et à la reprise des réglages.

## Choisir les poses · 22 décembre 2026

Maquette 30 validée. Le parcours guidé remplace le menu « Cible et filtre ». Une cible unique passe directement à la suite. Les nuits sont réunies par défaut. On peut en retenir une seule ou les traiter séparément. La synthèse lance toutes les séries sélectionnées. Un filtre distinct ou un format de capteur différent produit son propre résultat. Le réglage détaillé porte sur la série affichée.

Les lignes de filtre comparent la valeur de l’en-tête et le libellé du projet. Réunir plusieurs séries sous un nom commun demande confirmation. Le projet enregistre les empreintes des poses choisies séparément des exclusions de qualité. Une correction d’en-tête sur disque reste facultative avec aperçu, confirmation et sauvegarde. La sélection suit les nouvelles empreintes.

Pour les images de type inconnu, comparer le fond, le bruit, la saturation, le gradient et les structures lumineuses avec les mesures d’une brute compatible. Le détecteur ignore les points chauds isolés et les bords. Une image sombre peut être une mauvaise brute. Le classement proposé et l’utilisation sont deux décisions réversibles distinctes. Les deux aperçus partagent le même éclaircissement. Le détail donne accès aux réglages et au choix par fichier. Les anciens projets sans mesure de structure nécessitent une actualisation de l’inventaire pour bénéficier de cette proposition.

« Vérifier les fichiers » rassemble les lots à examiner, signale les flats saturés et les écarts de focale. « Tous les lots » ouvre les sélections par plage ou fichier. Les corrections restent locales au projet tant que l’utilisateur ne confirme pas l’écriture.

Scénarios natifs avec `HP_AUTOTEST` et `HP_FILE` sur des copies de travail. Utiliser `HP_UI_STACK=auto` pour réunir les nuits ou `HP_UI_STACK=auto-separate` pour les traiter séparément. Comparer les résultats produits au nombre annoncé, puis vérifier le transfert au traitement et la sélection à la réouverture.

Contrôles du 22 décembre sur copies de SD Orange. IC 5070 a produit un FITS de 12 poses en L et un de 3 poses en L Pro. La série L seule a produit deux FITS de 6 poses en séparant les nuits. NGC 7023 a produit un FITS de 6 poses avec 30 darks de 180 s confirmés. Les cinq en-têtes et empreintes correspondent aux bilans. La réouverture des trois projets restitue les sélections. Une brute témoin privée de son type et renommée DARK a été écartée des propositions. Les contrôles natifs portent sur les aperçus chargés, la place du bouton et le parcours jusqu’au traitement. Les captures locales dans `target/diagnostics/stacking/choix/` proviennent du rendu Chromium de l’interface avec les vignettes du moteur, la capture de la fenêtre macOS étant indisponible.

## Parcours livré dans l’application · 21 décembre 2026

**Entrée** depuis « Empiler des prises… » à l’accueil ou dans le menu Fichier. Le parcours regroupe les neuf blocs en sept écrans. La pondération se règle dans les options avancées. Les deux projets ont des commandes d’ouverture et d’enregistrement distinctes.

1. Importer les dossiers ou les fichiers FITS et XISF. Les acquisitions restent en place. La bibliothèque mémorise les répertoires sur ce poste. Choisir un dossier de travail accessible avant de préparer les masters.
2. Choisir une cible et un filtre. Déplier un groupe pour corriger les types et les libellés de tout ou partie des prises. Une confirmation distincte après prévisualisation est nécessaire pour écrire dans les originaux. Les XISF, les FITS munis de CHECKSUM, les masters et les fichiers de la bibliothèque sont protégés.
3. Examiner les barres et les mesures de chaque pose. Un écart à la médiane du groupe ou une détection de traînée constitue un indice. Le tri est toujours explicite. Pour plusieurs nuits, choisir entre un filtre commun confirmé et une sortie par nuit.
4. Associer les lots de calibration par groupe. Les darks doivent avoir la même durée que les brutes. Vérifier la compatibilité des flats, y compris le montage. Les dark-flats suivent la durée des flats. L’utilisateur peut valider l’absence de correction.
5. Contrôler la calibration avec une pose témoin. Les masters sont créés par médiane dans « Masters HelloPhotons ». Le master flat est normalisé par canal ou position de la matrice de Bayer.
6. Contrôler les superpositions avant et après alignement. La référence peut être imposée ou calculée. Les images sont recalées par translation, rotation et échelle uniforme. Des étoiles sont réservées au contrôle dès que leur nombre le permet. Sans correspondances suffisantes, le moteur indique la prise à examiner.
7. Vérifier le temps retenu, le champ maximal et la place estimée pour l’intégration. Les options avancées règlent la normalisation, la combinaison, la pondération, les seuils de rejet et le drizzle × 2. Aucune intégration d’essai sur une zone.
8. Suivre le calcul, interrompre ou relancer. Le moteur vérifie les projections par empreinte avant de les réutiliser. Le mode économique, actif par défaut dans Réglages, retire les projections de ce calcul après relecture du FITS, du bilan et des masters. Les catalogues de mesures restent disponibles. Les zones sans couverture contiennent NaN dans le FITS et s’affichent en noir à l’ouverture.
9. « Poursuivre le traitement » ouvre directement l’étape 1 « Charger et identifier », sans export ni enregistrement préalable du projet. Le programme contrôle l’empreinte des octets transmis à l’analyseur habituel, la marque du FITS linéaire, ses dimensions, ses canaux, le nombre de poses et la durée totale. Si un contrôle échoue, le traitement courant reste en place. « Retrouver le FITS… » accepte une copie identique déplacée. L’astrométrie utilise les indices de pointage et l’échantillonnage disponibles. « Enregistrer le FITS » en fait une copie vérifiée sans écraser un fichier existant.

Avec une sortie par nuit, le bilan sélectionne la nuit affichée lors du lancement. La date apparaît dans la liste des versions. La sauvegarde du projet conserve cette sélection. Pour les anciens projets, la dernière version reste le choix initial. Le retour depuis un traitement recherche le chemin du bilan et l’empreinte du FITS ensemble, puis l’empreinte seule en cas de déplacement. Les noms proposés pour enregistrer ou exporter un traitement lié incluent les huit premiers caractères de cette empreinte pour distinguer deux intégrations de même nom.

### Fichiers et reprise

Pour les acquisitions déjà mesurées pendant cette session, HelloPhotons contrôle la taille, la date de modification et trois extraits de 1 % chacun (début, milieu, fin), comme pour les SER. Les mesures et la petite vignette sont alors réutilisables. Un changement hors des extraits avec une date et une taille inchangées peut échapper à ce contrôle rapide. La lecture des pixels pour le calcul, la modification des en-têtes et la vérification des résultats conservent le contrôle intégral.

Le projet `.hpstack` référence les prises par chemin et empreinte SHA-256. Il garde les corrections, les exclusions, les associations, les paramètres et les versions du bilan avec leurs images de comparaison. Il faut l’enregistrer pour retrouver les décisions antérieures au calcul. Le fichier `bilan.hpstack.json` permet aussi de rouvrir isolément une intégration. On peut examiner ses aperçus du résultat hors ligne et retrouver le FITS par son empreinte.

Le projet `.hellophotons` conserve ses pixels et ses états de traitement. Son lien facultatif vers le projet, le bilan et l’empreinte du résultat n’est jamais nécessaire à sa réouverture. Une autre intégration démarre un nouveau traitement après le contrôle habituel des modifications non enregistrées.

### Périmètre et contrôles

- Entrées de calcul FITS et XISF, image principale mono, Bayer ou RVB. Les cartes de rejet annexes des masters PixInsight ne participent pas au calcul. Les résultats restent des FITS. Les TIFF restent accessibles par l’ouverture d’image. Le regroupement des nuits utilise une coupure à midi UTC. Les propositions de note, pondération et rejet restent empiriques.
- Le champ maximal n’implique pas une couverture uniforme. L’alignement ne corrige pas la distorsion optique locale. Le drizzle dépose des gouttes carrées de largeur 0,8 pixel du capteur après dématriçage. Son intérêt dépend des décalages entre les poses.
- Tests Rust avec `cargo test --release -p hp-stack -p hp-io -p hellophotons --lib`. Tests d’interface avec `node --test tests/*.test.mjs` depuis le répertoire de l’application.
- Scénario natif dédié avec `HP_AUTOTEST` désignant le rapport de contrôle, `HP_UI_STACK=1` et `HP_FILE` désignant un dossier de prises de test ou un bilan. Le scénario travaille dans un nouveau dossier, ignore la bibliothèque personnelle, confirme le filtre commun de la série de test, choisit le seul lot de darks compatible le cas échéant et n’écrit aucun en-tête d’origine. Il clique sur le bouton du bilan avant toute sauvegarde, vérifie le refus d’un fichier incohérent et l’annulation du remplacement d’un projet modifié. Il sauvegarde et rouvre les deux projets. Le mode par défaut évite le solveur externe. Utiliser `HP_UI_STACK=separate` avec au moins deux nuits de deux poses ou plus pour contrôler les résultats séparés. Utiliser `HP_UI_STACK=solve` sur un poste équipé du solveur et du catalogue local pour exiger une solution astrométrique.


### Vérification du 21 décembre 2026

- **Passage direct à l’analyse** — Six brutes IC 5070 de 120 s et deux darks valides, une copie tronquée isolée. Avec les deux nuits réunies, un master partagé et un FITS de 4 180 × 2 878, 720 s. Avec deux sorties, la première nuit sélectionnée s’ouvre sur 4 148 × 2 830, 360 s. La sélection est restaurée après sauvegarde. Le traitement commun se rouvre à l’étape 1 après mise hors ligne des fichiers de test, y compris le FITS et les deux fichiers de provenance. Le bilan existant des 148 poses de NGC 7023 a aussi été transféré avec résolution ASTAP locale. Les rapports se trouvent dans `target/diagnostics/stacking/direct/`.
- **NGC 7023** — Les 148 brutes FITS de 180 s ont été conservées pour ce test sans dark ni flat. Le moteur a repris les projections contrôlées après interruption. La pose 2 est la référence automatique. Les 112 poses après retournement ont une rotation proche de 180°. L’écart médian des 147 autres poses est de 0,34 pixel, avec au moins 497 étoiles de contrôle par pose. Le FITS RVB 32 bits de 4 267 × 3 003 pixels totalise 7 h 24. Le bilan a été relu, puis 22,76 Go de projections ont été retirés. L’application macOS a rouvert ce bilan, vérifié l’empreinte du FITS, affiché l’étape 1 et enregistré les deux projets. L’analyse retrouve la cible, la caméra ASI294MC Pro, le filtre L, 148 poses et 26 640 s.
- **IC 5070** — Quatre brutes de 120 s réparties sur deux nuits, deux darks valides, une copie tronquée détectée. Un seul master pour les deux nuits. L’application a réouvert le traitement à l’étape 1, image linéaire de 4 157 × 2 852 pixels, après déplacement des répertoires de test contenant les acquisitions, le FITS, le projet d’empilement et le bilan.
- **Supports amovibles** — Sur le volume exFAT, lectures de bandes successives sans anticipation sous macOS, traitement des pixels en parallèle. Le système refuse certaines publications par lien physique. Le moteur réserve alors le nom de sortie par création exclusive avant renommage. Le test sur le volume réel vérifie aussi le refus d’une collision de nom.
- **Limites de la validation** — Les essais réels ci-dessus ne valident pas chaque filtre ni chaque montage. Les flats, dark-flats, bias, la réécriture contrôlée des cartes, le drizzle et les incidents de fichier sont aussi couverts sur données synthétiques. Aucun en-tête des acquisitions réelles n’a été modifié. Les résultats chiffrés du moteur sont distincts des simulations ci-dessous.

## Empilement automatique

**Décision du 21 décembre 2026.** Après l’import, un seul écran récapitule les poses retenues, les exclusions et les calibrations proposées. Une validation unique vaut accord pour l’ensemble. Une question n’apparaît que si un choix reste ambigu. Les poses impossibles à aligner sont mises de côté d’office, sans interrompre le calcul, et listées au bilan. Aucun fichier d’origine n’est modifié. Le parcours en sept étapes reste accessible pour tout régler.

**Constat à l’origine.** Sur les 246 brutes « L » d’IC 5070 non triées, le moteur s’arrête sur 13 poses, une par une (échelle de signal incertaine). Douze figurent parmi les 34 exclusions proposées par la note, pas la 102.

**Maquette 25 validée le 21 décembre 2026.** Données d’IC 5070 et de NGC 7023, calcul simulé. La correction des pixels chauds et le rejet dès cinq poses y sont supposés acquis. Ils ont été livrés au point 2.

**Ordre validé.** 1. Fiabilité (livré). 2. Rejet dès cinq poses et correction des pixels chauds (livré). 3. Écran récapitulatif (livré).

### Accueil de l’empilement, livré le 22 décembre 2026

**Maquette 26 validée le 22 décembre 2026**, avec la photo de l’Iris (NGC 7023) d’Arnaud livrée dans l’application.

- **Une seule action.** Choisir un dossier ou le déposer dans la fenêtre. La liste des sept étapes n’apparaît plus à l’accueil. Elle reste accessible par « Régler chaque étape ».
- **Image.** Curseur entre une pose de 3 minutes et les 148 poses empilées, même éclaircissement. Fichiers et crédit dans `app/public/stack/`.
- **Dépôt.** Les événements de la fenêtre Tauri donnent les chemins. Le dépôt fonctionne à l’accueil, dans « Importer les images » et dans le récapitulatif. Un `.hpstack` ou un bilan déposé s’ouvre.
- **Lecture.** Nombre de brutes et de calibrations déjà lues, fichiers restants, bouton « Interrompre… ». Le curseur de l’image reste utilisable.
- **Reprendre.** Cartes lues sur le disque par `stack_recent` : cible, filtre, poses, durée, date et image. Un projet enregistré remplace ses bilans dans la liste. Un fichier absent est signalé.
- **Dossier sans image.** Le message dit ce que l’empilement sait lire et liste les fichiers ignorés. Ce dossier n’est pas relu à l’import suivant.

**Vocabulaire.** « Prises » employé seul n’est pas d’usage. On écrit **images** pour l’ensemble importé, **brutes** pour les images du ciel, **poses** pour les compter et donner la durée, **nuit** pour une séance. Les textes de ce plan antérieurs au 22 décembre gardent l’ancien mot.

### Point 1 · Fiabilité, livré le 21 décembre 2026

- **Poses impossibles à aligner.** Le calcul continue sans elles. Leur nom et la raison figurent à l’alignement et au bilan. La durée, les poids et le champ ne comptent que les poses alignées. Si la référence automatique n’aligne pas la majorité des poses, le moteur essaie les deux suivantes. Une référence choisie à la main n’est jamais remplacée.
- **Masters flottants entre 0 et 1.** Darks, dark-flats et bias sont remis à l’échelle du capteur avant soustraction. Si l’échelle reste inconnue, le calcul s’arrête avec une explication.
- **Masters reconnus.** Un dark, flat, dark-flat ou bias dont l’en-tête compte plusieurs poses (`STACKCNT` ou `NCOMBINE`) est un master, plus un résultat antérieur.
- **Alertes sans blocage.** Flat sans dark-flat ni bias, flat sur des brutes sans dark ni bias, écart de température de plus de 3 °C. Elles s’affichent dans les associations et dans la confirmation. Le seuil de 3 °C est une proposition. Il ne s’applique pas aux [dark-flats courts](#dark-flats-courts--22-décembre-2026).

**Contrôle réel.** Sur les 246 brutes « L » d’IC 5070 non triées et sans calibration, 233 poses empilées en 6 minutes et 13 mises de côté. WBPP en avait intégré 245. Le seuil d’échelle de signal et le taux de rejet ont été examinés au point 2.

### Point 2 · Rejet et pixels défectueux, livré le 21 décembre 2026

- **Rejet automatique dès cinq poses.** Chaque écart est rapporté au bruit de la pose. Ce bruit se mesure sur la différence avec la référence, ce qui annule les étoiles faibles du champ. Il sert de plancher à la dispersion, peu fiable sur cinq valeurs. Une tolérance de 10 % du relief local laisse varier les étoiles avec la turbulence. Le relief ignore la pente régulière d’une nébuleuse, où une traînée reste donc écartée.
- **Mise au point qui change.** Chaque pose reçoit une tolérance sur les étoiles selon l’écart entre sa largeur stellaire et la médiane. Une pose de largeur ordinaire garde la tolérance de 10 %. Sans cette règle, le calcul écartait les poses les plus nettes et creusait le cœur des étoiles.
- **Arrondi des fichiers entiers.** Les trois modes de rejet ne descendent pas sous 0,3 pas de numérisation.
- **Pixels défectueux.** Recherche sur 15 poses au plus, après calibration et avant dématriçage. Elle porte sur toutes les poses, puis sur chaque groupe d’au moins trois poses. Un défaut est isolé, présent sur la moitié des poses examinées et fixe sur le capteur pendant que le ciel se déplace. Sur un capteur couleur, une étoile rouge peut l’imiter : le pixel doit alors dominer ses voisins de même couleur, ou le déplacement dépasser 1,8 fois la largeur des étoiles. À défaut de déplacement, il doit éclairer ses voisins moins qu’une étoile. Sinon la recherche est déclarée impossible au bilan. Les colonnes entières et les amas de plus de deux pixels ne sont pas traités.
- **Pondération « Équilibrée » · décision du 21 décembre 2026.** Poids proportionnels à 1 / (bruit² × largeur), au lieu de 1 / (bruit × largeur). Une pose sans bruit mesurable ou au fond écrêté reçoit le bruit médian.

| Contrôle réel | NGC 7023, 148 poses | IC 5070, 233 poses |
|---|---|---|
| Contributions rejetées | 0,06 % | 0,23 % |
| Bruit du fond, comparé au calcul sans rejet | − 0,6 à − 1,1 % | − 0,5 à − 0,8 % |
| Étoiles dont le pic perd plus de 3 %, avant la règle de mise au point | 292 sur 1 054 | 2 sur 1 567 |
| Étoiles dont le pic perd plus de 3 %, version livrée | 0 sur 1 054 | 2 sur 1 567, 5 % au plus |
| Pixels défectueux corrigés par pose | 459 | 418 |

Sur six poses de NGC 7023, la traînée la plus nette passe de 55,8 à 4,5 ADU. Les autres gardent 3 à 13 ADU et restent un peu visibles à cet effectif.

**Netteté de NGC 7023.** La largeur des étoiles passe de 4,7 à 6,8 px au retournement au méridien (pose 37), puis revient à 5,7 px. Une mise au point décalée est probable, sans preuve directe.

| | 148 poses, 7 h 24 | 36 premières poses, 1 h 48 |
|---|---|---|
| Largeur médiane des étoiles | 6,8 px | 4,4 px |
| Bruit du fond, canal vert | 3,8 ADU | 7,1 ADU |

**Seuil d’échelle de signal.** Conservé à 20. À ce niveau, une pose compte pour moins d’un centième d’une pose ordinaire.

**Limites**

- Les modes Sigma et Winsor ne tiennent pas compte de la netteté de chaque pose. Ils peuvent encore abaisser le pic des étoiles si la mise au point change.
- Sur une étoile, une traînée portée par une pose plus nette ou plus floue que les autres peut être gardée en partie.
- Le cœur d’une étoile saturée peut dépasser 1 dans le FITS quand une pose voilée est ramenée au niveau des autres.
- Sur un capteur couleur avec un filtre à bande étroite, des étoiles de moins de 1,7 px et aucun décalage entre les poses, une étoile peut passer pour un pixel défectueux.
- En champ dense, les étoiles faibles gonflent le bruit qui sert aux poids. Une mesure par différence n’apporterait que 0,3 % de bruit en moins sur IC 5070 et rien sur NGC 7023. Elle n’est pas retenue.

### Point 3 · Écran récapitulatif, livré le 21 décembre 2026

- **Un écran après l’import.** Il reprend la maquette 25 : poses à l’écart, darks, flats, traînées et pixels défectueux, dossier de travail. Le bouton « Empiler » vaut accord pour toute la liste. « Régler chaque étape » ouvre le parcours détaillé avec les mêmes choix.
- **Propositions.** Un lot est relié d’office s’il a les mêmes réglages, moins de 3 °C d’écart (sauf [dark-flats courts](#dark-flats-courts--22-décembre-2026)) et au moins cinq prises. Un flat demande aussi son niveau noir et celui des brutes. Une proposition n’écrase jamais un choix fait à la main, même après une correction de cible ou de filtre.
- **Questions.** Quatre au plus, seulement si elles se posent : même filtre d’une nuit à l’autre, réglages différents, nuit d’une seule pose, montage inchangé depuis les flats.
- **Changement de netteté.** La note compare à la médiane et ne voit rien si les poses les moins nettes dominent. Une ligne signale désormais un écart d’au moins 15 % entre deux parties d’une nuit. Rien n’est écarté d’office. NGC 7023 : 112 poses signalées à partir de 22:05 UTC, + 25 %. IC 5070 : aucun signalement. Le seuil de 15 % est une proposition.
- **N’empiler que les poses nettes, ajouté le 22 décembre 2026.** Ce bouton accompagne le signalement, avec la largeur moyenne des étoiles et le temps de pose avant et après, image par image si les nuits sont séparées. Le clic écarte exactement les poses annoncées et ne change pas la note des autres. « Tout empiler » reste le choix par défaut. Le choix est réversible par « Les reprendre » et reste distinct du tri proposé et des exclusions faites à la main. Le bruit annoncé suit la racine du temps de pose, c’est une estimation.
- **Fichiers absents.** Des brutes ou des calibrations débranchées bloquent le calcul, avec le choix d’actualiser ou de continuer sans elles. Les recettes que le moteur refuserait sont signalées avant le lancement.
- **Nuits séparées.** Une image et un bilan par nuit. Une nuit en échec n’arrête pas les autres et reste indiquée au bilan.

## Bloc 1 · Importation et inventaire

### Bibliothèque permanente de calibrations

**Validé le 21 décembre 2026 pour la première version de l’empilement.** L’utilisateur peut déclarer des répertoires de darks, bias, dark-flats et masters existants. HelloPhotons les mémorise entre les projets. Pour chaque nouvelle session, il recherche les correspondances et indique les critères de compatibilité et l’ancienneté des candidats. L’utilisateur tranche les ambiguïtés.

**Fonctionnement proposé**

- Indexer les fichiers sur place pour économiser l’espace disque. Dédupliquer les fichiers également présents dans le dossier du projet.
- Indiquer si un disque est déconnecté et permettre de retrouver son répertoire. Vérifier la disponibilité et l’identité des fichiers avant le calcul.
- Présenter les candidats du projet et de la bibliothèque dans la même vue. Expliquer les écarts de durée, de température et de configuration du capteur. Pour un master flat, vérifier aussi le filtre et le montage optique.
- Conserver dans le projet la sélection validée et sa provenance. Un nouveau master disponible peut être proposé sans remplacer silencieusement le précédent.

**Cas de contrôle.** Pour NGC 7023, les darks de 180 s de 2022 peuvent être proposés en signalant l’offset inconnu et leur ancienneté. Les darks ASI294 de 300 s ne conviennent pas aux brutes ASI533 de Patrice, même avec une durée identique.

### Entrée dans le parcours

Depuis l’accueil, ouvrir une image déjà intégrée ou empiler des acquisitions. Accepter plusieurs dossiers ou fichiers, parcourir les sous-dossiers, séparer les résultats antérieurs et signaler les fichiers incomplets. Inventorier les en-têtes puis analyser progressivement les pixels. Choisir le volume de travail et estimer l’espace libre nécessaire avant les calculs lourds.

**Parcours proposé entre les maquettes 13 et 14.** « Importer les prises » ouvre le sélecteur de répertoire. Afficher les noms des dossiers dans le détail des sources. Après l’inventaire, « Choisir la cible » présente un aperçu, les nuits, le nombre de brutes et le temps de pose par cible. Ouvrir « Vérifier les types d’images » pour une cible à la fois. Les autres brutes restent dans l’inventaire. Conserver les calibrations candidates, même sans cible déclarée, et vérifier leur compatibilité séparément.

### Première lecture de l’inventaire

**Identification et analyse · 1er janvier 2027.** Maquette 63 validée par Arnaud,
avec suppression de l’anneau ouvert devant le fichier courant. Premier import,
actualisation et lecture de la bibliothèque utilisent le même écran : fichiers
parcourus à gauche, fichier en cours d’analyse au centre, fichiers restants à
droite. Les piles reprennent le composant du récapitulatif. L’aperçu vient du
cache créé pendant la vraie lecture, sans relire les pixels sur le réseau.
Le compteur inclut les fichiers écartés ou illisibles : « parcourus » ne signifie
pas « retenus pour l’empilement ». Le fichier courant reste parmi les restants.

La recherche dans les dossiers est nommée séparément, sans pourcentage inventé.
Le moteur pilote seul la progression ; une horloge actualise la durée et signale
une absence de nouvelles après vingt secondes. La durée restante est une
estimation pour cette opération. Le détail et le focus restent en place lors des
mises à jour. L’interruption conserve sa confirmation existante et reste visible
pendant le défilement. [Implémentation et contrôles](IMPLEMENTATION-ANALYSE-IMAGES.md).

**Maquette 13 validée le 21 décembre 2026.** La validation porte sur l’interface d’importation et d’inventaire. La formule de qualité reste à évaluer au bloc 3.

- **Brutes par nuit.** Conserver la présence des poses en bleu. Au-dessus, aligner une barre verte sur chaque brute, d’autant plus haute que sa qualité estimée est bonne. Les pauses restent vides. Si la qualité est encore inconnue, conserver la présence sans lui attribuer de note. Donner accès à l’heure, aux mesures et à la référence de comparaison au clic, y compris au clavier.
- **Hors inventaire.** Regrouper les résultats antérieurs par logiciel de création et afficher les indices disponibles. Donner priorité aux métadonnées de création. Le nom du dossier et l’extension seuls ne suffisent pas. Laisser « À identifier » en cas de doute. Permettre de renseigner ou corriger la provenance des fichiers sélectionnés (Siril, PixInsight, HelloPhotons, autre logiciel précisé ou origine inconnue) et de revenir à la détection. Garder la correction dans le projet sans la généraliser. Aucune réintégration automatique de ces fichiers.
- **Cas observé sur SD Orange.** Parmi les 1 101 fichiers de traitement, 1 082 mentionnent PixInsight, 3 déclarent HelloPhotons dans la propriété de création XISF et 16 n’ont pas de signature vérifiée. Le logiciel qui a écrit le fichier ne résume pas toute la chaîne de traitement.

## Bloc 2 · Identification et regroupement

**Vocabulaire validé le 21 décembre 2026.** L’étape « Vérifier les types d’images » distingue cinq types selon le rôle de chaque prise — Brutes (Lights), Darks, Flats, Dark-flats et Bias (Offsets). Un groupe réunit des images du même type ayant des caractéristiques communes. Des darks de 120 s et de 180 s appartiennent au même type et forment des groupes distincts.

**Proposition à discuter.** Présenter les images par type, puis par groupe. Pour les brutes, préciser la cible, la nuit et le filtre. Conserver les données d’origine et leur provenance. Séparer les groupes de calibration des groupes d’intégration. Montrer en priorité ce qui demande une décision.

**Maquette 14 · Horaires et confirmations.** Trier les groupes par ordre de prise de vue. Aligner les poses sur une échelle horaire commune en UTC, en signalant le lendemain par « +1 ». Distinguer le temps de pose cumulé de la plage entre le début de la première pose et la fin de la dernière. Dans le détail des brutes, une pause d’au moins dix minutes délimite un créneau pour la lecture, sans scinder le groupe. Ce seuil est une proposition.

Sur IC 5070, les trois poses « L Pro » du 10 septembre totalisent six minutes sur deux créneaux. Le libellé explicite permet de garder ce groupe distinct sans exiger une confirmation. Le bouton principal passe au prochain doute sans enregistrer une validation. Les 110 poses « L » commencent environ 34 minutes après la dernière « L Pro ». La demande de confirmation porte sur le filtre réellement employé pour les deux nuits marquées « L ». La chronologie seule ne démontre pas un changement de filtre.

Pour IC 5070, deux nuits portent le libellé générique L. Les 110 et 136 poses représentent ensemble 8 h 12 avant tri. L’utilisateur peut confirmer un filtre commun, indiquer un filtre différent par groupe ou garder les groupes séparés. Les trois poses L Pro distinctes restent à part. Si le filtre a changé en cours de nuit, permettre de scinder le groupe à la pose concernée.

**Décision du 21 décembre 2026 · Les corrections restent limitées aux prises sélectionnées.** Le projet conserve la correction pour retrouver le travail à sa réouverture. Aucun apprentissage des habitudes ou des conventions de nommage. Chaque nouvel import est analysé indépendamment, même pour une nuit ajoutée au même projet avec le même matériel. Une correction passée ne sert ni de règle ni de suggestion.

### Flats dont le filtre est inconnu

**Maquette 14 · Regroupement par date.** Présenter une ligne par date de début de séquence. Seule une longue interruption crée automatiquement une nouvelle ligne dans la nuit. La maquette propose un seuil de 30 minutes entre la fin d’une pose et le début de la suivante. Minuit ne coupe pas une séquence continue. Une scission manuelle reste possible en cas de changement de filtre.

Les variations de gain et de durée restent accessibles dans « Détail des poses et des gains ». Conserver les valeurs exactes de chaque prise pour les associations avec les dark-flats et la création des masters. Le regroupement visuel ne préjuge pas de la compatibilité des prises.

Les 174 flats de l’inventaire étudié occupent deux lignes, 54 le 15 mars et 120 le 11 septembre. La pause de 8 min 06 s en septembre conserve le groupe entier. L’alerte de quasi-saturation concerne 60 de ses 120 poses. Les 174 en-têtes indiquent `Flat Frame` dans `IMAGETYP` et aucun ne renseigne `FILTER`. Signaler « À préciser » dans la colonne Filtre et proposer directement « Renseigner le filtre » sur le groupe sélectionné.

- Présenter les horaires, le gain, la durée et la focale déclarée. Expliquer pourquoi le filtre et le montage optique doivent correspondre à ceux des brutes. Ne déduire aucun filtre de la date, de la cible ou d’une correction précédente.
- Laisser choisir le filtre dans la liste pour tout le groupe ou une plage de poses. « Sans filtre » indique une prise de vue sans filtre installé. Si l’utilisateur ne sait pas, garder le groupe à part, sans association automatique. Le bilan permet de retrouver les flats dont le filtre reste inconnu.
- Conserver les alertes de saturation après le choix du filtre. La compatibilité optique et la qualité des flats font l’objet de vérifications distinctes.

**Cas de contrôle.** Choisir « L Pro » pour les poses 2 à 9 du 15 mars prépare huit corrections du seul mot-clé `FILTER` si l’écriture physique est demandée. Les 46 autres poses de mars et les 120 de septembre restent à vérifier, soit 166 flats.

### Correction des en-têtes FITS originaux

Dans « Modifier ou scinder », choisir le filtre dans une liste déroulante qui regroupe les valeurs détectées et les filtres usuels. « Autre filtre… » permet de préciser un modèle absent. Distinguer « Sans filtre » de « Non renseigné ». Appliquer le changement au groupe ou à une plage de poses. L’extension à une autre nuit demande un choix explicite.

Par défaut, seule la valeur du projet change. Proposer aussi **« Corriger les en-têtes des FITS originaux »** pour réécrire les fichiers sélectionnés sur le disque, à leur emplacement actuel. Au prochain import, toute application pourra lire les valeurs effectivement inscrites dans ces fichiers.

**Garde-fous proposés pour l’écriture physique**

1. Afficher le nombre de fichiers réellement modifiés et le détail par chemin, avec les anciennes et nouvelles valeurs de chaque mot-clé concerné (`FILTER`, `OBJECT`, `IMAGETYP`). Ignorer les fichiers déjà conformes. Exiger une confirmation distincte avant toute écriture.
2. Vérifier les droits, la disponibilité du volume et l’absence de modifications depuis l’aperçu. Sauvegarder les en-têtes d’origine et prévoir la restauration en cas d’interruption.
3. Relire chaque FITS après écriture, vérifier les mots-clés et l’intégrité des pixels. En cas d’échec, arrêter le lot, tenter de restaurer le fichier concerné et indiquer précisément les fichiers corrigés, restaurés, à contrôler ou encore intacts.

La maquette simule cette opération. Pour les poses 11 à 30 du groupe de 110, l’aperçu doit annoncer 20 fichiers si les 20 valeurs diffèrent. Annuler à cette étape laisse le projet et les fichiers dans leur état précédent.

**Cas de contrôle.** L’utilisateur identifie « L » comme « L-Extreme » sur les 110 poses de la première nuit. Les 136 poses de la deuxième nuit gardent leur libellé d’origine. Si leurs propres données ne permettent pas de lever l’ambiguïté, HelloPhotons demande une confirmation sans présélectionner « L-Extreme ». La bibliothèque permanente reste disponible pour rechercher les calibrations compatibles.

## Bloc 3 · Diagnostic de qualité

**Principe retenu le 21 décembre 2026.** Proposer une note globale sur 100 pour chaque brute, avec le détail des critères. L’utilisateur garde la décision de conserver ou d’écarter chaque pose. La formule, les pondérations et les seuils restent à éprouver sur les images réelles.

### Lecture de la note proposée

- Dans la liste, afficher la note et le principal motif de vigilance. Un clic sur « Pourquoi cette note ? » montre les mesures, le groupe de comparaison et la contribution de chaque critère. Suivre les principes de [pédagogie et de validation humaine](RECHERCHE-STACKING-MULTINUITS.md#apprendre-sur-ses-propres-images).
- Lors du diagnostic rapide, examiner le nombre, la largeur et la rondeur des étoiles, la luminosité et les variations du fond, les traînées, la saturation et les conditions d’acquisition. Après calibration et alignement, réévaluer les mesures et compléter par la précision du recalage et la couverture. Expliquer tout changement de note et préserver les choix humains.
- Comparer les poses de même champ, filtre, durée et configuration. Vérifier aussi les écarts entre nuits comparables pour repérer une nuit uniformément dégradée. Éviter de pénaliser plusieurs fois un même défaut lorsque plusieurs mesures sont liées.
- Si les mesures sont insuffisantes, indiquer « Note indisponible » et expliquer pourquoi. Une donnée absente ne vaut pas zéro. Une incompatibilité de calibration reste visible quelle que soit la note. Les darks et flats ont leurs propres contrôles de validité.
- La note sert au tri. Le poids d’intégration se détermine séparément. Aucun seuil de note ne déclenche une exclusion automatique.

**Cas de contrôle.** La pose 134 de NGC 7023 présente une longue traînée, avec environ 3 950 étoiles détectées contre 3 860 dans son groupe de comparaison. Montrer la trace et proposer de tester le rejet local avant de renoncer aux trois minutes de pose. À l’inverse, la pose 111 d’IC 5070 cumule une chute des détections et des étoiles plus larges. Expliquer pourquoi l’ensemble de la pose mérite un examen. Dans la maquette, cette dernière obtient 14/100 pour 345 détections contre une médiane de 2 459,5.

**Essai de visualisation, formule à valider.** Pour les 447 brutes de la maquette, comparer à la médiane de chaque groupe de la même nuit, à cible, caméra, durée et filtre déclaré identiques. Calculer le rapport mesure sur médiane pour les détections et la rondeur, et le rapport inverse pour la largeur, le fond et sa variation spatiale. La hauteur traduit le plus faible des cinq rapports, plafonné à 100 %. Signaler séparément les traînées, les écarts thermiques et les références fragiles. Cet indicateur relatif ne permet pas de comparer directement la qualité de deux nuits.

### Maquette 15 · Examiner les brutes

**Tri par lots proposé.** Ouvrir sur la synthèse de la cible. Regrouper les alertes par décision suggérée et afficher les vignettes numérotées. Sur petit écran, déplier les poses d’un lot à la demande. Afficher avant validation le nombre de prises retenues et la durée perdue. L’utilisateur peut modifier la proposition de chaque lot, reporter un lot, tout conserver ou traiter une exception. Une seule validation applique les décisions proposées aux prises encore sans décision. Une annulation restaure le lot entier sans perdre les choix individuels antérieurs. Aucun choix n’est généralisé à une autre cible.

**Exemple sur IC 5070.** Sur 249 brutes, 201 ne présentent pas d’alerte. La maquette propose de mettre à l’écart 17 poses fortement dégradées, de garder les 8 poses avec une traînée isolée pour tester le rejet local et de conserver les 23 autres poses signalées, dont deux cumulent une irrégularité du fond et une traînée possible. Le tri proposé conserve 232 brutes et 7 h 44 sur 8 h 18. Si la brute 111 est conservée à la main, la durée retenue passe à 7 h 46.

**Examen individuel à la demande.** La chronologie garde le bleu pour la présence, la hauteur verte pour la note et un repère orange pour une alerte indépendante de cette note. La nuit est identifiée par sa date de début. Après minuit, « +1 » précise le changement de jour et la liste indique la date UTC effective de la pose.

- Parcourir les alertes par cible, motif ou état de la décision. « Comparer avec la 261 » montre une prise sans alerte du même groupe, commencée 2 min 08 s après la 260. Préciser le sens et l’écart de temps et rappeler que la décision concerne la 260 pendant la comparaison. Les contrastes sont ajustés séparément. Comparer les fonds à partir des mesures.
- Distinguer la médiane du groupe, utilisée pour la note, de la voisine, utilisée pour l’examen visuel. Montrer la trace présumée à la demande. Sur NGC 7023, la pose 134 atteint 100/100 sur les cinq rapports et présente une trace d’environ 4 106 px. Sa nature reste incertaine.
- Conserver, écarter, reporter la décision ou, pour une traînée, conserver la brute en demandant de tester un rejet local à l’intégration. Le bilan par cible indique les alertes en attente et le temps de pose restant. Une décision peut être annulée. Les prises sans décision restent incluses.

**Données de la maquette.** Les mesures couvrent 447 brutes. Les comparaisons visuelles couvrent 48 alertes sur IC 5070, 25 sur NGC 7023 et une sur AE Aurigae. Les autres poses donnent accès à leurs mesures. Cette maquette autonome utilise les filtres déclarés à l’acquisition et ne reprend pas les modifications de la maquette 14. Les choix sont temporaires. Aucun rejet de pixels ni traitement des fichiers.

## Bloc 4 · Graphe de traitement interactif

**Décision du 21 décembre 2026.** HelloPhotons organise automatiquement le graphe. L’utilisateur clique sur un élément pour consulter ou modifier ses associations. Il n’a pas à placer les blocs ni à tracer les liens.

**Lecture du graphe · 21 décembre 2026.** Pour chaque groupe, rendre visibles le type d’image, le nombre de fichiers et leur taille cumulée sur disque. Un libellé et un repère graphique permettent de comparer les groupes, par exemple « Flats · 174 fichiers · 4,07 Go ». Signaler les types à confirmer. Distinguer le volume des sources de l’espace temporaire estimé pour le calcul. Un master relié à plusieurs groupes ne compte qu’une fois dans le total sur disque.

**Parcours proposé pour les maquettes**

1. La vue d’ensemble présente les groupes d’images et montre les masters partagés et les résultats attendus. Déplier un groupe donne accès aux fichiers et aux diagnostics.
2. Sélectionner une brute met en évidence les corrections dont elle dépend. Sélectionner un master révèle les groupes et les résultats qui l’utilisent. Le panneau explique les liens et signale les incertitudes.
3. « Modifier l’association » présente les candidats, leurs critères de compatibilité et le périmètre du changement. Pour un master partagé, distinguer le groupe sélectionné de l’ensemble des groupes concernés.
4. Afficher le nombre de prises, la durée concernée et les calculs à refaire avant de confirmer. Actualiser le graphe en conservant la sélection. Les calculs longs restent déclenchés explicitement.

**Cas de contrôle.** Si les deux nuits d’IC 5070 utilisent le même master dark de 120 s, le sélectionner met en évidence 246 poses marquées L, soit 8 h 12 avant tri. Remplacer ce dark pour la seule deuxième nuit modifie la calibration de 136 poses, soit 4 h 32. Les 110 poses de la première nuit gardent leur association. Une intégration commune déjà calculée serait à refaire.

### Maquette 16 · Vérifier les associations

**Vue compacte validée le 21 décembre 2026.** Une seule ligne présente les darks disponibles, les darks retenus et le nombre de masters prévus, avec leurs volumes. Le lot et le nombre de fichiers mis de côté figurent dessous. « Changer de lot » agit directement sur la sélection. « Voir le détail » ouvre les explications et donne accès au graphe complet.

**Détail facultatif.** Séparer les décisions sur les fichiers des opérations sur les pixels. Seuls les darks retenus entrent dans la fabrication du master dark.

1. **Choisir les darks.** Filtrer par durée d’exposition des brutes avant tout comptage. Les darks d’une autre durée restent dans l’inventaire général et sont invisibles dans la préparation du master, y compris les détails, les volumes, le comparateur et le graphe. Pour IC 5070, seuls les 60 darks de 120 s apparaissent. La proposition retient les 30 d’avril et garde les 30 de mars en réserve. Les dark-flats possibles sont traités avec les flats. Avant un changement de lot, indiquer ce qui entre et sort du calcul, ainsi que les brutes concernées.
2. **Combiner les prises.** Montrer le même pixel dans trois extraits et dans le master proposé. La démonstration calcule la médiane des 30 valeurs sur une région réelle de 96 × 96 pixels. Le détail montre les valeurs triées et les deux valeurs centrales. Le choix de la médiane reste illustratif. Deux lots affectés à des nuits différentes produisent deux masters distincts.
3. **Faire le bilan sur disque.** Dans le cas initial, aucun fichier supprimé et un master prévu, estimé à 46,8 Mo. Aucun master complet n’est créé par la maquette.

**Explication facultative · À quoi sert ce master ?** Illustrer sur le pixel choisi la soustraction du master à une brute. Expliquer le rôle du signal thermique, de l’offset inclus dans le dark et de l’incertitude ajoutée par la calibration, en s’appuyant sur [l’explication de Siril sur les signaux de calibration](https://siril.org/fr/2021/12/stop-%C3%A0-la-mode-des-dark-flats/). Montrer les valeurs négatives éventuelles et inviter à examiner plusieurs poses avant de juger la correction.

**Exemple après le tri proposé.** La maquette autonome reprend les données de l’inventaire et les propositions de l’écran 15. Elle ne lit pas les choix temporaires des autres maquettes.

- **IC 5070.** Après les 17 exclusions proposées, 94 brutes L du 10 septembre et 136 du 11 septembre pourraient produire un FITS de 7 h 40 si le filtre commun est confirmé. Les deux L Pro restantes totalisent 4 min et ont leur propre sortie. Le master dark de 120 s peut servir aux trois groupes. Par hypothèse, la maquette propose le lot du 3 avril, le plus récent des deux candidats. La stabilité du capteur et les résidus restent à vérifier.
- **Portée du changement.** Remplacer le lot du 3 avril par celui du 15 mars uniquement pour le 11 septembre conserve le premier master pour les autres groupes et en prévoit un deuxième. Le volume des sources reliées passe de 262 fichiers (6,13 Go) à 292 fichiers (6,83 Go). Le changement est réversible. L’estimation des fichiers créés et d’une passe temporaire est séparée des sources.
- **Flats et dark-flats.** Les 174 flats ASI294 restent hors du calcul. Les deux dates, les focales déclarées, le filtre inconnu, la saturation et les écarts de gain, de durée et de température se consultent en détail. Il est possible de poursuivre sans flat en acceptant explicitement que le vignettage et les poussières restent à contrôler.
- **NGC 7023.** Les 30 darks de 180 s de 2022 restent à part tant que l’utilisateur n’a pas vérifié leur type, leur offset et leur validité.
- **AE Aurigae.** Les 10 darks ASI533 de 300 s sont proposés pour les 50 poses. Les darks ASI294 de même durée sont incompatibles. Aucun flat ASI533 n’est disponible.

Les flèches en pointillé indiquent une intégration à confirmer. Les masters et les FITS de sortie sont prévisionnels. Les volumes estimés supposent les dimensions natives et 32 bits flottants, avec un plan pour les darks et trois pour les images couleur. Le champ maximal après alignement peut les augmenter.

### Maquette 17 · Préparer le master flat

**Températures des prises.** Les vues Darks et Flats montrent la plage de température du capteur des brutes retenues et celle du lot examiné. Utiliser les mesures `CCD-TEMP`, conserver les valeurs inconnues et distinguer la consigne. Au clic, donner le détail par nuit, filtre et lot, y compris les poses écartées et les dark-flats possibles. Pour IC 5070, les 232 brutes retenues vont de −10,5 à −9,4 °C. Les darks retenus vont de −10 à −9,4 °C. La pose à +8,7 °C figure parmi les exclusions proposées.

**Synthèse validée le 21 décembre 2026.** Sur 174 flats ASI294, 60 presque saturés et 6 à médiane échantillonnée nulle sont mis à part pour contrôle. Il reste 108 prises à vérifier, dont 48 du 15 mars et 60 du 11 septembre. Leur température va de −3,9 à +14,1 °C. Aucun master n’est prévu tant que le filtre et le montage sont inconnus.

**Dark-flats.** Rapprocher les dark-flats des flats de même durée et de mêmes réglages du capteur. Montrer les températures des deux lots. Les 30 darks de 1,7 s à gain 0 ne correspondent en durée et gain qu’à des flats presque saturés. Ils restent visibles dans le détail de ces prises. Aucun dark-flat associé aux 108 prises à vérifier.

**Choix de l’utilisateur.** Choisir une date, un filtre dans la liste et les nuits concernées. Confirmer le montage réel. En l’absence de dark-flat ou de bias compatible, la maquette permet de prévoir explicitement un essai à vérifier sur une brute ou de poursuivre sans flat. Les choix sont temporaires et réversibles. Aucun calcul de master ni écriture de FITS.

## Bloc 5 · Calibration et création des masters

**Décision du 21 décembre 2026.** HelloPhotons ajoute automatiquement à la bibliothèque permanente chaque master de calibration qu’il crée avec succès (dark, bias, flat ou dark-flat). L’ajout ne demande aucune confirmation. À chaque nouvel import, l’application réévalue la compatibilité avec les prises du projet. Les corrections manuelles d’un projet ne deviennent jamais des règles pour les suivants.

**Fonctionnement proposé**

1. Contrôler les images de calibration et rechercher les masters disponibles. Expliquer les correspondances, les incertitudes et les lots à créer.
2. Enregistrer chaque master sur le volume choisi, hors des fichiers temporaires. Après vérification du fichier, l’indexer sur place avec ses sources, ses paramètres, sa date et son diagnostic. Un calcul interrompu ne crée aucune entrée utilisable.
3. Éviter les doublons lors d’une nouvelle analyse du répertoire. Conserver les variantes distinctes sans remplacer les masters déjà associés à un projet.
4. Proposer une comparaison avant et après calibration sur une brute représentative de chaque groupe, avec le même éclaircissement. En cas de correction suspecte, expliquer le défaut observé et permettre de comparer un autre master ou de poursuivre sans cette correction.

**Cas de contrôle.** Un master dark de 120 s créé pour la première nuit d’IC 5070 apparaît dans la bibliothèque sans intervention. Une nouvelle analyse de son dossier conserve une seule entrée. Il peut être proposé pour la deuxième nuit après vérification des réglages. Il ne convient pas aux poses de 180 s de NGC 7023 en calibration directe.

### Maquette 18 · Vérifier la calibration

**Présentation validée le 21 décembre 2026.** Pour chaque groupe, montrer une brute avant et après correction, une phrase sur l’effet visible et une action indiquant le nombre de brutes concernées. Réunir cible, nuit et filtre dans une seule liste. Réserver les températures, les mesures du pixel entouré, les autres masters et les options d’affichage à « Voir le détail ».

**Choix par groupe.** Présenter les lots de dark de même durée avec leur date, leur effectif et les températures mesurées. Permettre de comparer les corrections, de continuer sans dark et d’annuler. Afficher le nombre de brutes concernées avant de retenir un choix. Aucune propagation à une autre nuit ou à un autre filtre.

**Essais sur les données de la SD.** Pour IC 5070, le lot du 15 mars donne un écart médian au voisinage plus faible que celui du 3 avril sur les trois brutes témoins de 120 s. Sur la première du 10 septembre en L, on mesure 148,25 ADU contre 582 ADU. Cette comparaison porte sur les mêmes 242 positions à signal élevé dans les deux masters. Pour chacune, mesurer après soustraction l’écart absolu à la médiane des 168 voisins de même position Bayer dans un carré de 25 × 25 pixels. Le résultat ne préjuge ni du reste du champ ni des autres poses. Ces critères d’étude restent à évaluer.

**Limites de la maquette.** Cinq témoins sur trois cibles. Pour NGC 7023, le dark de 2022 reste un essai à cause du type et de l’offset inconnus. Pour AE Aurigae, aucun flat disponible. Pour IC 5070, les 60 flats du 11 septembre peuvent être essayés sans dark-flat ni bias après sélection du filtre et confirmation du montage. Aucune écriture dans les FITS ou la bibliothèque. Les choix sont temporaires.

## Bloc 6 · Alignement et pondération

**Décision du 21 décembre 2026.** La première version de l’empilement conserve le champ maximal. Pour chaque intégration, le cadre englobe toutes les poses retenues après alignement, y compris les bords couverts par une seule nuit. Aucun choix de cadrage à ce stade. L’utilisateur pourra recadrer le FITS à l’étape 2 du parcours actuel.

**Fonctionnement proposé**

- Proposer une référence selon la netteté, la rondeur des étoiles et le recouvrement. Expliquer le choix et permettre de changer la référence. Les dimensions de cette pose ne limitent pas le champ final.
- Contrôler le recalage jusque dans les angles, y compris après un retournement au méridien. Calculer chaque pixel avec les seules contributions valides. Une absence de données ne doit pas assombrir la moyenne.
- Étudier une pondération équilibrée par défaut, avec deux variantes donnant la priorité à la netteté ou au signal faible. Expliquer les poids séparément de la note de qualité.

**Cas de contrôle.** Deux images de 4 000 × 3 000 pixels décalées horizontalement de 100 pixels, sans rotation ni changement d’échelle, produisent un cadre de 4 100 × 3 000 pixels. Les deux bandes extérieures de 100 pixels conservent chacune les valeurs de la seule pose qui les couvre.

L’affichage de la carte de couverture et la manipulation libre du graphe sont inscrits au [backlog pour plus tard](BACKLOG.md#pistes-pour-les-versions-suivantes-de-lempilement). Le graphe du bloc 4 reste organisé automatiquement avec modification des associations au clic.

### Maquette 19 · Aligner les étoiles

**Présentation validée le 21 décembre 2026.** Superposer deux brutes témoins en bleu et orange, avant et après alignement. Les étoiles qui coïncident apparaissent presque blanches. Un clic agrandit les deux vues ensemble. Réserver au détail le choix de la référence, les mesures et la comparaison du centre et de deux coins. Permettre d’annuler par groupe.

**Référence proposée.** Pour cette démonstration, privilégier la plus faible largeur d’étoile divisée par la rondeur parmi les deux témoins. Changer de référence inverse la transformation. Le choix de la référence pour une session complète devra aussi tenir compte du recouvrement. Le cadrage de l’aperçu ne limite pas le champ final.

**Vérification sur la SD.** Quatre paires de brutes originales, dont deux nuits d’IC 5070 en L, une paire distincte en L Pro, NGC 7023 et AE Aurigae. Sur les témoins L des nuits du 10 et du 11 septembre, la maquette ajuste la translation, la rotation et l’échelle à partir de 933 paires d’étoiles. Sur 473 autres correspondances, l’écart médian passe de 23,68 à 0,20 pixel du capteur. Ce contrôle géométrique ne confirme ni l’identité du filtre ni la qualité de toutes les prises. La maquette ne produit aucun FITS.

**Détail du contrôle.** Afficher l’écart médian avant et après sur le secteur choisi et sur le champ entier. Dans la maquette, la première brute est divisée en neuf secteurs égaux pour garder les mêmes étoiles de contrôle en changeant de référence. Sur IC 5070 en L, l’écart résiduel médian atteint 0,16 pixel au centre (62 étoiles), 0,22 en haut à gauche (49) et 0,24 en bas à droite (91). Chaque vignette montre un extrait du secteur. Le zoom simultané des deux vues conserve les mesures du secteur entier.

### Maquette 20 · Pondérer les brutes

**Présentation validée le 21 décembre 2026.** Ouvrir la pondération depuis les options avancées de l’intégration. Garder « Équilibrée » par défaut sans ajouter de validation obligatoire. Le graphique montre une barre par brute retenue, dans l’ordre des acquisitions. Le trait pointillé marque le poids moyen de 1. Sélectionner une barre pour lire son poids et comparer les trois priorités en gardant la même pose. Réserver les mesures et la méthode au détail. Retenir ou annuler un choix par groupe.

**Essai sur le tri proposé.** La simulation reprend 430 des 447 brutes et maintient les cinq groupes séparés par cible, nuit et filtre déclaré. Les 17 exclusions correspondent au scénario de la maquette 15. Aucun changement de tri ni de temps de pose quand on change de priorité. La note de qualité ne participe pas au calcul.

**Hypothèses de démonstration.** Pour une largeur stellaire L et un bruit estimé B sur la brute lissée, essayer 1/(L × B) en mode équilibré, 1/L² pour la netteté et 1/B² pour le signal faible. Diviser par la moyenne du groupe. Sur les 94 brutes L du 10 septembre d’IC 5070, la 103 présente des étoiles plus larges (4,46 px contre 3,64) et un fond moins bruité (7,31 contre 7,77). Ses poids relatifs sont respectivement de 0,87, 0,67 et 1,12.

**Limites.** Ces mesures précèdent la calibration. Les formules servent à expliquer le choix de priorité. Pour les évaluer, contrôler la transmission sur les étoiles communes, comparer le bruit à échelle photométrique commune, remesurer après calibration et alignement et vérifier le résultat intégré. Aucun calcul de FITS ni enregistrement des choix dans cette maquette.

## Bloc 7 · Réglages d’intégration

**Décision du 21 décembre 2026.** La première version ne proposera pas d’intégration d’essai sur une zone sélectionnée. L’utilisateur lance directement l’empilement sur le champ maximal après avoir examiné les réglages. Cette décision concerne uniquement l’aperçu d’intégration.

**Parcours proposé.** Présenter les réglages recommandés selon les acquisitions retenues et expliquer brièvement leur effet. Regrouper la normalisation, la pondération, la méthode de combinaison, le rejet statistique et le drizzle dans les options avancées. Avant « Lancer l’empilement », récapituler le nombre de poses, le temps retenu, la destination et l’espace disque estimé.

### Maquette 21 · Préparer l’empilement

**Présentation validée le 21 décembre 2026.** Écran de lancement pour une cible et un filtre à la fois. Montrer la durée totale et sa répartition par nuit, le nombre de brutes et le champ maximal. Une phrase résume la pondération et le rejet. Afficher la destination, le volume estimé et le nombre de FITS avant l’action principale. Les cinq réglages se trouvent sous « Options avancées », avec retour aux propositions du groupe.

**Filtre.** Reprendre la décision de l’identification si elle existe. La maquette autonome illustre le cas encore indéterminé sur IC 5070. Les 94 et 136 brutes L donnent un FITS de 7 h 40 si le filtre commun est confirmé ou deux FITS de 3 h 08 et 4 h 32 si les nuits restent séparées. Les deux L Pro donnent une sortie de 4 min, sans rejet statistique ni drizzle dans cette proposition. NGC 7023 conserve 148 poses de 180 s et AE Aurigae 50 poses de 300 s. Les 10 et 24 traînées possibles sur IC 5070 L et NGC 7023 correspondent aux brutes retenues avec un segment détecté, y compris les alertes multiples.

**Espace disque.** Estimer une passe temporaire en RVB flottant 32 bits et les sorties aux dimensions natives, ou quatre fois ce volume avec drizzle × 2. Pour IC 5070 L, environ 32,4 Go avec une sortie et 32,6 Go avec deux. La maquette utilise un relevé ponctuel du 21 décembre 2026. Pour l’application, recalculer le besoin à partir du champ maximal réel, des temporaires simultanés et des autres créations prévues, puis relire l’espace libre avant le lancement.

**Contrôles de la maquette.** Lancement simulé indisponible si le choix du filtre manque ou si l’estimation dépasse la place disponible. La moyenne simple et la médiane désactivent la pondération. La simulation suppose les décisions de calibration déjà prises. Aucun calcul, aucune écriture de FITS.

## Bloc 8 · Empilement et contrôle du résultat

**Décisions du 21 décembre 2026.** Privilégier les visuels qui permettent de juger le résultat sur ses propres images. Activer par défaut le mode économique avec nettoyage automatique des temporaires après vérification du résultat final.

### Bilan visuel proposé

**Historique du 21 décembre.** Les comparaisons proposées ci-dessous et dans la maquette 23 ont été remplacées le 22 décembre par le [bilan centré sur le résultat](#bilan-dempilement--22-décembre-2026).

L’image intégrée reste au premier plan. Le bilan montre d’abord les changements les plus significatifs et les points à vérifier. Chaque visuel répond à une question, comporte une légende courte et permet de retrouver la zone ou les poses concernées. Les détails et les explications du mini-wiki s’ouvrent à la demande.

| Question du photographe | Visuel proposé |
|---|---|
| Qu’ai-je gagné en empilant ? | Comparateur à curseur entre une pose calibrée représentative et le résultat, à cadrage, échelle de signal et éclaircissement communs. Repérer un détail faible et une zone de ciel. |
| Combien de temps de pose ai-je conservé ? | Barres par nuit et par filtre avec durées retenues et écartées. Un clic révèle la chronologie des poses et les motifs. Une pose avec plusieurs alertes ne compte qu’une fois. |
| Les étoiles sont-elles restées nettes ? | Loupes à 100 % au centre et dans les coins, avec repères sur le champ. Comparer les mêmes étoiles et indiquer leur largeur et leur rondeur lorsque les mesures sont fiables. |
| Le fond est-il plus régulier ? | Montrer deux extraits de la même zone de ciel, avec la dispersion mesurée avant et après. N’afficher un gain de rapport signal/bruit que si le signal et le bruit sont tous deux mesurables sur des zones comparables. |
| La traînée a-t-elle disparu ? | Aligner trois vues de la même zone, pose d’origine, pixels rejetés et résultat. Permettre d’afficher la carte de rejet à la demande. Elle représente les échantillons écartés pendant l’intégration. La carte de couverture reste reportée. |
| Reste-t-il des défauts ? | Localiser les résidus suspects sur l’image et donner accès à un agrandissement commenté. Distinguer une observation de sa cause supposée. |

**Cas de contrôle.** Pour la pose 134 de NGC 7023, montrer la trace dans le haut du champ puis le même emplacement dans le résultat. Si seuls certains pixels ont été rejetés, les trois minutes restent dans la durée nominale. L’utilisateur doit pouvoir vérifier visuellement si une trace subsiste.

### Calcul et mode économique

**Réglage global.** Le mode économique reste activé par défaut. Son état et sa commande figurent uniquement dans les paramètres de l’application. L’inventaire et le sélecteur du disque de travail indiquent la destination, sa capacité libre et les estimations de volume. Le parcours d’empilement ne présente ni badge ni option de mode économique.

**Reprises et entretien du dossier de travail.** Changer les seuils de rejet, la combinaison ou les poids permet de réutiliser les projections vérifiées. La normalisation, le drizzle et la correction cosmétique changent les pixels projetés et donnent une autre clé. Au démarrage d’une préparation en mode économique, les autres projections de ce mode peuvent être supprimées après 30 jours d’inactivité. La reprise courante, les calculs actifs, les catalogues de mesures partagés, les anciennes reprises sans indication du mode et les projections volontairement conservées sont exclus de ce nettoyage.

Dans Réglages → Empilement → Libérer de l’espace, choisir un dossier de travail. Le volume annoncé comprend les mesures et les projections reconnues, y compris les reprises interrompues et celles gardées hors mode économique. Après confirmation, un changement de la liste des fichiers annule l’opération. Les acquisitions, masters, projets et résultats restent sur le disque. Les fichiers inconnus, les liens et les verrous restent en place.

**Couleurs.** Pour un FITS de hauteur paire écrit de bas en haut, la première ligne stockée change la phase verticale de la matrice de Bayer. Le calcul tient aussi compte des décalages du capteur et conserve les pixels dans leur ordre d’origine. Lorsque la phase enregistrée dans un ancien projet diffère, relancer l’inventaire. Si une brute monocanal ne donne aucun motif exploitable, le récapitulatif annonce le monochrome. Un motif inconnu bloque le calcul. Les [mires Bayer v6](https://free-astro.org/download/Bayer_test_pattern_v6.tar.gz) permettent de contrôler les couleurs avec le test Rust `public_bayer_v6_colour_patches` en désignant leur répertoire par `HP_BAYER_V6`.

Pendant le calcul, proposer la progression par opération, le temps restant estimé, l’espace disponible sur le volume choisi, l’annulation et un journal détaillé.

En mode économique, conserver les masters, le FITS linéaire final et le rapport avec les mesures et extraits nécessaires au bilan. Préparer ces extraits avant nettoyage pour que le bilan reste consultable après réouverture.

**Séquence de vérification proposée.** Fermer puis relire le FITS, vérifier ses dimensions, ses canaux et ses données, puis contrôler la réouverture du rapport et la présence des masters. Après succès, supprimer uniquement les temporaires créés pour ce calcul et indiquer l’espace libéré. Préserver les originaux, la bibliothèque et les résultats antérieurs. En cas d’échec, d’annulation ou de volume déconnecté, suspendre le nettoyage automatique et expliquer les possibilités de reprise.

**Cas de contrôle.** Après une intégration réussie, rouvrir le bilan et vérifier les aperçus du résultat sans utiliser les fichiers intermédiaires. Simuler ensuite un FITS tronqué et vérifier que le nettoyage ne démarre pas.

### Maquette 22 · Suivre l’empilement

**Présentation validée le 21 décembre 2026.** Suivi du calcul avec cible, filtre, nuits et durée de pose. Une barre segmentée indique l’avancement global. Chaque opération a son compteur. Le temps restant estimé et l’espace libre restent visibles. Le journal horodaté s’ouvre à la demande.

**Interruption et reprise.** Confirmer une annulation avant de suspendre le calcul. En cas de disque déconnecté, ne plus afficher la dernière capacité comme disponible. Proposer de vérifier les fichiers de travail avant toute reprise. Si le FITS est incomplet, proposer une nouvelle écriture à partir des données conservées. Recontrôler le FITS, le rapport, ses extraits et les masters avant de libérer les temporaires. La réussite de ces contrôles ne juge pas la qualité de l’image.

**Simulation.** Le scénario suppose le filtre commun confirmé pour les 230 brutes L d’IC 5070. Les compteurs de zones, les durées, les volumes et la reprise sont illustratifs. Le sélecteur d’incident et la lecture accélérée servent uniquement à essayer la maquette. La démonstration s’arrête au résumé de sortie. Aucun fichier de travail n’est créé, modifié ou supprimé.

### Maquette 23 · Bilan de l’empilement

**Présentation validée le 21 décembre 2026.** Ouvrir sur le comparateur entre une pose représentative et le résultat. Garder la même zone et la même courbe d’affichage de chaque côté. Une phrase indique ce qu’il faut regarder. Les vues Fond, Étoiles, Traînée et Champ complètent le résultat. Un clic sur la durée ouvre la chronologie. Les mesures et leurs limites se consultent dans le détail. « Poursuivre le traitement » termine la démonstration.

**Essai sur NGC 7023.** Les 148 brutes de 180 s du 12 septembre totalisent 7 h 24. La pose 130 sans alerte sert de témoin visuel. Le repère de la 134 permet de conserver la traînée dans le haut du champ. Les 36 premières poses nécessitent une rotation proche de 180°. Sur les 147 autres poses comparées à la référence, la médiane des écarts médians est de 0,34 pixel du capteur, avec 441 à 516 correspondances de contrôle par pose.

**Méthode exploratoire distincte du futur moteur.** Sans dark ni flat. Un échantillon RVB par bloc Bayer de 2 × 2 pixels, interpolation bilinéaire, recentrage par médiane de canal et mise à l’échelle sur des étoiles communes. À partir de 12 contributions, écarter les luminances s’écartant de la médiane de plus de 3,5 fois la dispersion robuste (1,4826 fois l’écart absolu médian, plancher de 6 unités). Faire la moyenne à poids égaux des contributions restantes. Mesurer avant éclaircissement. Le prototype montre des extraits du champ de référence. Aucun FITS final, aucun changement de l’application. Les images de la maquette autonome restent sur le volume de travail.

- **Fond.** Sur 90 × 90 pixels de travail, l’écart absolu médian de luminance passe de 15,85 à 4,44 unités. La mesure inclut les variations du ciel et les étoiles.
- **Étoiles.** Le rayon quadratique médian du cœur augmente légèrement dans les trois extraits. Il passe de 1,95 à 2,07 pixels de travail au centre sur cinq étoiles, de 1,45 à 1,53 en haut à gauche sur vingt et de 1,81 à 1,84 en bas à droite sur quatorze. Ces petits groupes ne décrivent pas tout le champ.
- **Traînée.** Sur les 633 échantillons rejetés de la pose 134 dans l’extrait de 560 × 230 pixels, 502 sont à moins de quatre pixels du segment estimé. Par colonne, comparer la médiane à moins de deux pixels du tracé à celle des bandes distantes de sept à douze pixels. La médiane de ces différences passe de 81,02 à 0,17 unité. Cela ne démontre ni l’effacement complet de la trace ni l’effet isolé du rejet par rapport à la moyenne seule.

### Maquette 27 · Prêt à empiler

**Version 3 « La pile » validée le 22 décembre 2026.** Trois versions du récapitulatif, avec les images d’AE Aurigae. L’empilement se lit comme une recette : la pile de poses, moins les darks, divisée par les flats, donne l’image. Un flat manquant laisse un emplacement vide en pointillés. La pose écartée est posée à côté de la pile. L’action principale rejoint le contenu. « Ton image » est une évocation floutée, pas un aperçu du résultat.

**Livré et installé le 22 décembre 2026.** Code dans `app/src/ui/stack-pile.ts`. Un vide sépare les nuits dans la pile, et chaque nuit traitée à part donne sa propre image. Les poses moins nettes portent une tranche orange. Leur signalement, avec « N’empiler que les poses nettes », se place au-dessus de la pile pour rester visible dans une petite fenêtre. Chaque alerte se lit sous la calibration concernée. « Voir » ouvre le détail d’un élément. Les vignettes viennent des fichiers importés (`stack_tile`), une à la fois. Au-delà de 50 poses, la pile en montre 50, réparties sur toute la série.

### Maquette 28 · Ton image se forme

**Validée, livrée et installée le 22 décembre 2026.** Écran de calcul, dans la continuité de la pile. Les cartes éparpillées s’alignent, s’allument une à une quand l’alignement leur est appliqué, puis se réunissent en une seule image. À droite, un aperçu provisoire montre le grain qui baisse. Le journal affiche ses dernières lignes en direct, avec un repère qui bat à chaque message reçu du moteur et une barre par opération. Sans message récent, l’écran l’indique au lieu de simuler une activité.

**Vocabulaire.** Quatre étapes affichées : Calibration, Alignement, Empilement, Vérification. « Projection » disparaît de l’écran. L’usage courant, dont la [documentation française de Siril](https://siril.readthedocs.io/fr/stable/preprocessing/registration.html), range le calcul de la transformation et son application sous « Alignement ». Dans le journal : « Alignement · calcul », puis « Alignement · application ».

**Données de l’essai.** Moyenne pondérée des 49 poses, calculée hors de l’application à partir des alignements du bilan réel, en demi-résolution, avec le dark et sans rejet. Grain mesuré ÷ 6,2 par rapport à une pose médiane de cette zone. Le bilan de l’application donne ÷ 6,7 dans sa propre zone. Les durées par opération de la maquette sont simulées, pour un total proche des 5 min 15 s réelles.

**Dans le moteur.** `crates/hp-stack/src/live.rs` calcule les vues sur une zone centrale réduite : une brute avec ses étoiles repérées, la moyenne provisoire des poses alignées, puis la même zone du résultat. Une vue qui échoue n’arrête pas le calcul. Sur les 49 poses d’AE Aurigae, FITS et master identiques au bit près avec et sans vues, 0,8 s de calcul en plus sur 94,7 s et 35 Mo de mémoire (mesure faite avant les corrections de relecture). Après ces corrections, FITS de nouveau identique sur trois poses d’IC 5070.

**Mesure du grain.** L’écart entre deux moitiés de la pile, où le ciel s’annule, donne le grain de la moyenne. Une mesure prise dans une seule image comptait aussi les étoiles faibles et plafonnait trop tôt. Sur 14 poses simulées, le grain est divisé par 3,7, pour 3,74 attendu. Une pose voilée ou hors de la zone ne fausse ni le grain ni le contraste.

**Écran de calcul.** `app/src/ui/stack-live.ts` traduit les opérations du moteur dans les quatre étapes, calcule le temps restant de l’opération en cours et signale un silence anormal. Fermer l’application pendant un calcul propose de l’interrompre.

**Vérifications.** 33 tests du moteur, 28 d’entrées-sorties, 68 de l’application, 116 d’interface. Parcours natifs dans le bundle signé, avec passage à l’étape 1 : 28 poses simulées sur deux nuits, réunies puis séparées, et six brutes réelles d’IC 5070. Deux relectures, une trentaine de défauts confirmés et corrigés. Le comportement d’Échap propre à Windows est vérifié dans Chromium, pas dans l’application sous Windows.

**Séries réelles.** Essais sur des copies, originaux intacts. AE Aurigae, 49 poses, FITS identique à la référence, contrôlé de nouveau après installation. NGC 6960, 53 poses et 30 darks, puis avec 30 flats et 30 dark-flats. Grain ÷ 7 affiché pendant le calcul, comme annoncé avant. La vignette des vrais flats est claire et laisse voir les poussières.

**Constat sur NGC 6960.** Les flats n’ont pas de filtre dans leur en-tête. Il faut l’indiquer à l’étape « Identifier les images » pour qu’ils soient reliés. Leurs dark-flats de 3,4 s ont environ 6 °C d’écart avec eux, ce qui a conduit à la décision suivante.

### Dark-flats courts · 22 décembre 2026

**Décision d’Arnaud.** Ignorer l’écart de température des dark-flats de quelques secondes, avec un réglage dans l’application. La limite de 3 °C reste pour les darks des brutes.

- **Règle.** Jusqu’à 10 s de pose, la température des dark-flats ne compte pas, même absente de l’en-tête. À choix égal, le lot le plus proche en date est relié. « Voir » indique l’écart ignoré.
- **Réglage.** Réglages → Empilement, de 0 à 60 s. Avec 0, la température compte toujours. Les propositions suivent à la fermeture des Réglages. Un choix fait à la main n’est jamais remplacé. Les Réglages s’ouvrent aussi au-dessus de l’empilement, sauf pendant un calcul.
- **Origine des 10 s.** Estimation sur 20 darks de 300 s, 20 dark-flats et 20 flats de NGC 6960 (ASI294, 11,7 millions de pixels), en supposant que le signal thermique double tous les 6 °C. Pour 6 °C d’écart :

| Durée du flat | Erreur médiane, en % du flat | Pixels dont l’erreur dépasse 1 % |
|---|---|---|
| 3,4 s | 0,00005 | 46 |
| 10 s | 0,00015 | 116 |
| 30 s | 0,0005 | 254 |
| 120 s | 0,002 | 3 708 |

Ces valeurs concernent une caméra refroidie et des flats bien exposés. Un écart plus grand ou un capteur plus chaud augmente l’erreur.

## Bloc 9 · Deux projets indépendants

**Décision du 21 décembre 2026.** Le projet d’empilement et le projet de post-traitement s’ouvrent et s’enregistrent séparément. Un lien facultatif permet de retrouver l’empilement qui a produit l’image utilisée pour le traitement.

**Fonctionnement proposé**

- Le projet d’empilement conserve les références aux acquisitions et aux masters, le graphe, les sélections, les réglages, le bilan et la référence au FITS linéaire produit. Si un disque est absent, permettre de consulter les décisions et de retrouver les fichiers nécessaires avant un nouveau calcul.
- Depuis le bilan, « Poursuivre le traitement » ouvre le résultat à l’étape 1, « Enregistrer le FITS » permet de l’utiliser séparément et « Revoir l’empilement » ramène au graphe.
- Le [projet de post-traitement autonome](lots/LOT-18.md) conserve ses pixels et ses réglages. Il doit se rouvrir même si le projet d’empilement, le FITS externe ou le disque des acquisitions sont indisponibles. L’ouverture directe d’une image reste possible.
- Le lien identifie le projet d’origine et la version précise du résultat. Si une nouvelle intégration est disponible, proposer de démarrer un nouveau traitement lié à cette version. Préserver le traitement précédent et ses exports. Un lien rompu peut être rétabli ou retiré sans modifier les pixels.

**Cas de contrôle.** Traiter IC 5070 après deux nuits, puis ajouter une troisième nuit au projet d’empilement. Vérifier que le premier traitement se rouvre à l’identique, y compris disque des acquisitions déconnecté. Le nouveau résultat peut alimenter un second traitement indépendant, relié au même projet d’empilement.

### Maquette 24 · De l’empilement au traitement

**Présentation validée le 21 décembre 2026.** Depuis le bilan, ouvrir directement l’étape 1 du traitement. Une ligne « Empilement d’origine » permet de retrouver la version utilisée, revoir son bilan ou retirer le lien. Si une nouvelle intégration existe, indiquer les poses supplémentaires et proposer de créer un autre traitement. « Mes projets » permet de retrouver chaque traitement et les deux bilans.

**Essai sur NGC 7023.** Le premier résultat regroupe les poses 37 à 148 après le retournement au méridien, soit 112 poses et 5 h 36. Le second reprend les 148 poses de la maquette 23, soit 7 h 24. Deux extraits réels de la même nuit, avec le même cadrage et le même éclaircissement, illustrent le changement de version.

**Contrôles de la maquette.** Après modification de l’identification du premier traitement, ouvrir le second et retrouver séparément les deux images et les réglages. Essayer aussi une déconnexion, le retrait du lien et son rétablissement. Les états restent en mémoire dans la maquette. Le disque, le lien et les opérations sur les projets sont simulés. Le contrôle sur trois nuits d’IC 5070 et la réouverture depuis les fichiers restent à réaliser lors de l’implémentation.
