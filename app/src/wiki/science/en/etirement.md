### A rich yet dark image

In a **linear** image, twice the light gives about twice the useful signal. Bright stars occupy the upper end of the range. The sky and faint strands cluster near black.

#### Making room for faint light

Stretching redistributes brightness levels. Small dark differences become easier to see. A **histogram** counts how many pixels fall within each brightness interval.

---

### One simple GHS case

In chapter two strength s controls a hyperbolic curve. The input x ranges from 0 to 1. Here b is 1, symmetry and low protection are 0, and high protection is 1.

```math
D=\exp(s)-1
```

```math
y=\frac{x(1+D)}{1+D\,x}
```

At zero strength y equals x. Increasing s lifts faint values. Excessive strength pushes both example tones towards white.

---

### From GHS to automatic settings

GHS stands for Generalized Hyperbolic Stretch. HelloPhotons uses the documented equations. Object-specific brightness targets, noise adjustments and the strength search belong to its own automation.

#### On this nebula

The 5.2 and 6.25 views are real engine outputs. The engine can protect extremes, limit black clipping and offer a second pass. The two-grey curve isolates one setting for clarity.

---

### Papers and documentation

#### Payne & Cranfield · Documentation

[Generalized Hyperbolic Stretch](https://www.ghsastro.co.uk/doc/tools/GeneralizedHyperbolicStretch/GeneralizedHyperbolicStretch.html)

Full equations including protection parameters.

#### GHS · History

[GHS Information](https://ghsastro.co.uk/information/)

Background on the method and tool development.

#### Lupton et al. · 2004

[Preparing Red-Green-Blue Images from CCD Data](https://arxiv.org/abs/astro-ph/0312483)

A different family of stretches using the inverse hyperbolic sine.
