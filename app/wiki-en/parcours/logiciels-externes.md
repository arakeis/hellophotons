---
rubrique: Parcours
titre: "Use an external program"
resume: "HelloPhotons can send an image to a separately installed program. Settings shows the program’s location and which tools are available."
mots: ["CLI", "RC Astro", "NoiseXTerminator", "BlurXTerminator", "temporary files", "process"]
---

## The idea

In **Settings → RC Astro**, HelloPhotons shows where it found the RC Astro program, its version and which tools are available. NoiseXTerminator, BlurXTerminator and StarXTerminator share one executable. Each has its own licence. If you installed the executable elsewhere, select it using **Choose location…**.

A preview makes a temporary copy of the image, runs the program with your settings and reads back the result. When you apply the same settings to the same image, HelloPhotons reuses the result on screen. If the program fails or you cancel, the project keeps its current image.

### The PHP equivalent

`proc_open()` starts a program with arguments. Its exit code indicates whether it finished successfully. HelloPhotons then checks that the output can be read and that its dimensions and channels match the input.

## Exercise

Select **NoiseXTerminator** in the noise reduction step and start a preview. Examine the result in the loupe, then apply the settings. Find the engine name and strength in the history.
