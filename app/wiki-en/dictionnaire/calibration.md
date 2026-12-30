---
rubrique: Dictionnaire
titre: Calibration
resume: "Remove equipment effects from light frames before stacking. Darks subtract the sensor signal; flats correct dark corners and dust shadows."
mots: [stacking, dark, flat, bias, offset, dark flat, master, sensor, vignetting]
---

## The idea

A light frame records the sky and the signature of your equipment.

- A **dark** is an exposure taken with the sensor covered, using the same exposure time as the lights. It contains hot pixels and the sensor level. HelloPhotons **subtracts** it.
- A **flat** is an image of an evenly lit surface. It reveals dark corners and dust shadows. HelloPhotons **divides** by the flat.
- A **bias** measures just the sensor's readout level. It is used when a dark is missing or to correct flats.

Several darks or flats are first combined into a less noisy **master**, kept for future nights.

Related entries [[Light frame|brute]] · [[Dark frame|dark]] · [[Flat frame|flat]] · [[Flat dark|dark-flat]] · [[Bias frame|bias]] · [[Master calibration frame|master]] · [[Camera gain|gain]] · [[Hot and dead pixels|pixel-chaud]] · [[Vignetting|vignettage]] · [[Sky gradient|gradient]].

## The maths

For each pixel, with a flat normalised to a mean of 1:

```math
\text{corrected exposure} = \frac{\text{light frame} - \text{dark}}{\text{flat}}
```

For example, the light frame value is 1,200, the dark is 200 and the flat is 0.8 in a dark corner. The corrected value is $(1200 - 200) / 0.8 = 1250$.
