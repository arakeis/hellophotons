### What the camera adds

Take several exposures with the cap on under the same conditions as the sky images. Patterns recurring at the same spot reveal what the sensor adds. Combining them gives a **master dark**.

#### What the optics transmit

Corners may receive less light than the centre. Dust can cast a round shadow. A **flat** measures those differences against a uniform light source. Moving the dust or rotating the camera can put the correction in the wrong place.

---

### One addition and one multiplication

Here S is the wanted light, F the response of the optics and D the added signal. B is the raw measurement.

```math
B=F\times S+D\qquad S=\frac{B-D}{F}
```

Order matters. At the edge (85 − 5) ÷ 0.80 restores 100. Reversing the corrections gives 101.25. This model leaves out random noise in each measurement.

---

### On the sensor grid

HelloPhotons calibrates before reconstructing colour from the sensor mosaic. It subtracts the dark or, if needed and available, the bias frame that measures the camera baseline.

#### A reference for the flat

The software can correct flats with their own short darks or biases. It then normalises the response around 1. A response of 0.05 or less is marked invalid to avoid extreme division.

---

### Papers and documentation

#### Marshall & DePoy · 2005

[Flattening Scientific CCD Imaging Data with a Dome Flat Field System](https://arxiv.org/abs/astro-ph/0510233)

Why a good uniform source matters for flats.

#### Astropy · Guide

[Calibrating the flats](https://www.astropy.org/ccd-reduction-and-photometry-guide/v/2.0.0/notebooks/05-03-Calibrating-the-flats.html)

Worked examples of correcting flats before combining them.
