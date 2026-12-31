---
rubrique: Parcours
titre: Play and animate a planetary series
resume: Follow a planet across captures, check the times and choose which stacks to play.
mots: [planet, series, timeline, video, SER, APNG, UTC, rotation]
---

Choose **Planetary series** from the **File** menu. Select several SER videos, session.json files or planetary video projects. To reopen a batch, select its series.json file on its own.

## Prepare the batch

Enter the target, equipment and filter. For a colour camera with no extra filter, enter “Colour”. Expand a row to enter an exception. Frames are ranked within each video. Keeping 25% selects the best quarter of each video.

The batch creates a folder with one project per successful capture. Keep these projects together with series.json. You can inspect a stack in finishing and save a variant under a new name.

If processing stops, open **series.json** in the batch folder to see the captures already saved in the timeline. If the disk is full, free up some space. Start a new batch with the missing captures. Processing does not resume automatically.

## Read the times

Click a bar to see its stack. The bar spans the first and last retained frames. The dot marks their mean time, using the same weights as the stack. A long break leaves a gap. With a bar selected, use **←** and **→** to browse dated stacks. **Home** and **End** jump to the first and last.

A stack without a reliable time cannot be animated. If the camera clock was off, enter the offset in seconds when preparing the SER files and record the reason. An offset cannot recreate a missing time table.

## Set the pace

Uncheck stacks to skip them. At three frames per second, six stacks play in two seconds even if the captures span forty seconds. No intermediate frames are generated.

Check UTC times, equipment, scale and orientation before export. Visible captions are optional. The animated PNG retains the dates in its metadata. Viewers without APNG support may show only the first frame.

## What is rotating?

Field rotation turns the entire scene. Planetary rotation moves details across the disc. These frames are centred. Over a few seconds, an apparent change in a band may simply result from a sharper capture.

## Compare corrections

In the player, choose **Compare corrections**. This uses the raw stacks and preserves each project. The movie keeps the centred frames in observation order.

- **Field rotation** turns the entire scene. If the camera rotated, Saturn’s rings turn with the rest of the image.
- **Jupiter’s globe** brings features to the time of the reference capture before averaging the selected stacks. Keep at least two short stacks. Exclude transits, shadows and rapidly changing features. This correction does not apply to rings or within a video.
- **RGB assembly** combines three monochrome stacks. Check the filter assigned to each colour. For Jupiter, you can also compensate for cloud motion between captures.

### Which numbers do I need?

Check the centre and equatorial radius in pixels. On an unmirrored image, north at the top is 0°, right is +90° and left is −90°. Field rotation alone corrects camera orientation.

For the globe, look up ephemerides for your location at the UTC time shown for each stack. In JPL Horizons, use Jupiter’s west central meridian in System III and the observer’s planetographic latitude (ObsSub-LON and ObsSub-LAT). The pole position angle on the sky alone does not determine your camera orientation. Skip derotation if the times or angles are uncertain.

### How do I decide?

Compare **Centre × 3** and **Limb × 3**. If details appear doubled or colours separate, try captures closer together in time or keep the best stack alone. The useful interval depends on your images. Rescaling cannot restore detail lost in a softer filter.

The floating-point FITS file contains the recipe and times. It keeps only pixels supported by all captures. Missing areas may appear black in the preview. Recalculate after editing the measurements before saving.
