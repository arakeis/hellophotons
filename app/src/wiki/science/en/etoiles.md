### What we want to isolate

A bright star can hide a delicate strand. Separation software estimates the sky without those points of light. The difference from the original photo mostly contains stars.

#### Why keep both images?

Gas clouds can be enhanced without enlarging stars. Starlight can then be adjusted when the stars return. Some nebulosity can end up in the wrong layer. Inspect both before blending.

---

### A difference that can be negative

I is the photo, N the estimated starless version and E the stellar layer. With a blend factor a from 0 to 1 and no further edits we get these relations.

```math
E=I-N
```

```math
R=N+a\times E
```

If the estimate brightens an area the difference there is negative. Keeping it allows the original value to return when a equals 1.

---

### Separation and recomposition

After stretching, HelloPhotons can call an available external engine, StarNet or StarXTerminator. It keeps the original, the starless version and the signed difference. The separation models come from their authors.

#### What the slider does

It illustrates only the amount restored from the two previews. In the application, size, brightness and saturation of stars can also be adjusted during finishing.

---

### Papers and documentation

#### StarNet · Documentation

[About StarNet](https://starnetastro.com/about/)

The author’s introduction to the project.

#### RC Astro · Documentation

[StarXTerminator](https://www.rc-astro.com/software/sxt/)

Function and limitations described by the second engine’s publisher.

#### Alard & Lupton · 1998

[A method for optimal image subtraction](https://arxiv.org/abs/astro-ph/9712287)

Further reading on astronomical image differences. The paper concerns two observations and does not describe the separation models.
