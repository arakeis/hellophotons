### Compare several scales

Imagine two copies of a photo, one slightly blurred. Their difference isolates what the blur removed. Repeating this with broader blurs gives detail layers called **wavelets**.

#### The risk to fine detail

A star and a grain speck can be the same size. Typical fluctuations in the sky and the presence of structure help decide what to attenuate. Too little protection can smooth away filaments.

---

### Difference of two smoothings

L₀ denotes the initial photo. L₁ through L₅ are increasingly smooth versions. Layer j contains the detail lost at that stage.

```math
D_j=L_{j-1}-L_j
```

```math
L_0=L_5+D_1+D_2+D_3+D_4+D_5
```

Adding all layers back to the last smoothing reconstructs the photo. Noise reduction first adjusts some small differences according to noise measurements and detail protection.

---

### Five layers of the same size

The engine increases the spacing of a B3 filter without reducing image size. It processes brightness and two colour differences, estimating noise separately for each layer and component.

#### Reading these measurements

In this sky patch, a strength of 35% reduced measured grain by 34%. At 75% the drop was 73%. Results depend on the area and the photo.

---

### Papers and documentation

#### Starck & Murtagh · 1998

[Automatic Noise Estimation from the Multiresolution Support](https://doi.org/10.1086/316124)

Distinguishing noise from structure at several scales. The engine uses its own estimator.

#### Starck & Bobin · 2009

[Astronomical Data Analysis and Sparsity](https://arxiv.org/abs/0903.3383)

An introduction to wavelets and their use in astronomy.
