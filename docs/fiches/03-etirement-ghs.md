---
rubrique: Traitements
titre: "L'étirement hyperbolique généralisé (GHS)"
resume: "L’étirement révèle les zones faibles de l’image. Avec le GHS, l’appli règle la courbe en observant l’histogramme et protège les zones déjà brillantes."
lot: 3
---

# L'étirement hyperbolique généralisé (GHS)

## L’idée

### 1. L'intuition

Le [[GHS|ghs]] est un type d’[[étirement|etirement]]. Ici, l’[[histogramme]] aide à placer son point de symétrie.

Après le stacking, l'image est **linéaire** : la valeur d'un pixel est proportionnelle à la lumière reçue.
C'est exact, mais l'œil n'y voit rien.
Le fond du ciel vaut par exemple 0,01 (1 % du blanc). Les bras d'une galaxie valent 0,02. Le cœur vaut 0,6.
Tout ce qui est intéressant est écrasé dans le premier pour cent.

**Étirer**, c'est appliquer une **courbe** à chaque pixel : une fonction qui reçoit une luminosité entre 0 et 1 et en rend une autre, entre 0 et 1.
Une bonne courbe :

- monte très vite au début, pour écarter les nuances sombres (fond, bras faibles) ;
- monte doucement à la fin, pour ne pas brûler les zones claires (cœur, étoiles) ;
- ne redescend jamais, sinon une zone plus claire deviendrait plus sombre.

Le **GHS** (Generalized Hyperbolic Stretch) est une famille de courbes de ce genre.
Sa particularité : on choisit **où** l'éclaircissement est le plus fort. C'est le **point de symétrie** (SP).
On le place juste sous le fond du ciel : c'est là que se trouvent les nuances à révéler.

### 2. Le visuel

L'appli montre l'**histogramme** : pour chaque luminosité (de gauche à droite), combien de pixels l'ont.

```
 avant l'étirement                après l'étirement
 nombre de pixels                 nombre de pixels
 │█                               │
 │█                               │      ▄█▄
 │█▄                              │    ▄█████▄▄
 │██▄                             │   ▟█████████▄▄▄
 │███▄▄▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁            │  ▟████████████████▄▄▄▁▁
 └──────────────────────► lum.    └──────────────────────► lum.
 0                      1         0     ↑ 0,2             1
```

- Avant : un pic collé à gauche. Presque tous les pixels sont sombres.
- Après : au premier passage, le pic est vers 0,2 ; le réglage de luminosité du ciel peut ensuite le ramener vers la gauche. À sa droite, l'histogramme descend en pente régulière : ce sont les nuances de l'objet, bien étalées.

L'axe vertical est en **échelle logarithmique** : sinon, le pic écraserait tout le reste.
Sur cette échelle, une bonne image étirée montre une pente **presque droite** du sommet vers la droite, **sans second pic**.
C'est exactement ce que l'appli vise (pointillés blancs dans le graphique de l'étape 7).

## Les maths

### 3. Les maths, pas à pas

On suit les équations publiées par Mike Cranfield et Mark Shelley (documentation du GHS, section « Transformation equations »).

### 3.1 La force D

L'utilisateur règle un nombre positif, la force de l'étirement. On en tire :

> D = e^(force) − 1

- force 0 → D = 0 : pas d'étirement.
- force 2 → D = e² − 1 ≈ 6,39.

Le « e^ » fait monter D très vite. Le curseur reste ainsi précis aux petites forces.

### 3.2 La courbe de base, avec b

Le paramètre **b** choisit la forme de la courbe. Pour b > 0 :

> T(x) = 1 − (1 + b·D·x)^(−1/b)

Cas particulier b = 1, la courbe « harmonique », la plus facile à calculer à la main :

> T(x) = 1 − 1 / (1 + D·x)

Avec D = 6,39 :

| x (avant) | 1 + D·x | T(x) | T(x) / T(1) (après) |
|---|---|---|---|
| 0,01 | 1,064 | 0,060 | **0,069** |
| 0,1 | 1,639 | 0,390 | **0,451** |
| 0,5 | 4,195 | 0,762 | **0,881** |
| 1 | 7,389 | 0,865 | **1** |

On divise par T(1) pour que le blanc reste blanc (1 → 1).
Lecture : un fond à 0,01 passe à 0,069, soit 7 fois plus clair. Un cœur à 0,5 passe seulement à 0,88.
C'est l'effet voulu : les sombres gagnent beaucoup, les clairs presque rien.

Avec **b = 10** et le même D, x = 0,01 donne 0,141 au lieu de 0,069 ; x = 0,5 donne 0,865, presque pareil.
Un **b élevé concentre** l'éclaircissement tout près du point de symétrie.
D'autres valeurs de b donnent d'autres formules (logarithme pour b = −1, exponentielle pour b = 0) : c'est le « généralisé » du nom.

### 3.3 Le point de symétrie (SP)

On décale la courbe pour que sa pente la plus forte tombe sur SP :

- à droite de SP : T₃(x) = T(x − SP) ;
- à gauche de SP : T₂(x) = −T(SP − x), la même courbe retournée.

La courbe est donc **symétrique** autour de SP, d'où son nom.

### 3.4 Les protections LP et HP

- **LP** (protection des ombres) : sous LP, la courbe devient une simple droite. Les pixels très sombres ne sont pas trop écartés.
- **HP** (protection des zones claires) : au-dessus de HP, droite aussi. Les étoiles et le cœur ne sont pas compressés.

Chaque droite part du point de raccord avec la même pente que la courbe : pas de cassure visible.

### 3.5 Remettre entre 0 et 1

Enfin, on normalise :

> résultat = (T(x) − T(0)) / (T(1) − T(0))

### 3.6 Le point noir

Avant tout cela, on retire un **point noir** : la valeur sous laquelle il n'y a que du bruit.

> x' = (x − noir) / (1 − noir)

En couleur, chaque canal a son propre point noir (voir le réglage automatique).

### 4. Le réglage automatique

L'appli suit la méthode décrite dans le tutoriel GHS (documentation publique), traduite en règles :

1. **Mesurer le fond** de chaque canal : sa médiane (m) et son bruit (σ, estimé par l'écart absolu médian).
2. **Point noir**, un par canal, juste sous le fond : on ne coupe presque aucun pixel utile.
   En couleur classique, chaque canal reçoit le point noir qui amène son fond au **même niveau** que les autres (m − 2,8 σ du canal le moins bruité).
   Sans cela, une petite dominante du fond (pollution lumineuse, capteur) devient énorme après l'étirement : tout le ciel vire au bleu ou au vert.
   C'est la **neutralisation du fond**. La courbe, elle, reste la même pour les trois canaux.
   Une limite supplémentaire sur le 0,1e centile empêche une médiane dominée par la nébuleuse de couper trop de valeurs sombres.
3. **SP** juste à gauche du sommet de l'histogramme : SP = m − k·σ (k = 0,5 pour une galaxie, 1 pour une nébuleuse).
4. **b élevé** au premier passage (10 pour une galaxie, 6 pour une nébuleuse, 12 pour un amas).
5. **Chercher D** pour que le fond arrive à la luminosité visée (0,18 pour une galaxie, 0,22 pour une nébuleuse, 0,15 pour un amas). La courbe monte toujours : on peut chercher par **dichotomie**.
6. Si le fond reste trop sombre, **second passage** avec b = 2.
7. **Luminosité du ciel** : mesurer des cases valides et peu texturées, retenir celles entre les 20e et 40e centiles de luminosité pour écarter les bordures très sombres et les zones brillantes. Une courbe monotone commune aux couleurs vise un ciel à 12 % pour une galaxie, 14 % pour une nébuleuse ou un objet inconnu, 10 % pour un amas, sans éclaircir un ciel déjà plus sombre. Ces nombres sont des propositions esthétiques dans l’image étirée, pas une mesure physique du ciel.

Le curseur **Luminosité du ciel** ajuste immédiatement l’aperçu. Il ne relève pas le point noir : les nuances restent ordonnées et les niveaux au-dessus de 75 % sont conservés. Une courbe sombre réduit néanmoins la visibilité des détails faibles : compare les filaments avant d’appliquer. **Sans ajustement du ciel** retrouve la courbe GHS seule. Les options avancées restent disponibles.

Cette mesure est une estimation, notamment si l’objet remplit tout le champ. Avec trop peu de cases fiables, l’ajustement automatique du ciel n’est pas proposé. Une ancienne recette conserve exactement son rendu tant que ses réglages ne sont pas modifiés.

En bi-bande, chaque couleur est étirée **séparément** : le rouge (Hα) et le bleu-vert (OIII) n'ont pas le même fond.

### 5. Pseudo-code

```
fonction réglage_auto(image, type_objet):
    style ← cible, b, k selon type_objet
    pour chaque canal:
        m, σ ← médiane et bruit du fond
        noir ← min(centile_0,1%, max(0, m − 2,8·σ))
        m ← (m − noir) / (1 − noir)        // le fond après le point noir
        sp ← max(0, m − k·σ)
        // dichotomie : la courbe monte quand la force monte
        bas ← 0 ; haut ← 12
        répéter 60 fois:
            force ← (bas + haut) / 2
            si courbe(force, b, sp)(m) < cible: bas ← force
            sinon: haut ← force
    rendre noir, sp, force pour chaque canal, et b
```

### 6. Le code commenté

Extrait de `crates/hp-process/src/ghs.rs`, la courbe de base :

```rust
/// T(x) pour x ≥ 0, selon b (équations publiées par Cranfield et Shelley).
fn base(&self, x: f64) -> f64 {
    let (d, b) = (self.d, self.b);
    if (b + 1.0).abs() < 1e-9 {
        (d * x).ln_1p() // logarithmique (b = −1) : ln(1 + D·x)
    } else if b < 0.0 {
        (1.0 - (1.0 - b * d * x).powf((b + 1.0) / b)) / (d * (b + 1.0)) // intégrale
    } else if b.abs() < 1e-9 {
        1.0 - (-d * x).exp() // exponentielle (b = 0)
    } else {
        1.0 - (1.0 + b * d * x).powf(-1.0 / b) // hyperbolique (b > 0 ; harmonique pour b = 1)
    }
}
```

On ne teste pas `b == -1.0` exactement : un calcul en virgule flottante peut donner −0,999 999 999. On regarde si l'écart est minuscule (`< 1e-9`).

Les calculs se font en `f64` (double précision) : près de zéro, les différences sont minuscules.

La recherche de D, par dichotomie :

```rust
fn solve_stretch(x: f64, target: f64, b: f64, sp: f64, lp: f64, hp: f64, max: f64) -> f64 {
    let at = |s: f64| GhsCurve::new(s, b, sp, lp, hp).apply(x);
    if at(max) < target {
        return max; // même la force maximale ne suffit pas : on s'arrête là
    }
    let (mut lo, mut hi) = (0.0, max);
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if at(mid) < target { lo = mid } else { hi = mid }
    }
    0.5 * (lo + hi)
}
```

### Parallèle PHP

La dichotomie, c'est le jeu « plus grand, plus petit » :

```php
function trouverForce(callable $courbe, float $fond, float $cible): float {
    [$bas, $haut] = [0.0, 12.0];
    for ($i = 0; $i < 60; $i++) {
        $milieu = ($bas + $haut) / 2;
        if ($courbe($milieu, $fond) < $cible) { $bas = $milieu; } else { $haut = $milieu; }
    }
    return ($bas + $haut) / 2;
}
```

À chaque tour, l'intervalle est coupé en deux. Après 60 tours, il fait 12 / 2⁶⁰ : bien plus fin que nécessaire.

### L'aperçu en direct

Quand tu bouges un curseur, l'appli ne recalcule pas l'image (24 millions de pixels).
Elle calcule la courbe sur 65 536 points, puis l'écran lit la courbe comme une table de correspondance.
En PHP, ce serait un tableau `$table[$valeur]` rempli une fois, au lieu d'appeler la fonction pour chaque pixel.

## Exercice

### 7. Petit exercice

Avec la courbe harmonique (b = 1), SP = 0, et D = 6,39 :

1. Calcule le résultat pour x = 0,02 (n'oublie pas de diviser par T(1) = 0,865).
2. Un fond à 0,01 et des bras à 0,02 : quel écart avant ? Quel écart après ? L'étirement a-t-il « écarté » les nuances ?
3. Dans l'appli, ouvre les options avancées de l'étape 7 et monte le point de symétrie bien au-dessus du sommet de l'histogramme. Que devient le fond ? Pourquoi ?

<details><summary>Réponses</summary>

1. 1 + 6,39 × 0,02 = 1,128 ; T = 1 − 1/1,128 = 0,113 ; résultat ≈ 0,131.
2. Avant : 0,02 − 0,01 = 0,01. Après : 0,131 − 0,069 = 0,062. L'écart est multiplié par 6 : les bras se détachent du fond.
3. Le fond passe à gauche du point de symétrie, là où la courbe est retournée : il est assombri, et l'éclaircissement profite à des zones plus claires. Le fond devient noir et les détails faibles disparaissent.

</details>
