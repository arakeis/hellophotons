---
rubrique: Traitements
titre: "Comment l'appli reconnaît le type d'image"
resume: "L’appli compare les formes dans les canaux rouge, vert et bleu. Si le vert et le bleu se ressemblent davantage, l’image est probablement bi-bande."
lot: 2
---

# Comment l'appli reconnaît le type d'image

## L’idée

### 1. L'intuition

Une image couleur, c'est trois images en noir et blanc superposées : le **canal** rouge, le canal vert et le canal bleu.

Avec une **caméra couleur classique (OSC)** et sans filtre spécial, chaque canal voit la même scène.
La galaxie, les étoiles et le fond sont présents partout, seulement un peu plus ou un peu moins forts.
Les trois canaux **se ressemblent**.

Avec un **filtre bi-bande**, c'est différent.
Le filtre ne laisse passer que deux couleurs très précises :

- la raie de l'**hydrogène alpha (Hα)**, rouge profond, qui arrive surtout dans le canal rouge ;
- la raie de l'**oxygène III (OIII)**, bleu-vert, qui arrive dans le vert et le bleu.

L'hydrogène et l'oxygène ne sont pas rangés au même endroit dans une nébuleuse.
Résultat : le vert et le bleu se ressemblent entre eux, mais le rouge montre **d'autres formes**.

Enfin, une **caméra monochrome** ne donne qu'un seul canal. Là, pas besoin de mesurer.

### 2. Le visuel

On prend chaque pixel et on le place sur un graphique : sa valeur dans le rouge en bas, sa valeur dans le vert à gauche.
C'est un **nuage de points**.

```
 Caméra couleur classique           Filtre bi-bande
 (rouge et vert se ressemblent)     (rouge et vert différents)

 vert                               vert
  │            · ·                   │   ·      ·    ·
  │         · ·· ·                   │ ·   ·  ·    ·   ·
  │      · ···                       │    ·  ·   ·  ·
  │   · ··                           │  ·   ·    ·   ·  ·
  │ ···                              │ ·  ·    ·  ·    ·
  └──────────────── rouge            └──────────────── rouge
   les points suivent une ligne       les points sont éparpillés
   → corrélation proche de 1          → corrélation faible
```

Quand les points suivent une ligne qui monte, les deux canaux « montent et descendent ensemble ».
Le **coefficient de corrélation** mesure à quel point le nuage ressemble à cette ligne.

## Les maths

### 3. Les maths, pas à pas

Le coefficient de corrélation de Pearson se note `r`. Il va de −1 à 1 :

- `r = 1` : les deux canaux varient exactement ensemble ;
- `r = 0` : aucun lien ;
- `r = −1` : quand l'un monte, l'autre descend.

Prenons 4 pixels, avec leur valeur dans le rouge (R) et dans le vert (V) :

| pixel | R | V |
|---|---|---|
| 1 | 1 | 2 |
| 2 | 3 | 3 |
| 3 | 5 | 6 |
| 4 | 7 | 9 |

**Étape 1 · Les moyennes.**
Moyenne de R : (1 + 3 + 5 + 7) / 4 = **4**.
Moyenne de V : (2 + 3 + 6 + 9) / 4 = **5**.

**Étape 2 · Les écarts à la moyenne.** On retire la moyenne à chaque valeur.
Écarts de R : −3, −1, 1, 3.
Écarts de V : −3, −2, 1, 4.

**Étape 3 · Les produits des écarts.** Pixel par pixel, on multiplie l'écart de R par l'écart de V.
(−3)×(−3) = 9 ; (−1)×(−2) = 2 ; 1×1 = 1 ; 3×4 = 12. Somme : **24**.
Un produit positif veut dire « les deux sont du même côté de leur moyenne » : ils vont ensemble.

**Étape 4 · Les carrés des écarts.**
Pour R : 9 + 1 + 1 + 9 = **20**. Pour V : 9 + 4 + 1 + 16 = **30**.

**Étape 5 · La formule.**

```math
r = \frac{S_{RV}}{\sqrt{S_{RR}\,S_{VV}}}
  = \frac{24}{\sqrt{20 \times 30}}
  \approx 0{,}98
```

Ici, `S_RV` désigne la somme des produits des écarts. `S_RR` et `S_VV` sont les sommes des carrés pour le rouge et le vert.

0,98 : le rouge et le vert se ressemblent beaucoup.
Le dénominateur sert à ramener le résultat entre −1 et 1, quelle que soit la luminosité de l'image.

### 4. Deux précautions avant de mesurer

**Réduire l'image.** Le **bruit** (le grain aléatoire) est différent dans chaque canal.
Il ferait baisser `r` même sur une image couleur classique.
On réduit donc l'image à 128 pixels de côté, en faisant la **moyenne de blocs** de pixels.
Sur une image de 6 000 pixels, chaque point est la moyenne de 47 × 47 pixels : le bruit s'efface, les formes restent.

**Écrêter les extrêmes.** Quelques étoiles très brillantes pèseraient trop dans les sommes.
On ramène chaque valeur entre le 1ᵉʳ et le 99ᵉ **centile** (les valeurs sous lesquelles se trouvent 1 % et 99 % des pixels).

### 5. La règle de décision

1. Une seule couche → **mono**.
2. Trois canaux identiques → **mono** (enregistrée en couleur).
3. Le nom du filtre dans l'en-tête est un filtre bi-bande connu (L-eXtreme, L-eNhance, ALP-T, NBZ…) → **bi-bande**, sûr.
4. Vert-bleu ≥ 0,85 et rouge nettement moins ressemblant (au moins 0,15 de moins) → **bi-bande**, à vérifier.
5. Les trois coefficients ≥ 0,8 → **couleur classique** (sûr si tous ≥ 0,9).
6. Sinon → **couleur classique**, à vérifier.

« À vérifier » s'affiche dans le panneau : l'appli propose, tu confirmes.

**Limite connue.** Une nébuleuse en émission photographiée **sans** filtre peut ressembler à une image bi-bande : son rouge (Hα) est très différent du vert et du bleu.
C'est pour ça que l'appli dit « à vérifier » dans ce cas, et que le nom du filtre l'emporte quand il est connu.

### 6. Pseudo-code

```
fonction deviner_type(image, filtre):
    si image a 1 canal: retourner MONO
    pour chaque canal c: petit[c] = moyenne_par_blocs(image[c], 128)
    si petit[R] == petit[V] == petit[B]: retourner MONO
    pour chaque canal c: petit[c] = écrêter(petit[c], centile 1, centile 99)
    rv = pearson(petit[R], petit[V])
    rb = pearson(petit[R], petit[B])
    vb = pearson(petit[V], petit[B])
    si filtre est bi-bande: retourner BI_BANDE (sûr)
    si vb >= 0,85 et min(rv, rb) <= vb - 0,15: retourner BI_BANDE (à vérifier)
    si min(rv, rb, vb) >= 0,8: retourner COULEUR (sûr si >= 0,9)
    retourner COULEUR (à vérifier)
```

### 7. Le code commenté

Extrait de `crates/hp-analyze/src/image_type.rs` :

```rust
/// Coefficient de corrélation de Pearson (0 si un canal est plat).
fn pearson(a: &[f32], b: &[f32]) -> f32 {
    let n = a.len() as f64;
    // Étape 1 : les moyennes.
    let ma = a.iter().map(|&x| x as f64).sum::<f64>() / n;
    let mb = b.iter().map(|&x| x as f64).sum::<f64>() / n;
    // Étapes 2 à 4 : écarts, produits, carrés, tout en une seule boucle.
    let (mut sab, mut saa, mut sbb) = (0.0, 0.0, 0.0);
    for (&x, &y) in a.iter().zip(b) {
        let (dx, dy) = (x as f64 - ma, y as f64 - mb);
        sab += dx * dy; // somme des produits
        saa += dx * dx; // carrés de a
        sbb += dy * dy; // carrés de b
    }
    // Étape 5 : la formule. Un canal tout plat n'a pas de forme : on renvoie 0.
    if saa == 0.0 || sbb == 0.0 { 0.0 } else { (sab / (saa * sbb).sqrt()) as f32 }
}
```

On calcule en `f64` (nombres à virgule plus précis) : sur 16 000 pixels, les sommes deviennent grandes et les petites erreurs d'arrondi s'additionneraient.

### Parallèle PHP

```php
function pearson(array $a, array $b): float {
    $ma = array_sum($a) / count($a);
    $mb = array_sum($b) / count($b);
    $sab = $saa = $sbb = 0.0;
    foreach ($a as $i => $x) {
        $dx = $x - $ma;
        $dy = $b[$i] - $mb;
        $sab += $dx * $dy;
        $saa += $dx * $dx;
        $sbb += $dy * $dy;
    }
    return ($saa == 0 || $sbb == 0) ? 0.0 : $sab / sqrt($saa * $sbb);
}
```

`a.iter().zip(b)` en Rust fait la même chose que `foreach ($a as $i => $x)` suivi de `$b[$i]` : parcourir les deux listes en même temps.

### L'en-tête, comme un tableau associatif

Les informations du fichier (objet, caméra, filtre, pose) sont lues comme dans un tableau PHP :
`$header['OBJECT'] ?? $props['Observation:Object:Name'] ?? null`.
Le nom trouvé est ensuite cherché dans le **catalogue intégré** : les 110 objets de Messier et une soixantaine d'objets NGC et IC célèbres.
« M51 », « M 51 », « Messier 51 », « NGC5194 » et « Whirlpool » mènent tous à la galaxie du Tourbillon.

## Exercice

### 8. Petit exercice

Quatre pixels, canal rouge et canal bleu :

| pixel | R | B |
|---|---|---|
| 1 | 1 | 2 |
| 2 | 3 | 2 |
| 3 | 5 | 6 |
| 4 | 7 | 6 |

1. Calcule `r` entre R et B, en suivant les 5 étapes.
2. Recommence avec B = 6, 2, 6, 2. Que remarques-tu ?

<details>
<summary>Solution</summary>

1. Moyennes : 4 et 4. Écarts de R : −3, −1, 1, 3. Écarts de B : −2, −2, 2, 2.
   Produits : 6 + 2 + 2 + 6 = 16. Carrés : 20 et 16.
   `r = 16 / √(20 × 16) = 16 / 17,89 ≈ 0,89`. Ils se ressemblent.
2. Écarts de B : 2, −2, 2, −2. Produits : −6 + 2 + 2 − 6 = −8. Carrés : 20 et 16.
   `r = −8 / 17,89 ≈ −0,45`. Négatif : quand le rouge monte, le bleu a tendance à descendre.
   Les formes ne se ressemblent pas.

</details>
