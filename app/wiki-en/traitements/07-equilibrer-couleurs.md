---
rubrique: Traitements
titre: "Balance colours"
resume: "Measure the sky background and the flux of isolated stars to estimate offsets and gains for the red, green and blue channels."
lot: 7
mots: ["colour balance", "gains", "sky", "photometry", "stars"]
---

# Balance colours

## The idea

Like a camera’s white balance, colour balancing needs a reference. In broadband data, use a population of isolated stars. The median of their colours provides an approximate white reference. A red star can still look red.

```text
annulus around the star → local background per channel
disc over the star      → starlight + local background
difference              → stellar flux
```

Reject sources that are saturated, very extended, near the edge or close to another star. Measuring flux in a disc and estimating the background in an annulus is called aperture photometry. [Photutils guide](https://docs.astropy.org/projects/photutils/en/stable/user_guide/aperture.html)

## The maths

1. Take the median sky levels in the same quiet areas in all three channels. Each channel has its own background level, background[c].
2. Calculate R/G and B/G flux ratios for each retained star. Take the median of each ratio. Invert those medians to obtain the red and blue gains. Green gain is 1.
3. Subtract the channel background, multiply the signal by its gain and add the green background. This aligns all three backgrounds and applies the gain to light above the sky level. If you untick sky neutralisation, restore each channel’s original background instead.

```text
for each channel c
    signal = pixel[c] − background[c]
    output[c] = signal × gain[c] + output_background[c]
```

The calculation preserves the floating-point values of the linear image. Here Rust vectors play the role of PHP arrays indexed by channel.

```rust
// R, G, B. The engine gets these values from the analysis.
let background = [0.038, 0.050, 0.042];
let gain = [1.0 / 1.20, 1.0, 1.0 / 0.80];
let pixel = [0.158, 0.150, 0.122];
let red = (pixel[0] - background[0]) * gain[0] + background[1];
```

In narrowband data the channels represent different emission bands. Bring the levels of strong, measurable signal closer to the green level. Stars keep the colours produced by the palette. A channel with no reliable signal keeps its original gain.

## Exercise

Median stellar fluxes in a field are R = 120, G = 100 and B = 80. Which gains should you apply? What is the background offset for?

<details><summary>Solution</summary>

R × 0.833, G × 1 and B × 1.25. The gains bring the reference fluxes to 100. The offset equalises the sky backgrounds.

</details>
