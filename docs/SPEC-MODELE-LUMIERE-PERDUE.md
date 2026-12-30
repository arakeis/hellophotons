# Modèle de lumière perdue

Spec du 26 décembre 2026. **Acceptée par Arnaud**, qui valide ensuite chaque étape. Les seuils, les tailles et les répartitions ci-dessous sont des propositions.

But : trouver et neutraliser les poussières sans flat, de façon fiable et rapide. À terme, fabriquer un flat synthétique (poussières et vignetage) pendant l’empilement.

## Pourquoi changer

Le modèle V4 essaie des cercles de huit tailles, les classe avec deux petits réseaux, puis applique une suite de seuils.

- Il a appris sur deux ciels, M8 et Sh2-108, et sur les poussières d’un seul instrument.
- Une forme imprévue demande une nouvelle règle. La taille de 204 px, ajoutée le 26 décembre, en est un exemple.
- La détection et la correction sont deux calculs séparés. Une poussière peut être bien trouvée et mal corrigée.

## Ce que le modèle calcule

L’image vaut `I = T × (ciel + objet)`. `T` est la part de lumière qui arrive au capteur : 1 partout sans défaut, 0,98 sous une poussière qui en retire 2 %.

En logarithme, la multiplication devient une addition. Le réseau cherche `log T`.

| | |
| --- | --- |
| **Entrée** | l’image linéaire réduite par blocs de 6 px, en logarithme, un ou trois canaux |
| **Sortie 1** | la carte des poussières, avec son signe (ombre ou halo laissé par un flat) |
| **Sortie 2** | la carte du vignetage, très lisse |
| **Sortie 3** | l’incertitude en chaque point |

La sortie 2 sert d’abord à empêcher le modèle de prendre le vignetage pour une poussière. Elle n’est pas appliquée à l’étape 2 bis : sur une seule image, vignetage et gradient du ciel se confondent.

La même carte `T` sert aux trois couleurs. L’accord entre canaux aide à écarter les nébuleuses, sans seuil fixe.

### Du calcul à l’écran

L’utilisateur garde ses points à cocher. Chaque tache de la carte devient un point, avec son contour réel. Un point incertain arrive décoché. Le parcours de l’étape 2 bis ne change pas. Toute évolution de l’écran passera par une maquette.

La recette devra enregistrer la carte corrigée de chaque point, donc un nouveau format. Les recettes actuelles restent rejouées par le code actuel.

## Le réseau

Un réseau convolutif en U : il réduit l’image par paliers pour voir large, puis revient au détail. Il voit à la fois une poussière de 30 px et un anneau de 500 px de diamètre, sans liste de tailles.

- Taille visée : moins de 500 000 paramètres, soit environ 2 Mo.
- Calcul dans HelloPhotons : en Rust, sur le processeur, sans bibliothèque d’IA ajoutée. PyTorch sert à l’entraînement seulement.
- On part de la version la plus petite. On ne grossit que si le banc d’essai montre un gain.

Notre code part des publications, jamais du code d’autres logiciels.

## Les données d’entraînement

Chaque exemple est fabriqué : **ciel propre × carte connue**. La réponse exacte est donc toujours disponible.

### Les poussières

Une poussière loin du capteur projette l’ombre du miroir ou de l’objectif : un disque, avec un trou central si le télescope a un miroir secondaire. Plus elle est loin, plus l’ombre est grande.

Pour chaque image fabriquée, on tire **un télescope** :

- un même rapport de trou central pour toute l’image, de 0 (lunette) à 0,5 ;
- deux ou trois distances au capteur, donc deux ou trois familles de tailles ;
- un trou qui se décale quand on s’éloigne du centre.

On tire ensuite les poussières : nombre (souvent zéro), place, profondeur de 0,3 à 15 %, taille du grain, flou, forme un peu irrégulière. Elles peuvent se superposer et sortir du cadre. On ajoute le mouvement entre les poses, un retournement au méridien, et parfois un flat décalé pour créer les halos.

S’ajoutent de vraies poussières, tirées de flats.

### Les ciels

- Images déjà corrigées par un vrai flat.
- Retournements, rotations, changements d’échelle et de luminosité du fond.
- **Images sans poussière ajoutée : environ une sur trois.** Le réseau doit apprendre à ne rien faire.
- Pièges volontaires : bulles, globules sombres, filaments en arc, halos d’étoiles brillantes, vignetage seul.

Un ciel supposé propre peut garder une trace. Les ciels sont donc regardés un par un avant usage.

### Ce qui est disponible

Recherche du 26 décembre 2026. Les licences ont été lues à la source.

| Source | Contenu vérifié | Rôle |
| --- | --- | --- |
| [Deneb, Luis Conti](https://deneb.science/), CC0 | 44 séries sur Internet Archive, dont 26 avec leurs flats bruts. Schmidt-Cassegrain LX90, Maksutov 127, Newton 114, lunette 72ED, caméra ASI533MC | **vraies poussières** et séries complètes |
| [Moana, Erellaz](https://erellaz.com/moana/open-datasets/), CC BY 4.0 | une trentaine de champs, poses brutes et masters. Newton de 254 mm, caméra mono ASI1600MM | **ciels propres** |
| Séries d’Arnaud | trois champs avec flats à 800 mm | mise au point et examen |
| [Nocturne](https://nocturneastro.com/sample-data.html), CC BY 4.0 | huit empilements | ciels, déjà vus par le modèle actuel |
| [M51, université de Bath](https://doi.org/10.15125/BATH-01225), CC BY 4.0 | série avec flats | poussières et ciel |
| [Archives de l’ESO](https://archive.eso.org/cms/eso-data-access-policy.html), CC BY 4.0 | TRAPPIST-Sud (60 cm) et quatre SPECULOOS (1 m) : 121 jeux choisis de 2011 à 2025, anneaux nets | **vraies poussières**, SPECULOOS Callisto réservé à l’examen |

Contrôle visuel de 14 jeux de flats Deneb, une vue chacun : anneaux nets et nombreux sur le LX90, deux disques presque noirs sur le Maksutov en octobre 2024, grands anneaux pâles sur le Newton. Sur la lunette, presque rien. Deux jeux du Maksutov sont trop faibles pour conclure. Trois masters flats Moana sur quatorze, regardés de la même façon, ne montrent aucune poussière nette : ses images conviennent donc comme ciels de départ.

Limites :

- Les 26 séries Deneb partagent parfois le même jeu de flats : il y en a 19 distincts, et les mêmes poussières reviennent d’un mois à l’autre.
- Moana est en mono et Deneb en couleur. Les ciels en couleur seront recomposés à partir des filtres.
- Les empilements restent à faire, avec le moteur de HelloPhotons.

Écartés :

- [Palomar](https://doi.org/10.5281/zenodo.3254683) : son flat montre la structure du capteur professionnel et de minuscules points, sans rapport avec nos anneaux ;
- licence non commerciale : MILAN, Lonely Lockley, RIT, Las Cumbres ;
- aucune licence indiquée : jeux de Santiago Rodriguez à Berlin ;
- redistribution interdite : Los Colores Invisibles ;
- encore vide : Open Horizon Observatory.

Les poids du modèle sont distribués avec un logiciel sous GPL : une donnée réservée à un usage non commercial ne convient pas. Chaque source CC BY sera citée dans les crédits.

## La validation humaine

Proposée par Arnaud : les poussières sont validées à l’œil, image par image. Elle se fait en trois passages.

1. **Les flats.** Sans ciel, une poussière s’y voit immédiatement. Une seule validation par jeu de flats sert à toutes les images de la série : la place de chaque poussière est ensuite reportée par le calcul. Garder, supprimer ou ajouter un point.
2. **Les images de mise au point et d’examen.** Pour chaque poussière validée : la vois-tu dans l’image ? Oui, non, je ne sais pas. **« Visible » est donc défini par un œil humain, et non par une formule.**
3. **Les ciels propres.** Reste-t-il une trace ? Un ciel douteux est retiré de l’apprentissage.

Quatre précautions :

- Les réponses du modèle ne sont jamais montrées pendant la validation, pour ne pas l’influencer.
- Quelques images reviennent deux fois, pour mesurer si les réponses sont stables.
- Au deuxième passage, des endroits sans poussière sont mélangés aux vrais. Ils mesurent les « oui » donnés par erreur.
- Les images fabriquées n’ont pas besoin de validation : leur réponse est connue.

Volume estimé : 27 jeux de flats, puis une quarantaine d’images. L’outil sera une page locale simple, utilisable au clavier. Sa maquette est validée. Le premier passage est prêt : voir [le banc d’essai](../tools/dust-bench/README.md). Les deux autres suivront, car ils dépendent des flats validés.

**Deuxième passage prêt le 28 décembre**, sur les cinq empilements de mise au point seulement : 104 morceaux en couleur. 74 montrent une poussière confirmée par le flat (59 jugées lisibles par la mesure automatique, 15 plus pâles), 15 un creux de nébuleuse et 15 un endroit vide, dont 8 répétitions en tout. La place des poussières vient du corrigé (mêmes poses avec et sans flat), pas des morceaux de flat déjà validés. Le contraste est poussé, pareil pour les trois couleurs : une poussière jugée visible ici peut l’être moins dans une image finie.

## Séparer l’apprentissage et l’examen

Mesuré le 26 décembre : les flats d’Arnaud des 11/09, 12/09 et 05/10 se ressemblent (corrélation de 0,69 à 0,82). Les plus grosses poussières sont aux mêmes endroits. Apprendre sur l’un et noter sur l’autre serait tricher.

On sépare donc par **champ** et par **télescope**, jamais par morceaux d’image.

| Lot | Contenu | Règle |
| --- | --- | --- |
| Apprentissage | poussières simulées, flats LX90, Newton 114, 72ED et Bath, ciels Moana et Nocturne | |
| Mise au point | IC 5070 et NGC 6960 d’Arnaud, quelques séries LX90 retirées de l’apprentissage | on peut regarder et ajuster |
| Examen | NGC 7023 d’Arnaud, **toutes les séries du Maksutov 127**, SPECULOOS Callisto | ouvert une seule fois, à la fin |

Le Maksutov donne une série très sale (octobre 2024) et une autre peu marquée (juin 2025). Ses flats de février et de décembre 2025 dépassent à peine le noir : ils sont inutilisables, on ne peut donc pas les dire propres. Aucune image du même champ ne figure à la fois à l’apprentissage et à l’examen, même prise par quelqu’un d’autre.

Les poussières d’Arnaud ne servent jamais à l’apprentissage. Si l’examen échoue et que l’on corrige le modèle, il faut un nouvel examen.

## D’abord une seule poussière

Décision d’Arnaud du 27 décembre : commencer simple.

1. **Un morceau d’image, une poussière au plus.** On valide à l’œil, on entraîne et on note sur des morceaux. La question est : y a-t-il une poussière au centre, et quelle lumière manque ?
2. **Une image entière, plusieurs poussières.** Seulement quand le premier cas est réussi.

Le réseau est convolutif : le même s’applique à un morceau puis à l’image entière.

### Bilan du premier cas, 27 décembre 2026

Sur des flats seulement. Mise au point sur 230 endroits jugés par Arnaud, examen toujours fermé.

| | Repérage simple | Réseau `g1` | Objectif |
| --- | ---: | ---: | ---: |
| Faux positifs | 5 sur 93 (5,4 %) | 5 sur 93 (5,4 %) | moins de 5 % |
| Poussières retrouvées à ce seuil | 30 sur 137 (22 %) | 107 sur 137 (78 %) | 80 % |
| Relief restant après correction | 40 % | 35 % | 30 % |
| Poussières aggravées | 0 | 0 | 0 |
| Lumière modifiée à tort | 0,13 % | 0,05 % | 0,1 % |

Ce qui a compté : poser les poussières simulées sur de vrais flats, noter les deux méthodes à règles égales, ne garder que des réponses humaines stables, et corriger dès 20 % de certitude au lieu de 50 %, qui laissait un liseré. Ce qui n’a rien apporté : changer seul le grain simulé ou ajouter un point clair au centre.

**Le résultat dépend du tirage** : un second entraînement identique, `g2`, ne retrouve que 78 poussières sur 137 (57 %) au même seuil, avec une correction équivalente (36 % de relief restant). Le chiffre de `g1` est donc un haut de fourchette. Avec 93 endroits vides, le seuil ne tient qu’à cinq d’entre eux.

Limites : un seul juge, des seuils réglés sur ces mêmes endroits. Les télescopes SPECULOOS et TRAPPIST fournissent aussi des fonds d’entraînement, pris à d’autres dates. Les petites poussières de moins de 60 px restent les plus oubliées (66 sur 92). **Aucun essai sur une image du ciel.**

## Le lot suivant : taches multiples et sur-corrections

Deux axes demandés par Arnaud le 27 décembre, à intégrer **après** le lot « une seule poussière ». Pistes à valider avant de coder.

### Taches multiples

- **Vraies poussières qui se touchent ou se recouvrent.** Leurs transmissions se multiplient, donc leurs logarithmes s’additionnent. La carte les décrit sans avoir à les séparer. Les séparer ne sert qu’à l’écran, pour cocher des points. Exemple réel : les flats de Bath.
- **Une même poussière qui bouge pendant la session.** L’empilement moyenne les poses : l’ombre devient une traînée, ou plusieurs copies plus pâles. À l’inverse d’un recouvrement, on fait ici la moyenne des transmissions, chacune pesée par sa part du temps de pose. Le décalage entre les poses et le retournement au méridien produisent le même effet dans l’image alignée.

### Sur-corrections d’un empilement mal calibré

Le flat retire une ombre absente des poses, ou placée ailleurs : il reste un halo clair, souvent jumeau d’une ombre. Voir la [spec de la sur-correction](SPEC-SUR-CORRECTION-FLATS.md). La carte a déjà un signe. La certitude devra distinguer ombre et halo. Un niveau noir mal retiré touche tout le champ : à signaler, pas à corriger comme une poussière.

**Corrigé réel possible** : empiler les poses d’Arnaud avec le flat d’une autre date. Le rapport avec l’empilement correct donne la carte exacte des ombres et des halos.

**Premiers résultats, 27 décembre.** Note sur de vrais couples de flats (`mixed.py`), à 5 % de fausses alertes, deux tirages :

| | Avant | `h1` | `h2` |
| --- | ---: | ---: | ---: |
| Halos | 0 % | 71 % | 67 % |
| Ombres d’une mauvaise calibration | 80 et 74 % | 74 % | 52 % |
| Poussières qui bougent | 69 et 58 % | 67 % | 50 % |
| Poussière simple | 78 et 57 % | 77 % | 43 % |

Les halos sont acquis dans les deux tirages. Le reste dépend trop du tirage. Les poussières mobiles manquées sont surtout les plus pâles : la moyenne divise leur profondeur, leur forme n’est pas en cause.

Avec 9 000 pas de plus et une moyenne glissante des poids : halos 80 et 76 %, ombres 75 et 70 %, poussières mobiles 69 et 58 %, poussière simple 77 et 51 %. **L’instabilité vient des petites poussières** (moins de 60 px de rayon) : 71 % contre 32 % selon le tirage, alors que les grandes sont à 89 et 91 %. L’entraînement notait par pixel, une petite pesait donc bien moins qu’une grande : poids rééquilibré ensuite.

| Poids rééquilibré, 5 % de fausses alertes | `j1` | `j2` |
| --- | ---: | ---: |
| Halos | 84 % | 84 % |
| Ombres d’une mauvaise calibration | 81 % | 74 % |
| Poussières qui bougent | 79 % | 65 % |
| Poussière simple | 79 % | 54 % |
| Relief restant, poussière simple | 27 % | 28 % |

L’objectif de correction (30 %) est tenu dans les deux tirages, sans aucune poussière aggravée. `j2` reste bloqué sur les petites poussières (36 % contre 76 %). Deux « non » de référence, qui fixent le seuil de tous les réseaux, montrent en fait un anneau : relecture demandée à Arnaud.

Chaque cas aura ses morceaux jugés à l’œil et sa propre note. Un progrès moyen ne doit pas cacher un recul sur la poussière simple.

### Note finale du lot et candidat, 27 décembre 2026

Relecture terminée : 140 poussières et 89 endroits vides. Les dix derniers morceaux de la liste étaient des répétitions de contrôle, hors de la note. Au seuil de 4 fausses alertes sur 89 (4,5 %) :

| Réseau | Poussières simples | Ombres de mauvaise calibration | Halos | Poussières mobiles |
| --- | --- | --- | --- | --- |
| `j1` | 85 % | 86 % | 84 % | 79 % |
| `j2` | 54 % | 77 % | 84 % | 70 % |
| `k3`, reparti de zéro | 69 % | | | |
| `k4`, reparti de zéro | 54 % | | | |

Les trois dernières colonnes sont mesurées à 5 % de fausses alertes. Les votes sans `j1` donnent 61 à 71 % de poussières simples.

`j1` est figé comme candidat (`target/diagnostics/dust-train/candidat-j1.pt`, SHA-256 `24200fb5…`). Il a été choisi sur ces mêmes endroits : sa note est donc flatteuse, et un réentraînement identique peut faire nettement moins bien. Seul l’examen, toujours fermé, pourra la confirmer.

### Premier essai sur le ciel, 27 décembre 2026

`j1` tel quel, sans réentraînement, sur cinq empilements de mise au point faits sans flat. Étoiles retirées grossièrement avant lecture. Une zone est juste si le corrigé montre une vraie ombre à cet endroit.

| Empilement | Zones désignées | dont fausses | Zones sur le ciel déjà corrigé par le flat |
| --- | ---: | ---: | ---: |
| NGC 6960, est | 12 | 4 | 3 |
| NGC 6960, deux côtés | 8 | 5 | 4 |
| IC 5070, nuit 1, est | 16 | 15 | 21 |
| IC 5070, nuit 1, ouest | 19 | 19 | 20 |
| IC 5070, nuit 2, est | 29 | 29 | 20 |

- Le réseau confond les creux de nébuleuse avec des poussières. Sa correction abîmerait l’image : elle ne doit pas être appliquée au ciel.
- Le même réseau, sur les corrigés de ces séries, retrouve 11 à 22 poussières par image, soit 65 à 95 %. La difficulté vient du ciel, pas de ces poussières.
- Dans IC 5070, 7 à 9 poussières par image dépassent le relief de la nébuleuse à leur taille, sur 16 à 27. Les autres ne sont probablement pas récupérables sur une image seule.
- Le détecteur livré désigne 12 zones sur les cinq images, dont 7 fausses avec la même règle.
- Ce contrôle automatique est sévère : lues sur le corrigé lui-même, 29 zones sur 125 sont déjà comptées fausses. Une vraie poussière fondue dans une zone de nébuleuse compte aussi comme fausse (grand anneau d’IC 5070, nuit 2).

Planche : `target/diagnostics/dust-bench/essai-ciel-j1.png`.

### La couleur aide-t-elle ? 27 décembre 2026

Mesuré sur les cinq mêmes empilements, tous issus d’une caméra couleur.

- **Le principe est vrai** : dans les corrigés, une poussière a la même profondeur dans les trois couleurs, à 11 % près au plus en médiane.
- **Trier tache par tache ne suffit pas** : l’écart entre couleurs classe correctement une poussière et un creux du ciel dans 77 % des cas sur NGC 6960, 64 % sur IC 5070 (50 % = hasard). En n’acceptant que 5 % des creux, on ne garderait que 32 et 15 % des poussières.
- **Mélanger les couleurs aide nettement** : trois poids dont la somme vaut 1 gardent l’ombre intacte, et sont choisis pour réduire le relief du ciel (combinaison linéaire interne, méthode publiée en cosmologie). Les poids viennent de l’image seule, sans flat.

| `j1`, toujours sans réentraînement | Image grise | Couleurs mélangées |
| --- | ---: | ---: |
| NGC 6960 : zones fausses sur zones désignées | 9 sur 20 | 5 sur 17 |
| IC 5070 : zones fausses sur zones désignées | 58 sur 67 | 23 sur 28 |
| Ciels déjà corrigés, les cinq : zones désignées | 71 | 30 |
| Relief du ciel, NGC 6960 | 0,28 et 0,35 % | 0,22 et 0,26 % |
| Relief du ciel, IC 5070 | 1,25 à 1,86 % | 0,90 à 1,19 % |

Limites : le mélange augmente le grain sur IC 5070 (poids de −2 à +3,7), le nombre de poussières lisibles ne change presque pas, et une image monochrome n’a pas cet indice. Le réseau doit donc aussi fonctionner en gris. L’image grise est ici la moyenne des trois couleurs, contre la médiane dans l’essai précédent : les comptes diffèrent un peu.

Planche : `target/diagnostics/dust-bench/essai-couleur.png`.

### Des poussières simulées sur de vrais ciels, 28 décembre 2026

`j1` n’a appris que sur des flats, donc jamais vu de nébuleuse. La suite se prépare avec les poses par filtre de Moana, calibrées, alignées et recomposées en trois couleurs (`skies.py`). Les poses en deux bandes, Ha et OIII, imitent un filtre bi-bande sur caméra couleur.

- **Séparation respectée** : aucun champ de la mise au point ou de l’examen n’y figure (NGC 6960, IC 5070, NGC 7023, IC 434, M1, M12, M101).
- **27 ciels** (la Californie est retirée, son archive n’a pas d’OIII). Une traînée droite reste dans la nébuleuse de la Tulipe, gardée comme piège. Ces ciels n’ont pas été validés par Arnaud.
- **Une poussière mal corrigée chez Moana** : dans la série aux flats de 2023, une tache revient au même endroit du capteur sur neuf ciels sur dix, 2,4 % de lumière en moins en médiane. L’œil seul l’avait manquée sur les premiers ciels. Elle a été trouvée en superposant les champs. Cette bande du capteur est écartée (`SCAR` dans `paste.py`). Rien de comparable dans les 17 ciels de l’autre série, dont les nébuleuses au centre limitent toutefois le contrôle.
- La deuxième planche ci-dessous date d’avant ce retrait.
- **Fabrication** (`paste.py`) : nébuleuse diluée, grain, vignetage et voile ajoutés pour retrouver les niveaux mesurés sur les vrais empilements. Une poussière a la même profondeur dans les trois couleurs. L’image fabriquée suit ensuite exactement la même préparation qu’une vraie.

Première planche, six images fabriquées et six vraies : Arnaud en a désigné une seule, fabriquée, « contraste trop fort et centre trop petit ». La mesure lui donne raison, le simulateur a été corrigé.

| | Vraies poussières | Simulées avant | Simulées après |
| --- | ---: | ---: | ---: |
| Trou central, en part du rayon | 0,31 à 0,45 | 0,20 à 0,65 | 0,29 à 0,50 |
| Profondeur médiane sur image entière | 0,53 % | non mesurée ainsi | 0,63 % |
| Profondeur dépassée par une poussière sur dix | 0,88 % | non mesurée ainsi | 1,66 % |

Les plus marquées restent donc un peu trop contrastées. Le trou vient de 24 poussières validées bien ajustées, dont beaucoup de TRAPPIST : l’échantillon est petit.

Deuxième planche : `target/diagnostics/dust-bench/planche-ciels-2.png`. Arnaud remarque que la tache noire du n° 11 (IC 405, fabriquée) se voit en relief et pas en couleur. Vérification : c’est un vrai creux de la nébuleuse en Ha, présent dans le ciel d’origine, sans poussière ajoutée. Le relief gris confond les deux, la couleur non. Sur 16 images fabriquées avec ce creux et une poussière simulée de même taille, le mélange des couleurs ne laisse que 17 % environ du creux et garde 80 % de la poussière (`creux-ou-poussiere.png`). Cas favorable, à deux émissions seulement : sur les vraies images d’IC 5070, le mélange seul laissait encore 23 zones fausses sur 28. Arnaud donne son accord pour l’entraînement le 28 décembre.

### Premiers entraînements sur le ciel, 28 décembre 2026

Deux vues en entrée, grise et mélangée. 432 images entières tirées de 27 ciels (`bank.py`), poussières simulées posées à la volée, départ depuis `j1`. Note automatique `sky.py` sur les cinq empilements sans flat de NGC 6960 et IC 5070. Une tache est retenue si son cœur dépasse 95 % de certitude.

| Réseau | Pas | Zones fausses | Inventées sur ciel propre | Lisibles vues, NGC 6960 | Lisibles vues, IC 5070 | Flats, à 5 fausses sur 89 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `j1`, avant | | 12 sur 26 | 21 | | | 86 % |
| `l0`, essai court | 3 000 | 0 sur 11 | 0 | 10 sur 50 | 2 sur 23 | |
| `l1` | 9 000 | 0 sur 10 | 0 | 10 sur 50 | 1 sur 23 | 87 % |
| `l2` | 9 000 | 0 sur 9 | 0 | 9 sur 50 | 1 sur 23 | 90 % |
| `n1`, mélange par taille | 6 000 | 0 sur 10 | 0 | 9 sur 49 | 2 sur 32 | 87 % |
| `n2`, mélange par taille | 6 000 | 0 sur 9 | 1 | 7 sur 49 | 2 sur 32 | 88 % |

- **Acquis** : presque plus de fausses alertes, et deux tirages enfin proches sur les flats.
- **Pas acquis** : peu de poussières trouvées, et environ la moitié de l’écart reste après correction (52 à 54 % en médiane, critère 30 %).
- **Hypothèse démentie** : le mélange par taille de détail divise le grain par cinq sur IC 5070, sans améliorer la détection. Il est gardé, il ne coûte rien.
- S’entraîner plus longtemps n’apporte rien non plus. L’essai avec la moitié des ciels n’a pas été mené à terme.
- Seuil et règle de note ont été réglés sur ces mêmes images : le « zéro » est flatteur. 0 sur 10 ne prouve pas moins de 5 %. Examen jamais ouvert. Planche : `target/diagnostics/dust-bench/essai-ciel-n1.png`.
- **« Lisible » est une mesure automatique**, sûrement trop généreuse : beaucoup font 0,3 à 0,5 % de profondeur. Le critère reste l’œil humain, voir ci-dessous.

### Ce que l’œil voit vraiment (28 décembre)

Deuxième passage fait par Arnaud : 104 réponses, 8 répétitions sur 8 identiques. Hors répétitions, 96 endroits.

| Endroits | Oui | Ne sait pas | Non | Trouvés par `n1` | Trouvés par `n2` |
| --- | ---: | ---: | ---: | ---: | ---: |
| 68 poussières confirmées par le flat | 3 | 1 | 64 | 8 | 6 |
| 14 creux de nébuleuse | 0 | 0 | 14 | 0 | 0 |
| 14 endroits vides | 0 | 0 | 14 | 0 | 0 |

- **La mesure automatique « lisible » est abandonnée** : sur 53 poussières qu’elle disait lisibles, l’œil en voit 3.
- Les trois poussières vues et l’incertaine sont trouvées par tous les réseaux (`j1`, `l1`, `l2`, `n1`, `n2`). Les autres trouvailles de `n1` (4) et `n2` (2) sont de vraies ombres, trop pâles pour l’œil.
- `j1` prenait aussi 5 creux de nébuleuse sur 14 et un endroit vide.
- Écart restant avec `n1` et `n2` : 32 à 41 % sur les deux poussières les plus nettes, 66 et 67 % sur la troisième, profonde de 0,8 %. Le critère de 30 % n’est pas atteint.

Limites : quatre exemples seulement, tous sur NGC 6960, dont l’incertain et la plus grosse qui semblent être la même poussière. Seuil réglé sur ces mêmes empilements. Zéro erreur sur 28 endroits ne garantit que moins de 10 % environ. Ni les 80 % retrouvées ni les 5 % de fausses alertes ne sont prouvés.

### Première image entière : M51 (28 décembre)

Accord d’Arnaud. Image d’un autre télescope et d’une autre caméra, jamais vue par les réseaux, avec ses repères A (bord gauche) et B (coupé par le bord bas). Certitude 0,95, inchangée. Pas de corrigé : aucun flat pour cette image.

| Moteur | A | B | Autres zones |
| --- | --- | --- | ---: |
| Détecteur livré, automatique | non | non | 1 petit halo, non vérifié |
| `j1` | oui | non | 8, dont le cœur de la galaxie |
| `n1` | non, de justesse (0,95) | non | 0 |
| `n2` | oui | non | 0 |
| `n1` et `n2` avec un socle | **oui** | non | 0 |

- **Échelle.** Rectifié ensuite : l’historique du fichier montre un gradient retiré, un débruitage GraXpert et **deux étirements**. Ce n’est donc pas une image linéaire : le creux de A y vaut environ 17 % et le grain 12 à 16 % par bloc, contre 3 % et 1,5 % au plus à l’entraînement. Un socle ajouté avant la recherche, puis retiré, ramène le grain à 1 %. Tous les réseaux essayés trouvent alors A, pour des socles de 2 à 20 fois le ciel. Le fond de l’anneau passe de −18 à −6 %, pour −4 % juste autour.
- **Bord.** B reste manqué par tous, avec ou sans socle. À l’entraînement, la poussière principale tombe toujours dans le cadre, et une poussière coupée est rare. Vérifié ensuite, voir plus bas : le bord gêne, mais n’explique pas B à lui seul.

Le socle est un diagnostic, pas une règle validée. Planche : `target/diagnostics/dust-bench/entieres/M_51-socle/avant-n1-n2.png`.

### Quatre autres images entières (28 décembre)

Accord d’Arnaud. M33, M8, NGC 7000 et SH2-108. **`n1` et `n2` n’y signalent aucune zone**, avec ou sans socle. Le détecteur livré en propose 17 sur M33 et une sur M8, posée sur une tache brillante du ciel. Aucun corrigé : l’absence de poussière reste à confirmer à l’œil.

Pour savoir si le réseau y est aveugle, 8 anneaux connus sont posés dans chaque image, pour chacune des tailles de 48, 96 et 168 px de rayon. Retrouvés sur 24 (`n1`, `n2`) :

| Image | 0,5 % | 1 % | 2 % |
| --- | ---: | ---: | ---: |
| SH2-108, linéaire | 24, 24 | 24, 24 | 24, 24 |
| NGC 7000, linéaire | 22, 21 | 24, 24 | 24, 24 |
| M8, gradient retiré et déconvolution | 8, 10 | 23, 22 | 23, 23 |
| M51, étirée | 1, 2 | 11, 12 | 23, 24 |
| M33, étirée | 0, 0 | 1, 2 | 5, 6 |

M33 porte le même historique que M51 : gradient, débruitage, deux étirements. Pour M51 et M33, les profondeurs s’entendent après ajout du socle.

**Bord du cadre.** Dix anneaux de 1,5 % posés sur les bords, sur M8, NGC 7000, SH2-108 et NGC 6960, soit 40 en tout (`n1`, `n2`) :

| Rayon | Dans le cadre | 3/4 visible | Moitié visible | 1/4 visible |
| --- | ---: | ---: | ---: | ---: |
| 96 px | 39, 39 | 31, 29 | 20, 17 | 27, 26 |
| 168 px | 39, 39 | 39, 35 | 38, 37 | 27, 28 |

Sur IC 5070, en pleine nébuleuse, les anneaux de 1,5 % sont presque tous manqués même loin du bord : aucun sur 10 à 96 px, 2 et 3 sur 10 à 168 px.

**Ce que cela change** : l’échelle n’est pas un défaut d’entraînement, c’est un usage hors du domaine prévu. L’étape 2 bis travaille sur l’image linéaire, juste après le recadrage. Restent deux vrais défauts : les nébuleuses très contrastées, et les poussières moyennes coupées par le bord. M51 et M33 ne doivent pas servir à noter le réseau. Limite : ces anneaux sont simulés et bien ronds, donc plus faciles que de vraies poussières.

### Trois champs avec leur corrigé : IC 443, NGC 2264, Sh2-129 (28 décembre)

Accord d’Arnaud pour IC 443. Les deux autres champs sont ajoutés pour compenser une erreur : il avait été annoncé qu’IC 443 n’avait servi à rien, or **un ciel IC 443 de Moana est dans l’apprentissage** de `l0`, `l1`, `l2`, `n1` et `n2`. Autre télescope et autres poussières, mais même nébuleuse. Son score de fausses alertes est donc favorable. NGC 2264 et Sh2-129 ne sont ni dans l’apprentissage ni dans l’examen. Certitude 0,95, inchangée.

| Image | Zones fausses `n1` | Zones fausses `n2` | Zones du détecteur livré |
| --- | ---: | ---: | --- |
| IC 443, 12 poses | 1 sur 8 | 0 sur 7 | 4, justes |
| NGC 2264, 5 poses | 0 | 0 | 1 petit halo, hors du cadre noté |
| Sh2-129, 3 poses | 0 sur 1 | 0 sur 1 | aucune |
| Sh2-129, 6 poses | 0 sur 2 | 0 sur 2 | aucune |

- **IC 443, six anneaux connus** : `n1` et `n2` en trouvent quatre, les mêmes. (2727, 405) est manqué de justesse, certitude 0,94, alors que `j1`, `l1`, `l2` et le détecteur livré le trouvent. (3939, 699), en pleine nébuleuse, est manqué par tous. Sur les 19 creux du corrigé, 7 chacun, y compris des ombres de 0,3 % très pâles.
- **Correction sur IC 443** : sur les quatre anneaux trouvés, 1 à 23 % de la profondeur moyenne reste. Point par point, l’écart reste de 46 à 91 %, avec un corrigé bruité (trois flats) et un liseré visible au bord de deux anneaux. Les deux mesures ne se comparent pas.
- La zone « fausse » de `n1` tombe sur un creux de 0,20 à 0,24 % du flat, à la limite de la règle (0,2 %).
- **Sh2-129, corrigé faux.** Le flat sur-corrige : les deux grandes ombres, creusées d’environ 0,6 % en gris, deviennent des halos de 1 % dans l’image avec flat. Le réseau les ramène près du ciel. Aucun écart restant ne peut être noté sur ce champ. Un corrigé se vérifie toujours sur l’image avec flat.
- **Halos manqués** : aucun réseau ne signale ces deux halos évidents. Ils sont pourtant mesurés (certitude 0,83 à 0,86, 75 à 90 % de leur hauteur), sous le seuil de 0,95. Ce seuil a été réglé sur les ombres seulement. Rien n’est modifié.

Au total `n1` fait 1 erreur sur 11 zones et `n2` 0 sur 10, avec deux empilements du même champ. Moins de 5 % n’est toujours pas prouvé. Planches : `target/diagnostics/dust-bench/ic443-six-anneaux.png` et `sh2129-flat-trop-fort.png`.

### Causes des défauts restants (28 décembre)

Mesurées avant d’écrire le [plan du prochain entraînement](PLAN-ENTRAINEMENT-POUSSIERES.md), à valider. Trois idées écrites plus haut sont corrigées :

- le liseré et une bonne part de l’écart restant viennent de la découpe de la zone, pas du réseau ;
- à relief égal, IC 5070 est presque aussi bien traitée que les ciels d’apprentissage : c’est surtout l’information qui manque dans une seule image ;
- la préparation efface 22 % du creux d’une poussière de 180 px de rayon, 32 à 38 % au bord, ce que l’entraînement ne montrait pas.

### Le duo dans l’application (30 décembre)

Demande d’Arnaud : « teste le duo sur mes empilements et si c’est valable (pas parfait) alors implémente dans l’app ». Le réseau `n2` trouve et corrige les ombres. L’ancienne recherche d’anneaux V4 reste à ses côtés.

L’idée de départ, laisser V4 corriger à l’endroit trouvé par le réseau, a été abandonnée après mesure : 61 à 63 % de l’ombre restait, contre 43 à 44 % avec la carte du réseau.

| Neuf empilements de mise au point, zones cochées d’office | V4 | V5 |
| --- | ---: | ---: |
| Zones cochées | 15 | 19 |
| Fausses | 7 | 0 |
| Ombre restante, valeur médiane | 62 % | 45 % |

Ces images viennent d’un seul télescope et deux d’entre elles ont servi à régler le seuil. Zéro fausse zone n’est donc pas une garantie. L’examen reste fermé.

Règles de la V5, dans [lost.rs](../crates/hp-dust-detect/src/lost.rs) :

- une ombre du réseau est cochée ;
- un couple ombre et halo confirmé par V4 garde sa mesure V4, cochée ;
- tout ce que V4 voit seul (halo, anneau, couple plus pâle) arrive décoché, « à vérifier » ;
- le pointage manuel ne change pas.

Le format des recettes ne change pas : chaque zone est écrite comme un cercle avec son profil, au lieu de la carte libre prévue plus haut. Un projet enregistré avec V4 se rouvre avec V4. Une version antérieure de HelloPhotons refusera un projet enregistré avec V5.

Limites : beaucoup de poussières pâles, petites ou coupées par le bord restent manquées, et une partie de l’ombre demeure. Sur une petite image très recadrée, une très grande ombre est peu corrigée. Images linéaires seulement. Le vignetage et le flat synthétique ne sont pas traités.

Mesures : `tools/dust-bench/app.py`, `duo.py` et `export.py --check`.

## Ce que l’entraînement récompense

- Retrouver la carte exacte, surtout le bord des poussières.
- **Ne pas abîmer le ciel** : une correction inventée coûte plus cher qu’une poussière oubliée.
- Annoncer honnêtement son incertitude.

Le rapport entre ces coûts est le principal réglage. Il se choisit sur le lot de mise au point.

## Critères, fixés avant l’entraînement

Le corrigé vient des mêmes poses empilées deux fois, sans puis avec flat. Sur fond calme, il concorde avec l’image à environ 10 % près sur les poussières contrôlées de NGC 6960. Près d’une nébuleuse vive, l’image seule ne permet pas ce contrôle.

| Mesure à l’examen | Seuil proposé |
| --- | --- |
| **Faux positifs** : endroits sans poussière déclarés poussière (objectif d’Arnaud, 27/12) | **moins de 5 %** |
| Fausses détections cochées d’office sur une image entière | au plus une pour deux images |
| Poussières visibles retrouvées | au moins 80 % |
| Écart restant sur les poussières corrigées | au plus 30 % |
| Poussières aggravées par la correction | aucune |
| Changement du ciel hors poussière | au plus 0,1 % |
| Temps pour 12 Mpx sur le Mac d’Arnaud | au plus 2 s |

« Visible » veut dire : vue par un œil humain dans l’image, lors de la validation.

Le modèle actuel passe le même examen. Le nouveau ne le remplace que s’il respecte ces seuils **et** fait mieux. Sinon, on garde l’actuel et on écrit pourquoi.

## Le flat synthétique, ensuite

Avec les poses séparées, deux indices ne dépendent plus de la forme :

1. **La position.** `T` reste fixe sur le capteur, le ciel se déplace.
2. **La luminosité.** Quand le fond de ciel monte, l’ombre se creuse en proportion. La nébuleuse, elle, ne change pas.

Ces principes sont publiés : [auto-étalonnage par décalages](https://arxiv.org/pdf/astro-ph/0002258) en astronomie, [BaSiC](https://doi.org/10.1038/ncomms14836) en microscopie. On cherche la carte `T` commune à toutes les poses, et le réseau fournit le point de départ.

Limites connues :

- Un décalage de quelques pixels ne sépare pas un anneau de 500 px d’une nébuleuse. Il faut un retournement au méridien, plusieurs cibles ou un ciel dont la luminosité change.
- Le gradient du ciel change au cours de la nuit, le vignetage non. S’il ne change pas assez, les deux restent mêlés.
- Un niveau noir mal retiré fausse tout le calcul. Les darks restent nécessaires.

Dans ces cas, HelloPhotons devra annoncer que la série ne suffit pas. Ce volet aura sa propre spec, après l’examen du modèle.

## Déroulement

Chaque étape se termine par un bilan, puis attend la validation d’Arnaud.

1. **Données et validation humaine.** Télécharger, empiler, puis valider.
2. **Banc d’essai.** Finir et figer la notation, noter le modèle actuel. Les scripts commencés dans `tools/dust-bench` sont une ébauche, à reprendre proprement.
3. **Simulateur.** Montrer une planche d’images fabriquées à côté de vraies. Si Arnaud les distingue facilement, on ne passe pas à l’entraînement.
4. **Premier entraînement, petit.** Vérifier que le réseau apprend, puis mesurer l’effet du nombre de ciels. Cette courbe dira combien de séries manquent.
5. **Entraînement complet** et réglage sur le lot de mise au point.
6. **Examen**, une seule fois, contre le modèle actuel.
7. **Intégration en Rust**, seulement en cas de réussite.

L’étape 4 est le vrai point de décision : si le résultat s’améliore encore nettement avec chaque nouveau ciel, il faut des données, pas des réglages.

## Ce qui reste incertain

- Aucune publication trouvée ne traite exactement ce cas, une seule image du ciel et des poussières floues. La recherche a été rapide.
- Certaines nébuleuses resteront indiscernables d’une poussière sur une image seule.
- La durée d’entraînement sur le Mac n’est pas connue. Elle sera mesurée à l’étape 4.
