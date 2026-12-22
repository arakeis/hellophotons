---
rubrique: Traitements
titre: "De 32 bits à 8 bits : enregistrer une image"
resume: "À l’export 8 bits, chaque valeur rejoint l’une des 256 nuances par canal. Un léger tramage atténue les bandes dans les dégradés."
lot: 4
---

# De 32 bits à 8 bits : enregistrer une image

## L’idée

### 1. L'intuition

Dans l'appli, chaque pixel est un nombre à virgule entre 0 (noir) et 1 (blanc), en **32 bits flottants**.
Entre 0 et 1, il y a des milliards de valeurs possibles : 0,0213, 0,02131, 0,021312…

Un fichier PNG ou JPEG range chaque couleur dans **un octet** : 8 bits, donc 2⁸ = **256 nuances**, de 0 à 255.
Un TIFF 16 bits en range 2¹⁶ = **65 536**.

Exporter, c'est donc **ranger chaque valeur dans la case la plus proche**.
Comme des températures mesurées au centième de degré, qu'on arrondirait au degré près pour un bulletin météo.

| Format | Nuances par couleur | Usage |
|---|---|---|
| PNG, JPEG | 256 | partager, écran, web |
| TIFF 16 bits | 65 536 | imprimer, retravailler |
| FITS, XISF 32 bits | des milliards | archive, autre logiciel astro |

### 2. Le visuel : les bandes, et le tramage qui les efface

Un fond de ciel monte doucement, par exemple de 0,100 à 0,104 sur 1 000 pixels.
En 256 nuances, cela ne fait qu'**une seule marche** : 0,100 × 255 = 25,5 et 0,104 × 255 = 26,5.
Résultat : deux larges bandes, avec une frontière nette au milieu. L'œil la voit tout de suite.

```
vraie valeur   : ▁▁▁▂▂▂▂▃▃▃▃▄▄▄▄▅   (monte doucement)
arrondi simple : ▁▁▁▁▁▁▁▁▅▅▅▅▅▅▅▅   (une marche : une bande)
avec tramage   : ▁▁▅▁▁▅▁▅▁▅▅▁▅▅▅▅   (mélange fin : l'œil voit un dégradé)
```

Le **tramage** ajoute un bruit minuscule (moins d'une nuance) avant d'arrondir.
Près de la frontière, certains pixels tombent d'un côté, d'autres de l'autre.
De loin, l'œil fait la moyenne : il voit de nouveau un dégradé régulier.
C'est la même idée que les points d'une photo imprimée dans un journal.

## Les maths

### 3. Les maths, pas à pas

### 3.1 Passer de 0–1 à 0–255

On multiplie par 255 :

- 0 → 0 (noir) ;
- 1 → 255 (blanc) ;
- 0,5 → 127,5.

Puis il faut un **nombre entier**. Deux façons :

- **arrondir** (16 bits) : 127,5 → 128. L'erreur est d'au plus une demi-nuance ;
- **tramer** (8 bits) : on ajoute un nombre au hasard `t` entre 0 et 1, puis on garde la partie entière.

### 3.2 Pourquoi le tramage ne change pas la luminosité moyenne

Prenons 127,3. On ajoute `t`, puis on garde la partie entière :

- si `t` < 0,7, on obtient 127 (70 % des cas) ;
- si `t` ≥ 0,7, on obtient 128 (30 % des cas).

Moyenne : 0,7 × 127 + 0,3 × 128 = **127,3**. Exactement la vraie valeur.
Chaque pixel se trompe d'au plus une nuance, mais une zone entière garde sa bonne luminosité.

### 3.3 Et en 16 bits ?

On multiplie par 65 535 et on arrondit.
Une nuance 16 bits vaut 1/65 535 ≈ 0,000015 : bien trop fin pour que l'œil voie des bandes. Pas besoin de tramage.

### 4. Le pseudo-code

```
pour chaque pixel p et chaque couleur c :
    v ← valeur entre 0 et 1 (on coupe ce qui dépasse)
    si 8 bits :
        t ← nombre « au hasard » entre 0 et 1, toujours le même pour ce pixel
        octet ← partie entière de (v × 255 + t), au plus 255
    si 16 bits :
        mot ← arrondi de (v × 65 535)
```

Le « hasard » est **reproductible** : il dépend seulement de la position du pixel.
Exporter deux fois la même image donne deux fichiers identiques.

### 5. Le code commenté

Extrait de `crates/hp-io/src/export.rs` :

```rust
/// Pixels en 8 bits, entrelacés (R, V, B, R, V, B…), avec tramage.
pub fn to_u8(img: &Image) -> Vec<u8> {
    let (n, len) = (img.channels(), img.plane_len());
    (0..len * n)
        .into_par_iter()                          // tous les cœurs du processeur en même temps
        .map(|k| {
            let (i, c) = (k / n, k % n);          // pixel i, couleur c
            let v = img.plane(c)[i].clamp(0.0, 1.0) * 255.0 + noise(k);
            v.floor().min(255.0) as u8            // partie entière, jamais plus que 255
        })
        .collect()
}
```

- `clamp(0.0, 1.0)` coupe ce qui dépasse (un pixel à 1,02 devient 1).
- `noise(k)` rend un nombre entre 0 et 1, toujours le même pour le même `k`.
- L'image de travail range ses couleurs en **plans** (tout le rouge, puis tout le vert…). Un PNG les veut **entrelacées** (R, V, B d'un pixel, puis du suivant) : d'où `k / n` et `k % n`.

**Parallèle PHP** : avec la bibliothèque GD, on ferait la même chose à la main, puis on enregistre :

```php
$v = min(max($valeur, 0), 1);                       // couper entre 0 et 1
$octet = min(255, (int) floor($v * 255 + mt_rand() / mt_getrandmax()));
imagesetpixel($img, $x, $y, imagecolorallocate($img, $octet, $octet, $octet));
imagepng($img, 'M51.png');                          // ou imagejpeg($img, 'M51.jpg', 92);
```

### 6. Le JPEG, en deux mots

Le PNG garde exactement les 256 nuances de chaque pixel : il est **sans perte**.
Le JPEG, lui, simplifie les petits détails que l'œil remarque peu, pour un fichier bien plus léger.
La **qualité** (92 % par défaut dans l'appli) règle ce compromis.
Pour l'astro, évite de descendre sous 85 % : le bruit du fond devient des petits carrés.

## Exercice

### 7. Petit exercice

1. Combien de nuances 16 bits tombent dans **une seule** nuance 8 bits ?
2. Le fond du ciel vaut 0,0400 dans ton image. Quelle nuance 8 bits obtiens-tu ? Quelle nuance 16 bits ?
3. Avec tramage, sur 1 000 pixels qui valent tous 0,0400, combien vaudront environ 10, et combien 11 ?

<details><summary>Réponses</summary>

1. 65 536 / 256 = **256** nuances 16 bits par nuance 8 bits.
2. 0,04 × 255 = 10,2 → **10** en arrondi. 0,04 × 65 535 = 2 621,4 → **2 621**.
3. 10,2 : environ **800 pixels à 10** et **200 à 11**. Moyenne : 10,2.

</details>
