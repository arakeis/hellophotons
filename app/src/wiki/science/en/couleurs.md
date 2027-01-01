### A cast between the stars

The sky background is the diffuse light in places without visible stars or objects. More blue than red there can give the photo a blue cast. We may choose to make that glow neutral.

#### A second question for the nebula

The sensor and filter respond differently to each colour. After allowing for sky glow we can amplify colours separately. A filter that blocks part of the spectrum limits what we can recover.

---

### Shift and multiply

For a channel, C is the reading, S its sky level, g its gain and V the green sky level. With neutralisation enabled the engine computes the following value per pixel.

```math
C'=(C-S)\times g+V
```

When C equals S the result equals V in every channel. The gain changes the distance of other readings from that sky level. At gain 1 only the sky offset changes.

---

### The Veil Nebula example

The L Extreme filter admits narrow bands. Here HelloPhotons uses each channel’s signal levels. Measured gains are 1.447 for red, 1 for green and 0.926 for blue.

#### With other filters

With broadband data, isolated unsaturated stars can provide a reference. A separate option uses the Gaia catalogue. These stellar references were not used in this example.

---

### Papers and documentation

#### High et al. · 2009

[Stellar Locus Regression](https://arxiv.org/abs/0903.5302)

Context for broadband calibration using stars. The narrowband example follows a different method.

#### Ramírez et al. · 2012

[The UBV(RI)c colors of the Sun](https://arxiv.org/abs/1204.0828)

Solar colours as a reference for the stellar approach.

#### Sen · 1968

[Estimates of the Regression Coefficient Based on Kendall’s Tau](https://doi.org/10.1080/01621459.1968.10480934)

Robust slope estimation used in the Gaia workflow.
