---
rubrique: Dictionnaire
titre: Alignment
resume: "Match the stars in every exposure before stacking. Between exposures, the sky shifts and rotates slightly on the sensor."
mots: [stacking, registration, stars, rotation, shift, translation]
---

## The idea

Tracking is never perfect. Between exposures, the image shifts by a few pixels and may rotate slightly. After a meridian flip, it even turns through half a revolution. Stacking without correcting this would produce double stars.

HelloPhotons works in two stages. With a colour camera, [[debayering|debayering]] takes place just before applying the alignment to each exposure.

- **Calculation.** It finds the stars in each exposure and compares them with those in a reference exposure. It derives the shift, rotation and scale.
- **Application.** It transforms each exposure so that its stars fall at the same positions. The exposures can then be combined to form your image.

An exposure with too few stars, perhaps because of clouds, cannot be aligned. It is set aside and the report explains why.

## The maths

A point at $(x, y)$ becomes, with angle $\theta$, scale $s$ and shift $(t_x, t_y)$:

```math
\begin{aligned}
x' &= s\,(x \cos\theta - y \sin\theta) + t_x \\
y' &= s\,(x \sin\theta + y \cos\theta) + t_y
\end{aligned}
```

Two shared stars are enough to determine these four numbers. HelloPhotons uses many more, then checks the result against stars that were not used in the calculation.
