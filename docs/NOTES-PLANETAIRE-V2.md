# HelloPhotons · Planétaire V2

Projet de notes de version · [État des vérifications et compatibilité](PLAN-PLANETAIRE-V2-P5.md)

## Français

Ouvre une vidéo SER pour classer les images. Clique sur la courbe de qualité pour inspecter une image en zoom. Compare ensuite six proportions d’images à conserver. Les deux courbes montrent combien de netteté tu gardes et combien de grain disparaît. Choisis le compromis en regardant le même détail sur chaque aperçu.

- Au clavier, active **Zoom ×2** puis utilise les flèches sur ce bouton pour déplacer l’image. Désactive le zoom pour la recentrer. Sur Mac, si Tab ignore les boutons, utilise Option + Tab.
- Affine la pile sur quatre échelles. Compare deux moitiés de la vidéo pour vérifier qu’un détail se répète. Tu peux aussi partir d’une pile TIFF ou FITS.
- Enregistre un projet de finition autonome. Pour refaire le tri, conserve la vidéo d’origine. Si tu la déplaces, HelloPhotons vérifie son contenu avant de reprendre l’analyse.
- Ouvre plusieurs prises dans **Séries planétaires**. Utilise les flèches sur la chronologie, vérifie les heures, puis exporte une animation PNG. Après une interruption, ouvre le dernier fichier `series.json` enregistré et relance les prises manquantes dans un nouveau lot.
- Compare les corrections au centre et au bord du disque. Vérifie l’orientation et les éphémérides avant de corriger la rotation de Jupiter. Les angles sont à renseigner.

**Limites connues.** Le lecteur accepte les SER mono et Bayer RGGB en 8 ou 16 bits, Bayer GRBG en 8 bits, BGR en 8 ou 16 bits par canal et RGB en 16 bits par canal, dans la limite de 64 Mio par image brute. L’AVI reste hors périmètre. La dérotation du globe concerne les piles courtes de Jupiter. Écarte les transits et les ombres. Elle ne s’applique ni à Saturne ni à l’intérieur d’une vidéo. Certains lecteurs PNG affichent uniquement la première vue d’une animation.

## English

Open a SER video and click the quality curve to inspect a frame at higher magnification. Compare six percentages of frames to keep. The two curves show how much sharpness remains and how much grain is reduced. Look at the same detail in each preview before choosing a percentage.

- Turn on **Zoom ×2** and use the arrow keys while the button has focus to move the image. Turn off zoom to centre it again. On Mac, if Tab skips buttons, use Option + Tab.
- Adjust detail at four scales. Compare independent halves of the video to check whether a feature appears in both. You can also start with a TIFF or FITS stack.
- Save a self-contained finishing project. Keep the original video if you want to rank frames again. If you move it, HelloPhotons checks its contents before reusing the analysis.
- Open multiple captures in **Planetary series**. Use the arrow keys on the timeline, check the times and export an animated PNG. After an interruption, reopen the last saved `series.json` and start a new batch with the missing captures.
- Compare corrections at the centre and near the edge of the disc. Check the orientation and ephemerides before correcting for Jupiter’s rotation. Enter the angles manually.

**Known limits.** Supported SER formats are 8- and 16-bit mono and Bayer RGGB, 8-bit Bayer GRBG, 8- and 16-bit BGR and 16-bit RGB per channel, up to 64 MiB per raw frame. AVI is unsupported. Planetary derotation is limited to short stacks of Jupiter. Avoid transits and shadows. It does not cover Saturn or rotation within a single video. Some PNG viewers display only the first frame of an animation.
