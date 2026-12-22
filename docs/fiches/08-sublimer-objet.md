---
rubrique: Traitements
titre: "Sublimer l’objet"
resume: "On renforce les détails à plusieurs échelles et les couleurs de l’objet avec une protection progressive du fond du ciel et des étoiles."
lot: 8
---

# Sublimer l’objet

## L’idée

Imagine un égaliseur audio. Les graves donnent la forme générale, les médiums révèlent les filaments et les aigus contiennent les grains les plus fins. Ici, on règle surtout les couches intermédiaires.

```text
image légèrement floue ──┐
                         ├─ différence → détails de cette taille
image davantage floue ──┘
```

On mesure où se trouve le signal et où se trouvent les étoiles. Le traitement s’atténue vers le ciel et autour des sources ponctuelles.

## Voir l’effet dans le comparateur

Ajuste l’image à la fenêtre et choisis un filament dans la nébuleuse. Augmente d’abord le contraste local. Le filament clair ressort et les creux qui le bordent se marquent. Si le traitement rend le grain ou un halo trop visibles, réduis l’intensité.

Augmente ensuite la saturation. Les teintes déjà présentes gagnent en intensité. La courbe des rouges permet de renforcer cette famille seule. Sur ces graphes, l’axe horizontal va des ombres aux hautes lumières et la hauteur d’un point dose le traitement. Observe le relief de l’histogramme pour cibler les tons où il y a du signal. La courbe de luminosité sert, elle, à éclaircir ou assombrir des tons.

## Protéger les détails faibles

Dans **Options avancées**, le diagnostic affiche en noir le ciel protégé ou en blanc les structures et les couleurs jugées fiables. Il ne figure jamais dans un export. Les cartes sont des estimations. Regarde aussi l’image à 100 %.

- **Filaments** dose les couches fines. **Structures larges** agit sur les couches plus étendues. Ces deux réglages multiplient le contraste local.
- **Inclure les structures faibles** étend progressivement le traitement vers les nébulosités peu lumineuses. Diminue ce réglage si du grain apparaît.
- **Protection du bruit coloré** limite la saturation dans les zones où les couleurs varient de façon incohérente. À zéro, seule cette protection est désactivée. Le réglage du ciel effectué à l’étirement est conservé.

Après séparation, **Quantité d’étoiles** dose le calque réintégré. **Taille** atténue les épaules des profils. La luminosité et la saturation des étoiles se règlent séparément. Ces réglages restent partagés avec la finalisation et ne modifient pas le calque de la nébuleuse. Les cœurs déjà blancs ne retrouvent pas leur couleur d’origine.

## Les maths

1. On lisse la luminance avec un filtre à cinq coefficients. On espace progressivement les coefficients pour regarder des structures de plus en plus larges. Chaque différence entre deux lissages consécutifs forme une couche de détail. [Application astronomique de la transformée à trous](https://arxiv.org/abs/0903.3383)
2. On pondère les couches moyennes selon la taille de l’objet, puis on limite les corrections fortes. On multiplie le résultat par le masque. Il vaut zéro sur le fond et sur le cœur des étoiles identifiées.
3. En couleur, on sépare la clarté `L` de la couleur `a, b` dans Oklab. Multiplier `a` et `b` par le même facteur change la chroma en gardant la teinte. Pour les couleurs qui sortent de la gamme d’affichage, on réduit ce facteur jusqu’à retrouver une couleur affichable. [Publication d’Oklab](https://bottosson.github.io/posts/oklab/)
4. On relie les points de la courbe de luminosité par une interpolation cubique monotone. Un ton plus clair reste au moins aussi clair que le ton qui le précède. [Interpolation de Fritsch et Carlson](https://doi.org/10.1137/0717021)

```text
detail = somme des couches pondérées
clarté = clarté initiale + masque × correction de clarté
chroma = chroma initiale × (1 + masque × confiance couleur × gain de saturation)
```

Le masque s’applique pixel par pixel. Comme avec un tableau PHP, la même position `i` dans chaque tableau désigne le même pixel.

```rust
// Le moteur borne le contraste extrême pour réduire les halos.
let couche = 0.06_f32;
let masque = 0.8;
let gain = 0.5;
let delta = masque * gain * couche / (1.0 + 8.0 * couche.abs());
let clarte = 0.45 + delta;
```

## Les palettes

En HOO, l’hydrogène apparaît en rouge et l’oxygène donne le vert et le bleu. Une image bi-bande peut utiliser cette palette. En SHO, les trois bandes distinctes sont le soufre en rouge, l’hydrogène en vert et l’oxygène en bleu. Le réglage doré atténue la composante verte.

## Exercice

Un fond lisse vaut 0,40. Les couches intermédiaire et fine valent respectivement 0,06 et −0,01. Quel résultat donne un doublement de la couche intermédiaire, avant le masque et la limitation du gain ?

<details><summary>Solution</summary>

0,40 + 2 × 0,06 − 0,01 = 0,51. Le pixel avec ses détails d’origine valait 0,45.

</details>
