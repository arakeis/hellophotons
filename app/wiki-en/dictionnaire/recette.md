---
rubrique: Dictionnaire
titre: Recipe
resume: "The list of processing steps applied to an image, with their settings. It records what was done so it can be understood and repeated."
mots: [history, settings, project, SD previews, snapshots]
---

When you apply a treatment, the recipe keeps the step name, engine and parameters used. For example, it records which engine removed the gradient and at what strength. The recipe can accompany the exported image as a JSON file.

The file also contains **SD previews**. Open **Technical console → SD previews** to browse the results using the arrows. **Open a recipe…** lets you inspect another JSON file without changing the project. An older recipe may contain no images.

The JPEGs have a maximum long side of 960 pixels. Before stretching, they reproduce the display stretch. The final preview shows the result prepared for export, with your chosen stars and annotations. If you share the recipe, these images are visible. To judge fine star detail, use the project at 100%.

The `.hellophotons` project also keeps image snapshots. The application reloads a snapshot's pixels to recover the exact saved state, even if the original engine version has changed. **Restore this point** reuses an available snapshot.

## Keep a single file

Use **Project → Save project** (⌘ S or Ctrl S). The `.hellophotons` file combines the full-resolution working image, available snapshots, recipe, measurements and SD previews. At step 10, select “Export a JSON copy” only if you want a separate recipe.

## Choose the project name

The template in **Settings → New project names** can suggest, for example, `NGC6960_2026-12-18_HOO_3h45.hellophotons`. Unknown fields are omitted. The date is the start of the first observing night. An exposure timestamped before noon belongs to the previous night. Total exposure time is rounded to the nearest minute, or expressed in seconds when below one minute. After stacking in HelloPhotons, a short identifier distinguishes two integrations of the same target.

Click fields to insert them into the template. You can edit the proposed name in the save dialogue. Exports then use the name you chose. Duplicates are numbered starting at `_02`.

## Exercise

You want to transfer your work to another computer and continue finishing it. Which file do you take?

<details>
<summary>Check</summary>
Take the `.hellophotons` project. The JSON recipe describes the actions; the project also contains the images needed to resume work.
</details>
