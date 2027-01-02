# Translating HelloPhotons

You can translate HelloPhotons at your own pace. Anything you have not translated yet appears in English, so a partial translation already works.

You need to read English and know the vocabulary astrophotographers use in your language. You do not need to know how to code.

French and English are maintained in the project and always complete. Please report a mistake in either one instead of editing it in a translation.

## Where to start

Translate the files in this order. The first two cover most of what people see while processing an image.

| Order | File | What it contains | Words |
| --- | --- | --- | --- |
| 1 | `ui` | Windows, menus, home screen | 4,600 |
| 2 | `steps` | The processing steps | 3,800 |
| 3 | `native` | Messages and errors from the processing engine | 3,600 |
| 4 | `stack` | Stacking | 4,900 |
| 5 | `settings`, `common`, `dust`, `recipe`, `wiki` | Settings, dust removal, help window | 1,700 |

The help articles come later. They add about 100,000 words, most of them about sky objects.

## What must stay unchanged

- **Parameters in braces.** In `{count} exposures`, keep `{count}` exactly. You can move it within the sentence.
- **Link targets.** In `[[Stacking|empilement]]`, translate `Stacking` and keep `empilement`, even though it is a French word: it is the address of the article.
- **Tags and formulas** in the help articles, such as `<details>` or `$R \times G$`.
- **Names**: HelloPhotons, ByeByeDonut, GraXpert, StarNet, BlurXTerminator, ASTAP, Gaia, catalogue names such as NGC 7023.
- **File formats and standard symbols**: FITS, XISF, RGB, HOO, SHO, Hα, O III, S II, FWHM, SNR, GHS, PSF.

An empty text counts as not translated. Leave it empty rather than copying the English.

## Style

- Address the reader informally where that is natural in your language. Keep sentences short, with one idea each.
- Use the words astrophotographers really use, even when they are English. *Dark*, *flat* and *stretching* stay in English in French, for example.
- Keep doubt where the English has it. “Possible vignetting” must not become “Vignetting”.
- Buttons say what they do. Keep them short, because they share a narrow panel.
- Do not submit machine translation you have not read and corrected yourself.

## Words that are easy to confuse

| English | Meaning here |
| --- | --- |
| Lights | The exposures of the sky, before stacking. |
| Exposure | One shot of the sky, or its duration when written “exposure time”. |
| Dark flats | Darks taken to calibrate the flats. Also called flat darks. |
| Night | An observing session, even when it ends after midnight. |
| Align stars | Match the stars of several exposures. Finding the position on the sky is “identify” or “plate solving”. |
| Stack, stacking | The resulting image, and the calculation that produces it. |
| Set aside | A whole exposure left out. The file is not deleted. |
| Rejected samples | Single pixel values left out while combining exposures. |
| Display stretch | Brightens the view only. The image does not change. |
| Stretch | Step 7. This one changes the image. |
| Preview, apply | A preview is temporary. Applying changes the working image. |
| Save, export | Saving keeps the project. Exporting writes an image file. |
| Skip | Leaves a step out. It can be reactivated. |
| Quality score, weight | The score estimates how good an exposure is. The weight sets how much it counts in the stack. |

The full French and English glossary is in [GLOSSAIRE-ET-ECHANTILLON.md](i18n/GLOSSAIRE-ET-ECHANTILLON.md), with explanations in French.

## Plurals

English has two forms, written as two texts: `wiki.count_one` and `wiki.count_other`. Your language may have one form, like Japanese, or four, like Polish. Write the forms your language uses: `_zero`, `_one`, `_two`, `_few`, `_many`, `_other`.

Some texts also end in `_exact0` or `_exact1`. They are special sentences for exactly 0 or 1, such as “No articles found”. They are optional.

## Working directly with the files

1. Create a folder named after your language code: `app/src/i18n/es/`, `app/src/i18n/pt-BR/`.
2. Add a file with the same name as the English one, for example `ui.json`. Include only the texts you have translated:

   ```json
   {
     "ui.home.folder": "Elegir una carpeta"
   }
   ```

3. From `app/`, run `npm ci` once, then check your work:

   ```bash
   npm run translations
   ```

   It shows your progress for each file and lists any parameter, tag or link that no longer matches the English.

4. Open a pull request. The same checks run there. Missing texts are accepted, damaged ones are not.

Help articles work the same way: copy an article from `app/wiki-en/` to the same place in `app/wiki-es/` and translate it whole. In its header, translate `titre`, `resume` and `mots`. Under `image`, translate only `constellation`, `distance`, `telescope` and `license`. Keep the same `##` sections in the same order.

### The project page

You can also translate [README.md](../README.md), the page people see first on GitHub. Save your version next to it, for example as `README.es.md`, and add your language to the links at the top of each version.

## When your language appears in HelloPhotons

Arnaud publishes a language once the main screens are translated and someone has read them in the application. Settings then show it with its progress, for example “Español · 62%”.

For maintainers, publishing is one line in [`language.ts`](../app/src/i18n/language.ts):

```ts
es: { name: "Español", locale: "es-ES", published: true },
```

Right-to-left languages are not supported yet. The layout would need work first.

## Licence and credit

Translations are published under [GPL-3.0-only](../LICENSE), like the code. Your name and the email address you use for Git or Weblate stay visible in the public history of the project. Choose an address you are happy to share.
