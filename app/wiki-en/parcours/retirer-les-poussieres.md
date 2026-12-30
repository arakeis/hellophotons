---
rubrique: Parcours
titre: "Remove dust spots"
resume: "ByeByeDonut helps you find and correct dust shadows and rings in a stacked image."
mots: ["ByeByeDonut", "dust", "donut", "doughnut", "shadow", "halo", "flat"]
---

Dust in the optical path can leave a dark or bright ring. Flats that match your imaging session prevent these marks. After stacking, the optional **Remove dust spots** step lets you touch up any remaining rings.

The search starts as soon as you arrive. ByeByeDonut enhances the sky background and outlines each ring it finds. The preview already shows the corrected image. Your project has not changed yet.

Clear shadows are ticked for you. A bright halo or a doubtful ring arrives unticked and marked **to check**: in a nebula, it is often a reflection or a detail of the sky. Look at the sky background, then tick the ones you recognise. Very faint dust, or dust right on the edge, can go unnoticed.

Work through the **Points** list. Click a point to zoom in on it. Untick it if the ring looks like a stellar halo or overlaps a structure you want to preserve. If the ring is still visible, or a new one appears, adjust its **Strength**. **Fine adjustments** change the radius and edge softness.

A slightly shifted flat leaves couples: a shadow and its halo, always offset by the same amount. Starting from one clear couple, ByeByeDonut looks for the fainter ones. They also arrive marked **to check**.

Was a ring missed? Select **Mark a dust donut**, then click the centre of the ring. It is measured straight away. If the measurement is unreliable, the point stays unticked for you to adjust.

Compare with **Before / after**, then select **Remove dust spots**. You can come back to it with **Edit**. If the field is already clean, select **Skip** to continue processing.

## When bright halos are everywhere

A bright halo is a dust shadow that has been corrected too strongly. If they appear all over the field, and the corners are too bright as well, the calibration is probably at fault: a black level was left in the lights, or was not removed correctly from the flats.

Touching up each ring is not enough. The right gain is then different on the sky and on the nebula. Check the darks, bias frames and dark flats, then stack again.

## Sharing the points

If a contribution server is configured, a question appears after the correction. **Review and share** shows what would be sent: the frames on the image, the status of each point, the size and the destination. Nothing is sent before you agree. The full file, its name and its headers stay on your computer.
