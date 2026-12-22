---
rubrique: Traitements
titre: "Recadrer : trouver les bords abîmés"
resume: "Après l’empilement, l’appli examine les bords pour repérer les zones vides, plus bruitées ou plus sombres que le reste de l’image."
lot: 5
---

# Recadrer : trouver les bords abîmés

## L’idée

### 1. L'intuition

Pendant une nuit, tu prends par exemple 100 poses de 3 minutes.
Entre deux poses, le télescope bouge un tout petit peu : suivi imparfait, décalage volontaire (le *dithering*), rotation du champ.
Pour empiler, le logiciel **aligne** les poses sur les étoiles. Les poses alignées ne se recouvrent plus exactement :

```
 pose 1   ┌──────────┐
 pose 2     ┌──────────┐        au centre : les 3 poses se recouvrent
 pose 3   ┌──────────┐          sur les bords : 1 ou 2 poses seulement
            ↑ zone commune ↑
```

Au centre, chaque pixel est la moyenne de 100 poses. Près du bord, de 30, de 10, ou d'aucune.
Résultat sur le bord :

- des bandes **vides** (valeur 0) là où aucune pose n'arrive ;
- des bandes **plus bruitées** là où il y a moins de poses ;
- parfois une bande **plus sombre**.

Ces bords trompent les étapes suivantes : le retrait du gradient et l’équilibrage des couleurs les prendraient pour du ciel.
On les coupe donc **avant**.

### 2. Le visuel : le bruit, ligne par ligne

Imagine qu'on mesure le bruit de chaque colonne, de la gauche vers la droite :

```
bruit
  ▲
  │█
  │█▆
  │█▆▃▂▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁   ← niveau du centre
  └──────────────────────────▶ colonne
   ↑ ↑
   vide, puis trop bruité : on coupe ici
```

Tant que la colonne est nettement plus bruitée que le centre (plus de 1,5 fois), elle est abîmée.
L'appli fait de même pour les quatre côtés.

## Les maths

### 3. Les maths, pas à pas

### 3.1 La médiane : le « milieu » qui ne se laisse pas tromper

Pour connaître le fond du ciel d'une ligne, on ne prend pas la moyenne : une seule étoile brillante la ferait grimper.
On prend la **médiane** : on range les valeurs, on prend celle du milieu.

Exemple : 0,05 · 0,05 · 0,06 · 0,05 · **0,90** (une étoile).
Moyenne : 0,222 (faussée). Médiane : on range → 0,05 · 0,05 · 0,05 · 0,06 · 0,90 → **0,05**. Juste.

### 3.2 Le bruit : l'écart absolu médian (MAD)

Le bruit, c'est de combien les pixels s'écartent les uns des autres.
On regarde l'écart entre **chaque pixel et son voisin** : une galaxie ou un dégradé changent peu d'un pixel au suivant ; le bruit, lui, change à chaque pixel.

1. Pour chaque paire de voisins, on calcule |b − a| (écart en valeur absolue).
2. On prend la **médiane** de ces écarts.
3. On convertit en écart-type : σ = médiane ÷ (0,6745 × √2) ≈ médiane ÷ 0,954.

Pourquoi ces nombres ? Pour un bruit « en cloche » (gaussien), la moitié des valeurs s'écarte de moins de 0,6745 σ du centre.
Et la différence de deux pixels a un bruit √2 fois plus fort qu'un pixel seul.

### 3.3 Pourquoi moins de poses = plus de bruit

Empiler N poses divise le bruit par **√N**.

| Poses empilées | Bruit (le centre = 1) |
|---|---|
| 100 | 1 |
| 44 | 1,5 |
| 25 | 2 |
| 4 | 5 |

La règle « plus de 1,5 fois le bruit du centre » revient donc à « moins de 44 % des poses ».

### 3.4 Éplucher l'image

On ne coupe pas les quatre côtés d'un coup. L'appli **épluche** :

1. elle mesure les quatre lignes qui bordent le cadre (haut, bas, gauche, droite) ;
2. si l'une est abîmée, elle retire la plus abîmée ;
3. elle recommence avec le nouveau cadre, jusqu'à ce que les quatre bords soient sains.

Chaque bord n'est mesuré que sur la longueur du cadre courant.
C'est ce qui permet de couper proprement les **coins noirs** d'une image tournée : on enlève un peu de chaque côté, à tour de rôle.

### 4. Le pseudo-code

```
référence ← bruit mesuré au centre de l'image (écarts entre voisins)

cadre ← image entière
répéter :
    pour chacun des 4 côtés du cadre :
        ligne ← les pixels de ce côté, sur la longueur du cadre
        abîmée si : plus de 1 % de pixels vides
                 ou bruit(ligne) > 1,5 × référence
                 ou médiane(ligne) nettement sous celle de la ligne
                    située 48 lignes plus à l'intérieur (marche brusque)
    si aucun côté n'est abîmé : arrêter
    retirer une ligne du côté le plus abîmé
    noter la raison (vide, bruit, marche sombre) pour ce côté
ajouter 2 pixels de marge sur les côtés coupés
```

**Pourquoi une « marche » et pas « plus sombre que le fond » ?** Sur une nébuleuse, le ciel loin de l'objet est naturellement plus sombre que la moyenne de l'image. Comparer chaque bord au fond global faisait couper du ciel propre (retour de démo sur IC 5070, 13 % coupés à tort). On compare donc chaque ligne à sa voisine plus à l'intérieur : un dégradé doux ne bouge presque pas sur 48 lignes, un bord abîmé fait une marche nette (plus de 6 fois le bruit et plus d'un quart du niveau).

### 5. Le code commenté

Extrait de `crates/hp-analyze/src/edges.rs` :

```rust
/// Bruit (écart-type) estimé à partir des écarts entre pixels voisins.
fn noise_from_diffs(diffs: &mut [f32]) -> f32 {
    median(diffs) / (0.6745 * std::f32::consts::SQRT_2)
}

fn median(v: &mut [f32]) -> f32 {
    let mid = v.len() / 2;
    // « select_nth » range juste assez pour trouver l'élément du milieu : plus rapide qu'un tri.
    *v.select_nth_unstable_by(mid, f32::total_cmp).1
}
```

Le recadrage lui-même (`crates/hp-process/src/crop.rs`) recopie les pixels du cadre, sans rien recalculer.
Les quarts de tour aussi : pour chaque pixel de l'image finale, on cherche d'où il vient.

**Parallèle PHP** : avec GD, on ferait

```php
$propre = imagecrop($img, ['x' => 162, 'y' => 92, 'width' => 5838, 'height' => 3908]);
$tournee = imagerotate($propre, -90, 0);   // un quart de tour dans le sens des aiguilles
imageflip($tournee, IMG_FLIP_HORIZONTAL);  // « Retourner »
```

Et la médiane d'un tableau :

```php
sort($valeurs);
$mediane = $valeurs[intdiv(count($valeurs), 2)];
```

## Exercice

### 6. Petit exercice

1. 100 poses au centre, 25 sur le bord. De combien le bruit du bord est-il plus fort ?
2. Une ligne a ces écarts entre voisins : 0,002 · 0,001 · 0,003 · 0,002 · 0,040. Quelle est leur médiane ? Quel bruit σ en déduis-tu ?
3. Le centre a un bruit de 0,0015. Cette ligne est-elle abîmée ?

<details><summary>Réponses</summary>

1. √(100 / 25) = √4 = **2 fois** plus fort.
2. Rangés : 0,001 · 0,002 · 0,002 · 0,003 · 0,040 → médiane **0,002** (l'étoile à 0,040 ne compte pas). σ ≈ 0,002 ÷ 0,954 ≈ **0,0021**.
3. 0,0021 ÷ 0,0015 = 1,4. C'est sous 1,5 : la ligne est **saine**.

</details>
