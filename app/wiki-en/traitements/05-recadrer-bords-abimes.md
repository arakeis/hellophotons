---
rubrique: Traitements
titre: "Crop damaged edges"
resume: "After stacking, the app examines the borders for empty areas and strips that are noisier or darker than the rest of the image."
lot: 5
mots: ["crop", "alignment", "dither", "edge", "median", "noise"]
---

# Crop damaged edges

## The idea

### 1. The intuition

Imagine taking 100 three-minute exposures in a night. Between exposures the field moves slightly because of tracking error, deliberate dithering or field rotation. Stacking software **aligns the stars**, so the aligned exposures no longer overlap exactly.

```
 Exposure 1   ┌──────────┐
 Exposure 2     ┌──────────┐     Centre: all three overlap
 Exposure 3   ┌──────────┐       Edges: only one or two overlap
                ↑ common area ↑
```

Each central pixel is the mean of 100 exposures. At the edge there may be 30, 10 or none. This creates **empty strips** (zero where no exposure reaches), **noisier strips** where fewer exposures overlap, and sometimes a **darker strip**. Gradient removal and colour balancing could mistake these edges for sky, so crop them first.

### 2. Noise, column by column

Measure the noise of each column from left to right:

```
 noise
  ▲
  │█
  │█▆
  │█▆▃▂▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁   ← central level
  └──────────────────────────▶ column
   ↑ ↑
   empty, then too noisy: crop here
```

A column with more than 1.5 times the noise at the centre counts as damaged. The app checks all four edges this way.

## The maths

### 3.1 A median that resists outliers

One bright star can pull the mean of a row above the true sky level. Use the **median** instead: sort the values and take the middle one. For example, 0.05, 0.05, 0.06, 0.05, **0.90** (a star) have a biased mean of 0.222. Sorted, they give 0.05, 0.05, 0.05, 0.06, 0.90. The median of **0.05** represents the sky.

### 3.2 Noise and the median absolute deviation (MAD)

Noise describes the variation between pixels. Measure the difference between **each pixel and its neighbour**. A galaxy or gradient changes slowly over one pixel, whereas random noise changes at every pixel.

1. Take |b − a| for each neighbouring pair.
2. Take the **median** of these absolute differences.
3. Convert to standard deviation: σ = median ÷ (0.6745 × √2) ≈ median ÷ 0.954.

For bell-shaped (Gaussian) noise, half the values lie within 0.6745 σ of the centre. The difference of two independent neighbouring pixels has √2 times the noise of one pixel.

### 3.3 Why fewer exposures mean more noise

Stacking N exposures divides noise by **√N**.

| Exposures stacked | Noise (centre = 1) |
|---|---|
| 100 | 1 |
| 44 | 1.5 |
| 25 | 2 |
| 4 | 5 |

“More than 1.5 times the central noise” thus means roughly “fewer than 44% of the exposures”.

### 3.4 Peel the image from the edges

The app measures the four lines along the current frame (top, bottom, left and right). If any are damaged it removes the worst one, then repeats on the smaller frame until all four edges are sound. Each line is measured only over the current frame. Removing a little from alternate sides crops the black corners of a rotated image cleanly.

### 4. Pseudocode

```
reference ← noise at image centre (neighbour differences)
frame ← whole image
repeat:
    for each of the four sides:
        line ← pixels on this side within the current frame
        damaged if: more than 1% empty pixels
                 or noise(line) > 1.5 × reference
                 or median(line) markedly below that of the line
                    48 lines further in (an abrupt step)
    if no side is damaged: stop
    remove one line from the worst side
    record the reason (empty, noisy, dark step) for this side
add a margin of 2 pixels on cropped sides
```

**Why test for a step?** Sky away from a nebula is naturally darker than the image average. Comparing edges to the global background cut clean sky (13% wrongly cropped in a demonstration on IC 5070). Compare each edge with a line further inside instead. A gentle gradient changes little across 48 lines. A damaged edge forms a distinct step, greater than six times the noise and more than a quarter of the level.

### 5. Annotated code

From `crates/hp-analyze/src/edges.rs`:

```rust
/// Noise (standard deviation) estimated from neighbouring pixel differences.
fn noise_from_diffs(diffs: &mut [f32]) -> f32 {
    median(diffs) / (0.6745 * std::f32::consts::SQRT_2)
}

fn median(v: &mut [f32]) -> f32 {
    let mid = v.len() / 2;
    // select_nth partially orders the values to find the middle, faster than a full sort.
    *v.select_nth_unstable_by(mid, f32::total_cmp).1
}
```

Cropping itself, in `crates/hp-process/src/crop.rs`, copies the pixels inside the frame without recalculating them. Quarter-turns work similarly: for each output pixel, find its source pixel.

In PHP with GD:

```php
$cropped = imagecrop($img, ['x' => 162, 'y' => 92, 'width' => 5838, 'height' => 3908]);
$rotated = imagerotate($cropped, -90, 0); // clockwise quarter-turn
imageflip($rotated, IMG_FLIP_HORIZONTAL); // flip horizontally
```

For the median of an array:

```php
sort($values);
$median = $values[intdiv(count($values), 2)];
```

## Exercise

### 6. Check a border

1. There are 100 exposures at the centre and 25 at the edge. How much noisier is the edge?
2. Neighbour differences along one line are 0.002, 0.001, 0.003, 0.002 and 0.040. What is their median? What noise σ does it imply?
3. The central noise is 0.0015. Is this line damaged?

<details><summary>Answers</summary>

1. √(100 / 25) = √4 = **twice** as noisy.
2. Sorted: 0.001, 0.002, 0.002, 0.003, 0.040. The median is **0.002** despite the star at 0.040. σ ≈ 0.002 ÷ 0.954 ≈ **0.0021**.
3. 0.0021 ÷ 0.0015 = 1.4, below 1.5, so the line passes the noise check.

</details>
