### Blur leaves a fingerprint

At this scale a distant star acts like a point. Diffraction, atmospheric turbulence and focus spread its light over several pixels. The resulting footprint is the **point spread function (PSF)**.

#### From a star to the nebula

Think of a filament as a collection of points. Each point leaves a footprint that overlaps its neighbours. Adding up those footprints is **convolution**. Isolated stars help us estimate how much the filament was blurred.

#### How can we recover detail?

1. Start with an estimate of the sharp image.
1. Apply the measured blur. Does the prediction match the observation?
1. Use the differences to refine the estimate and repeat.

Different images may explain the same observation. Too many iterations can strengthen noise. Compare a filament with the sky beside it.

---

### Full width at half maximum

Set the sky level to zero. If the peak is 100 units above the sky, slice it at 50. The distance between the edges is the **FWHM**. On this fitted star, each edge is 1.7 pixels from the centre.

```math
1.7 + 1.7 = 3.4\ \text{pixels}
```

#### The shape of the profile

The Moffat model describes brightness at distance *r* from the centre. The peak is 1. The parameter *α* sets the scale and *β* influences the wings.

```math
P(r)=\left[1+\left(\frac{r}{\alpha}\right)^2\right]^{-\beta}
```

```math
\mathrm{FWHM}=2\alpha\sqrt{2^{1/\beta}-1}
```

Here β is 8 and α is about 5.65 pixels. We then normalise the kernel so its weights sum to 1.

#### One Richardson–Lucy iteration

Let *f* be our estimate, *g* the image and *h* the blur kernel. ∗ means convolution. Division and multiplication happen pixel by pixel.

```math
f_{\text{next}}=f\times\left[h^{\circlearrowleft}\ast\frac{g}{h\ast f}\right]
```

If we measure 12 but predict 10, the ratio is 1.2. The kernel rotated by 180° distributes the correction among contributing pixels. Rotation leaves a circular kernel unchanged.

This is the basic method. The native engine includes additional safeguards.

---

### What HelloPhotons does

On this stack of **53 exposures of NGC 6960**, the built-in engine retained **58 stars** with a median full width at half maximum of **3.4 pixels**.

#### 1. Estimate blur using multiple stars

The engine fits circular Moffat profiles to isolated stars and rejects poor fits or atypical widths. It requires at least five reliable profiles. Median width and β represent the whole image. Changing blur near the corners can be harder to capture.

#### 2. Restore detail carefully

With positive strength, HelloPhotons runs six Richardson–Lucy iterations on linear luminance. It limits corrections based on noise, neighbouring pixels and structure at several scales. Stars are protected here.

#### 3. Blend the result

At 50% the current algorithm uses half the correction computed in six iterations. At 0% the image is untouched. The comparison shows full strength so that the effect is easier to see.

The two-star simulation allows up to 120 iterations without those safeguards, illustrating a risk of the basic method.

---

### Research behind the method

#### A. F. J. Moffat · 1969

[A Theoretical Investigation of Focal Stellar Images in the Photographic Emulsion and Application to Photographic Photometry](https://ui.adsabs.harvard.edu/abs/1969A%26A.....3..455M/abstract)

The model used to describe the core and wings of a star.

#### W. H. Richardson · 1972

[Bayesian-Based Iterative Method of Image Restoration](https://doi.org/10.1364/JOSA.62.000055)

An iterative restoration method based on Bayes’ theorem.

#### L. B. Lucy · 1974

[An iterative technique for the rectification of observed distributions](https://doi.org/10.1086/111605)

Iterative deconvolution applied to astronomical observations.

#### N. Dey et al. · 2006

[Richardson–Lucy algorithm with total variation regularization for 3D confocal microscope deconvolution](https://doi.org/10.1002/jemt.20294)

A way to suppress oscillations in microscopy. HelloPhotons adapts regularisation to two-dimensional images.
