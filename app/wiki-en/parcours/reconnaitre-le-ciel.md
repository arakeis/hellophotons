---
rubrique: Parcours
titre: "Identify the sky"
resume: "Astrometry matches positions on an image to coordinates on the sky."
mots: ["astrometry", "plate solving", "ASTAP", "right ascension", "declination", "scale", "WCS"]
---

Right ascension measures position along the celestial equator. Declination measures angular distance north or south of that equator. Image scale tells you the angle covered by one pixel, often in arcseconds per pixel.

If the file contains field coordinates, HelloPhotons reads them when you open it. Otherwise it uses ASTAP to locate the field. You can interrupt the search and identify the object yourself.

ASTAP is bundled with HelloPhotons. The application can also use your own ASTAP installation. The first time you need a star catalogue, you can download it. The window shows the download size. The catalogue then remains available offline on this computer. Your image stays on your machine.

To choose a catalogue, HelloPhotons estimates the field height from the focal length, pixel size and height in pixels. With the same sensor, a longer focal length shows a smaller patch of sky and requires more reference stars per square degree. If the field remains unsolved and the scale is missing, enter its height under **Step 1 → Advanced options → Field height in degrees**, then restart the search. You can also let ASTAP search automatically.

ASTAP looks for groups of four stars and compares their shapes with its catalogue. Ratios of distances stay the same when a pattern is rotated or scaled uniformly. From matching patterns it calculates position, rotation and image scale. HelloPhotons uses the WCS projection to place labels on the corresponding pixels. [ASTAP documentation](https://www.hnsky.org/astap.htm)

## Exercise

An image is 6,000 pixels wide and its scale is 1.05″ per pixel. Approximately how wide is the field in degrees?

<details>
<summary>Check your answer</summary>
6,000 × 1.05″ = 6,300″. There are 3,600 arcseconds in a degree, so the field is about 1.75° wide.
</details>
