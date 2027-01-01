### Keep stars in the same place

Stars form a recognisable pattern across frames. Shifting and rotating each photo to match the patterns is called **registration**.

#### Let random fluctuations average out

At a fixed sky position one reading may be a little bright and another a little dark. Averaging brings them closer to the shared signal. A bright satellite trail can skew that average and needs separate handling.

---

### Noise in the mean

For N equal-quality frames, with independent noise and equal weights, the typical size of the fluctuations follows this relation.

```math
\sigma_m=\frac{\sigma}{\sqrt N}
```

Four frames halve the noise and sixteen reduce it fourfold. A pattern fixed in the same place may survive the average. The Iris comparison shows a real result without assuming that all 148 frames are ideal.

---

### Recognising the field

HelloPhotons compares pairs of stars and groups matching shifts, rotations and changes of scale. The three photos in chapter one were already registered. They were moved apart to illustrate the operation.

#### Rejecting outliers

Automatic rejection takes account of frame noise, frame count and nearby stars. The exercise simply averages available previews at each location. The Iris comparison shows the actual stack from the engine.

---

### Papers and documentation

#### Beroiz, Cabral & Sanchez · 2020

[Astroalign](https://arxiv.org/abs/1909.02946)

Another pattern-based registration method to compare with the star pairs in HelloPhotons.

#### Gruen, Seitz & Bernstein · 2014

[Robust image artifact removal in SWarp](https://arxiv.org/abs/1401.4169)

Rejection before averaging to limit trails and transient artefacts.

#### Zackay & Ofek · 2017

[How to coadd images? I](https://arxiv.org/abs/1512.06872)

Weighting for source detection and photometry. HelloPhotons has its own integration rules.
