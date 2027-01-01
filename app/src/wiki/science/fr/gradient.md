### Le voile ou la nébuleuse ?

Regarde entre les étoiles, loin du ruban bleu. Même à cet endroit, le ciel émet ou diffuse un peu de lumière. C’est cette lueur qu’on appelle le **fond du ciel**.

La Lune ou les lumières d’une ville peuvent éclairer davantage un côté du champ. Ce voile s’ajoute à la lumière du ciel et des objets. Sur une photo très étirée, une petite variation peut devenir évidente.

#### Comment deviner le ciel derrière le filament ?

Imagine que tu poses une feuille souple sur des repères dont la hauteur indique la luminosité du ciel. À gauche, elle passe plus bas. À droite, elle monte. Entre les repères, elle donne une estimation du fond, même là où la nébuleuse le cache.

#### Pourquoi déplacer une seule mesure change toute l’image

Une étoile n’occupe souvent que quelques pixels dans une case. La médiane résiste à ces valeurs très claires. Un filament diffus peut occuper presque toute la case. Sa lumière relève la mesure et peut faire basculer le modèle. Le traitement risque alors de retirer une partie du signal de la nébuleuse.

#### Que regarder sur ta photo ?

Repère un filament faible et suis-le jusqu’au bout avant et après correction. S’il s’efface ou si le ciel semble creusé autour de l’objet, vérifie les mesures. Essaie de protéger la zone, puis compare à nouveau.

---

### Ramener le fond au même niveau

On prend le niveau de référence du ciel comme base 100. Dans le canal vert, le modèle de cette photo donne environ **98,0 en A** et **105,3 en B**.

```math
A\quad 98{,}0+2{,}0=100
```

```math
B\quad 105{,}3-5{,}3=100
```

On ajoute un peu de lumière au côté sombre et on en retire au côté clair. Ce calcul concerne le fond estimé. Les étoiles, le filament et le bruit restent visibles.

#### Comment calculer la pente ?

Pour chaque couleur, on relie le niveau du ciel à la position horizontale *x* et verticale *y*. Un plan suffit pour une pente simple.

```math
M(x,y)=a+bx+cy
```

On cherche les trois nombres *a*, *b* et *c* qui rendent la somme des carrés des écarts aux mesures la plus petite possible. Pour une surface courbe, on peut aussi ajouter des termes en x², xy et y².

#### Que règle l’intensité ?

```math
I_{\text{corrigée}}=I-k\times(M-R)
```

*I* représente le pixel d’origine, *M* le fond estimé à sa position et *R* le niveau de référence. À 50 %, *k* vaut 0,5. En B, on retire alors environ 2,65 unités sur 5,3.

<details><summary>Exercice · Un filament en B</summary>

Si le pixel du filament vaut 112,3, il dépasse le fond de 7 unités. À 100 %, il vaut 107. Le ciel estimé vaut 100. L’écart reste de 7 si l’estimation du fond est juste.

</details>

---

### Le choix de HelloPhotons sur NGC 6960

Le moteur intégré a retenu **147 cases sur 384**. La variation maximale du fond représente **13,4 %** du niveau de référence dans le canal le plus touché. Le ciel est plus clair en bas à droite.

#### 1. Choisir les cases de ciel

Sur cette image linéaire, le moteur a réparti les mesures en 24 colonnes et 16 lignes. Dans chaque case, il échantillonne jusqu’à 17 × 17 pixels. Il estime une médiane par couleur en écartant les valeurs atypiques. Il vérifie la texture de la zone et sa cohérence avec les autres mesures de fond.

#### 2. Tester la forme sur d’autres cases

Le moteur commence par un plan. Il garde des cases de côté pour vérifier ses prédictions. Ici, une surface courbe de degré 2 prédit mieux ces mesures. Le moteur conserve cette forme. Si les références sont mal réparties ou la prédiction trop incertaine, il peut renoncer à la correction automatique.

#### 3. Corriger chaque couleur

Le rouge, le vert et le bleu ont chacun leur surface. La référence est la médiane des valeurs de cette surface aux emplacements retenus. Le moteur soustrait la variation autour de ce niveau.

#### Si la nébuleuse occupe une grande partie du champ

Dans **Ciel détecté**, vérifie où tombent les mesures. Utilise **Protéger une zone** pour exclure une nébulosité. En manuel, trois mesures valides non alignées permettent déjà d’ajuster un plan. L’expérience « Le piège » en utilise quatre.

Des coins sombres peuvent aussi indiquer un vignettage. L’optique atténue alors le signal. Les flats servent à le corriger lors de la calibration des poses.

---

### Pour approfondir la mesure du ciel

Ces articles éclairent les choix et les limites de la méthode. Les seuils et les règles de sélection de HelloPhotons sont propres au logiciel.

#### E. Bertin & S. Arnouts · 1996

[SExtractor: Software for source extraction](https://aas.aanda.org/articles/aas/pdf/1996/08/ds1060.pdf)

Estimer le ciel par petites zones et limiter l’influence des sources lumineuses.

#### M. R. Blanton et al. · 2011

[Improved Background Subtraction for the Sloan Digital Sky Survey Images](https://arxiv.org/abs/1105.1960)

Masquer les objets avant de modéliser le fond, puis mesurer l’effet sur la luminosité des grandes galaxies.

#### A. E. Watkins et al. · 2024

[Strategies for optimal sky subtraction in the low surface brightness regime](https://arxiv.org/abs/2401.12297)

Comprendre comment des structures trop faibles pour être détectées peuvent fausser un modèle de ciel.
