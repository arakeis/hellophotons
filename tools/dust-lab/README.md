# ByeByeDonut

Correction des traces de poussière sur une image empilée.

Étude locale du 22 décembre 2026. Le réseau classe les formes et un calcul séparé estime la correction. Le seul fichier astronomique requis à l’usage est l’empilement linéaire. Les brutes et les flats servent à vérifier le résultat au laboratoire.

**V4 expérimentale du 22 décembre 2026.** La V4 conserve les deux réseaux et la sélection de la V3. Elle mesure ensuite chaque zone sur les pixels d’origine. La sélection examine les anneaux faibles sur douze secteurs et écarte certaines structures colorées. Un mode facultatif vise les taches diffuses. Le score classe les propositions. Vérifier les zones avant toute application. Une image seule ne permet pas de garantir une calibration photométrique.

## Application autonome

**ByeByeDonut 4.2.** Le [moteur Rust commun](../../crates/hp-dust/src/lib.rs) applique la correction de chaque zone dans l’aperçu autonome, dans l’éditeur intégré et lors du rejeu par HelloPhotons. Python conserve la détection V4 et l’ajustement des profils. La copie autonome utilise les pixels linéaires calculés en mémoire, avec leur précision de travail de 32 ou 64 bits. Les réglages d’affichage restent séparés.

**Partage facultatif.** Si un [serveur de contributions](CONTRIBUTIONS.md) est configuré, la fenêtre propose de partager toute la liste après vérification de la copie ou application dans HelloPhotons. Elle indique la version du modèle et le statut de chaque point. Seul un clic sur **Partager** déclenche l’envoi.

Sur Mac Apple Silicon, ouvrir le paquet `ByeByeDonut.app` et y déposer un FITS ou un XISF de PixInsight. Consulter le [guide de prise en main](LIRE-MOI.txt) et le [guide pour HelloPhotons](INTEGRATION.md). L’application utilise le même moteur V4 que la commande ci-dessous. Elle accepte également les FITS entiers de 16 ou 32 bits et les convertit en flottants pour la copie. Choisir une image linéaire mono, RVB ou Bayer, avec au moins 180 pixels par côté et un fond positif.

**Recherche automatique.** À l’ouverture, l’application cherche simultanément les ombres et les halos clairs. La mesure du contraste local détermine le sens de la correction pour chaque zone, même si les deux types apparaissent sur la même photo. Le bilan décrit les traces repérées sans déduire si un flat a été appliqué.

La liste est cochée à l’ouverture. Le bilan compte toutes les propositions. Le compteur « Zones » indique le nombre de zones cochées sur le total. Décocher les erreurs, compléter par des clics et comparer avant de sauvegarder. Seuls les pixels linéaires servent à l’export. La copie est créée à un nouvel emplacement. L’application relit le bloc de pixels et vérifie sa somme de contrôle avant d’annoncer la réussite.

### Grandes poussières dédoublées en 4.1

Une poussière déplacée entre les poses et le flat peut laisser deux anneaux qui se chevauchent. L’un assombrit le ciel et l’autre l’éclaircit. La recherche automatique les propose ensemble sous le numéro de l’ombre. Le cercle indique son rayon extérieur. Comparer aussi la région voisine du cercle avant de garder la correction. Décocher la zone restitue les deux empreintes. Le mode CLI `missing` exclut cette recherche.

Le module [paired.py](paired.py) complète les réseaux V4 existants. Sur le fond logarithmique à un échantillon par bloc de 6 × 6, six filtres cherchent des réponses de signes opposés à des rayons initiaux compris entre 132 et 336 px. Le calcul ajuste sur les gradients les deux centres, le rayon extérieur, le rayon intérieur, le flou des bords et la profondeur commune. Il vérifie séparément les deux côtés du motif et l’accord entre les canaux. Le score correspond à la plus faible proportion de gradients concordants des deux côtés. Il ne donne pas une probabilité.

Si une empreinte seule avait déjà été repérée au même emplacement et à une échelle comparable, la paire reprend son numéro. Une autre collision ou une empreinte tronquée empêche la correction. Le gain est calculé une seule fois à partir de la différence des deux profils logarithmiques. Tout recadrage modifie les coordonnées. Le réglage manuel conserve le décalage entre les centres.

**Essai de développement sur NGC 6960.** Sur les 53 poses avec décalage simulé du flat décrit plus bas, les trois petites zones sont conservées. La quatrième a un rayon extérieur de 228,9 px et un rayon intérieur de 88,1 px. Le décalage estimé vaut (+131,4, +68,2) px pour un déplacement injecté de (+144, +72) px. Dans un disque fixe de rayon 340 px centré en (2460, 2000), la moyenne absolue du logarithme du rapport RVB à la référence passe de 0,781 % à 0,186 % après retrait de la même pente locale ajustée entre 400 et 540 px. Avec un fond quadratique, elle passe de 0,781 % à 0,192 %. La référence ne sert qu’à l’évaluation. Les deux autres versions de ce champ (sans flat et avec flat aligné) ne déclenchent aucune paire. Ces essais ne mesurent pas la fiabilité sur des déplacements réels ou des anneaux très déformés.

### Doser la correction

Clique sur un point coché ou marque une croix, puis ajuste **Intensité**. À 100 %, le moteur utilise sa proposition. Le maximum dépend du plafond de gain du profil. **Garder la correction** valide le résultat du point. **Rétablir** revient à la proposition pour le cercle courant. Dans **Réglages fins**, on peut préciser le sens, les rayons et la douceur des bords d’une zone simple. Une paire ombre et halo conserve une intensité commune.

Si la mesure échoue, [tuning.py](tuning.py) propose une couronne ou un disque à partir du contraste local sur la vue logarithmique du canal vert ou mono avant correction. En l’absence de contraste fiable, le réglage de départ reste faible (0,015 en logarithme) et porte un score nul. Vérifie le résultat sur le ciel et les nébulosités avant de le garder. Les contraintes de rayon, de bord, de superposition et de gain restent actives. Les brouillons modifient seulement l’aperçu. Le projet conserve les gestes validés et le profil final du moteur Rust.

### Marquer plusieurs donuts

Active **＋ Marquer un donut**, puis clique au centre de chaque anneau manqué. Si la dernière recherche au clic a échoué, sa croix devient le premier repère. La liste **Points** rassemble les détections automatiques (cadre de visée) et les ajouts manuels (main). Les croix gardent leur lettre A, B, C… sur l’image et dans la liste après mesure. Le point d’interrogation indique un repère **À vérifier**. Une case cochée indique **À corriger** et une case vide **Exclu**. Le rayon proposé démarre à 60 px ou reprend celui de la zone sélectionnée. Le prochain repère reprend le dernier rayon réglé.

Sélectionne une croix dans l’image ou dans la liste. Glisse la croix pour déplacer le centre et le point blanc pour régler le rayon. Au clavier, utilise les flèches pour le centre et **[** ou **]** pour le rayon. Maintiens **Maj** pour avancer de dix pixels. **Entrée** mesure uniquement la couronne désignée sur l’original. Si le profil est confirmé, le point est coché et conserve sa lettre. En cas de refus, le motif apparaît sous la liste et la croix reste modifiable. Une zone déjà présente, même décochée, peut empêcher une mesure qui la recouvre.

**Échap** termine le pointage et conserve les repères. **Retirer** supprime le repère sélectionné. Les repères en attente restent dans cette fenêtre tant que l’image est ouverte. Ils ne modifient aucun pixel et restent exclus du projet, de la copie et du partage.

### Mesure du rayon en V4

Sélectionner une zone pour l’agrandir. **R** indique le rayon extérieur sur le grand axe, en pixels de l’image, quel que soit le zoom. Le contour suit la forme utilisée pour la correction. Les pointillés intérieurs apparaissent dans les réglages fins quand un rayon intérieur est défini. L’épaisseur correspond à la différence des deux rayons. L’aplatissement vaut 1 moins le rapport du petit axe au grand axe. Le dixième de pixel affiché sert au réglage et ne garantit pas la précision de la mesure.

Glisser le point blanc horizontalement pour modifier le rayon, ou cliquer dans la zone pour replacer le centre. La valeur proposée change pendant le geste. **Entrée** remesure la correction sur l’original avec le centre et le rayon choisis. **Échap** annule le geste. **⌘Z** retrouve la mesure précédente. L’orientation et l’aplatissement restent fixes. Après un grand changement de taille, vérifie le libellé de la zone. Le centre clair d’un grand anneau sombre peut avoir été pris pour un petit halo. La fenêtre empêche l’export pendant un réglage. Vérifier la correction avec **C** et masquer les repères avec **H**.

La détection initiale fournit toujours un centre approximatif et un rayon de grille. Le calcul local échantillonne ensuite 80 directions et 78 distances par interpolation sur les pixels d’origine. Il estime en même temps un fond incliné, le contraste, le flou des bords et la géométrie d’une couronne elliptique. Une perte robuste limite l’influence des étoiles. Quand les variations entre directions voisines augmentent, un rappel vers l’estimation de départ limite l’effet du bruit. Le profil de base retient 90 % du contraste ajusté et plafonne à 0,04 en logarithme. Une couronne forte déjà validée par la V3 conserve la mesure directionnelle, reprise dans le repère de l’ellipse.

L’ajustement automatique et les paires ombre-halo restent entre 70 et 140 % du rayon de départ. Pour une zone simple, la poignée permet de choisir un rayon de **21 à 336 px**. Au-delà de la plage initiale ou près d’un bord, le calcul compare le centre, la couronne et le ciel dans 24 secteurs. Au moins 12 secteurs doivent être exploitables et les trois quarts de ceux-ci doivent confirmer le même sens de contraste. Seule la partie visible de l’anneau est corrigée. Une croix manuelle peut se trouver à moins d’un demi-rayon d’un bord si les trois autres bords restent à au moins un rayon du centre. Dans ce cas, un lissage local de 3 % du rayon stabilise la mesure sur les pixels disponibles. Ce lissage ne touche pas les pixels exportés. Les autres zones conservent la marge d’un demi-rayon. Les corrections doivent rester séparées.

Pour une ombre marquée à la main au bord de l’image, si le rayon atteint 60 px et que le profil sature à 0,04, le moteur compare les médianes de la couronne (0,5 à 0,95 rayon) et du ciel extérieur (1,35 à 1,6 rayon). Il renforce la correction seulement si la perte logarithmique dépasse 0,06 dans chaque canal et si les mesures sont cohérentes. Le canal le moins atténué limite le gain commun. Le profil reste plafonné à 0,18 en logarithme. Les anciennes recettes conservent leur gain initial.

Le rapport des axes reste entre 0,75 et 1. Si l’ajustement automatique échoue, **R ≈** signale que le profil de départ est conservé. Un réglage manuel refusé laisse la correction précédente intacte. La couronne mesurée et le support du gain ont des tailles différentes, car la correction s’éteint progressivement au-delà du bord.

Sur NGC 6960 avec flat décalé, les trois propositions initiales de rayon 42 px donnent des rayons extérieurs de 44,1, 39,9 et 37,3 px. Sur les quatre ombres d’IC 443 sans flat, ils valent 46,5, 43,6, 50,0 et 44,5 px. À zones de comparaison fixes (disques initiaux de 1,5 rayon avec pente estimée entre 1,55 et 2 rayons), l’écart moyen absolu en logarithme à la référence avec flat diminue sur six zones sur sept par rapport à la V3. Sur la deuxième ombre d’IC 443, il passe de 0,285 % à 0,287 %. Ces deux champs ont servi à la mise au point. Le résultat ne prédit pas la performance sur de nouvelles images.

### Images avec matrice de Bayer

Ouvrir directement une image FITS ou XISF non dématricée. Le bandeau indique le motif au premier pixel, par exemple « Bayer RGGB ». Les quatre motifs RGGB, GRBG, GBRG et BGGR sont reconnus à partir du champ XISF `ColorFilterArray`, du mot-clé `BAYERPAT` ou d’un motif dans `COLORTYP`. Les décalages `XBAYROFF` et `YBAYROFF` sont pris en compte. Un fichier à trois canaux reste RVB même si son en-tête mentionne encore la matrice du capteur.

Une interpolation bilinéaire fournit les couleurs pour le détecteur et la visionneuse. Les croix restent dans les coordonnées du capteur. Le gain s’applique directement aux photosites de la mosaïque originale. La copie contient un seul plan en virgule flottante, de mêmes dimensions, avec les indications nécessaires à son dématriçage ultérieur. Les photosites hors des zones corrigées gardent leurs valeurs.

Privilégier une image linéaire déjà corrigée du signal électronique. Sur une pose isolée, le bruit peut masquer des anneaux. Utiliser **Fond de ciel** puis pointer leur centre. La correction reste soumise à la confirmation du profil par le détecteur. Une image à un seul plan sans indication de matrice est traitée comme monochrome.

### Examiner les poussières

La barre sous la photo propose trois vues de la même image. La touche **N** alterne entre Couleur et N&B sur un empilement RVB. Une image monochrome s’ouvre directement en N&B. La touche **B** active « Fond de ciel » pour accentuer les variations locales du canal vert ou de l’image mono. Appuyer à nouveau sur **B** ramène à la vue précédente.

Le curseur **Luminosité** va de 40 à 160 %. Cliquer sur le pourcentage pour revenir à 100 %. La vue et la luminosité s’appliquent aux deux côtés de la comparaison (**C**). Les textes et les repères (**H**) restent lisibles. Ces réglages sont conservés pendant la réanalyse et réinitialisés à l’ouverture d’une autre image. Ils ne modifient ni la détection, ni les pixels exportés.

### Fichiers PixInsight

Glisser le fichier `.xisf` dans la fenêtre. La copie proposée porte le suffixe `-corrige.xisf`. Seule la première image est corrigée. Conserver le fichier source accessible jusqu’à la fin de l’export pour recopier les blocs annexes.

- Lecture des XISF 1.0 monolithiques en niveaux de gris ou RVB, échantillons Float32, Float64, UInt8, UInt16 ou UInt32, plans séparés ou canaux entrelacés. Les blocs peuvent être bruts ou compressés par zlib, LZ4, LZ4HC ou Zstandard, avec ou sans brassage d’octets.
- Les flottants gardent leur précision et les valeurs hors de l’intervalle 0 à 1. Les entiers XISF sont ramenés à cet intervalle. Les FITS en unités du capteur conservent leurs valeurs numériques.
- À l’export XISF, les pixels corrigés sont flottants et sans compression. La copie peut être plus volumineuse. Elle conserve les mots-clés utiles, les propriétés de l’image, la solution astrométrique et les éventuelles cartes de rejet, de pente ou de recadrage reconnues. L’ancienne miniature est retirée. Le journal des corrections est ajouté aux entrées HISTORY.
- L’export en FITS conserve l’image et les mots-clés compatibles. Pour conserver les données propres à PixInsight et les cartes annexes, choisir XISF.
- Pour cette version, utiliser une image sans couche alpha, sans décalage de niveau XISF, dont le bloc principal décompressé fait moins de 2 Gio. Si le fichier regroupe plusieurs images indépendantes, enregistrer l’intégration séparément dans PixInsight.

Pour lancer la fenêtre depuis les sources, utiliser ce dossier dans le dépôt complet, avec Python 3.12 et Rust stable. Relancer la commande Cargo après chaque changement de la bibliothèque Rust.

```sh
python3.12 -m venv .venv
.venv/bin/python -m pip install -r requirements-app.txt
cargo build --locked --release -p hp-dust
.venv/bin/python desktop.py
# Ou ouvrir directement un fichier
.venv/bin/python desktop.py image.fits
.venv/bin/python -m unittest -q test_model test_session test_xisf test_bayer test_display test_editor test_geometry test_native
```

Pour reconstruire le paquet Mac dans un répertoire temporaire, depuis le même environnement.

```sh
.venv/bin/python -m pip install -r requirements-build.txt
dest="$(mktemp -d)"
.venv/bin/python -m PyInstaller --distpath "$dest/dist" --workpath "$dest/build" ByeByeDonut.spec
open "$dest/dist/ByeByeDonut.app"
```

PyInstaller compile et embarque la bibliothèque native avec les poids des deux réseaux. Le paquet fonctionne hors ligne sans installation de Python ni de Rust. La version d’essai est signée localement et sans notarisation Apple. Les autres plateformes restent à tester.

## Essayer le modèle en ligne de commande

Python 3.12 testé sur Mac arm64. Exécuter depuis ce dossier. La détection seule peut fonctionner sans la bibliothèque native. Pour corriger une image avec `--accept` ou lancer les tests de correction, exécuter `cargo build --locked --release -p hp-dust` dans le dépôt complet. Le calcul se fait sur le processeur, hors ligne une fois les dépendances installées. Aucun besoin de HelloPhotons, de GPU ou de réentraînement.

```sh
python3.12 -m venv .venv
.venv/bin/python -m pip install -r requirements.txt
.venv/bin/python dust.py image.fits
.venv/bin/python dust.py image.xisf --mode auto
```

La V4 est sélectionnée par défaut. Les options `--model v1`, `--model v2` et `--model v3` permettent de reproduire les essais précédents. **Les numéros de sélection changent entre les modèles.** Relancer la détection sur le fichier avec le modèle et le mode choisis avant de reprendre une sélection.

Utiliser une image FITS ou XISF, mono, RVB ou Bayer, avec un fond de ciel positif, avant retrait du gradient et étirement. Le mode par défaut `auto` recherche les ombres et les halos clairs sur la même image. Chaque zone est classée séparément selon son contraste avec le ciel local. Le mode historique `residual` donne le même résultat. Pour reproduire une ancienne recherche limitée aux ombres, préciser `--mode missing`. Refaire la liste des zones avant de reprendre les numéros d’une ancienne sélection. Les coordonnées commencent à zéro, dans l’ordre des lignes du tableau de pixels. Les rayons sont en pixels. Une liste vide signifie que le détecteur s’abstient.

Avec la V3 ou la V4, ajouter `--diffuse` pour chercher aussi les grandes taches presque pleines de l’un ou l’autre signe. Cette recherche expérimentale risque de confondre une structure du ciel avec une poussière. Reprendre exactement les mêmes options lors de la sélection.

La commande suivante illustre une sélection de deux propositions. Les identifiants sont propres au fichier et au mode choisis. Employer exactement les mêmes fichier, version et mode pour relire puis appliquer une sélection.

```sh
.venv/bin/python dust.py image.xisf --mode auto --accept 1 2 --output essai.xisf
```

Aucune écriture d’image sans sélection et nouveau chemin. Le programme refuse d’écraser un fichier existant. Les identifiants, centres et rayons utiles se retrouvent dans le rapport JSON. Les centres et rayons appliqués sont inscrits dans HISTORY. Aucun appel réseau dans le moteur. HelloPhotons utilise le même éditeur à l’étape 2 bis.

## Guider la détection par des croix

Les croix recherchent aussi bien une ombre qu’un halo clair. L’option « Inclure les taches diffuses » concerne la forme de la trace. Son activation réexamine la dernière croix non confirmée si elle est restée en place. Chaque zone reste désactivable séparément.

En ligne de commande, si la recherche a été limitée aux ombres avec `--mode missing`, une croix sur un halo clair reste `unconfirmed`, avec `reason` égal à `bright`. Relancer avec `--mode auto` et les mêmes coordonnées. Vérifier les nouveaux identifiants avant de sélectionner les zones.

**Recentrer une zone existante.** Sélectionner la zone dans la liste ou cliquer sur son cercle pour l’agrandir. Avec les repères visibles (**H**), cliquer dans le cercle sélectionné pour poser la croix jaune. Les flèches la déplacent d’un pixel, **Maj** et les flèches de dix pixels. **Entrée** mesure le profil au centre exact de la croix. **Échap** annule le placement. Après validation, **⌘Z** rétablit le centre précédent.

Le calcul repart de l’image linéaire d’origine. La zone garde son numéro, son rayon et sa case cochée ou décochée. Les modèles vérifient le nouveau profil sans rechercher de centre voisin. Si le profil est incertain, si le ciel de référence manque ou si une autre correction est trop proche, l’ancienne correction reste en place. Ajuster alors la croix ou annuler avant d’enregistrer. L’historique de la copie indique `recentered` avec les coordonnées retenues. Un halo clair intense peut rester visible après correction, car le gain est limité.

La détection automatique reste active. En V3 ou V4, répéter `--point X Y` pour indiquer les centres approximatifs. Les coordonnées commencent à zéro dans le tableau de pixels. Tenir compte du retournement vertical éventuel de la visionneuse. Les croix sont des coordonnées séparées, jamais dessinées sur les pixels d’entrée.

```sh
.venv/bin/python dust.py image.fits --point 540 780 --point 1320 936
```

Avec des croix, le JSON contient les propositions dans `candidates` et les réponses dans `points`, dans l’ordre des clics. Les identifiants automatiques restent les mêmes. Une croix peut ajouter une proposition (`added`), désigner une zone existante (`matched`), signaler un recouvrement (`overlap`) ou rester sans confirmation (`unconfirmed`). Seul `--accept` accompagné de `--output` applique les corrections. Répéter alors les mêmes croix dans le même ordre. En Python, utiliser `dust.inspect_image(chemin, "missing", points=[(540, 780), (1320, 936)])`.

Pour le pointage, le détecteur explore d’abord quatorze rayons de 30 à 240 pixels. Il déplace le centre au maximum de 40 % du rayon, dans la limite de 30 pixels. Il cherche une couronne continue avec les deux réseaux et vérifie la cohérence des couleurs. Si trois traces automatiques ou davantage ont le même rayon initial et le même signe, leur profil médian fournit une seconde façon de confirmer une trace faible. Dans ce cas, le profil est testé sur 24 axes. Les propositions issues de clics ne servent jamais à former ce profil.

Pour une ombre au centre presque plein, cocher « Inclure les taches diffuses » **avant de cliquer**, ou combiner `--diffuse` et `--point X Y`. La même option active la recherche automatique et la vérification des clics. La vérification guidée teste quatre rayons supplémentaires pour les grandes taches. Les deux réseaux doivent confirmer la forme. Au moins deux canaux en RVB, ou le canal unique en monochrome, doivent confirmer le contraste sur au moins 20 des 24 paires de directions. Une couleur franchement contradictoire entraîne un refus. Un canal incertain réduit la force du gain commun. Le ciel de référence est recherché jusqu’à quatre rayons. Si le bord empêche de réunir dix paires de directions, une seconde mesure va jusqu’à trois rayons.

Une tache retenue apparaît dans la liste et porte la mention « diffuse ». Cliquer sur la ligne puis appuyer sur **C** pour comparer. Si aucune zone n’est ajoutée, les flèches déplacent la croix et **Entrée** relance la mesure. L’export nécessite au moins une zone cochée.

Un clic peut tomber sur une étoile ou un filament. Le modèle peut se tromper ou s’abstenir. Contrôler le signe, la taille et la zone avant application. Le mode guidé a été mis au point sur un champ réel et reste expérimental. Les essais publics automatiques ci-dessous n’emploient aucune croix.

## Comment la V3 choisit les zones

1. Réduire les pics stellaires sur une copie de mesure par blocs de 6 pixels de côté. Rechercher disques et couronnes à sept rayons de 30 à 240 pixels. Éviter les bords dépourvus de références.
2. Comparer 48 directions sur 20 cercles. La moyenne de deux points opposés atténue une pente du ciel. Résumer profil, dispersion et pente radiale en 84 valeurs.
3. Classer chaque proposition avec un petit réseau de 3 155 paramètres, deux couches de 32 et 12 neurones et trois sorties (fond, ombre, anneau clair). Les poids et la normalisation se trouvent dans `dust-v0.npz`. Le jeu d’apprentissage contient 17 612 exemples, dont des zones sans défaut ajouté. Certains fonds peuvent déjà contenir des défauts.
4. Dérouler le voisinage en deux cartes de 20 × 24 valeurs. L’une garde les structures du ciel après correction de la pente, l’autre regroupe les directions opposées. Un anneau complet ressemble à une bande continue. Le réseau convolutionnel à trois couches examine si la forme se poursuit autour du centre. Ses 2 853 paramètres se trouvent dans `context-v2.npz`. Le moteur complet utilise 6 008 paramètres et deux fichiers de poids de 28 530 octets au total.
5. Contrôler l’accord entre secteurs et couleurs. Les taches pleines doivent obtenir deux scores élevés. Si le creux annulaire est peu marqué, comparer le centre au ciel proche puis au ciel jusqu’à quatre rayons. Cette mesure évite de confondre le centre clair d’un grand anneau sombre avec une petite tache claire. Écarter les propositions sans assez de références. Pour éviter les doubles corrections, ne conserver qu’une proposition sur deux zones en recouvrement. En monochrome, le contrôle entre couleurs n’apporte aucune information.
6. Pour les anneaux faibles, abaisser le seuil de recherche de 0,002 à 0,0012 en logarithme. Une seconde lecture exige le bon signe sur au moins 22 des 24 paires opposées et un relief dans au moins 11 des 12 secteurs. Ces candidats passent après ceux de la sélection initiale. En mode `--diffuse`, tester aussi les centres peu creusés de rayon supérieur ou égal à 60 pixels avec deux scores élevés et un accord sur au moins 95 % des directions.
7. Une fois les doublons éliminés, comparer les différences entre canaux sur l’empreinte et à l’extérieur. Une variation de couleur persistante face aux fluctuations entre directions est un motif d’abstention. Cette règle peut aussi écarter des poussières réelles.
8. Mesurer un profil radial de transmission sur le ciel. Le profil de base applique 80 % de l’estimation plafonnée à 0,05 en logarithme naturel, avec une transition vers zéro à 1,45 rayon. Le même facteur multiplie les trois canaux de l’original, sans recréer de texture.

### Anneaux fortement marqués dans ByeByeDonut 3.6

Sur une couronne très marquée, le plafond du profil de base peut conduire à corriger le centre et la couronne avec la même intensité. La V3 examine à nouveau les anneaux continus et isolés dont les secteurs et les couleurs concordent. La mesure repart des médianes de blocs de 6 × 6 pixels de l’original. Le filtre qui atténue les étoiles pour la détection peut élargir les ombres et ne sert donc pas à cette seconde mesure.

Pour chaque canal, estimer la pente du ciel entre 1,75 et 1,95 rayon en écartant les valeurs aberrantes. Combiner les contrastes par leur médiane. Si le pic dépasse 0,05 en logarithme et que le ciel environnant est suffisamment régulier, estimer le profil moyen et ses deux premières harmoniques autour du centre retenu. Elles permettent de suivre un anneau plus fort d’un côté ou légèrement allongé. L’intensité estimée est retenue à 98 %, plafonnée à 0,12 en logarithme et ramenée progressivement à zéro à 1,95 rayon. Au-delà, les pixels restent intacts. Le profil de base est conservé si la mesure échoue ou si la correction étendue empiète sur une autre zone.

L’historique de la copie signale les zones concernées par `directional profile`. La correction modifie aussi le flux des étoiles dans la zone, comme toute multiplication par un gain local. Elle conserve leurs rapports de couleurs. Pour comparer des mesures de flux, il faut une référence calibrée.

Un empilement peut mélanger plusieurs positions d’une même poussière. La transmission estimée est une approximation, surtout si les poses ont subi des décalages de fond ou des rotations. Un signal perdu ou saturé ne peut pas être retrouvé ainsi.

## Vérification sur NGC 6960

Deux empilements du laboratoire utilisent les mêmes 53 premières poses de 300 s sur deux nuits, les mêmes 30 darks, la même pose de référence et le même champ de 4 275 × 2 907 pixels. La 54ᵉ pose lisible est hors du lot historique. Le second calcul emploie aussi 30 flats et 30 dark-flats. Le filtre L Extreme des flats est une hypothèse du plan de test, car leurs en-têtes ne le renseignent pas. Les fichiers sources restent inchangés.

Les deux réseaux ont été entraînés sans cette série. Les règles de filtrage ont été ajustées après observation du premier essai sur ce champ. Ces quatre zones constituent donc un essai de développement. La référence avec flats reste approximative. Les rejets et les poids peuvent varier entre les deux empilements.

| Repère V1 | Centre (x, y) | Rayon | Sans flat | Après essai V1 | Proposition V2 |
| --- | --- | ---: | ---: | ---: | --- |
| 1 | 1 778,5 · 938,5 | 42 px | 0,405 % | 0,177 % | nº 1 |
| 2 | 386,5 · 170,5 | 42 px | 0,257 % | 0,126 % | nº 3 |
| 3 | 2 354,5 · 638,5 | 60 px | 0,190 % | 0,797 % | Écartée, reste à 0,190 % |
| 4 | 2 372,5 · 1 970,5 | 240 px | 0,582 % | 0,423 % | nº 2, avec réserve |

La mesure vaut 100 fois la moyenne des valeurs absolues du logarithme du rapport à la référence, une fois la pente locale retirée. Cette valeur approche un écart relatif en pourcentage pour les petits écarts. La pente est estimée entre 1,55 et 2 rayons sur l’image initiale, puis conservée avant et après. La mesure porte sur les trois canaux jusqu’à 1,5 rayon. Un fond quadratique confirme le sens des quatre variations mais change fortement l’estimation de la zone 4 (gain de 72 % au lieu de 27 %). La photométrie sur des poussières réelles reste à vérifier.

Sur cette série uniquement, la sélection V2 complète reproduit bit à bit les pixels du FITS corrigé en sélectionnant les repères V1 1, 2 et 4. En mode `residual`, la V2 propose encore une zone claire sur le résultat avec flats, en (1 820,5 · 2 084,5). Sa nature reste inconnue. Aucune correction de cette zone n’a été appliquée.

`python compare.py sans.fits avec.fits` refait ces mesures sur deux fichiers RVB déjà alignés. Les lignes de `stats` correspondent au fond plan puis au fond quadratique. Chaque ligne donne l’erreur initiale, l’erreur finale et la réduction relative. Le contrôle de la copie FITS avec les zones 1, 2 et 4 a confirmé 305 664 positions modifiées, aucune hors sélection. Les sommes de contrôle FITS ont été relues.

## Essai avec un décalage simulé du flat

Sur les mêmes 53 poses, une copie du master flat a servi à provoquer un défaut connu. Après regroupement de la matrice RGGB par blocs de 2 × 2, la composante intermédiaire du logarithme du flat a été déplacée de 144 pixels vers la droite et de 72 lignes vers le bas. La tendance générale du vignettage et les plus petits détails sont restés en place. Ce procédé déplace aussi d’autres structures de taille comparable aux poussières. Le moteur d’empilement a repris les mêmes poses, le même master dark, le même champ et la même référence. Le modèle a été utilisé sans changer les poids ni les seuils.

Le mode `residual` de la V2 propose quatre zones. Face à l’empilement avec le flat initial, les erreurs locales des deux ombres diminuent de 60 % et 61 %. Celle de l’anneau clair situé en (530,5 · 236,5) diminue de 50 %. L’autre trace claire, en (1 820,5 · 2 084,5), est déjà proposée sur la référence. La traiter augmente l’écart de 0,048 % à 0,690 %. Il faut l’écarter. Le témoin V1 propose huit zones, dont quatre aggravations. Ces mesures portent sur les propositions du moteur et ne comptent pas toutes les poussières manquées.

La commande `python compare.py decale.fits reference.fits --mode residual` évalue ces propositions sur des empilements déjà alignés. Ce contrôle simule un défaut de calibration sur de vraies images. Une série acquise avec une poussière qui a vraiment bougé reste à étudier.

La V3 conserve les trois corrections favorables et ne propose plus la zone claire défavorable. Le contrôle en mode `auto` retrouve deux ombres et un halo clair. Avec seulement les zones 2 et 3 cochées, la copie FITS contient 34 980 valeurs éclaircies et 34 956 valeurs atténuées sur les trois canaux. Décocher les deux restitue les pixels d’origine. Elle ne propose rien sur le témoin avec flats. Ce champ a servi à la mise au point de la sélection.

## Essais de développement

Les défauts sont ajoutés aux cartes de mesure réduites issues de vrais champs. Les règles de la V2 ont été ajustées sur ces essais, dont un premier passage qui aggravait 19 cas sur les 256 anneaux. Le contrôle du ciel lointain a corrigé ce problème dans ce corpus. Les résultats caractérisent toute la chaîne de sélection, y compris les règles de géométrie, et ne mesurent pas isolément le bénéfice du CNN.

| Cas | V1 localisés | V2 localisés | V3 localisés | Aggravations V1 / V2 / V3 |
| --- | ---: | ---: | ---: | ---: |
| 256 anneaux simulés sur M45 et NGC 281 | 199 | 223 | 224 | 8 / 0 / 0 |
| 208 injections de profils de Palomar sur M16 et NGC 7000 | 15 | 114 | 113 | 0 / 0 / 0 |

Les 64 positions du premier essai reçoivent chacune quatre injections séparées, claires et sombres à 1 % et 3 %. Les 26 profils de Palomar sont surtout des taches pleines. Pour ces profils, quatre autres corrections V2 et six en V3 diminuent l’erreur tout en manquant le critère de localisation. Sur les cas localisés, les réductions médianes de l’erreur sont respectivement de 69,8 % et 73,8 % en V2. Les données portent sur quelques champs avec plusieurs variantes par position.

La localisation requiert le bon signe, une erreur de centre inférieure au demi-rayon et un rayon compris entre 50 % et 160 % du rayon injecté. L’erreur cumule les écarts absolus de transmission sur tout l’extrait, corrections hors cible comprises.

## IC 1805, contrôle initial des V1 et V2 puis développement de la V3

Les modèles V1 et V2 et leurs seuils ont été figés avant le contrôle sur [IC 1805 de Nocturne](https://nocturneastro.com/sample-data.html), 331 poses de 10 s. Le test ajoute sur une copie du FITS RVB pleine résolution 60 anneaux clairs ou sombres, de rayons et d’étalements différents. Chaque empreinte combine 15 décalages d’un disque évidé. Le FITS original constitue la référence. Le premier calcul des statistiques sur les bords a été corrigé pour mesurer 60 cellules disjointes couvrant tout le champ. La sélection V3 a été ajustée sur les échecs de la V2 dans ce champ.

| Contraste nominal | V1 | V2 | V3 |
| --- | ---: | ---: | ---: |
| 0,5 % | 7 sur 20 | 10 sur 20 | 18 sur 20 |
| 1 % | 16 sur 20 | 19 sur 20 | 20 sur 20 |
| 3 % | 17 sur 20 | 20 sur 20 | 20 sur 20 |
| Ensemble | 40 sur 60 | 49 sur 60 | 58 sur 60 |

Le mode `residual` examine les deux signes. La V2 conserve les 40 succès de la V1, en ajoute neuf et laisse les onze autres zones intactes. La V1 aggravait une zone. Sur ce seul champ, aucune proposition V2 supplémentaire et aucune détection des deux versions avant injection. La somme des erreurs relatives absolues de tous les pixels diminue de 54,3 % en V1, de 65,5 % en V2 et de 68,5 % en V3. Les 58 localisations V3 réduisent toutes l’écart. Aucune autre proposition en V3.

Sur 176 pics stellaires touchés par l’injection, l’écart médian au flux avant injection est de 1,83 % sans correction, 1,10 % en V1 et 1,04 % en V2. Le 90ᵉ centile reste à 5,41 % en V2. Mesure sur le canal vert, rayon de 6 pixels et ciel médian entre 9 et 13 pixels. Ce test n’établit pas une précision photométrique générale.

## Contrôle réservé sur M31

Le détecteur V3 par défaut a été figé avant ce contrôle sur [M31 de Nocturne](https://nocturneastro.com/sample-data.html), 302 poses de 10 s. Le premier calcul a rencontré une cellule du bord entièrement à zéro. Le protocole corrigé tire 48 cellules de 700 × 700 pixels entièrement couvertes avant d’assigner les contrastes. Les mêmes défauts simulés sont évalués en V2 et V3. L’erreur globale porte sur tous les pixels finis et positifs de la référence, y compris hors des cellules tirées.

| Contraste nominal | V2 | V3 |
| --- | ---: | ---: |
| 0,3 % | 0 sur 12 | 7 sur 12 |
| 0,5 % | 8 sur 12 | 11 sur 12 |
| 1 % | 10 sur 12 | 11 sur 12 |
| 3 % | 11 sur 12 | 11 sur 12 |
| Ensemble | 29 sur 48 | 40 sur 48 |

Aucune proposition sur le champ original, aucune proposition hors cible après injection, aucune cellule aggravée. L’erreur globale diminue de 59,0 % en V2 et 62,9 % en V3. Sur 803 pics, l’écart médian au flux passe de 3,10 % à 1,82 % en V2 et 1,57 % en V3. Le 90ᵉ centile se dégrade légèrement de la V2 à la V3, de 12,30 % à 12,43 %. Un seul champ ne suffit pas pour estimer le taux de fausses alertes sur d’autres instruments. Ces chiffres concernent le mode `residual` sans l’option `--diffuse`.

## Reproduire les essais publics

Les huit empilements sont téléchargeables chez [Nocturne](https://nocturneastro.com/sample-data.html). Les noms et les empreintes SHA-256 sont dans `nocturne.json`. Placer les FITS dans une copie de travail du dossier. Les tests emploient les poids fournis. Le réentraînement facultatif écrit `apprentissage.npz` séparément et crée deux caches M8 et SH2. Lancer les scripts dans ce dossier.

```sh
.venv/bin/python -m unittest -v test_model
.venv/bin/python test_anneaux.py --model v1
.venv/bin/python test_anneaux.py --model v2
.venv/bin/python test_anneaux.py --model v3
.venv/bin/python test_profils.py --model v1
.venv/bin/python test_profils.py --model v2
.venv/bin/python test_profils.py --model v3
.venv/bin/python test_fits.py IC1805_drizzle_331x10s_55min.fits
.venv/bin/python test_fits.py M31_302x10s_50min.fits
.venv/bin/python -m pip install scikit-learn==1.5.2
.venv/bin/python train.py
.venv/bin/python -m pip install torch==2.5.1
.venv/bin/python train_context.py . nouvel-entrainement.npz
```

Les deux dernières installations servent uniquement à l’entraînement. Le réseau de contexte utilise 8 343 exemples positifs sur 17 612 et 15 passages sur le corpus. Les données réelles non annotées sont des négatifs présumés. Deux entraînements locaux ont reproduit le même fichier de poids. L’écart absolu maximal entre PyTorch et NumPy sur 256 exemples d’export vaut 0,00000138 au plus. Les tests vérifient la pente, la périodicité des convolutions, le rejet des centres inversés, le champ uniforme et l’application locale. L’estimation de la pente par médianes sur deux axes peut varier légèrement selon l’orientation. Les versions des bibliothèques et les calculs flottants peuvent faire varier ces résultats sur une autre machine.

### Provenance des données

Les sources suivantes sont sous [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Les mesures et transformations sont propres à cette étude.

- [Nocturne](https://nocturneastro.com/sample-data.html), empilements Seestar. M8 et Sh2-108 pour l’apprentissage, M16, NGC 7000, M45 et NGC 281 pour les essais de développement, IC 1805 pour le contrôle initial puis la mise au point de la V3, M31 pour le contrôle réservé de la V3. Extraction de cartes de fond, ajout de défauts et de contre-exemples.
- [Peter Sloan, University of Bath, 2023](https://doi.org/10.15125/BATH-01225), série M51. Quatre flats de Flats.zip (Blue 001, Green 002, Luminance 003 et 014). La partie Bath de `profils.npz` contient 280 profils candidats obtenus par normalisation, combinaison médiane, mesure radiale et sélection automatique. Ils ne constituent pas 280 poussières certifiées.
- [Erik Tollerud et Matthew Craig, Palomar](https://doi.org/10.5281/zenodo.3254683), Large Field Camera, puce 0. Trois flats g′, images 014 à 016, zone de lecture excédentaire écartée. La partie Palomar de `profils.npz` contient 26 profils normalisés réservés aux essais.

## ByeByeDonut dans HelloPhotons

L’étape facultative **2 bis · ByeByeDonut** ouvre le même éditeur après le recadrage. Le bouton **Appliquer à HelloPhotons** transmet les zones cochées au projet. L’application autonome conserve son bouton **Enregistrer une copie**. Voir le [parcours et la construction](INTEGRATION.md).

Pour les prochaines validations, privilégier les séries avec un vrai flat décalé, les instruments absents de l’apprentissage et les images monochromes.
