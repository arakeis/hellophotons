# Poussières sur une image empilée

Étude locale du 22 décembre 2026. Le réseau classe les formes et un calcul séparé estime la correction. Le seul fichier astronomique requis à l’usage est l’empilement linéaire. Les brutes et les flats servent à vérifier le résultat au laboratoire.

**V3 expérimentale du 22 décembre 2026.** Les deux réseaux de la V2 sont inchangés. La sélection examine les anneaux faibles sur douze secteurs et écarte certaines structures colorées. Un mode facultatif vise les taches diffuses. Le score classe les propositions. Vérifier les zones avant toute application. Une image seule ne permet pas de garantir une calibration photométrique.

## Application autonome

Sur Mac Apple Silicon, ouvrir le paquet `Poussieres.app` et y déposer un FITS. Consulter le [guide de prise en main](LIRE-MOI.txt) et la [proposition pour HelloPhotons](INTEGRATION.md). L’application utilise le même moteur V3 que la commande ci-dessous. Elle accepte également les FITS entiers de 16 ou 32 bits et les convertit en flottants pour la copie. Une seule image mono ou RVB, au moins 180 pixels par côté, avec un fond positif. Les brutes Bayer sont refusées. Choisir soi-même un empilement encore linéaire.

La liste est cochée à l’ouverture. Décocher les erreurs, compléter par des clics et comparer avant de sauvegarder. La vue « Fond de ciel » met en évidence les variations locales sur le vert ou l’image mono. Seuls les pixels linéaires servent à l’export. Le FITS de sortie est créé à un nouvel emplacement puis relu pour vérifier ses sommes de contrôle.

Pour lancer la fenêtre depuis les sources, dans ce dossier avec Python 3.12 sur macOS Apple Silicon.

```sh
python3.12 -m venv .venv
.venv/bin/python -m pip install -r requirements-app.txt
.venv/bin/python desktop.py
# Ou ouvrir directement un fichier
.venv/bin/python desktop.py image.fits
.venv/bin/python -m unittest -q test_model test_session
```

Pour reconstruire le paquet Mac dans un répertoire temporaire, depuis le même environnement.

```sh
.venv/bin/python -m pip install -r requirements-build.txt
dest="$(mktemp -d)"
.venv/bin/python -m PyInstaller --distpath "$dest/dist" --workpath "$dest/build" Poussieres.spec
open "$dest/dist/Poussieres.app"
```

Le paquet inclut les poids des deux réseaux. Il fonctionne hors ligne sans installer Python. La version d’essai est signée localement et sans notarisation Apple. Les autres plateformes restent à tester.

## Essayer le modèle en ligne de commande

Python 3.12 testé sur Mac arm64. Exécuter dans le dossier décompressé. Le calcul se fait sur le processeur, hors ligne une fois les dépendances installées. Aucun besoin de HelloPhotons, de GPU ou de réentraînement.

```sh
python3.12 -m venv .venv
.venv/bin/python -m pip install -r requirements.txt
.venv/bin/python dust.py image.fits
.venv/bin/python dust.py image.fits --mode residual
```

La V3 est sélectionnée par défaut. Les options `--model v1` et `--model v2` permettent de reproduire les essais précédents. **Les numéros de sélection changent entre les modèles.** Relancer la détection sur le fichier avec le modèle et le mode choisis avant de reprendre une sélection.

Utiliser un FITS flottant, mono ou RVB, à une seule image, avec un fond de ciel positif, avant retrait du gradient et étirement. Le mode par défaut cherche les ombres d’un flat absent. Le mode `residual` inclut les anneaux clairs possibles après un mauvais flat. Les coordonnées commencent à zéro, dans l’ordre des lignes du tableau FITS. Les rayons sont en pixels. Une liste vide signifie que le détecteur s’abstient.

Avec la V3, ajouter `--diffuse` pour chercher aussi les grandes ombres presque pleines. Associer cette option à `--mode residual` pour inclure les surcorrections claires. Cette recherche expérimentale risque de confondre une structure du ciel avec une poussière. Reprendre exactement les mêmes options lors de la sélection.

La commande suivante illustre une sélection de deux propositions. Les identifiants sont propres au fichier et au mode choisis. Employer exactement les mêmes fichier, version et mode pour relire puis appliquer une sélection.

```sh
.venv/bin/python dust.py image.fits --mode residual --accept 1 2 --output essai.fits
```

Aucune écriture du FITS sans sélection et nouveau chemin. Le programme refuse d’écraser un fichier existant. Les identifiants, centres et rayons utiles se retrouvent dans le rapport JSON. Les centres et rayons appliqués sont inscrits dans HISTORY. Aucun appel réseau dans le moteur. La prise en charge du XISF et le branchement dans HelloPhotons restent à réaliser.

## Guider la détection par des croix

La détection automatique reste active. En V3, répéter `--point X Y` pour indiquer les centres approximatifs. Les coordonnées commencent à zéro dans le tableau FITS. Tenir compte du retournement vertical éventuel de la visionneuse. Les croix sont des coordonnées séparées, jamais dessinées sur les pixels d’entrée.

```sh
.venv/bin/python dust.py image.fits --point 540 780 --point 1320 936
```

Avec des croix, le JSON contient les propositions dans `candidates` et les réponses dans `points`, dans l’ordre des clics. Les identifiants automatiques restent les mêmes. Une croix peut ajouter une proposition (`added`), désigner une zone existante (`matched`), signaler un recouvrement (`overlap`) ou rester sans confirmation (`unconfirmed`). Seul `--accept` accompagné de `--output` applique les corrections. Répéter alors les mêmes croix dans le même ordre. En Python, utiliser `dust.inspect_image(chemin, "missing", points=[(540, 780), (1320, 936)])`.

Le modèle explore quatorze rayons de 30 à 240 pixels. Il déplace le centre au maximum de 40 % du rayon, dans la limite de 30 pixels. Il cherche une couronne continue avec les deux réseaux et vérifie la cohérence des couleurs. Si trois traces automatiques ou davantage ont le même rayon et le même signe, leur profil médian fournit une seconde façon de confirmer une trace faible. Dans ce cas, le profil est testé sur 24 axes. Les propositions issues de clics ne servent jamais à former ce profil. Les clics visent les anneaux. L’option `--diffuse` étend seulement la sélection automatique.

Un clic peut tomber sur une étoile ou un filament. Le modèle peut se tromper ou s’abstenir. Contrôler le signe, la taille et la zone avant application. Le mode guidé a été mis au point sur un champ réel et reste expérimental. Les essais publics automatiques ci-dessous n’emploient aucune croix.

## Comment la V3 choisit les zones

1. Réduire les pics stellaires sur une copie de mesure par blocs de 6 pixels de côté. Rechercher disques et couronnes à sept rayons de 30 à 240 pixels. Éviter les bords dépourvus de références.
2. Comparer 48 directions sur 20 cercles. La moyenne de deux points opposés atténue une pente du ciel. Résumer profil, dispersion et pente radiale en 84 valeurs.
3. Classer chaque proposition avec un petit réseau de 3 155 paramètres, deux couches de 32 et 12 neurones et trois sorties (fond, ombre, anneau clair). Les poids et la normalisation se trouvent dans `dust-v0.npz`. Le jeu d’apprentissage contient 17 612 exemples, dont des zones sans défaut ajouté. Certains fonds peuvent déjà contenir des défauts.
4. Dérouler le voisinage en deux cartes de 20 × 24 valeurs. L’une garde les structures du ciel après correction de la pente, l’autre regroupe les directions opposées. Un anneau complet ressemble à une bande continue. Le réseau convolutionnel à trois couches examine si la forme se poursuit autour du centre. Ses 2 853 paramètres se trouvent dans `context-v2.npz`. Le moteur complet utilise 6 008 paramètres et deux fichiers de poids de 28 530 octets au total.
5. Contrôler l’accord entre secteurs et couleurs. Les taches pleines doivent obtenir deux scores élevés. Si le creux annulaire est peu marqué, comparer le centre au ciel proche puis au ciel jusqu’à quatre rayons. Cette mesure évite de confondre le centre clair d’un grand anneau sombre avec une petite tache claire. Écarter les propositions sans assez de références. Pour éviter les doubles corrections, ne conserver qu’une proposition sur deux zones en recouvrement. En monochrome, le contrôle entre couleurs n’apporte aucune information.
6. Pour les anneaux faibles, abaisser le seuil de recherche de 0,002 à 0,0012 en logarithme. Une seconde lecture exige le bon signe sur au moins 22 des 24 paires opposées et un relief dans au moins 11 des 12 secteurs. Ces candidats passent après ceux de la sélection initiale. En mode `--diffuse`, tester aussi les centres peu creusés de rayon supérieur ou égal à 60 pixels avec deux scores élevés et un accord sur au moins 95 % des directions.
7. Une fois les doublons éliminés, comparer les différences entre canaux sur l’empreinte et à l’extérieur. Une variation de couleur persistante face aux fluctuations entre directions est un motif d’abstention. Cette règle peut aussi écarter des poussières réelles.
8. Mesurer un profil radial de transmission sur le ciel. Limiter sa force à 80 % du profil estimé, après plafonnement à 0,05 en logarithme naturel. Appliquer le même gain progressif aux valeurs d’origine des trois canaux, sans recréer de texture. En dehors de 1,5 rayon, les valeurs restent intactes.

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

La V3 conserve les trois corrections favorables et ne propose plus la zone claire défavorable. Elle ne propose rien sur le témoin avec flats. Ce champ a servi à la mise au point de la sélection.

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

## Suite proposée pour HelloPhotons

Priorité à une série avec vrai flat décalé, à des instruments absents de l’apprentissage et à des images monochromes. La V3 se limite à des propositions individuelles, à contrôler avant application. Conserver un moteur partagé entre l’outil autonome et HelloPhotons, avec une sélection explicite sur le FITS ou XISF linéaire, après recadrage et avant retrait du gradient.
