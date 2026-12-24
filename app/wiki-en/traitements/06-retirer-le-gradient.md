---
rubrique: Traitements
titre: "Remove the sky background gradient"
resume: "Sample the sky in several places and fit a smooth surface. Subtract its variation while protecting areas where the background cannot be measured."
lot: 6
mots: ["gradient", "background", "vignetting", "subtraction", "division", "GraXpert"]
---

# Remove the sky background gradient

## The idea

Imagine a faint filament in a nebula. Light from a town adds a veil on the left. If that veil has almost the same brightness on either side of the filament, subtracting it preserves the filament’s contrast.

```text
image profile         ─────╱╲────────╱────────
estimated background  ──────────────╱────────
corrected image       ─────╱╲────────────────
                           filament
```

The app samples small sky patches. The **median** is the middle value. A few stellar pixels have little effect on it. Values far from the median are excluded and the median is calculated again. A faint halo filling a whole patch can still bias the measurement. Use **Protect an area** to exclude patches that overlap your selection. **Detected sky** shows the patches used.

## The maths

1. Along a line, write a straight-line model as a + bx. The value a is the background at the centre and b is the slope.
2. In an image add the vertical direction. The background plane becomes a + bx + cy.
3. For each sample calculate the difference between the measured background and the surface. **Least squares** selects coefficients that minimise the sum of squared differences. Exclude samples inconsistent with the model and fit again.
4. Fit to some samples and check the prediction against the others. Adding curvature helps if it improves the prediction on these held-out samples.
5. For each channel subtract the variation in the model. Suppose the estimated background is 130 on the left and 100 on the right, with a reference of 110. Subtract 20 on the left and add 10 on the right. Both backgrounds reach 110.

Light pollution adds signal, so subtract its variation. **Vignetting** reduces the light transmitted by the optics. Correct it by dividing by a normalised flat when calibrating the light frames. [Background extraction documentation](https://siril.readthedocs.io/en/stable/processing/background.html)

### Choose a correction in GraXpert

For a glow on one side of the field, try **Subtraction**. If all four corners are dark, **Division** can compensate for some of the lost light but also amplifies noise at the edges. A good flat is preferable. [GraXpert algorithms](https://graxpert.com/docs/10-algorithms/)

HelloPhotons suggests **Division** when it detects possible vignetting and the stacking report confirms that no retained exposure received a flat. An imported image alone cannot establish this. You can always select the mode yourself.

Preview both modes with the same smoothing. The graph shows the largest difference between a corner median and the whole-image median, measured in green or monochrome. A small value indicates a more uniform background. Inspect stars and faint nebulosity in the comparison before applying.

### Pseudocode

```text
samples = robust medians of sky patches
plane = fit and validate against held-out patches
if samples are too sparse or the prediction too uncertain
    keep the image
else
    for each channel
        normal_background = median model value at sky positions
        corrected_image = image - strength × (model - normal_background)
```

The samples array is like a PHP array of rows. Each row contains a position and one level per channel. The code first [measures the patches](../../crates/hp-analyze/src/sky.rs), then [fits and subtracts the surface](../../crates/hp-process/src/gradient.rs).

## Exercise

Four patches at (0,0), (2,0), (0,2) and (2,2) measure 100, 120, 110 and 130 respectively. Find a, b and c. Calculate the prediction at (1,1). A pixel there measures 121 and the model there equals the reference level. How much filament signal lies above the background?

<details>
<summary>Solution</summary>

a = 100, b = 10 and c = 5. The model predicts 115 at (1,1). The filament is 121 − 115 = 6 units above the background. The local contrast stays at 6 when the filament and neighbouring sky receive the same correction.

</details>
