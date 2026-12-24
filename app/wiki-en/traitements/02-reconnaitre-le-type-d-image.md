---
rubrique: Traitements
titre: "How the app recognises the image type"
resume: "The app compares shapes in the red, green and blue channels. If green and blue resemble each other more closely, the image is probably dual-band."
lot: 2
mots: ["OSC", "monochrome", "dual-band", "Pearson", "correlation"]
---

# How the app recognises the image type

## The idea

### 1. The intuition

A colour image consists of three superimposed greyscale images, the red, green and blue **channels**. With an ordinary **one-shot colour (OSC) camera** and no special filter, all three see the same scene. The galaxy, stars and background appear in every channel at slightly different strengths. The channels look similar.

A **dual-band filter** admits just two narrow wavelength ranges:

- Deep-red **hydrogen alpha (Hα)** falls mainly in the red channel.
- Blue-green **oxygen III (OIII)** falls in both green and blue.

Hydrogen and oxygen occupy different parts of a nebula. Green and blue therefore resemble each other while red shows **different shapes**. A **monochrome camera** produces a single channel, so no measurement is necessary.

### 2. Picture the correlation

Plot each pixel’s red value horizontally and its green value vertically to make a **scatter plot**.

```
 Ordinary colour camera             Dual-band filter
 (red and green look similar)       (red and green differ)
 green                              green
  │            · ·                   │   ·      ·    ·
  │         · ·· ·                   │ ·   ·  ·    ·   ·
  │      · ···                       │    ·  ·   ·  ·
  │   · ··                           │  ·   ·    ·   ·  ·
  │ ···                              │ ·  ·    ·  ·    ·
  └──────────────── red              └──────────────── red
   points follow a line               points scatter
   → correlation near 1               → weak correlation
```

When the points follow a rising line, the channels rise and fall together. The **correlation coefficient** measures how closely the points follow that line.

## The maths

### 3. Work through four pixels

Pearson’s correlation coefficient, r, ranges from −1 to 1. At 1, the channels vary together exactly. At 0, there is no linear correlation. At −1, one falls as the other rises.

| Pixel | Red (R) | Green (G) |
|---|---|---|
| 1 | 1 | 2 |
| 2 | 3 | 3 |
| 3 | 5 | 6 |
| 4 | 7 | 9 |

**Step 1 · Means.** For R, (1 + 3 + 5 + 7) / 4 = **4**. For G, (2 + 3 + 6 + 9) / 4 = **5**.

**Step 2 · Deviations.** Subtract each channel’s mean. R gives −3, −1, 1, 3. G gives −3, −2, 1, 4.

**Step 3 · Products.** Multiply the two deviations at each pixel. (−3)×(−3) = 9, (−1)×(−2) = 2, 1×1 = 1 and 3×4 = 12. The sum is **24**. A positive product means both values are on the same side of their respective means.

**Step 4 · Squared deviations.** For R, 9 + 1 + 1 + 9 = **20**. For G, 9 + 4 + 1 + 16 = **30**.

**Step 5 · The formula.**

```math
r = \frac{S_{RG}}{\sqrt{S_{RR}\,S_{GG}}}
  = \frac{24}{\sqrt{20 \times 30}}
  \approx 0.98
```

S_RG is the sum of products. S_RR and S_GG are the sums of squared red and green deviations. At 0.98, red and green look very similar. The denominator keeps the result between −1 and 1 regardless of image brightness.

### 4. Two precautions

**Reduce the image.** Random grain differs between channels. It would lower r even for ordinary colour data. Reduce the image to 128 pixels across by **averaging blocks**. For a 6,000-pixel image each point averages 47 × 47 pixels, suppressing noise while preserving shapes.

**Clip extremes.** A few bright stars would carry too much weight. Clamp each value between the 1st and 99th percentiles, the values below which 1% and 99% of pixels fall.

### 5. Decide the type

1. A single channel → **mono**.
2. Three identical channels → **mono** saved as colour.
3. A known dual-band filter in the header (L-eXtreme, L-eNhance, ALP-T, NBZ…) → **dual-band**, confident.
4. Green–blue ≥ 0.85 and red substantially less similar (at least 0.15 lower) → **dual-band**, check.
5. All three coefficients ≥ 0.8 → **ordinary colour**, confident if all ≥ 0.9.
6. Otherwise → **ordinary colour**, check.

When the panel asks you to check, confirm the proposed type. An emission nebula captured without a filter can resemble dual-band data because its red Hα differs from green and blue. This is why the app asks you to check and gives a recognised filter name priority.

### 6. Pseudocode

```
function guess_type(image, filter):
    if image has 1 channel: return MONO
    for each channel c: small[c] = block_mean(image[c], 128)
    if small[R] == small[G] == small[B]: return MONO
    for each channel c: small[c] = clamp(small[c], percentile 1, percentile 99)
    rg = pearson(small[R], small[G])
    rb = pearson(small[R], small[B])
    gb = pearson(small[G], small[B])
    if filter is dual-band: return DUAL_BAND (confident)
    if gb >= 0.85 and min(rg, rb) <= gb - 0.15: return DUAL_BAND (check)
    if min(rg, rb, gb) >= 0.8: return COLOUR (confident if >= 0.9)
    return COLOUR (check)
```

### 7. Annotated code

From `crates/hp-analyze/src/image_type.rs`:

```rust
/// Pearson correlation coefficient (0 if a channel is flat).
fn pearson(a: &[f32], b: &[f32]) -> f32 {
    let n = a.len() as f64;
    // Step 1: the means.
    let ma = a.iter().map(|&x| x as f64).sum::<f64>() / n;
    let mb = b.iter().map(|&x| x as f64).sum::<f64>() / n;
    // Steps 2–4: deviations, products and squares in one loop.
    let (mut sab, mut saa, mut sbb) = (0.0, 0.0, 0.0);
    for (&x, &y) in a.iter().zip(b) {
        let (dx, dy) = (x as f64 - ma, y as f64 - mb);
        sab += dx * dy; // sum of products
        saa += dx * dx; // squared deviations in a
        sbb += dy * dy; // squared deviations in b
    }
    // Step 5: return 0 for a flat channel, which has no shape.
    if saa == 0.0 || sbb == 0.0 { 0.0 } else { (sab / (saa * sbb).sqrt()) as f32 }
}
```

The code uses f64 for precision. Across 16,000 pixels the sums become large and small rounding errors would accumulate.

### The PHP equivalent

```php
function pearson(array $a, array $b): float {
    $ma = array_sum($a) / count($a);
    $mb = array_sum($b) / count($b);
    $sab = $saa = $sbb = 0.0;
    foreach ($a as $i => $x) {
        $dx = $x - $ma;
        $dy = $b[$i] - $mb;
        $sab += $dx * $dy;
        $saa += $dx * $dx;
        $sbb += $dy * $dy;
    }
    return ($saa == 0 || $sbb == 0) ? 0.0 : $sab / sqrt($saa * $sbb);
}
```

Rust’s `a.iter().zip(b)` walks both lists together, like PHP’s `foreach ($a as $i => $x)` followed by `$b[$i]`.

### The header as an associative array

Object, camera, filter and exposure metadata are read as in a PHP array: `$header['OBJECT'] ?? $props['Observation:Object:Name'] ?? null`. The app looks the resulting name up in its **built-in catalogue** of 110 Messier objects and about sixty well-known NGC and IC objects. M51, M 51, Messier 51, NGC5194 and Whirlpool all lead to the Whirlpool Galaxy.

## Exercise

### 8. Try a second pair of channels

| Pixel | R | B |
|---|---|---|
| 1 | 1 | 2 |
| 2 | 3 | 2 |
| 3 | 5 | 6 |
| 4 | 7 | 6 |

1. Calculate r for R and B using the five steps.
2. Repeat with B = 6, 2, 6, 2. What changes?

<details>
<summary>Solution</summary>

1. Both means are 4. Red deviations are −3, −1, 1, 3 and blue deviations are −2, −2, 2, 2. Products sum to 6 + 2 + 2 + 6 = 16. The squared deviations sum to 20 and 16. r = 16 / √(20 × 16) = 16 / 17.89 ≈ 0.89. The channels resemble each other.
2. Blue deviations become 2, −2, 2, −2. Products sum to −6 + 2 + 2 − 6 = −8. The sums of squares remain 20 and 16. r = −8 / 17.89 ≈ −0.45. As red rises, blue tends to fall. Their shapes differ.

</details>
