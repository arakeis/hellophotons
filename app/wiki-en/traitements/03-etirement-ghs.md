---
rubrique: Traitements
titre: "Generalised hyperbolic stretch (GHS)"
resume: "Stretching reveals faint parts of the image. With GHS the app uses the histogram to set the curve and protect bright areas."
lot: 3
mots: ["histogram", "stretch", "sky brightness", "GHS", "symmetry point"]
---

# Generalised hyperbolic stretch (GHS)

## The idea

### 1. The intuition

[[GHS|ghs]] is a form of [[stretching|etirement]]. Here the [[histogram|histogramme]] helps place its symmetry point.

After stacking, the image is **linear**. Each pixel value is proportional to the light received. This is accurate, but faint detail is difficult to see. Suppose the background is 0.01 (1% of white), galaxy arms are 0.02 and the core is 0.6. The difference that reveals the arms occupies only one percentage point.

**Stretching** applies a **curve** to every pixel. It takes a brightness between 0 and 1 and returns another value between 0 and 1. A useful curve:

- rises steeply at first to separate dark tones such as the background and faint arms;
- rises gently near the top to avoid burning out bright cores and stars;
- never turns down, so brighter areas stay brighter.

GHS (Generalized Hyperbolic Stretch) is a family of such curves. It lets you choose where the brightening is strongest, at the **symmetry point** (SP). Place it just below the background, close to the tones you want to reveal.

### 2. Read the histogram

The histogram shows how many pixels have each brightness from left to right.

```
 before stretching                after stretching
 pixel count                      pixel count
 │█                               │
 │█                               │      ▄█▄
 │█▄                              │    ▄█████▄▄
 │██▄                             │   ▟█████████▄▄▄
 │███▄▄▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁            │  ▟████████████████▄▄▄▁▁
 └──────────────────────► level   └──────────────────────► level
 0                      1         0     ↑ 0.2             1
```

Before stretching, the peak hugs the left edge because almost every pixel is dark. After the first pass, the peak is near 0.2. The sky brightness adjustment can then move it left again. To its right, the histogram slopes down smoothly through the spread of object tones.

The vertical axis uses a **logarithmic scale** so the peak does not overwhelm everything else. On this scale a well-stretched image shows an almost straight slope to the right of the peak, without a second peak. The dotted white line in the step 7 graph shows what the app aims for.

## The maths

### 3. Work through the curve

These equations follow Mike Cranfield and Mark Shelley’s GHS documentation, in the “Transformation equations” section.

### 3.1 Strength and D

The user sets a positive stretch strength. The corresponding D is:

> D = e^(strength) − 1

Strength 0 gives D = 0 and no stretch. Strength 2 gives D = e² − 1 ≈ 6.39. The exponential makes D grow rapidly so the slider can stay precise at low strengths.

### 3.2 The base curve and b

The parameter **b** selects the shape. For b > 0:

> T(x) = 1 − (1 + b·D·x)^(−1/b)

The **harmonic** case, b = 1, is easiest to work out by hand:

> T(x) = 1 − 1 / (1 + D·x)

With D = 6.39:

| x (before) | 1 + D·x | T(x) | T(x) / T(1) (after) |
|---|---|---|---|
| 0.01 | 1.064 | 0.060 | **0.069** |
| 0.1 | 1.639 | 0.390 | **0.451** |
| 0.5 | 4.195 | 0.762 | **0.881** |
| 1 | 7.389 | 0.865 | **1** |

Dividing by T(1) keeps white at white (1 → 1). A background of 0.01 becomes 0.069, about seven times brighter. A core at 0.5 only reaches 0.88. The shadows gain much more than the highlights.

With **b = 10** and the same D, x = 0.01 gives 0.141 instead of 0.069, while x = 0.5 gives 0.865, almost the same as before. A large b concentrates the brightening very close to the symmetry point. Other values give other formulas (logarithmic for b = −1, exponential for b = 0), hence “generalised”.

### 3.3 Symmetry point (SP)

Shift the curve so its steepest slope falls at SP:

- To the right, T₃(x) = T(x − SP).
- To the left, T₂(x) = −T(SP − x), the same curve reflected.

This gives the curve its symmetry about SP.

### 3.4 Shadow and highlight protection

Below **LP**, the shadow protection point, the curve becomes a straight line. The very darkest pixels do not spread too far apart. Above **HP**, the highlight protection point, another straight line protects stars and cores from compression. Each line starts with the slope of the curve at the join, avoiding a visible kink.

### 3.5 Return to the range 0 to 1

Normalise the result:

> result = (T(x) − T(0)) / (T(1) − T(0))

### 3.6 Black point

Before applying the curve, subtract a **black point**, the level below which there is only noise.

> x' = (x − black) / (1 − black)

In colour, each channel has its own black point.

### 4. Automatic settings

The app turns the method in the public GHS tutorial into a set of rules:

1. **Measure the background** of each channel, including its median m and its noise σ estimated from the median absolute deviation.
2. **Set a black point** for each channel just below its background, clipping very few useful pixels. For ordinary colour data each channel gets a black point that brings its background to the same level as the others (m − 2.8 σ for the least noisy channel). Otherwise a small background cast from light pollution or the sensor would grow dramatically after stretching and turn the sky blue or green. This neutralises the background while keeping one stretch curve for all three channels. A further cap at the value below which 0.1% of pixels fall limits shadow clipping if the nebula dominates the median.
3. **Set SP** just left of the histogram peak. SP = m − k·σ, with k = 0.5 for a galaxy and 1 for a nebula.
4. **Use a large b** on the first pass: 10 for a galaxy, 6 for a nebula and 12 for a cluster.
5. **Find D** to bring the background to its target brightness: 0.18 for a galaxy, 0.22 for a nebula and 0.15 for a cluster. Because the curve always rises, a **binary search** works.
6. If the background is still too dark, make a **second pass** with b = 2.
7. For **Sky brightness**, measure valid patches with little texture. Keep those between the 20th and 40th brightness percentiles to avoid dark borders and bright regions. A monotonic curve shared by the colours aims for 12% sky brightness for a galaxy, 14% for a nebula or unknown object and 10% for a cluster. An already darker sky stays as it is. These targets are aesthetic suggestions for the stretched image, rather than physical sky measurements.

The **Sky brightness** slider immediately adjusts the preview. The black point stays put, tones stay in order and levels above 75% are preserved. A dark curve still makes faint detail harder to see, so compare filaments before applying. **No sky adjustment** restores the GHS curve alone. Advanced options remain available.

The background estimate is uncertain when the object fills the field. With too few reliable patches, the app does not suggest automatic sky adjustment. An older recipe keeps its exact appearance until you change its settings.

For dual-band data, each colour is stretched **separately** because red (Hα) and blue-green (OIII) have different backgrounds.

### 5. Pseudocode

```
function auto_settings(image, object_type):
    style ← target, b, k for object_type
    for each channel:
        m, σ ← background median and noise
        black ← min(percentile_0.1%, max(0, m − 2.8·σ))
        m ← (m − black) / (1 − black)     // background after black point
        sp ← max(0, m − k·σ)
        // binary search: curve rises with strength
        low ← 0; high ← 12
        repeat 60 times:
            strength ← (low + high) / 2
            if curve(strength, b, sp)(m) < target: low ← strength
            else: high ← strength
    return black, sp, strength for each channel, and b
```

### 6. Annotated code

The base curve from `crates/hp-process/src/ghs.rs`:

```rust
/// T(x) for x ≥ 0, by b (equations published by Cranfield and Shelley).
fn base(&self, x: f64) -> f64 {
    let (d, b) = (self.d, self.b);
    if (b + 1.0).abs() < 1e-9 {
        (d * x).ln_1p() // logarithmic (b = −1): ln(1 + D·x)
    } else if b < 0.0 {
        (1.0 - (1.0 - b * d * x).powf((b + 1.0) / b)) / (d * (b + 1.0)) // integral
    } else if b.abs() < 1e-9 {
        1.0 - (-d * x).exp() // exponential (b = 0)
    } else {
        1.0 - (1.0 + b * d * x).powf(-1.0 / b) // hyperbolic (b > 0, harmonic for b = 1)
    }
}
```

The code checks for a tiny difference (< 1e-9) instead of exact equality with −1.0 because floating-point arithmetic can give −0.999999999. Calculations use double precision (f64) because differences near zero are tiny.

Binary search for D:

```rust
fn solve_stretch(x: f64, target: f64, b: f64, sp: f64, lp: f64, hp: f64, max: f64) -> f64 {
    let at = |s: f64| GhsCurve::new(s, b, sp, lp, hp).apply(x);
    if at(max) < target {
        return max; // Even maximum strength falls short of the target.
    }
    let (mut lo, mut hi) = (0.0, max);
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if at(mid) < target { lo = mid } else { hi = mid }
    }
    0.5 * (lo + hi)
}
```

### The PHP equivalent

Binary search works like a game of “higher or lower”:

```php
function findStrength(callable $curve, float $background, float $target): float {
    [$low, $high] = [0.0, 12.0];
    for ($i = 0; $i < 60; $i++) {
        $mid = ($low + $high) / 2;
        if ($curve($mid, $background) < $target) { $low = $mid; } else { $high = $mid; }
    }
    return ($low + $high) / 2;
}
```

Each round halves the interval. After 60 rounds it is 12 / 2⁶⁰ wide, far finer than required.

### The live preview

Moving a slider does not recalculate a 24-million-pixel image. The app samples the curve at 65,536 points. The display then reads the curve as a lookup table. In PHP this would be an array such as `$table[$value]`, filled once instead of calling the function at every pixel.

## Exercise

### 7. Try the harmonic curve

Use b = 1, SP = 0 and D = 6.39.

1. Find the result for x = 0.02. Remember to divide by T(1) = 0.865.
2. The background is 0.01 and the arms are 0.02. What is the difference before and after the stretch? Has the stretch separated the tones?
3. In the step 7 advanced options, raise SP well above the histogram peak. What happens to the background, and why?

<details><summary>Answers</summary>

1. 1 + 6.39 × 0.02 = 1.128. T = 1 − 1/1.128 = 0.113. The result is about 0.131.
2. Before: 0.02 − 0.01 = 0.01. After: 0.131 − 0.069 = 0.062. The difference increases sixfold and the arms stand out from the background.
3. The background falls to the left of SP, on the reflected part of the curve. It darkens while brighter regions gain the benefit of the stretch. The background becomes black and faint detail disappears.

</details>
