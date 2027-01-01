### Sky glow or nebulosity?

Look between the stars, away from the blue ribbon. The sky itself emits or scatters some light. This faint glow is the **sky background**.

Moonlight or city lights can brighten one side of the field. This glow adds to the light from the sky and the objects. A small change can become obvious after stretching.

#### How can we estimate the sky behind the filament?

Imagine laying a flexible sheet over markers whose height represents sky brightness. The sheet sits lower on the left and higher on the right. Between markers, it estimates the background even where the nebula hides it.

#### Why one sample can affect the whole field

A star often covers just a few pixels in a patch. The median resists these bright outliers. A faint filament can fill most of the patch. Its light raises the measurement and tilts the model. The correction may then remove some of the nebula’s light.

#### What to watch for

Trace a faint filament to its tip before and after correction. If it fades or the sky looks hollow around the object, check the samples. Try protecting that region and compare again.

---

### Bringing the sky towards a common level

Set the reference sky level to 100. In the green channel, this image’s model gives about **98.0 at A** and **105.3 at B**.

```math
A\quad 98.0+2.0=100
```

```math
B\quad 105.3-5.3=100
```

We add a little light to the darker side and subtract some from the brighter side. This calculation describes the estimated sky. Stars, filaments and noise are still visible.

#### How do we fit the slope?

For each colour we relate sky brightness to horizontal position *x* and vertical position *y*. A plane describes a simple slope.

```math
M(x,y)=a+bx+cy
```

Choose *a*, *b* and *c* to minimise the sum of squared differences from the measurements. To model curvature, we can include x², xy and y².

#### What does strength control?

```math
I_{\text{corrected}}=I-k\times(M-R)
```

*I* is the original pixel, *M* the estimated sky at its location, and *R* the reference level. At 50%, *k* is 0.5. At B we subtract about 2.65 of the 5.3 units.

<details><summary>Try it · A filament at B</summary>

A filament pixel at 112.3 is 7 units brighter than the sky. At full strength the pixel becomes 107 and the estimated sky becomes 100. The difference stays at 7 if the model is accurate.

</details>

---

### How HelloPhotons processed NGC 6960

The native engine retained **147 of 384 patches**. The largest sky variation is **13.4%** of the reference in the most affected channel. The lower right is brighter.

#### 1. Select the patches

On this linear image, the engine used 24 columns and 16 rows. It samples up to 17 × 17 pixels per patch, estimates a median for each channel and rejects outliers. It checks texture and consistency with other sky measurements.

#### 2. Test the shape on other patches

The first candidate is a plane. The engine sets measurements aside to test predictions. Here a curved, second-degree surface predicts those measurements better. The engine keeps it. Poor coverage or unreliable predictions can prevent automatic correction.

#### 3. Correct each channel

Red, green and blue have separate surfaces. The reference level is the median value of each surface at the retained positions. The engine subtracts the variation around that level.

#### When the nebula fills much of the field

Check where the samples fall in **Detected sky**. Use **Protect an area** to exclude nebulosity. In manual mode, three valid samples that do not lie on a straight line are enough for a plane. “The trap” uses four.

Dark corners can indicate vignetting. The optics attenuate the signal. Flat frames help correct this during calibration.

---

### Further reading on sky estimation

These papers explain the principles and limitations. HelloPhotons uses its own thresholds and selection rules.

#### E. Bertin & S. Arnouts · 1996

[SExtractor: Software for source extraction](https://aas.aanda.org/articles/aas/pdf/1996/08/ds1060.pdf)

Estimating local sky levels in small patches while reducing the influence of bright sources.

#### M. R. Blanton et al. · 2011

[Improved Background Subtraction for the Sloan Digital Sky Survey Images](https://arxiv.org/abs/1105.1960)

Masking sources before modelling the background and measuring the impact on large galaxies.

#### A. E. Watkins et al. · 2024

[Strategies for optimal sky subtraction in the low surface brightness regime](https://arxiv.org/abs/2401.12297)

How light from undetected structures can bias a sky model.
