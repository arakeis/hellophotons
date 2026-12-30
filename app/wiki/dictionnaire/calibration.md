---
rubrique: Dictionnaire
titre: Calibration
resume: "Retirer des brutes les défauts de l’appareil, avant l’empilement. Les darks enlèvent le signal du capteur, les flats corrigent les coins sombres et les poussières."
mots: [stacking, empilement, dark, flat, bias, offset, dark-flat, master, capteur, vignettage]
---

## L’idée

Une brute contient le ciel, mais aussi la signature de ton matériel.

- Le **dark** est une image prise capteur couvert, à la même durée que les brutes. Il contient les points chauds et le niveau du capteur. HelloPhotons le **soustrait**.
- Le **flat** est l’image d’une surface éclairée uniformément. Il montre les coins sombres et les ombres de poussières. HelloPhotons **divise** par le flat.
- Le **bias** mesure le seul niveau de lecture du capteur. Il sert quand un dark manque, ou pour corriger les flats.

Plusieurs darks ou plusieurs flats sont d’abord réunis en un **master**, moins bruité. Il est gardé pour tes prochaines nuits.

À lire aussi [[Brute|brute]] · [[Dark|dark]] · [[Flat|flat]] · [[Dark-flat|dark-flat]] · [[Bias (offset)|bias]] · [[Master de calibration|master]] · [[Gain du capteur|gain]] · [[Pixels chauds et pixels morts|pixel-chaud]] · [[Vignettage|vignettage]] · [[Gradient du ciel|gradient]].

## Les maths

Pour chaque pixel, avec un flat ramené à une moyenne de 1 :

```math
\text{pose corrigée} = \frac{\text{brute} - \text{dark}}{\text{flat}}
```

Exemple : une brute vaut 1 200, le dark 200 et le flat 0,8 dans un coin sombre. La valeur corrigée est $(1200 - 200) / 0{,}8 = 1250$.
