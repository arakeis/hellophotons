---
rubrique: Dictionnaire
titre: Debayering
resume: "Recover all three colours at every pixel. On a colour sensor, each pixel measures only one: red, green or blue."
mots: [debayer, demosaicing, Bayer pattern, OSC, colour, RGGB, stacking]
---

## The idea

A colour sensor is covered by small red, green and blue filters, one per pixel: the Bayer pattern. Each pixel therefore measures just one colour. Debayering, also called demosaicing, estimates the other two from neighbouring pixels.

In HelloPhotons, this happens for each exposure after darks, flats and defective pixel correction. A hot pixel is therefore corrected before its signal can spread to neighbours. The exposure is then aligned, and the exposures are stacked colour by colour.

A [[monochrome camera|mono]] has no Bayer pattern, so there is nothing to reconstruct.

## The maths

Each block of four pixels contains one red, two green and one blue pixel. To estimate a missing colour, HelloPhotons averages pixels of that colour among the eight neighbours. A pixel that already measured that colour keeps its value.

## Exercise

Around a green pixel, the two red neighbours have values of 100 and 140. What red value does it receive?

<details>
<summary>Check</summary>
The average of 100 and 140: 120.
</details>
