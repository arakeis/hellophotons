---
rubrique: Traitements
titre: "From 32 bits to 8 bits: saving an image"
resume: "At 8-bit export each value is mapped to one of 256 levels per channel. A little dithering reduces visible banding in gentle gradients."
lot: 4
mots: ["export", "dithering", "rounding", "bit depth", "JPEG"]
---

# From 32 bits to 8 bits: saving an image

## The idea

### 1. The intuition

In the app each pixel value is a **32-bit floating-point number** between 0 (black) and 1 (white). There are billions of possible values, including 0.0213, 0.02131 and 0.021312.

The PNG or JPEG export stores each colour in **one byte**: 8 bits give 2⁸ = **256 levels** from 0 to 255. A 16-bit TIFF has 2¹⁶ = **65,536 levels**.

Export means putting each value into its nearest available slot, like rounding temperatures measured to a hundredth of a degree to whole degrees for a weather forecast.

| Format | Levels per colour | Use |
|---|---|---|
| PNG, JPEG | 256 | Sharing, screen, web |
| 16-bit TIFF | 65,536 | Printing, further editing |
| 32-bit FITS, XISF | Billions | Archiving, other astronomy software |

### 2. Banding and dithering

Suppose the sky background rises evenly from 26/255 to 27/255 over 1,000 pixels. Without dithering, rounding to 8 bits switches from 26 to 27 halfway along the ramp, at 26.5/255. The eye sees two broad bands with a sharp boundary.

```
True value       ▁▁▁▂▂▂▂▃▃▃▃▄▄▄▄▅   gently increasing
Simply rounded   ▁▁▁▁▁▁▁▁▅▅▅▅▅▅▅▅   one step creates a band
With dithering   ▁▁▅▁▁▅▁▅▁▅▅▁▅▅▅▅   fine mixture appears as a gradient
```

**Dithering** adds a tiny amount of noise (less than one level) before rounding. Near the boundary some pixels fall on one side and some on the other. From a distance the eye averages them into a smooth gradient, much as it does the dots in a newspaper photograph.

## The maths

### 3.1 Map 0–1 to 0–255

Multiplying by 255 maps 0 to 0 (black), 1 to 255 (white) and 0.5 to 127.5. The final value must be an integer. **Rounding**, as used for 16-bit output, would turn 127.5 into 128, with an error of at most half a level. For **8-bit dithering**, add a random t between 0 and 1 and take the integer part.

### 3.2 Why mean brightness stays the same

Start with 127.3, add t and take the integer part. If t < 0.7, the result is 127 (70% of cases). If t ≥ 0.7, it is 128 (30%). The mean is 0.7 × 127 + 0.3 × 128 = **127.3**, the original value. Each pixel differs by at most one level while an entire region retains its brightness on average.

### 3.3 What about 16 bits?

Multiply by 65,535 and round. A 16-bit level is 1/65,535 ≈ 0.000015, too fine for the eye to see banding. There is no need to dither.

### 4. Pseudocode

```
for each pixel p and each colour c:
    v ← value clamped to the range 0 to 1
    if 8 bits:
        t ← random number between 0 and 1, always the same at this position
        byte ← integer part of (v × 255 + t), at most 255
    if 16 bits:
        word ← rounded value of (v × 65,535)
```

The “random” value is **repeatable** because it depends only on position. For the same image and settings, dithering produces the same 8-bit values per channel.

### 5. Annotated code

From `crates/hp-io/src/export.rs`:

```rust
/// Interleaved 8-bit pixels (R, G, B, R, G, B…) with dithering.
pub fn to_u8(img: &Image) -> Vec<u8> {
    let (n, len) = (img.channels(), img.plane_len());
    (0..len * n)
        .into_par_iter()                          // use the processor cores in parallel
        .map(|k| {
            let (i, c) = (k / n, k % n);          // pixel i, colour c
            let v = img.plane(c)[i].clamp(0.0, 1.0) * 255.0 + noise(k);
            v.floor().min(255.0) as u8            // integer part, capped at 255
        })
        .collect()
}
```

- clamp(0.0, 1.0) clips out-of-range values, so 1.02 becomes 1.
- noise(k) returns a number between 0 and 1 and always gives the same value for the same k.
- The working image stores colours in **planes** (all red, then all green…). PNG expects **interleaved** values (R, G, B for one pixel, then the next), hence k / n and k % n.

In PHP with GD you could do this by hand and then save:

```php
$v = min(max($value, 0), 1); // clamp to 0–1
$byte = min(255, (int) floor($v * 255 + mt_rand() / mt_getrandmax()));
imagesetpixel($img, $x, $y, imagecolorallocate($img, $byte, $byte, $byte));
imagepng($img, 'M51.png'); // or imagejpeg($img, 'M51.jpg', 92);
```

### 6. A note on JPEG

PNG is **lossless** and preserves the exact 8-bit level of each pixel. JPEG simplifies fine detail that the eye is less likely to notice to produce a much smaller file. **Quality** (92% by default in the app) controls this trade-off. For astrophotography, avoid going below 85% because background noise starts to break into small squares.

## Exercise

### 7. Try converting a sky level

1. How many 16-bit levels fit in one 8-bit level?
2. The sky background is 0.0400. What is its nearest 8-bit level? Its 16-bit level?
3. With dithering, roughly how many of 1,000 pixels at 0.0400 will become 10 and how many 11?

<details><summary>Answers</summary>

1. 65,536 / 256 = **256** 16-bit levels per 8-bit level.
2. 0.04 × 255 = 10.2, rounded to **10**. 0.04 × 65,535 = 2,621.4, rounded to **2,621**.
3. For 10.2 expect about **800 pixels at 10** and **200 at 11**, averaging 10.2.

</details>
