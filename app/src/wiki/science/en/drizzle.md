### Looking between cells

A star covering only a few pixels is poorly described. This is called **undersampling**. Small shifts between exposures let the camera measure light at complementary positions.

#### The role of the drop

After alignment each reading is represented by a square, the **drop**. It shares its value among the fine cells it touches. Small drops can leave gaps. Large ones blend neighbouring detail.

---

### An area-weighted average

For one output cell Aᵢ is the area shared with drop i. Iᵢ is the pixel measurement. Here each exposure is normalised separately wherever total area is positive.

```math
I=\frac{\sum_i A_i\, I_i}{\sum_i A_i}
```

Measurements of 10 and 30 covering three quarters and one quarter of the area give 15. A cell with no coverage stays unknown. Twice the width does not guarantee twice the detail.

---

### Engine choices

HelloPhotons uses a double grid and a drop width of 0.8 pixels. Bayer camera colours are reconstructed before projection. The width slider in the guide is for demonstration only.

#### Limits of this adaptation

The centre of each drop follows registration. Squares stay parallel to the grid. Each projected exposure is normalised by its coverage before combination. This approach omits general optical distortion.

---

### Papers and documentation

#### Fruchter & Hook · 2002

[Drizzle](https://arxiv.org/abs/astro-ph/9808087)

The original paper on reconstructing undersampled images from shifted exposures.

#### Space Telescope Science Institute · Guide

[The DrizzlePac Handbook](https://www.stsci.edu/files/live/sites/www/files/home/scientific-community/software/drizzlepac/_documents/drizzlepac-handbook.pdf#page=42)

Drop size and dithering in Hubble observations.
