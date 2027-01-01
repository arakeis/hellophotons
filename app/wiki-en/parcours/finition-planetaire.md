---
rubrique: Parcours
titre: Sharpen a planet at four scales
resume: Choose which sizes of detail to enhance, inspect the edges and compare two groups of frames from the same video.
mots: [planet, wavelets, multiscale, SER, Jupiter, Saturn, Mars, RGB]
---

After stacking, choose **Start finishing**. Pick a detail on the disc, such as a small irregularity in a belt on Jupiter. Move the divider to see whether its shape is easier to distinguish.

## Which scale should I adjust?

Open **Adjust all 4 scales**. Each slider enhances details of a particular size. Start with medium details. The finest scales may reveal small structures but can also amplify grain. Broad scales bring out larger bands and can produce a bright rim along the limb. Change one slider at a time.

A profile stores the four scales, noise reduction and contrast. You choose when to reuse it. Channel offsets and colours stay with the individual capture.

## Why does the colour change?

Alignment moves red and blue into register with green. It cannot restore detail blurred by the atmosphere. Tone adjustment uses bright areas as a guide. Planets can have a natural colour cast. Turn this option off to compare or adjust each gain.

Both sides use the same colour settings by default. Select **Compare with raw** to see the original stack on the left.

## Does the detail recur?

**Check a detail** splits the selected frames into two groups by alternating through the sharpness ranking. Compare A and B at the same spot. A recurring shape is a useful clue. An optical defect can also recur.

Rebuilding the two groups requires the original video.

## How do I finish and share the image?

Choose **View summary** to see your finished image. **Edit finishing** takes you back to your settings. To resume editing later without reopening the video, choose **Save project**.

**Export finished image** creates a separate image. Both 32-bit FITS and 16-bit TIFF keep the full frame. For social media, PNG uses the summary’s framing around the planet, without the zoom or divider. For an imported stack it keeps the full frame. The app reduces the dimensions only if needed to stay under 2 MB.

## Resume work on an external stack

In **Planetary processing**, open a FITS or TIFF, record its origin and indicate whether sharpness or contrast has already been adjusted. When in doubt, keep **Unknown**. The stack opens without enhancement. FITS preserves floating-point values and missing pixels. For sharing, 16-bit TIFF shows missing pixels as black and drops the metadata.

## When should I use a PSF?

A star recorded with the same setup provides an estimate of blur called a point spread function (PSF). Filter, focus and seeing matter. A measurement made under different conditions can introduce false detail.

On a linear, unsharpened stack, open **Deconvolution with a PSF**. Enter the conditions and both scales in arcseconds per pixel, accounting for any resizing. Import an isolated star in a monochrome square with an odd side length of 5 to 31 pixels. Subtract the background, centre the peak and leave a dark margin. A flat peak or a peak at the maximum sample value is rejected.

Start with two iterations and no multiscale enhancement. Inspect the limb, rings and small shadows. Set the slider to zero to compare. If an edge doubles, reduce the number of iterations or turn correction off. The project saves the active PSF with its recipe. Sharpness profiles never transfer it to another capture.
