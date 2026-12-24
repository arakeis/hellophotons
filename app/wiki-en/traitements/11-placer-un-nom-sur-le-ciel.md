---
rubrique: Traitements
titre: "Place a name on the sky"
resume: "A plate solution converts an object’s sky coordinates to pixels so the app can label the photograph."
mots: ["field", "declination", "scale", "NGC", "astrometry"]
---

A plate-solved image contains a mapping between the sensor and the sky. HelloPhotons uses it to display object names in the field. Object positions and outlines come from the catalogue. The software arranges names around the markers to reduce overlap.

## The maths

A tangent-plane projection maps a small part of the celestial sphere onto a plane. Near the field centre, estimate displacement by dividing the angular offset by the image scale. A matrix accounts for the orientation of the sensor and the scale along each axis.

For an ellipse the catalogue supplies both axis lengths and sometimes the orientation. Project points along the outline and connect them in the image.

## Exercise

At 1.05 arcseconds per pixel, how far from the centre in pixels is an object offset by 0.1° in the sensor plane?

<details>
<summary>Check your answer</summary>
0.1° is 360 arcseconds. Dividing 360 by 1.05 gives about 343 pixels.
</details>
