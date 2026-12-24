---
rubrique: Parcours
titre: "Sharpen"
resume: "Deconvolution aims to reduce blur introduced during capture. Stars provide a measure of the blur and help determine how much correction to apply."
mots: ["deconvolution", "PSF", "stars", "FWHM"]
---

At the scale of the image a star should look like a point, but the optics, atmosphere and tracking spread its light. Compare isolated stars to estimate that spread, for example by measuring their [[FWHM|fwhm]].

Deconvolution uses this model to recover detail. Too much correction can amplify noise and create rings around stars. This step is optional and works on the linear image.

## In HelloPhotons

At **Sharpen**, HelloPhotons measures the width of isolated stars to estimate blur. The Richardson–Lucy method corrects it in small iterations on the luminance. Adjust **Strength** to control the correction. Bright star protection limits ringing around their cores. Use the loupe at 100% to compare a detail in the object and the edge of a bright star.

If the distortion mainly affects stars in the corners, start with [[Correct aberrations|corriger-les-aberrations]] at step 2 ter.

## Two passes with BlurXTerminator

At step 5, select **HelloPhotons** or **BlurXTerminator**. The optical correction at step 2 ter is optional. In BlurXTerminator’s full mode, **Star sharpening** sharpens stars and **Object detail** brings out structures such as nebular filaments. The engine estimates the blur automatically. Start with both sliders at 50% and change one setting at a time.

Choose **Preview BlurXTerminator** to process the whole image and open the comparison. The loupe displays the same result. If you see rings around stars, reduce the first slider. If filaments become grainy, reduce the second. Run the preview after each change. **Sharpen** keeps the result if the settings are unchanged.

While sharpening is the most recent processing step, you can switch engines and replace the result using the image from just before sharpening. Any optical correction you applied earlier is preserved.

[BlurXTerminator technical manual](https://www.rc-astro.com/blurxterminator-technical-manual/)
