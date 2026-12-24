---
rubrique: Parcours
titre: "Calibrate colours with Gaia"
resume: "HelloPhotons compares star colours in the image with Gaia catalogue colours to estimate gains for the red and blue channels."
mots: ["Gaia", "photometry", "magnitude", "colour index", "gains", "calibration"]
---

At the colour step, HelloPhotons suggests Gaia when the field has been plate-solved and the image is a linear broadband colour image. Choose **Preview Gaia calibration** to compare the result before applying it. Built-in channel balancing is also available and is suggested if the Gaia catalogue cannot be reached.

Magnitude measures brightness on a logarithmic scale. A decrease of one magnitude in a given band corresponds to about 2.51 times the flux. The magnitude difference between two bands describes a colour. Gaia’s BP − RP compares its blue and red photometer bands. HelloPhotons uses synthetic B, V and R magnitudes from Gaia DR3 to calculate the gains. [Gaia DR3 documentation](https://gea.esac.esa.int/archive/documentation/GDR3/index.html)

After plate solving, HelloPhotons matches the measured stars to catalogue stars. Without a spectral profile, the white reference is the Sun. Its B − R index in the Johnson–Cousins system is about 1.005 magnitudes, according to [measurements by Ramírez et al.](https://doi.org/10.1088/0004-637X/752/1/5).

The software measures how the camera’s red/green and blue/green ratios vary with the catalogue B − R index. It fits a straight line to each logarithmic ratio, rejecting outliers. The two fits predict the ratios for a star the colour of the Sun. Green is the reference. If the predicted red/green ratio is 0.80, the red gain is 1 ÷ 0.80 = 1.25. Applying the same gain across the whole image preserves colour differences between stars.

If the stars in the field do not support this estimate, the application suggests built-in balancing. If you reopen an older calibration that you can still edit, choose **Preview solar white** to compare the new result before applying it.

If you have the response curves for your equipment, open the advanced options and import a CSV profile. Each row gives the wavelength in nanometres and the red, green and blue responses from 0 to 1. An optional column gives the filter transmission. HelloPhotons then uses Gaia spectra to estimate how much light reaches the camera through these response curves.

## Exercise

The predicted blue/green ratio for a solar-colour star is 1.25. What blue gain will bring it back to 1?

<details>
<summary>Check your answer</summary>
The blue gain is 1 ÷ 1.25 = 0.80.
</details>
