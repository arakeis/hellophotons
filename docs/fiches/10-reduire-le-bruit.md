---
rubrique: Traitements
titre: Réduire le bruit tout en préservant les détails
resume: Compare le grain entre les étoiles, puis suis un filament ténu.
mots: [débruitage, grain, ciel, ondelettes, seuil, RC Astro, NoiseXTerminator]
lot: 10
---

## L’idée

Sur un fond de ciel, des pixels voisins peuvent être tantôt un peu trop clairs, tantôt un peu trop sombres. Un filament se distingue par une forme qui se prolonge sur plusieurs pixels. Un petit détail faible peut quand même ressembler au grain. La loupe aide à faire la différence.

En phase linéaire, l’image est souvent trop sombre à l’écran. La loupe utilise le **même éclaircissement d’écran des deux côtés**. Glisse le curseur pour comparer une zone de ciel, puis déplace le cadre sur un filament ou une étoile. Tu peux aussi cliquer sur **Choisir une zone**, puis sur l’image. La molette ou les boutons **−** et **+** ajustent le zoom de la loupe de 50 % à 400 %. Clique sur le pourcentage pour revenir à 100 %.

Dans le moteur intégré, **Intensité** mélange l’image corrigée avec l’image d’origine. **Protection des détails** préserve davantage les structures. Si tu choisis **NoiseXTerminator**, **Prévisualiser NoiseXTerminator** lance le CLI RC Astro sur l’image entière et affiche le résultat dans la grande image et dans la loupe. Le bouton **Réduire le bruit** réutilise cet aperçu aux mêmes réglages. Le réglage **Intensité** devient alors celui de NoiseXTerminator. [Installation et activation du CLI](https://www.rc-astro.com/stand-alone-rc-astro-tools-installation-instructions/)

**Grain irrégulier** indique que le fond a été davantage lissé que le voisinage des étoiles. **Lissage marqué** indique que le grain a fortement baissé dans plusieurs zones du fond. Le bouton proposé place la loupe sur une zone mesurée et montre une correction plus douce à vérifier.

Après l’étirement ou la finition, reviens à **Réduire le bruit** et clique sur **Modifier**. La loupe compare les images avant l’étirement. **Appliquer les nouveaux réglages et recalculer la suite** reprend les réglages enregistrés des étapes suivantes.

## Les maths

### Mesurer le grain

Sur un fond presque uniforme, on soustrait deux pixels voisins. Si leur bruit est indépendant et a le même écart-type, celui de la différence est multiplié par la racine de deux. On prend la médiane des différences absolues pour qu’une étoile isolée pèse peu. La mesure est répétée dans plusieurs zones sombres. La corrélation des pixels dans une image empilée limite la précision de cette estimation. [Estimation du bruit par Starck et Murtagh](https://iopscience.iop.org/article/10.1086/316124)

```math
\widehat{\sigma} \approx \frac{\operatorname{médiane}(|x_i-x_{i+1}|)}{0{,}6745\sqrt{2}}
```

Le [[rapport signal/bruit|snr]] local affiché est une estimation dans le champ. Il rapporte un niveau lumineux mesuré au-dessus du fond au bruit du fond. Il est omis quand le ciel est incertain ou que le signal mesuré est trop proche de lui.

### Séparer les tailles

On fabrique cinq versions de plus en plus lissées. La différence entre deux versions successives montre les détails à la taille que ce lissage vient d’enlever. Pour chaque couche, la médiane des valeurs absolues mesurées sur le fond donne un seuil adapté. La dernière version lissée porte les grandes formes et reste dans l’image. Le filtre B3 sans décimation vient du cadre des ondelettes à trous ; les mesures par couche et les protections du moteur sont une variante HelloPhotons, pas l’estimateur itératif complet de Starck et Murtagh. [Contexte des méthodes multirésolution](https://arxiv.org/abs/0903.3383).

Le seuillage doux retire jusqu’à une valeur seuil au coefficient. Dans l’application, cette correction décroît dès qu’un coefficient devient nettement plus fort que le bruit. Un masque réduit aussi la correction autour des structures cohérentes et des étoiles. En couleur, la clarté et les écarts de couleur sont traités séparément.

Avant chaque lissage, un pixel très différent de ses voisins est remplacé par leur valeur du milieu. Sans cela, une étoile s’étalerait dans les grandes couches et protégerait le grain autour d’elle. L’étoile elle-même reste dans l’image.

```math
d=x_{\mathrm{fin}}-x_{\mathrm{lissé}}
\qquad
d_{\mathrm{adouci}} = \operatorname{signe}(d)\max\left(|d|-t,\,0\right)
```

### Remonter les creux

Dans le grain, quelques pixels tombent bien plus bas que les autres. L’étirement les transforme en **points noirs**. Le moteur compare chaque pixel au carré de 9 pixels de côté qui l’entoure. S’il descend de plus de deux fois le bruit de sa zone, il est remonté jusqu’à cette limite. Cette limite n’assombrit jamais un pixel.

Un vrai trait sombre, comme une fine traînée de poussière, se prolonge sur plusieurs pixels. Un creux aligné avec ses voisins est donc mieux conservé. Un trait très fin et très faible peut quand même s’éclaircir un peu : vérifie-le dans la loupe.

### Pseudo-code

```text
mesurer le bruit des couches sur plusieurs zones de ciel
mesurer le bruit de chaque zone de 64 pixels
pour chaque couche de détail
    calculer la correction de seuillage dans le ciel et sur l’objet
    réduire cette correction là où la couche révèle une structure
ajouter les corrections à l’image, dosées par l’intensité
remonter les creux trop profonds, sauf ceux qui forment un trait
```

### Le calcul en PHP

```php
function seuilDoux(float $detail, float $seuil): float {
    $amplitude = max(abs($detail) - $seuil, 0.0);
    return $detail < 0 ? -$amplitude : $amplitude;
}
```

Cette fonction illustre la rampe de base. Dans le moteur, on garde la différence entre le coefficient corrigé et le coefficient d’origine. C’est cette correction qui est pondérée par le masque et par l’intensité.

## Exercice

Applique un seuil doux de 2 aux valeurs `[-7, -3, -2, -1, 0, 1, 3, 8]`. Une fois le seuil trouvé, mélange chaque résultat à 50 % avec sa valeur d’origine.

<details>
<summary>Solution</summary>

Après le seuil, on obtient `[-5, -1, 0, 0, 0, 0, 1, 6]`. Après mélange, on obtient `[-6 ; -2 ; -1 ; −0,5 ; 0 ; 0,5 ; 2 ; 7]`.

</details>
