---
rubrique: Traitements
titre: "Enhance the target"
resume: "Enhance colour and details at several scales, tapering the effect towards the sky background and stars."
lot: 8
mots: ["local contrast", "saturation", "filaments", "palette"]
---

# Enhance the target

## The idea

Imagine an audio equaliser. Bass gives the overall shape, midrange reveals filaments and treble holds the finest grain. Here you mainly adjust the middle layers.

```text
slightly blurred image ─┐
                        ├─ difference → details at this scale
more blurred image ─────┘
```

The app measures where the signal and stars are. The effect tapers off towards the sky and around point sources.

## See the effect in the comparison

Fit the image to the window and choose a filament in the nebula. Increase local contrast first. The bright filament stands out and the hollows beside it deepen. Reduce the strength if grain or a halo becomes too prominent.

Next increase saturation. Existing hues gain intensity. The reds curve targets that colour family alone. On these graphs the horizontal axis runs from shadows to highlights and a point’s height sets the strength. Use the histogram shape to target tones containing signal. The brightness curve lightens or darkens tones.

## Protect faint detail

In **Advanced options**, the diagnostic shows protected sky in black or structures and colours judged reliable in white. The diagnostic only affects the display. These maps are estimates, so also examine the image at 100%.

- **Filaments** controls the fine layers and **Broad structures** the larger ones. Both scale local contrast.
- **Include faint structures** gradually extends the effect into faint nebulosity. Reduce it if grain appears.
- **Colour noise protection** limits saturation where colours vary inconsistently. At zero, only this protection is disabled. The sky adjustment made during stretching is preserved.

After separation, **Star amount** sets how much of the star layer is added back. **Size** reduces the shoulders of stellar profiles. You can adjust star brightness and saturation separately. These settings are shared with finalisation and leave the nebula layer intact. Cores already clipped to white cannot recover their original colours.

## The maths

1. Smooth luminance with a five-coefficient filter. Space the coefficients further apart each time to examine increasingly broad structures. The difference between consecutive smoothings forms a detail layer. [Astronomical application of the à trous transform](https://arxiv.org/abs/0903.3383)
2. Weight the middle layers according to object size and limit strong corrections. Multiply by a mask that is zero on the background and at the cores of identified stars.
3. For colour, separate lightness L from colour components a and b in Oklab. Multiplying a and b by the same factor changes chroma while preserving hue. If a colour falls outside the display gamut, reduce that factor until it can be displayed. [Oklab publication](https://bottosson.github.io/posts/oklab/)
4. Join brightness curve points with monotonic cubic interpolation. Each lighter tone stays at least as light as the preceding tone. [Fritsch and Carlson interpolation](https://doi.org/10.1137/0717021)

```text
detail = sum of weighted layers
lightness = initial lightness + mask × lightness correction
chroma = initial chroma × (1 + mask × colour confidence × saturation gain)
```

Apply the mask pixel by pixel. As with PHP arrays, the same index i in each array refers to the same pixel.

```rust
// Limit extreme contrast to reduce halos.
let layer = 0.06_f32;
let mask = 0.8;
let gain = 0.5;
let delta = mask * gain * layer / (1.0 + 8.0 * layer.abs());
let lightness = 0.45 + delta;
```

## Palettes

In HOO, hydrogen appears in red and oxygen supplies green and blue. A dual-band image can use this palette. SHO uses three distinct bands: sulphur in red, hydrogen in green and oxygen in blue. The gold setting reduces the green component.

## Exercise

A smooth background is 0.40. The middle and fine layers are 0.06 and −0.01 respectively. What happens if you double the middle layer before masking and gain limiting?

<details><summary>Solution</summary>

0.40 + 2 × 0.06 − 0.01 = 0.51. The pixel with its original detail was 0.45.

</details>
