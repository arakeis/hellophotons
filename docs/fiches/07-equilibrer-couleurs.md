---
rubrique: Traitements
titre: "Équilibrer les couleurs"
resume: "On mesure le fond du ciel et le flux d’étoiles isolées pour estimer les décalages et les gains des canaux rouge, vert et bleu."
lot: 7
---

# Équilibrer les couleurs

## L’idée

Comme la balance des blancs d’un appareil photo, l’équilibrage a besoin d’une référence. En large bande, on prend une population d’étoiles isolées. La médiane de leurs couleurs donne un blanc approximatif. Une étoile rouge peut rester rouge.

```text
anneau autour de l’étoile → fond local par canal
disque sur l’étoile       → lumière de l’étoile + fond local
différence                → flux de l’étoile
```

On écarte les sources saturées, très étendues, proches du bord ou d’une autre étoile. Mesurer un flux dans un disque et estimer le fond dans un anneau est la photométrie d’ouverture. [Guide Photutils](https://docs.astropy.org/projects/photutils/en/stable/user_guide/aperture.html)

## Les maths

1. On prend la médiane des niveaux du ciel dans les mêmes zones calmes pour les trois canaux. Chaque canal a son niveau de fond, `fond[c]`.
2. Pour chaque étoile retenue, on calcule les rapports de flux R/V et B/V. On prend la médiane par rapport. En inversant ces deux médianes, on obtient les gains du rouge et du bleu. Le gain du vert vaut 1.
3. On enlève le fond d’un canal, on multiplie le signal par son gain, puis on ajoute le fond du vert. Les trois fonds s’alignent et le gain agit sur la lumière au-dessus du fond. Si tu décoches la neutralisation du ciel, on remet le fond d’origine de chaque canal.

```text
pour chaque canal c
    signal = pixel[c] − fond[c]
    sortie[c] = signal × gain[c] + fond_de_sortie[c]
```

Le calcul conserve les valeurs flottantes de l’image linéaire. Les vecteurs Rust jouent ici le rôle de tableaux PHP indexés par canal.

```rust
// R, V, B. Dans le moteur, ces valeurs viennent de l’analyse.
let fond = [0.038, 0.050, 0.042];
let gain = [1.0 / 1.20, 1.0, 1.0 / 0.80];
let pixel = [0.158, 0.150, 0.122];
let rouge = (pixel[0] - fond[0]) * gain[0] + fond[1];
```

En bande étroite, les canaux représentent des bandes d’émission différentes. On rapproche les niveaux du signal fort mesurable de celui du vert. Les étoiles gardent les couleurs produites par la palette. Un canal sans signal fiable garde son gain d’origine.

## Exercice

La médiane des étoiles d’un champ donne des flux R = 120, V = 100 et B = 80. Quels gains appliques-tu, et à quoi sert le décalage du fond ?

<details><summary>Solution</summary>

R × 0,833, V × 1 et B × 1,25. Les gains mettent les flux de référence à 100. Le décalage égalise les fonds du ciel.

</details>
