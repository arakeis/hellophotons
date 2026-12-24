---
rubrique: Traitements
titre: "Retirer le gradient du ciel"
resume: "On mesure le ciel dans plusieurs zones, puis on ajuste une surface lisse. On soustrait sa variation en protégeant les zones où le ciel ne peut pas être mesuré."
lot: 6
---

# Retirer le gradient du ciel

## L'idée

Imagine une nébuleuse avec un filament faible. À gauche, la lumière d’une ville ajoute un voile. Si le voile vaut presque la même chose de part et d’autre du filament, le filament garde son contraste quand on soustrait ce voile.

```text
coupe de l’image  ─────╱╲────────╱────────
fond estimé       ──────────────╱────────
image corrigée    ─────╱╲────────────────
                        filament
```

On mesure le ciel dans de petites cases. La **médiane** est la valeur du milieu. Elle bouge peu quand quelques pixels contiennent une étoile. On retire aussi les valeurs très éloignées de la médiane, puis on la recalcule. Un halo faible qui remplit une case peut encore déplacer la mesure. L’outil **Protéger une zone** exclut donc les cases qui recoupent la zone marquée. La vue **Ciel détecté** montre les cases utilisées.

## Les maths

1. Sur une ligne, une droite s’écrit (a + bx). La valeur (a) représente le fond au centre. La valeur (b) donne la pente.
2. Sur une image, on ajoute la direction verticale. Le plan du ciel devient (a + bx + cy).
3. Pour chaque mesure, on calcule l’écart entre le fond mesuré et la surface. Les **moindres carrés** choisissent les coefficients qui minimisent la somme des écarts au carré. On écarte les mesures incompatibles avec le modèle, puis on ajuste à nouveau.
4. On ajuste sur une partie des mesures et on vérifie la prédiction sur les autres. Une courbure apporte quelque chose si sa prédiction s’améliore sur ces mesures gardées à part.
5. Pour chaque canal, on soustrait la variation du modèle. Si le fond estimé vaut 130 à gauche et 100 à droite, avec une référence à 110, on retire 20 à gauche et on ajoute 10 à droite. Les deux valeurs de fond arrivent à 110.

La pollution lumineuse ajoute du signal, donc on soustrait sa variation. Le **vignettage** atténue le signal reçu par l’optique. On le corrige en divisant par un flat normalisé lors de la calibration des brutes. [Documentation sur l’extraction du fond](https://siril.readthedocs.io/en/stable/processing/background.html)

### Choisir la correction dans GraXpert

Si une lueur éclaire un côté du champ, essaie **Soustraction**. Si les quatre coins sont assombris, la **Division** peut compenser une partie de la perte de lumière. Elle amplifie aussi le bruit des bords. Un bon flat reste préférable. [Calculs de GraXpert](https://graxpert.com/docs/10-algorithms/)

HelloPhotons propose **Division** quand il repère un vignettage possible et que le bilan confirme qu’aucune pose retenue n’a reçu de flat. Une image importée seule ne donne pas cette certitude. Tu peux toujours choisir le mode.

Prévisualise les deux modes avec le même lissage. Le graphique indique le plus grand écart entre la médiane de chaque coin et celle de toute l’image, sur le vert ou en monochrome. Un chiffre faible indique un fond plus uniforme. Vérifie aussi les étoiles et les nébulosités faibles dans le comparateur avant de valider.

### Pseudo-code

```text
mesures = médianes robustes des cases de ciel
plan = ajuster et vérifier sur des cases gardées à part
si les mesures sont trop rares ou la prédiction trop incertaine
    conserver l’image
sinon
    pour chaque canal
        fond_normal = médiane du modèle aux positions de ciel
        image_corrigée = image - intensité × (modèle - fond_normal)
```

Le tableau `mesures` joue le même rôle qu’un tableau de lignes en PHP. Chaque ligne contient la position et un niveau par canal. Le code commence par [mesurer les cases](../../crates/hp-analyze/src/sky.rs), puis [ajuste et soustrait la surface](../../crates/hp-process/src/gradient.rs).

## Exercice

Quatre cases sont aux coordonnées ((0,0)), ((2,0)), ((0,2)) et ((2,2)). Elles donnent respectivement 100, 120, 110 et 130. Trouve (a), (b) et (c). Calcule la valeur prévue au point ((1,1)). Si un pixel y vaut 121 et que le modèle à cet endroit est aussi le niveau de référence, quel est le signal du filament au-dessus du fond ?

<details>
<summary>Solution</summary>

(a=100), (b=10) et (c=5). Le modèle donne 115 au point ((1,1)). Le filament dépasse le fond de (121-115=6) unités. Ce contraste local reste de 6 unités lorsque la correction est la même pour le filament et le ciel voisin.

</details>
