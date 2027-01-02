<p align="center">
  <img src="app/public/about-icon.png" width="88" alt="">
</p>

<h1 align="center">HelloPhotons</h1>

<p align="center"><strong>English</strong> · <a href="README.fr.md">Français</a></p>

<p align="center"><strong>Get guidance. Stay in control.</strong></p>

<p align="center">
  <a href="https://www.hellophotons.org/#alpha">Download the alpha for Mac, Windows or Linux</a> ·
  <a href="https://hellophotons.org/#parcours">See the Veil Nebula being processed</a> ·
  <a href="#build-hellophotons">Build HelloPhotons</a> ·
  <a href="#translate-hellophotons">Translate HelloPhotons</a>
</p>

HelloPhotons is a desktop application for stacking and processing your deep-sky photos. Not sure where to start? It guides you step by step and works out the first settings from your own image. If you already have your habits, open your stack directly and fine-tune the settings you care about.

## What do you gain by stacking 148 exposures?

| One 3 min exposure | 148 exposures stacked with HelloPhotons · 7 h 24 min |
| :---: | :---: |
| ![In a single exposure, noise is visible even in the blue heart of the Iris.](app/public/stack/iris-pose.jpg) | ![After stacking, the outlines of the dark clouds appear around the nebula.](app/public/stack/iris-empilement.jpg) |

*Same framing, same display stretch. Arnaud de Villèle — NGC 7023 (Iris Nebula) — [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).*

Look just above the central star. In the first image, you can barely tell where the blue of the nebula ends. Once the exposures are aligned and combined, the noise fades and the edge of the dark cloud takes shape.

How do you bring out the faintest parts of the Iris without burning out the heart of the nebula? At the **Stretch** step, HelloPhotons calculates a first curve for your image. Open **Advanced options**, raise **Strength (D)** slightly and compare the two versions around the star. The **Learn more** button opens the [article on stretching](app/wiki-en/traitements/03-etirement-ghs.md).

## Try the alpha

[Version 0.4.0 alpha, released on 1 January 2027](https://www.hellophotons.org/#alpha), is available in English and French for **Mac (Apple Silicon and Intel)**, **Windows x64** (EXE) and **Linux x64** (DEB or AppImage). ByeByeDonut, the dust removal tool, is included. [What’s new](docs/ROADMAP.md#040-1)

> **This is an alpha version.** Keep your originals and work on copies. The Mac versions are not notarized by Apple and the Windows installer is not signed. Your system may show a warning or block the application.

The [alpha source code](https://www.hellophotons.org/downloads/alpha-0-4-0/HelloPhotons-0.4.0-alpha-20270101-source.tar.gz) and [SHA-256 checksums](https://www.hellophotons.org/downloads/alpha-0-4-0/SHA256SUMS.txt) are available without an account. [Reference copy in the repository](docs/distribution/v0.4.0/SHA256SUMS.txt).

### First launch on Mac

1. On macOS 13 or later, check **Apple menu → About This Mac**. Choose the Apple Silicon DMG (Apple M chip, arm64) or the Intel DMG (Intel processor, x64).
2. Download it from the [official site](https://www.hellophotons.org/#alpha). In Terminal, type `shasum -a 256` followed by a space, drag the DMG into the window and press Return. Compare all 64 characters with the line for the same file, preferably in the reference copy. A checksum published on the download site alone cannot establish origin. Stop if you are unsure, if the checksum differs or if macOS reports damage or malware.
3. Drag HelloPhotons from the DMG to Applications and open it there. If macOS 15 or later can’t verify the app or its developer, dismiss the alert. Only if you trust this verified copy, go to **System Settings → Privacy & Security → Security** within about an hour. For HelloPhotons, click **Open Anyway**, authenticate if asked and confirm. [Apple support](https://support.apple.com/en-us/102445)

## Where to start

**You have just come home with a series of exposures.** Choose **File → Stack images…** and add your FITS or XISF lights, along with your darks and flats if you have any. Look at the exposures with elongated stars and decide which ones to keep. Once stacking is complete, you can inspect the stars and the sky background in the report, then choose **Continue processing**.

**You already have a stacked image.** Choose **File → Open an image…** and select your FITS, XISF or TIFF file. If you kept several versions, take the linear image, the one you have not stretched yet.

**You want to carry on tomorrow.** Save the project with **⌘ S** on Mac or **Ctrl S** on Windows and Linux. The `.hellophotons` file holds the full-resolution image, the settings and the available snapshots.

## A few things to try on your image

- **A ring remains despite your flats.** After cropping, open [ByeByeDonut](app/wiki-en/parcours/retirer-les-poussieres.md). Switch to the **Sky background** view, adjust the centre and radius of the ring, then tick only the areas you want to correct.
- **Part of the nebula disappears with the gradient.** In the **Detected sky** view, look at where HelloPhotons measured the sky background. If a measurement area falls on the nebula, exclude it with [Protect an area](app/wiki-en/traitements/06-retirer-le-gradient.md).
- **You can’t decide between two noise reductions.** Compare the GraXpert and NoiseXTerminator previews on the same filament. Once both previews are ready, you can switch between them without recalculating.
- **The sky background gets too dark.** During the [GHS stretch](app/wiki-en/dictionnaire/ghs.md), compare the histograms before and after. Lower the black point and see whether the faintest extensions reappear.
- **The stars take up too much room.** [Separate the stars](app/wiki-en/parcours/separer-les-etoiles.md) with StarNet or StarXTerminator, work on the contrast of the nebula, then choose how much of the star layer to add back at export.

HelloPhotons also offers [photometric colour calibration](app/wiki-en/parcours/etalonner-avec-gaia.md) and [deconvolution](app/wiki-en/parcours/nettete.md). GraXpert, StarNet and the [RC Astro tools](app/wiki-en/parcours/logiciels-externes.md) are optional. They are installed separately and have their own licences.

## Change a setting without starting over

At the end of processing, do the filaments look too smooth? Go back to [Reduce noise](app/wiki-en/traitements/10-reduire-le-bruit.md) and lower the strength in a variant. If **Apply new settings and recalculate later steps** is available, HelloPhotons reuses your settings for the steps that follow. Your first version stays intact.

When exporting, you can choose several formats at once from PNG, JPEG, 16-bit TIFF, FITS and XISF. To keep a record of the steps and settings you used, include the [recipe in JSON format](app/wiki-en/dictionnaire/recette.md). It also contains previews of your image.

## Report a problem

If your version has **Help → Copy diagnostics**, use it as soon as the problem occurs or after restarting HelloPhotons. Paste the report into your [issue](https://github.com/arakeis/hellophotons/issues) and describe what you were doing just before. The report lists the latest commands and the steps involved, without your images, file paths or settings. HelloPhotons never sends it automatically.

## Translate HelloPhotons

HelloPhotons is available in English and French. If you speak another language and practise astrophotography, you can translate it at your own pace, with no coding. Anything not translated yet appears in English.

1. **Tell us your language** in an [issue](https://github.com/arakeis/hellophotons/issues), so that two people don’t translate the same texts.
2. **Create a folder for your language** in [`app/src/i18n`](app/src/i18n), for example `es` for Spanish.
3. **Start with [`ui.json`](app/src/i18n/en/ui.json), then [`steps.json`](app/src/i18n/en/steps.json)**, working from the English files. They cover most of what people see while processing an image. Keep words in braces, such as `{count}`, unchanged.
4. **Open a pull request**, even a partial one. The checks report damaged parameters or links, never missing texts.

Read the [translator guide](docs/TRANSLATING.md) for a sample file, the vocabulary, plural rules and what to leave untranslated. A language appears in the application once its main screens have been translated and read through.

## Build HelloPhotons

The processing code is written in **Rust**. The application uses **Tauri 2**, **TypeScript** and **WebGL 2**.

Install stable Rust with the 2024 edition, Cargo, `rustfmt`, `clippy`, Node.js 22 and npm. You also need `curl` and `unzip` (`tar` on Windows).

| System | Build tools |
| --- | --- |
| macOS | Xcode command line tools |
| Windows x64 | [Visual Studio Build Tools, MSVC and WebView2](docs/DISTRIBUTION.md#compiler-et-tester-sous-windows) |
| Linux x64 | GTK 3, WebKitGTK 4.1 and the [packages used by the CI](.github/workflows/ci.yml) |

From the root of the repository, start the application in development mode.

```bash
cd app
npm ci
npm run tauri dev
```

On first launch, the [Tauri script](app/scripts/tauri.mjs) downloads ASTAP CLI for plate solving and verifies the checksum of the archive. Use `npm run tauri` so that the application can find this program.

Dust removal can be tested like any other step, with no Python or other program to set up.

On macOS, from `app/`, run `npm run tauri build -- --bundles app`. The result is in `target/release/bundle/macos/` at the root of the repository. The [distribution guide](docs/DISTRIBUTION.md#construction-des-paquets) explains how to create and check the installers.

The [installer matrix](.github/workflows/installers.yml) checks that a self-contained project reopens and that its stretch can be restored on all four targets. [Build and test on Windows](docs/DISTRIBUTION.md#compiler-et-tester-sous-windows)

## Check your changes

For the Rust engine, run these checks from the root of the repository.

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

For the interface, from `app/`, after `npm ci`, run the build and the tests.

```bash
npm run build
npm test
```

`npm run translations` shows the progress of each translation and its errors.

With `cargo-deny` installed, `cargo deny check licenses` checks the licences of the dependencies. If you change how images are processed, also see the [regression scenarios on real images](docs/NON-REGRESSION.md).

## Explore the repository

Most of the technical documentation is in French.

| To work on… | Start with |
| --- | --- |
| Processing and stacking | [Rust libraries](crates) · [Stacking](docs/PLAN-STACKING.md) |
| The desktop application | [Interface](app/src) · [Tauri commands](app/src-tauri) · [Architecture](docs/ARCHITECTURE.md) |
| The explanations in the application | [Help articles in English](app/wiki-en) · [Process handbook](docs/LIVRET-PROCESSUS.md) · [Teaching notes](docs/fiches) |
| Read-only inspection of images and projects | [Local MCP server](tools/hp-mcp/README.md) |
| Translations | [Translator guide](docs/TRANSLATING.md) · [Weblate settings](docs/i18n/WEBLATE.md) |
| Tests and distribution | [Scripts](scripts) · [Tools](tools) · [Continuous integration](.github/workflows/ci.yml) |
| The [hellophotons.org](https://hellophotons.org/) website | [Page and images](website) |

[Contributing](CONTRIBUTING.md) · [Roadmap](docs/ROADMAP.md) · [Processing workflow](docs/PARCOURS-UNIFIE-2026-12-18.md)

## Author and licence

Designed and developed by **Arnaud de Villèle**, © 2026.

Unless stated otherwise, the original HelloPhotons code is distributed under the [GNU GPL version 3 only](LICENSE) (`GPL-3.0-only`), without warranty.

Third-party components, images and catalogues keep their own licences. The [Iris images](app/public/stack/CREDITS.md) are under CC BY 4.0, and the OpenNGC and HYG extracts are under CC BY-SA 4.0. Gaia data downloaded during processing has separate terms of use, particularly for commercial use. See the [credits and notices](CREDITS.md).
