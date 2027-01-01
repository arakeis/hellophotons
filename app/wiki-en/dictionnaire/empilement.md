---
rubrique: Dictionnaire
titre: Stacking
resume: "HelloPhotons aligns stars across exposures, then combines measurements of the same sky positions. Shared detail stands out more clearly from the noise."
mots: [stacking, integration, lights, dark, flat, bias, offset, dark flat, master, calibration, alignment, weighting, drizzle]
---

## The idea

In **File → Stack images**, drop the folder for your observing night into the window or click **Choose a folder**. Subfolders are read too. HelloPhotons counts lights and calibration frames as it reads them. For several nights, add all the folders. Only combine views of the same field taken with the same filter. Two nights labelled “L” may use different filters. Check your observing log before linking them.

### Choose the exposures

If the folder contains several targets, choose the one you recognise in the previews. The durations shown are before selection. With a single target, this step is omitted.

- **Combine nights** is suggested by default. You get one image per filter and compatible sensor format.
- **Choose one night** keeps the others in the project for later.
- **Process each night separately** runs all the stacks in one batch. Two filters present on each of two nights produce four images.

In **Which filters did you use?**, compare the filter name in the FITS header with the filter name in the project. Give series taken through the same physical filter a shared name. Untick a series to leave it out of this calculation. If unsure, keep the nights separate.

### Check the files

For a possible dark, compare the sensor background with that of a light frame using the same display stretch. A dark-looking image could also be a failed light frame. Check date, exposure time, gain, offset and temperature. Only classify images taken with the sensor covered. In the summary, **Use** links compatible darks to lights. **Remove** undoes that link.

**Check files** groups the points needing review and lets you undo classification. **All sets** lets you select files or a range. Corrections stay in the project. If you also want to correct originals, open the FITS header details, preview the changes and confirm writing. A backup of each header is kept.

### The summary

Select a series to see its lights, darks and flats. Exposures set aside appear beside the stack. **View** explains each suggestion. The start button states how many stacks will be calculated. Check each series before starting, especially the optical setup used for the flats.

- A dashed outline marks missing calibration. Stacking is still possible. The text explains why files found were not linked.
- A batch is linked without a question when it has the same settings as the lights, a temperature difference below 3 °C and at least five frames. Using a flat also requires a dark or bias, and dark flats or a bias for the flat itself.
- **Dark flat** temperature is ignored up to an exposure time of 10 seconds: a short flat receives plenty of light and very little thermal signal. Above that limit, a difference over 3 °C prevents automatic linking. Change the limit in **Settings → Stacking**. At 0, temperature always counts.

**Adjust each step** opens the detailed workflow with these choices already filled in. Your changes there are no longer replaced by a suggestion.

### During processing

Processing follows four stages: [[calibration|calibration]], [[alignment|alignement]], stacking and verification. The stack shows exposures already aligned. Beside it, the **provisional preview** is the average of those exposures in the centre of the field. The display stretch stays fixed so you can compare the grain with a single exposure. This preview is independent of the final result. During stacking, rejection, if enabled, can reduce satellite trails where at least five exposures overlap.

With a colour camera, each exposure first undergoes [[debayering|debayering]], then alignment. The two operations follow each other exposure by exposure and are named separately in the log. With a [[monochrome camera|mono]], there is no debayering.

The indicator pulses at each engine message, and the log records each operation.

### Inspect the exposures

The blue bar locates an exposure in time. The green height shows its score relative to comparable exposures that night. Select a bar to read the measurements and inspect the light frame. A trail may cross a small part of an otherwise good exposure. Check rejection in the report before giving up its entire exposure time.

The score compares each exposure with the night's median. If most exposures are less sharp, it will not detect that. HelloPhotons also looks for a **change in sharpness** over the night. The summary flags stars becoming at least 15% wider, for example after a meridian flip. Nothing is excluded automatically: without those exposures, stars are finer but the background is noisier.

**Stack only the sharp exposures** sets them aside. Star width and remaining exposure time are shown beside the action. Background noise falls as the inverse square root of exposure time: keeping only a quarter of the time doubles the noise. For faint nebulosity, keeping everything is often preferable. For fine detail, try the sharper exposures. **Bring them back** undoes this choice.

### Link calibration frames

- A **light frame** records the sky and sensor signals.
- A **dark** records the sensor signal in darkness at the exposure time of the lights. Also check gain, offset and temperature. The dark already contains the readout level.
- A **bias**, also called an **offset frame**, measures that level with a very short exposure in darkness.
- A **flat** photographs an evenly lit field to measure illumination, dust and sensitivity differences. Check the filter, orientation and optical setup. A **dark flat** measures the sensor signal in darkness at the flat's exposure time. It takes precedence over a bias when correcting the flat.
- A **master** combines a batch's measurements by taking the median. HelloPhotons keeps masters on the working volume and adds their folder to the library.

The preview compares the same light frame before and after correction. Review dust spots, edges and bright pixels in particular. If a flat makes a defect stronger, return to the batch choice.

### Align and combine

After calibration, the stars determine each exposure's shift, rotation and scale. The residual error measures the distance between star positions after alignment. Compare the centre and corners. An exposure that cannot be aligned, often because of clouds, is set aside. The report gives its name and the reason. The file remains intact. Doubled stars in just one corner may indicate distortion that a global transform does not correct.

Global normalisation adjusts brightness using shared stars and the field background. The local variant also measures background differences by area. The weighted mean favours the most useful exposures. The median gives the central value of retained contributions. Statistical rejection excludes outlying values at each position, channel by channel. At least five exposures are needed at that position. Automatic mode accounts for each exposure's noise to retain signal from exposures taken through haze.

A **defective pixel**, hot or dead, stays at the same sensor position while stars move between exposures. HelloPhotons finds isolated pixels present in at least half the exposures inspected. It then checks that the sky moved behind them or that a star would have lit their neighbours more strongly. When uncertain, it leaves them alone. It replaces them with the median of neighbours of the same colour, without modifying your files. Slight framing shifts between exposures help this detection.

**Drizzle × 2** distributes each sample over a grid twice as fine in both directions. Shifts between exposures are needed to provide new information. Processing takes about four times as much space. The maximum field includes edges with less exposure time than the centre. You can crop them at step 2 of processing.

### Resume a stack and free up space

If you stop stacking, keep the same working folder. HelloPhotons checks the aligned exposures and can reuse them even if you change the rejection thresholds or weighting.

With **Save disk space** enabled, aligned exposures are removed once the result has been checked. When you prepare another stack in the same folder, resume files created in this mode may be removed after 30 days of inactivity.

To reclaim space, go to **Settings → Stacking → Free up space…**. Choose the working folder and check the amount shown. If you confirm, measurements and aligned exposures in this folder will need to be recomputed, including those you chose to keep. Your lights, masters, projects and results stay on disk.

### Continue processing

The report shows your stacked image. The preview is stretched for the screen; the FITS stays linear. Click the image to enlarge it. One bar per night shows its share of total exposure time. **Exposures set aside** lists the files the engine excluded and why.

- **Stars** lets you inspect the centre and four corners. Check whether stars stay round.
- **Sky background** enlarges a quiet area to inspect the grain.
- **Trail** appears when a trail was detected in an exposure. Check whether it remains visible in the result. You can also view that exposure's rejected samples.
- **Processing details** gives access to settings, measurements and the FITS location.

If several images were produced, use the report selector to choose the night or filter. **Save FITS…** creates a copy of the displayed result. **Continue processing** checks the FITS and starts analysis at **Load and identify**.

Save the stacking project to recover your images, choices and reports. Save the processing project separately to keep its pixels even when the image drive is absent. **Original stack** lets you revisit the report. If the FITS moved to another folder, use **Locate FITS…**. HelloPhotons checks that it is the same result before using it.

Related entries [[Frame normalisation|normalisation]] · [[Frame weighting|ponderation]] · [[Outlier rejection|rejet]] · [[Drizzle × 2|drizzle]] · [[Median|mediane]] · [[Dithering during capture|dithering]] · [[Frame coverage|couverture]].

## The maths

The experimental score takes the lowest of five ratios relative to the group median, capped at 100%. It favours more stars, rounder stars, finer stars, and a lower, more uniform background. Insufficient measurement leaves the score unavailable.

Weighting is independent of selection. With star width L and noise B scaled to the same signal level, weights are proportional to 1/(L × B²) for balance, 1/L² for sharpness and 1/B² for faint signal. Their mean is 1.

Sigma rejection estimates dispersion as 1.4826 times the median absolute deviation. Winsorised mode first limits extreme deviations to re-estimate the centre and dispersion, then checks the original values.

Automatic mode divides each deviation by the exposure's noise B. A value v is rejected if |v − centre| > 3.5 × √((d × B)² + (t × R)²). Here d is the dispersion of deviations, at least 1 (0.5 from twelve exposures). R is local relief: the pixel's height above its surroundings plus its difference from its neighbours. It is strong on a star, whose brightness varies with turbulence, and almost zero on extended nebulosity. A trail there is therefore rejected effectively. Tolerance t is 0.1 for an ordinary exposure. It increases when that exposure's stars are noticeably finer or wider than the median, for example after a focus change. Otherwise, processing would reject the sharpest exposures and hollow out stellar cores. Noise B is measured on the difference between two exposures, which cancels faint field stars.

## Exercise

Two nights contain 94 and 136 exposures of 120 seconds through the same filter. What exposure time covers the centre if it appears in every exposure?

<details>
<summary>Check</summary>
230 × 120 seconds gives 27,600 seconds, or 7 h 40 min. An area seen only during the first night has at most 3 h 08 min.
</details>
