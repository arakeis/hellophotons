---
rubrique: Traitements
titre: "Reduce noise while preserving detail"
resume: "Compare the grain between the stars, then trace a faint filament."
lot: 10
mots: ["denoising", "grain", "sky", "wavelets", "threshold", "RC Astro", "NoiseXTerminator"]
---

## The idea

In a sky background, neighbouring pixels can be a little too bright or a little too dark. A filament forms a shape that continues across several pixels. A small faint detail can still look like grain. Use the loupe to tell them apart.

Linear images often look too dark on screen. The loupe uses **the same display stretch on both sides**. Drag the divider to compare a patch of sky, then move the frame over a filament or star. You can also select **Choose an area** and click the image. Use the wheel or the **−** and **+** buttons to zoom from 50% to 400%. Click the percentage to return to 100%.

In the built-in engine, **Strength** blends the corrected image with the original. **Detail protection** preserves more structure. If you select **NoiseXTerminator**, **Preview NoiseXTerminator** runs the RC Astro CLI on the whole image and displays the result in both the main view and the loupe. **Reduce noise** reuses that preview with the same settings. **Strength** then controls NoiseXTerminator. [CLI installation and activation](https://www.rc-astro.com/stand-alone-rc-astro-tools-installation-instructions/)

**Uneven grain** means the background has been smoothed more than the areas around stars. **Heavy smoothing** means grain has fallen substantially in several background regions. The suggested button moves the loupe to a measured area and shows a gentler correction to inspect.

After stretching or finishing, return to **Reduce noise** and select **Edit**. The loupe compares the images before stretching. **Apply new settings and recalculate later steps** reuses the saved settings for those steps.

## The maths

### Measure grain

In a nearly uniform background, subtract neighbouring pixel values. If their noise is independent with equal standard deviation, the standard deviation of the difference is larger by a factor of √2. Take the median absolute difference so that an isolated star carries little weight. Repeat in several dark areas. Correlation between pixels in a stacked image limits the precision of this estimate. [Noise estimation by Starck and Murtagh](https://iopscience.iop.org/article/10.1086/316124)

```math
\widehat{\sigma} \approx \frac{\operatorname{median}(|x_i-x_{i+1}|)}{0.6745\sqrt{2}}
```

The displayed local [[signal-to-noise ratio|snr]] is an estimate within the field. It compares a brightness level measured above the background with the background noise. It is omitted if the sky is uncertain or the measured signal is too close to the sky level.

### Separate scales

Make five progressively smoother versions. The difference between successive versions shows detail at the scale just removed. For each layer the median absolute value measured on the sky gives an appropriate threshold. The final smooth version carries the broad shapes and stays in the image.

The undecimated B3 filter comes from the à trous wavelet transform. HelloPhotons uses its own layer measurements and safeguards, which differ from Starck and Murtagh’s full iterative estimator. See the [overview of multiresolution methods](https://arxiv.org/abs/0903.3383).

Soft thresholding subtracts up to one threshold value from the coefficient’s magnitude. In the app this correction decreases once a coefficient becomes substantially stronger than the noise. A mask also reduces correction around coherent structures and stars. In colour images, lightness and colour differences are processed separately.

Before each smoothing pass, a pixel that differs strongly from its neighbours is replaced with their median. Otherwise a star would spread into the broader layers and protect the grain around it. The star itself stays in the image.

```math
d=x_{\mathrm{fine}}-x_{\mathrm{smooth}}
\qquad
d_{\mathrm{soft}} = \operatorname{sign}(d)\max\left(|d|-t,\,0\right)
```

### Raise deep pits

In grain, a few pixels fall much lower than the others. Stretching turns them into **black specks**. The engine compares each pixel with the 9-pixel square around it. If it drops by more than twice the noise of its area, it is raised to that limit. This limit never darkens a pixel.

A real dark line, such as a thin dust lane, continues across several pixels. A pit that lines up with its neighbours is therefore better preserved. A very thin, very faint line may still brighten slightly, so check it in the loupe.

### Pseudocode

```text
measure layer noise in several sky patches
measure the noise of each 64-pixel area
for each detail layer
    calculate the threshold correction on the sky and the object
    reduce the correction where the layer reveals a structure
add the corrections to the image, scaled by strength
raise pits that are too deep, except those forming a line
```

### The calculation in PHP

```php
function softThreshold(float $detail, float $threshold): float {
    $amplitude = max(abs($detail) - $threshold, 0.0);
    return $detail < 0 ? -$amplitude : $amplitude;
}
```

This function illustrates the basic ramp. The engine keeps the difference between the corrected coefficient and the original. The mask and strength weight that correction.

## Exercise

Apply a soft threshold of 2 to [-7, -3, -2, -1, 0, 1, 3, 8]. Then blend each thresholded result 50% with its original value.

<details>
<summary>Solution</summary>

After thresholding: [-5, -1, 0, 0, 0, 0, 1, 6]. After blending: [-6, -2, -1, −0.5, 0, 0.5, 2, 7].

</details>
