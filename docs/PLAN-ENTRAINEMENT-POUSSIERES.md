# Prochain entraînement du modèle de poussières

Plan du 28 décembre 2026, demandé par Arnaud. **Validé jusqu’à la planche le 29 décembre, entraînement validé le 30.** Il complète la [spec du modèle](SPEC-MODELE-LUMIERE-PERDUE.md).

## État au 29 décembre

Étapes 1 à 3 codées, planche (`target/diagnostics/dust-bench/planche-bords-halos.png`, sur le Mac) acceptée par Arnaud le 30 décembre. L’entraînement est fait, voir le [bilan](#bilan-de-lentraînement-30-décembre-2026).

**Zone élargie.** 3 blocs pleins, puis un fondu jusqu’à 6. Les sept réglages essayés se valent. Sur 15 ou 16 zones justes de cinq empilements, l’écart restant médian passe de 53 à 42 % (`n1`) et de 52 à 43 % (`n2`). La pire zone de `n1` passe de 154 à 161 %.

**Épreuve** (`trial.py`). 96 images, six cartes de ciel pour cinq champs, 384 endroits vides. 109 vraies poussières sur 140 : les 31 autres sont trop pâles face au grain de leur flat pour être découpées. Leur forme et leur taille sont vraies, leur profondeur est tirée entre 0,6 et 3 %. Réseaux actuels, certitude 0,95 :

| | `n1` | `n2` |
| --- | ---: | ---: |
| Endroits vides déclarés poussière | 0 sur 384 | 0 sur 384 |
| Dans le cadre, 4 à 8 fois le relief | 50 % de 36 | 53 % de 36 |
| Dans le cadre, plus de 8 fois | 81 % de 37 | 81 % de 37 |
| Au bord, 4 à 8 fois | 0 % de 34 | 0 % de 34 |
| Au bord, plus de 8 fois | 20 % de 50 | 16 % de 50 |
| Halos, toutes forces | 0 % de 109 | 0 % de 109 |
| Écart restant sur les ombres trouvées | 31 % | 32 % |

Les ombres manquées sont surtout les petites, de moins de 48 px de rayon : 57 % trouvées au-dessus de 4 fois le relief, contre 79 % entre 48 et 72 px (`n2`). L’épreuve est plus dure que les anneaux parfaits des mesures ci-dessous. Les objectifs ne changent pas. Les 384 endroits vides viennent de cinq champs déjà vus par `n1` et `n2` : ce zéro est favorable.

**Images fabriquées.** Poser la poussière après la préparation, même avec une correction moyenne, laisse 12 à 31 % d’erreur sur sa forme. Elle est donc vraiment posée avant. Au-dessus de 0,8 % de lumière, les ombres couvrent 1,0 % des blocs et les halos 0,9 %.

## En bref

Quatre défauts restaient après IC 443. Avant de proposer un entraînement, chacun a été mesuré pour en trouver la cause.

| Défaut | Cause mesurée | Réponse |
| --- | --- | --- |
| Liseré après correction | la découpe de la zone, pas le réseau | **sans entraînement** |
| Halos trop peu sûrs | trop rares et mal étiquetés à l’entraînement | entraînement |
| Poussières coupées par le bord | presque absentes de l’entraînement | entraînement |
| Nébuleuses contrastées | l’image seule contient trop peu d’information | **pas d’entraînement** : poses séparées, plus tard |

Un cinquième défaut est apparu : la préparation efface une partie des grandes poussières, et l’entraînement ne le montre jamais.

## Ce que disent les mesures

Réseaux `n1` et `n2`, certitude 0,95. Scripts et sorties : `target/diagnostics/dust-bench/causes/`.

### 1. Le liseré vient de la découpe

Le réseau dessine bien l’ombre entière. La correction n’en garde que la partie où la certitude dépasse 0,5 : le bord est coupé. En élargissant la zone de 3 blocs (18 px), l’écart restant baisse, sans toucher au réseau.

| Poussière (`n2`) | Aujourd’hui | Zone élargie |
| --- | ---: | ---: |
| IC 443, (1737, 915) | 43 % | 26 % |
| IC 443, (2835, 2163) | 52 % | 27 % |
| IC 443, (2139, 1959) | 44 % | 33 % |
| IC 443, (333, 155) | 50 % | 44 % |
| NGC 6960, (1755, 933) | 42 % | 19 % |
| NGC 6960, (2355, 1965) | 31 % | 26 % |
| NGC 6960 deux nuits, (1845, 909) | 36 % | 31 % |
| NGC 6960 deux nuits, (2391, 1947) | 62 % | 54 % |

Le grain du corrigé est retiré du calcul, donc ces chiffres ne se comparent pas aux précédents. Planche : `target/diagnostics/dust-bench/lisere-zone-elargie.png`.

### 2. Les halos ne peuvent pas être sûrs

Sur 40 images de ciel de l’apprentissage, disques et anneaux posés puis cherchés :

| Profondeur 2 % | à 0,95 | à 0,80 |
| --- | ---: | ---: |
| Ombres | 78 à 88 % | 88 à 97 % |
| Halos | **0 %** | 69 à 83 % |

- À l’entraînement, un halo net occupe 0,6 % des blocs, contre 3,4 % pour une ombre.
- Un halo resté à la place de la poussière reçoit une étiquette de 0,5 au plus. Le flat simulé ne dépasse jamais 1,1 fois la bonne force. Celui de Sh2-129 retire près de trois fois trop.

Le réseau a donc appris à hésiter. Baisser le seuil cacherait le problème : à 0,80, des halos inventés apparaissent.

### 3. Le bord n’est presque pas montré

La poussière principale tombe toujours entre 15 et 85 % du morceau. Anneaux de 1,2 % posés sur quatre ciels, 16 essais par case, donc à lire comme un ordre de grandeur :

| Rayon | Dans le cadre | Centre sur le bord |
| --- | ---: | ---: |
| 48 px | 62 et 69 % | 12 et 12 % |
| 96 px | 75 et 81 % | 6 et 6 % |
| 180 px | 81 et 88 % | 44 et 44 % |

Une poussière à moitié visible restera plus difficile. L’écart actuel dépasse ce que la moitié manquante explique sans doute.

### 4. La préparation efface une partie des grandes poussières

Avant le réseau, on aplatit le fond. Ce calcul prend une grande ombre pour un défaut du ciel : à 180 px de rayon, il reste 78 % du creux dans le cadre, et 62 à 68 % au bord. L’entraînement pose les poussières **après** cette étape. Le réseau n’a donc jamais vu l’ombre déformée, et la corrige trop peu.

### 5. IC 5070 n’est pas un manque d’entraînement

On compare la profondeur de l’anneau au relief du ciel à la même taille.

| Profondeur / relief | Ciels d’apprentissage | IC 5070 |
| --- | ---: | ---: |
| 2 à 4 fois | 19 et 20 % | 16 et 21 % |
| 4 à 8 fois | 69 et 76 % | 60 et 67 % |
| plus de 8 fois | 100 et 100 % | 100 et 100 % (5 essais) |

À difficulté égale, le réseau fait presque aussi bien sur IC 5070 que sur les ciels qu’il connaît. Le relief d’IC 5070 est simplement plus fort, environ deux fois celui de NGC 6960. Montrer plus de nébuleuses n’y changera sans doute pas grand-chose. Ce qui peut aider, ce sont les **poses séparées** : la poussière reste fixe sur le capteur, la nébuleuse bouge. C’est le travail prévu pour le flat synthétique.

## Le plan

### Étape 1. Corriger la découpe

Élargir la zone corrigée de 3 blocs, en fondu pour ne pas laisser de marche. La détection ne change pas. Vérifier que le ciel autour n’est pas abîmé.

### Étape 2. Construire l’épreuve avant l’entraînement

Aujourd’hui, on conclut sur une dizaine de zones. C’est trop peu.

- **Ciels mis de côté** : Tulipe, Rosette, M78 et NGC 253 sortent de l’apprentissage. IC 443 aussi, pour réparer mon erreur : l’empilement d’Arnaud redevient un vrai test. Il reste 21 ciels sur 27 pour apprendre.
- **Vraies poussières** : les 140 validées par Arnaud, découpées dans leurs flats, puis posées sur ces ciels. Ce ne sont plus des anneaux parfaits.
- **Cinq cas** : dans le cadre, coupée par le bord, halo à la même place, halo décalé, et rien du tout.
- **Au moins 200 endroits vides**, pour pouvoir parler de moins de 5 %.

Les réseaux actuels passent cette épreuve d’abord. Ils connaissent déjà ces ciels, donc leur note sera un peu flatteuse.

Limite : beaucoup d’endroits, mais cinq ciels seulement. Les résultats seront donnés ciel par ciel.

### Étape 3. Changer les images fabriquées

1. **Poser la poussière avant la préparation**, comme dans la réalité. Le corrigé reste l’ombre entière.
2. **Bord** : dans une scène sur quatre, la poussière principale est coupée par un vrai bord d’image.
3. **Halos** : aussi fréquents que les ombres. Flat simulé de 0,6 à 3 fois la bonne force.
4. **Étiquettes** : elles décrivent ce qui reste visible dans l’image, pas la façon dont le défaut est né. Même règle pour les ombres et les halos.

Une planche sera montrée à Arnaud avant de lancer, avec des bords et des halos.

### Étape 4. Un seul entraînement, deux tirages

- Même réseau, même taille, 6 000 pas.
- Départ depuis `j1`, qui n’a vu aucun ciel. Repartir de `n1` fausserait l’épreuve, car il connaît les ciels mis de côté.
- Durée mesurée la dernière fois : 23 minutes par tirage. La fabrication des images s’ajoute, sans doute 15 à 30 minutes.
- L’avancement se suit avec `suivi.command`.

### Étape 5. Juger sur le plus faible des deux tirages

| Mesure sur l’épreuve | Mesuré à ce jour | Objectif |
| --- | ---: | ---: |
| Endroits vides déclarés poussière | non mesuré ainsi | **moins de 5 %** |
| Poussières 4 à 8 fois plus profondes que le relief | 69 et 76 % | au moins 80 % |
| Halos de 2 % | 0 % | à 10 points des ombres |
| Poussières à moitié visibles, 96 px | 6 % | au moins 40 % |
| Écart restant, valeur médiane | 19 à 54 %, zone élargie | au plus 30 % |

Les vrais empilements (NGC 6960, IC 5070, IC 443, NGC 2264, Sh2-129) sont notés ensuite. Aucun ne doit reculer.

« 4 à 8 fois le relief » remplace provisoirement « visible ». Une ancienne formule de ce genre s’est déjà trompée. Avant l’examen, Arnaud jugera donc un petit lot à l’œil pour confirmer ce repère.

### Étape 6. Décider

- **Objectifs atteints** : validation à l’œil, puis examen, une seule fois.
- **Progrès partiel** : on garde ce qui marche et on écrit pourquoi le reste échoue. Pas de nouvel entraînement dans la foulée.
- **Recul** : on garde `n1` et `n2`, avec la zone élargie.

## Ce que ce plan ne fait pas

- Baisser le seuil de certitude.
- Grossir le réseau ou l’entraîner plus longtemps : l’essai précédent n’a rien donné.
- Promettre un gain sur IC 5070.
- Toucher à l’application, ouvrir l’examen ou enregistrer dans Git.

## Risques

- **Plus de halos, plus d’erreurs sur les zones claires** : cœurs de galaxies et nœuds de nébuleuse. NGC 253 est mis de côté pour le mesurer.
- **Moins de ciels pour apprendre**, 21 au lieu de 27.
- Quatre changements à la fois. Chacun a sa propre ligne dans l’épreuve. Si une ligne recule, on refera un essai sans le changement en cause.

## Bilan de l’entraînement, 30 décembre 2026

Accord d’Arnaud (« ok, lance l’entraînement »). 1 796 images fabriquées en 22 minutes, aucune abîmée, aucun ciel de l’épreuve dedans. Deux tirages, `p1` et `p2`, 15 minutes ensemble.

**Les objectifs ne sont pas atteints.** Seuil 0,95, épreuve identique pour tous :

| Mesure | `n1` / `n2` | `p1` / `p2` | Objectif |
| --- | ---: | ---: | ---: |
| Endroits vides déclarés poussière | 0 / 0 sur 384 | 0 / 0 sur 384 | moins de 5 % |
| Dans le cadre, force 4 à 8 | 50 / 53 % | 39 / 36 % | 80 % |
| Dans le cadre, force > 8 | 81 / 81 % | 76 / 73 % | |
| Au bord, force > 8 | 20 / 16 % | 36 / 22 % | 40 % (96 px à moitié visibles) |
| Halos | 0 / 0 % | 0 / 0 % | à 10 points des ombres |
| Écart restant si trouvée | 31 / 32 % | 32 / 31 % | 30 % |
| Flats, poussières trouvées à 5 fausses sur 89 | 87 / 88 % | 82 / 82 % | |

Vrais empilements au même seuil : égalité sur NGC 6960 (9 et 7 vues contre 11 et 7), IC 5070 et Sh2-129. Recul sur IC 443, de 7 à 2 sur 19. Une fausse zone pour `n1`, aucune pour les autres. L’épreuve et IC 443 favorisent `n1` et `n2`, qui ont appris ces champs : le recul n’est donc pas prouvé, mais le progrès non plus.

### Pourquoi les halos restent à zéro

Le diagnostic du plan était incomplet. Les réseaux voient les halos forts, anciens comme nouveaux, mais avec une certitude de 0,7 à 0,8. Le seuil commun de 0,95 les écarte tous. À 0,8, les halos de force > 8 seraient trouvés à 64 à 74 %.

Ce seuil n’est pas utilisable : sur les neuf vrais empilements, les six zones claires signalées par chaque réseau à 0,8 sont toutes fausses. Pour `n1`, quatre sont des anneaux clairs présents avec et sans flat, très probablement des reflets d’étoiles brillantes, et deux des morceaux de nébuleuse. Dans une seule image, un tel reflet et un halo de poussière ont la même forme. Exemples (`target/diagnostics/dust-bench/reflets-pris-pour-halos.png`, sur le Mac).

### Décision selon l’étape 6

- `n1` et `n2` restent les réseaux de référence, avec la zone élargie. `p1` et `p2` sont gardés pour comparaison.
- Pas de nouvel entraînement dans la foulée. Examen non ouvert.
- Piste à discuter : les poses séparées. Quand le cadrage bouge entre les poses, la poussière reste à la même place sur le capteur, alors que le ciel se déplace. C’est aussi la voie du flat synthétique.

Mesures et scripts dans `target/diagnostics/dust-bench/bilan-p/`.

Le même jour, Arnaud a demandé d’essayer `n2` avec la recherche V4, puis de l’intégrer si le résultat était valable. Voir [le duo dans l’application](SPEC-MODELE-LUMIERE-PERDUE.md#le-duo-dans-lapplication-30-décembre).
