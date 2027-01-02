<p align="center">
  <img src="app/public/about-icon.png" width="88" alt="">
</p>

<h1 align="center">HelloPhotons</h1>

<p align="center"><a href="README.md">English</a> · <strong>Français</strong></p>

<p align="center"><strong>Laissez-vous guider. Gardez la main.</strong></p>

<p align="center">
  <a href="https://www.hellophotons.org/#alpha">Télécharger l’alpha pour Mac, Windows ou Linux</a> ·
  <a href="https://hellophotons.org/#parcours">Voir le traitement des Dentelles du Cygne</a> ·
  <a href="#compiler-hellophotons">Compiler HelloPhotons</a> ·
  <a href="#traduire-hellophotons">Traduire HelloPhotons</a>
</p>

HelloPhotons est une application de bureau pour empiler et traiter vos photos du ciel profond. Vous vous demandez par où commencer ? L’application vous guide étape par étape et calcule les premiers réglages sur votre image. Si vous avez déjà vos habitudes, ouvrez directement votre empilement et affinez les réglages qui vous intéressent.

## Que gagne-t-on à empiler 148 poses ?

| Une pose de 3 min | 148 poses empilées avec HelloPhotons · 7 h 24 |
| :---: | :---: |
| ![Sur une seule pose, le grain est visible jusque dans le cœur bleu de l’Iris.](app/public/stack/iris-pose.jpg) | ![Après empilement, les contours des nuages sombres se dessinent autour de la nébuleuse.](app/public/stack/iris-empilement.jpg) |

*Même cadrage, même éclaircissement. Arnaud de Villèle — NGC 7023 (nébuleuse de l’Iris) — [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).*

Regardez juste au-dessus de l’étoile centrale. Sur la première image, on distingue à peine où s’arrête le bleu de la nébuleuse. Une fois les poses alignées et combinées, le grain s’atténue et le bord du nuage sombre se dessine.

Comment faire ressortir les parties les plus pâles de l’Iris sans brûler le cœur de la nébuleuse ? À l’étape **Étirer**, HelloPhotons calcule une première courbe pour votre image. Ouvrez **Options avancées**, augmentez un peu la **Force de l’étirement** et comparez les deux versions autour de l’étoile. Le bouton **En savoir plus** ouvre la [fiche sur l’étirement](docs/fiches/03-etirement-ghs.md).

## Essayer l’alpha

La [version 0.4.0 alpha du 1er janvier 2027](https://www.hellophotons.org/#alpha) est disponible en français et en anglais pour **Mac Apple Silicon et Intel**, **Windows x64** (EXE) et **Linux x64** (DEB ou AppImage). L’outil de correction des poussières ByeByeDonut est inclus. [Nouveautés](docs/ROADMAP.md#040)

> **Cette version est en alpha.** Gardez vos originaux et travaillez sur des copies. Les versions Mac ne sont pas notarisées par Apple et l’installeur Windows n’est pas signé. Votre système peut afficher un avertissement ou bloquer l’ouverture.

Le [code source de l’alpha](https://www.hellophotons.org/downloads/alpha-0-4-0/HelloPhotons-0.4.0-alpha-20270101-source.tar.gz) et les [empreintes SHA-256](https://www.hellophotons.org/downloads/alpha-0-4-0/SHA256SUMS.txt) sont accessibles sans compte. [Copie de référence dans le dépôt](docs/distribution/v0.4.0/SHA256SUMS.txt).

### Première ouverture sur Mac

1. Sur macOS 13 ou ultérieur, consultez ** → À propos de ce Mac**. Choisissez le DMG Apple Silicon (puce Apple M, arm64) ou Intel (processeur Intel, x64).
2. Téléchargez-le depuis [le site officiel](https://www.hellophotons.org/#alpha). Dans Terminal, tapez `shasum -a 256` suivi d’une espace, glissez le DMG dans la fenêtre et validez. Comparez les 64 caractères avec la ligne du même fichier, de préférence dans la copie de référence. Une empreinte publiée sur le même site ne garantit pas l’origine. En cas de doute, d’écart, de fichier endommagé ou d’alerte de logiciel malveillant, arrêtez-vous.
3. Glissez HelloPhotons du DMG dans Applications et ouvrez-le depuis ce dossier. Si macOS 15 ou ultérieur ne peut pas vérifier l’app ou son développeur, fermez l’alerte. Uniquement si vous faites confiance à cette copie vérifiée, ouvrez **Réglages Système → Confidentialité et sécurité → Sécurité** dans l’heure. Pour HelloPhotons, cliquez sur **Ouvrir quand même**, authentifiez-vous si nécessaire et confirmez. [Aide Apple](https://support.apple.com/fr-fr/guide/mac-help/mh40616/mac)

## Par où commencer ?

**Vous rentrez avec une série de poses.** Choisissez **Fichier → Empiler des images…** et ajoutez vos brutes FITS ou XISF, ainsi que vos darks et vos flats si vous en avez. Examinez les poses où les étoiles sont allongées et décidez lesquelles garder. Une fois l’empilement terminé, vous pouvez inspecter les étoiles et le fond de ciel dans le bilan, puis choisir **Poursuivre le traitement**.

**Vous avez déjà fait l’empilement.** Choisissez **Fichier → Ouvrir une image…** et sélectionnez votre fichier FITS, XISF ou TIFF. Si vous avez conservé plusieurs versions, prenez l’image linéaire, celle que vous n’avez pas encore étirée.

**Vous voulez reprendre demain.** Enregistrez le projet avec **⌘ S** sur Mac ou **Ctrl S** sur Windows et Linux. Le fichier `.hellophotons` regroupe l’image en pleine résolution, les réglages et les instantanés disponibles.

## Quelques réglages à essayer sur votre image

- **Il reste un anneau malgré les flats.** Après le recadrage, ouvrez [ByeByeDonut](tools/dust-lab/INTEGRATION.md). Passez à la vue **Fond de ciel**, ajustez le centre et le rayon de l’anneau, puis cochez uniquement les zones à corriger.
- **Un bout de nébuleuse disparaît avec le gradient.** Dans la vue **Ciel détecté**, regardez où HelloPhotons a mesuré le fond de ciel. Si une zone de mesure tombe sur la nébuleuse, écartez-la avec [Protéger une zone](docs/fiches/06-retirer-le-gradient.md).
- **Vous hésitez entre deux débruitages.** Comparez les aperçus de GraXpert et de NoiseXTerminator sur le même filament. Une fois les deux aperçus prêts, vous pouvez passer de l’un à l’autre sans relancer les calculs.
- **Le fond de ciel devient trop noir.** Pendant l’[étirement GHS](app/wiki/dictionnaire/ghs.md), comparez les histogrammes avant et après. Baissez le point noir et regardez si les extensions les plus faibles réapparaissent.
- **Les étoiles prennent trop de place.** [Séparez les étoiles](app/wiki/parcours/separer-les-etoiles.md) avec StarNet ou StarXTerminator, travaillez le contraste de la nébuleuse, puis dosez la couche d’étoiles à l’export.

HelloPhotons propose aussi l’[étalonnage photométrique des couleurs](app/wiki/parcours/etalonner-avec-gaia.md) et la [déconvolution](app/wiki/parcours/nettete.md). GraXpert, StarNet et les [outils RC Astro](app/wiki/parcours/logiciels-externes.md) sont facultatifs. Ils s’installent séparément et ont leurs propres licences.

## Reprendre un réglage sans tout refaire

À la fin du traitement, les filaments vous paraissent trop lisses ? Revenez à [Réduire le bruit](docs/fiches/10-reduire-le-bruit.md) et baissez l’intensité dans une variante. Si l’option **Appliquer les nouveaux réglages et recalculer la suite** est disponible, HelloPhotons reprend vos réglages pour les étapes suivantes. Votre première version reste intacte.

À l’export, vous pouvez choisir plusieurs formats à la fois parmi PNG, JPEG, TIFF 16 bits, FITS et XISF. Pour retrouver les étapes et les réglages utilisés, joignez la [recette au format JSON](app/wiki/dictionnaire/recette.md). Elle contient aussi des aperçus de votre image.

## Signaler un blocage

Si votre version propose **Aide → Copier le diagnostic**, utilisez cette commande dès le blocage ou après avoir relancé HelloPhotons. Collez le rapport dans votre signalement et précisez ce que vous faisiez juste avant. Le rapport indique les dernières commandes et les étapes concernées, sans vos images, chemins de fichiers ni réglages. HelloPhotons ne l’envoie pas automatiquement.

## Traduire HelloPhotons

HelloPhotons existe en français et en anglais. Vous parlez une autre langue et vous pratiquez l’astrophotographie ? Vous pouvez la traduire, sans savoir programmer et à votre rythme : tout ce qui n’est pas encore traduit s’affiche en anglais.

1. **Annoncez votre langue** dans un [ticket](https://github.com/arakeis/hellophotons/issues), pour éviter que deux personnes traduisent la même chose.
2. **Créez le dossier de votre langue** dans [`app/src/i18n`](app/src/i18n), par exemple `es` pour l’espagnol.
3. **Commencez par [`ui.json`](app/src/i18n/en/ui.json), puis [`steps.json`](app/src/i18n/en/steps.json)**, à partir de l’anglais. Ces deux fichiers couvrent la plupart des textes visibles pendant un traitement. Gardez tels quels les mots entre accolades, comme `{count}`.
4. **Ouvrez une pull request**, même incomplète. Les contrôles signalent un paramètre ou un lien abîmé, jamais un texte manquant.

Le [guide des traducteurs](docs/TRANSLATING.md), en anglais, donne un exemple de fichier, le vocabulaire à connaître, les règles de pluriel et ce qu’il ne faut pas traduire. Une langue apparaît dans l’application une fois les écrans principaux traduits et relus.

## Compiler HelloPhotons

Les traitements sont écrits en **Rust**. L’application utilise **Tauri 2**, **TypeScript** et **WebGL 2**.

Installez Rust stable avec l’édition 2024, Cargo, `rustfmt`, `clippy`, Node.js 22 et npm. Prévoyez aussi `curl` et `unzip` (`tar` sous Windows).

| Système | Outils de compilation |
| --- | --- |
| macOS | Outils en ligne de commande de Xcode |
| Windows x64 | [Visual Studio Build Tools, MSVC et WebView2](docs/DISTRIBUTION.md#compiler-et-tester-sous-windows) |
| Linux x64 | GTK 3, WebKitGTK 4.1 et [paquets utilisés par la CI](.github/workflows/ci.yml) |

Depuis la racine du dépôt, lancez l’application en mode développement.

```bash
cd app
npm ci
npm run tauri dev
```

Au premier lancement, le [script Tauri](app/scripts/tauri.mjs) télécharge ASTAP CLI pour l’astrométrie et vérifie l’empreinte de l’archive. Utilisez `npm run tauri` pour que l’application trouve ce programme.

La correction des poussières se teste comme les autres étapes, sans Python ni autre programme à préparer.

Sur macOS, depuis `app/`, lancez `npm run tauri build -- --bundles app`. Le résultat se trouve dans `target/release/bundle/macos/` à la racine du dépôt. Le [guide de distribution](docs/DISTRIBUTION.md#construction-des-paquets) détaille la création et la vérification des installeurs.

La [matrice des installeurs](.github/workflows/installers.yml) vérifie la réouverture d’un projet autonome et le rétablissement de son étirement sur les quatre cibles. [Compiler et tester sous Windows](docs/DISTRIBUTION.md#compiler-et-tester-sous-windows)

## Vérifier les changements

Pour le moteur Rust, depuis la racine du dépôt, lancez les contrôles suivants.

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Pour l’interface, depuis `app/`, après `npm ci`, lancez la compilation et les tests.

```bash
npm run build
npm test
```

`npm run translations` affiche l’avancement des traductions et leurs erreurs.

Avec `cargo-deny` installé, `cargo deny check licenses` vérifie les licences des dépendances. Pour un changement de traitement, consultez aussi les [scénarios de non-régression sur de vraies images](docs/NON-REGRESSION.md).

## Explorer le dépôt

| Pour travailler sur… | Point de départ |
| --- | --- |
| Les traitements et l’empilement | [Bibliothèques Rust](crates) · [Empilement](docs/PLAN-STACKING.md) |
| L’application de bureau | [Interface](app/src) · [Commandes Tauri](app/src-tauri) · [Architecture](docs/ARCHITECTURE.md) |
| Les explications dans l’application | [Mini-wiki](app/wiki) · [Livret des processus](docs/LIVRET-PROCESSUS.md) · [Fiches pédagogiques](docs/fiches) |
| L’examen d’images et de projets en lecture seule | [Serveur MCP local](tools/hp-mcp/README.md) |
| Les traductions | [Guide des traducteurs](docs/TRANSLATING.md) (en anglais) · [Réglages de Weblate](docs/i18n/WEBLATE.md) |
| Les tests et la distribution | [Scripts](scripts) · [Outils](tools) · [Intégration continue](.github/workflows/ci.yml) |
| Le site [hellophotons.org](https://hellophotons.org/) | [Page et images](website) |

[Contribuer au projet](CONTRIBUTING.md) · [Feuille de route](docs/ROADMAP.md) · [Parcours de traitement](docs/PARCOURS-UNIFIE-2026-12-18.md)

## Auteur et licence

Conception et développement © 2026 **Arnaud de Villèle**.

Sauf mention contraire, le code original de HelloPhotons est distribué sous [GNU GPL version 3 uniquement](LICENSE) (`GPL-3.0-only`), sans garantie.

Les composants tiers, images et catalogues conservent leurs licences respectives. Les [images de l’Iris](app/public/stack/CREDITS.md) sont sous CC BY 4.0 et les extraits d’OpenNGC et de HYG sous CC BY-SA 4.0. Les données Gaia téléchargées pendant le traitement ont des conditions d’utilisation distinctes, notamment pour un usage commercial. Consultez les [crédits et notices](CREDITS.md).
