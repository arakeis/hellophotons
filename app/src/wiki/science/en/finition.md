### Contrast around a filament

A ridge stands out if it is slightly brighter than nearby gas. **Local contrast** strengthens this difference within a small area. Too much can create a dark rim or halo.

#### Colour and areas to protect

**Saturation** controls how vivid a colour appears. A **mask** is a map that controls where an effect applies. The example map helps identify structure to avoid boosting all the grain in the sky.

---

### A local adjustment

A simple example uses lightness L, proposed change Δ and weight m between 0 and 1. Zero protects the pixel completely. At 0.5 only half of the change applies.

```math
L'=L+m\times\Delta
```

In Oklab the a and b components carry colour information. Scaling both by the same positive k changes colour intensity while preserving its direction.

```math
(a',b')=(k\times a,k\times b)
```

---

### Boosting with care

HelloPhotons compares smoothed versions at several scales. It weights detail and limits strong changes. The black and white map shows only part of the final weight. The sky and star cores require additional protection.

#### Keeping colours displayable

The engine adjusts saturation in Oklab and limits the boost when a colour exceeds the display gamut. The brightness curve connects points while preserving tone order.

---

### Papers and documentation

#### Ottosson · Documentation

[A perceptual color space for image processing](https://bottosson.github.io/posts/oklab/)

Oklab components and conversions.

#### Fritsch & Carlson · 1980

[Monotone Piecewise Cubic Interpolation](https://doi.org/10.1137/0717021)

How to connect points while preserving monotonicity.

#### Starck & Bobin · 2009

[Astronomical Data Analysis and Sparsity](https://arxiv.org/abs/0903.3383)

Separating features by scale.
