---
rubrique: Parcours
titre: "Separate stars"
resume: "Separation produces a starless image for processing the object and a star layer to add back before export."
mots: ["stars", "layers", "recombination", "halos"]
---

In a nebula full of stars, this optional step lets you work on the colour and contrast of the gas separately. Adjust the star layer when finishing the image.

Inspect bright halos and small, star-like details in the object to check the quality of separation.

## Recombine the layers

For each pixel in each channel, HelloPhotons subtracts the starless value from the original value to obtain the star layer. At export it multiplies that difference by the chosen star amount and adds it to the object.

If a pixel is 0.6 in the original and 0.5 in the starless image, the star layer is 0.1. At 50%, the sum is 0.5 + 0.05 = 0.55. Star size works on this layer. Erosion uses lower neighbouring values to soften the edges, then the setting controls how much of the eroded layer blends with the original layer.

## Exercise

In an image editor, the **Screen** blend mode multiplies the complements of the two values and takes the complement of the result. What does it give for two layers at 0.6 and 0.5?

<details>
<summary>Check your answer</summary>
1 − (1 − 0.6) × (1 − 0.5) = 0.8.
</details>
