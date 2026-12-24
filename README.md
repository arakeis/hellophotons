<p align="center">
  <img src="app/public/about-icon.png" width="112" alt="Icône de HelloPhotons">
</p>

<h1 align="center">HelloPhotons</h1>

<p align="center">De vos poses au ciel révélé, avec un traitement guidé et expliqué.</p>

<p align="center">
  <a href="https://github.com/arakeis/hellophotons/actions/workflows/ci.yml"><img src="https://github.com/arakeis/hellophotons/actions/workflows/ci.yml/badge.svg" alt="Intégration continue"></a>
  <img src="https://img.shields.io/badge/version-0.1.0%20%C2%B7%20en%20d%C3%A9veloppement-blue" alt="Version 0.1.0 en développement">
  <img src="https://img.shields.io/badge/plateformes-macOS%20%C2%B7%20Windows%20%C2%B7%20Linux-555" alt="macOS, Windows et Linux">
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-GPL_v3-blue" alt="Licence GNU GPL v3"></a>
</p>

HelloPhotons est une application de bureau pour l’empilement et le traitement des images d’astrophotographie. Elle accompagne les choix de l’utilisateur avec des aperçus calculés sur ses images, des comparaisons avant/après et une aide intégrée qui explique les traitements.

Le moteur est écrit en **Rust**, l’application repose sur **Tauri 2** et son interface utilise **TypeScript et WebGL 2**.

> **État du projet :** développement actif, code sous GPL v3. Le dépôt reste privé pendant la préparation de son ouverture. Les validations de distribution sont suivies dans le [dossier de distribution](docs/DISTRIBUTION.md). La présence d’un build de test ne vaut pas validation d’une version publique.

## Ce que permet l’application

- **Empiler ses poses** : inventaire, calibration par darks et flats, alignement, pondération, rejet et bilan du résultat.
- **Préparer l’image linéaire** : identification du champ, recadrage, [correction facultative des poussières avec ByeByeDonut](tools/dust-lab/INTEGRATION.md), correction optique, gradient, couleurs, netteté et réduction du bruit.
- **Révéler l’objet** : étirement GHS, séparation des étoiles, finition et réintégration des étoiles.
- **Reprendre son travail** : projets autonomes, historique, variantes et recettes de traitement.
- **Exporter** : PNG, JPEG, TIFF 16 bits, FITS et XISF ; lecture des formats FITS, XISF et TIFF.
- **Comprendre ses réglages** : mini-wiki, définitions et explications scientifiques accessibles depuis le parcours.

ASTAP CLI est préparé par le script de lancement pour l’astrométrie. GraXpert et les outils RC Astro sont des intégrations facultatives, installées séparément et soumises à leurs propres conditions et licences. Voir les [crédits](CREDITS.md).

## Démarrer en développement

### Prérequis

- Rust stable avec l’édition 2024, Cargo, `rustfmt` et `clippy`.
- Node.js 22 et npm, comme dans la CI.
- Les outils de compilation de la plateforme : outils Xcode sur macOS ; outils C++ MSVC et WebView2 sur Windows ; GTK 3 et WebKitGTK 4.1 sur Linux. Les paquets Linux utilisés sont indiqués dans le [workflow CI](.github/workflows/ci.yml).
- `curl` et `unzip` (`tar` sous Windows) pour préparer ASTAP CLI. Le premier lancement nécessite une connexion pour télécharger les dépendances et ASTAP ; son archive est ensuite conservée hors Git et son empreinte est vérifiée.

Depuis la racine du dépôt :

```bash
cd app
npm ci
npm run tauri dev
```

Le script `npm run tauri` prépare le binaire auxiliaire ASTAP et configure son inclusion. Utiliser ce script pour lancer ou empaqueter l’application.

Pour disposer de la fenêtre ByeByeDonut en développement ou dans un paquet local, [préparer l’éditeur](tools/dust-lab/INTEGRATION.md#construire-léditeur) avec Python 3.12. Les installeurs la préparent pendant la compilation. L’utilisateur final n’a rien à installer séparément.

### Construire sur macOS

Sur macOS, depuis `app/` :

```bash
npm run tauri build -- --bundles app
```

Le bundle est produit dans `target/release/bundle/macos/`. Les installeurs DMG, NSIS, DEB et AppImage et les conditions de signature sont décrits dans le [guide de distribution](docs/DISTRIBUTION.md).

### Construire l’installeur Windows x64

La cible de distribution Windows est `x86_64-pc-windows-msvc` avec un installeur NSIS `.exe`. Sur Windows x64, installer Visual Studio Build Tools avec **Développement Desktop en C++** (MSVC x64 et SDK Windows), le runtime Microsoft Edge WebView2, Rust stable x64 MSVC, Node.js 22 et Python 3.12 x64. Vérifier que `curl.exe` et `tar.exe` sont accessibles. [Prérequis Windows de Tauri](https://v2.tauri.app/start/prerequisites/#windows)

Depuis la racine du dépôt, dans PowerShell, vérifier que `rustc -vV` indique `host: x86_64-pc-windows-msvc`, puis lancer les commandes suivantes.

```powershell
py -3.12 -m venv target/hp-dust/env
$dustPython = (Resolve-Path target/hp-dust/env/Scripts/python.exe).Path
& $dustPython -m pip install -r tools/dust-lab/requirements-build.txt

Set-Location app
npm.cmd ci
$env:HP_DUST_PYTHON = $dustPython
npm.cmd run tauri build -- --bundles nsis
Remove-Item Env:HP_DUST_PYTHON
Set-Location ..
```

Le script prépare ASTAP CLI et vérifie l’empreinte de son archive. Avec `HP_DUST_PYTHON`, il construit aussi ByeByeDonut avec PyInstaller et embarque son dossier, qui contient notamment Qt, les modèles et la DLL Rust. Python est requis sur la machine de build. L’installeur est produit dans `target/release/bundle/nsis/`.

Le [workflow Installeurs HelloPhotons](.github/workflows/installers.yml) construit cette même cible sur `windows-latest`. Sur un tag de version correspondant à `tauri.conf.json` ou sur lancement manuel en mode test, il construit l’éditeur, exécute ses tests Python, produit l’installeur et lance le scénario ci-dessous. En cas de succès, l’artefact `HelloPhotons-windows-x86_64` contient l’installeur et `windows-runtime.json`.

Pour rejouer le test depuis la racine, utiliser PowerShell 7.4 ou ultérieur dans une VM ou un compte Windows de test. L’installation silencieuse utilise un dossier temporaire et inscrit l’association `.hellophotons` dans le registre.

```powershell
$installer = Get-Item -Path target/release/bundle/nsis/*.exe
./scripts/test-windows-installer.ps1 -Installer $installer.FullName -Report target/release/bundle/nsis/windows-runtime.json
```

Le scénario vérifie l’association de fichiers, la réouverture d’un projet autonome dans WebView2 et le rétablissement de son étirement. Un premier installeur d’essai a été produit en compilation croisée depuis macOS. Au 23 décembre 2026, la validation de bout en bout sous Windows reste à faire. Le job Windows de la CI a été bloqué avant son démarrage par la facturation GitHub Actions. [Suivi de distribution](docs/DISTRIBUTION.md) · [Job Windows du 23 décembre](https://github.com/arakeis/hellophotons/actions/runs/51354072883/job/158656906496)

Après un test réussi, conserver l’installeur NSIS et son fichier `windows-runtime.json` dans `installer-artifacts/<version>/windows-x86_64/`. Ce dossier local est exclu de Git. Depuis la racine du dépôt, ces commandes vérifient l’empreinte avant la copie pour la release.

```powershell
$report = 'target/release/bundle/nsis/windows-runtime.json'
$result = Get-Content -LiteralPath $report -Raw | ConvertFrom-Json
if ($result.runtime.passed -ne $true -or (Get-FileHash -LiteralPath $installer.FullName).Hash -ne $result.installerSha256) {
    throw 'Le rapport ne valide pas cet installeur.'
}
$version = (Get-Content -LiteralPath app/src-tauri/tauri.conf.json -Raw | ConvertFrom-Json).version
$destination = New-Item -ItemType Directory -Force "installer-artifacts/$version/windows-x86_64"
Copy-Item -LiteralPath $installer.FullName, $report -Destination $destination.FullName
```

## Vérifier les changements

Depuis la racine :

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Depuis `app/`, après `npm ci` :

```bash
npm run build
npm test
```

Le contrôle des licences s’exécute avec `cargo deny check licenses` après installation de `cargo-deny`. La [CI](.github/workflows/ci.yml) compile et teste sur macOS, Windows et Linux ; sa sélection de tests d’interface est définie dans le workflow. Les vérifications sur de vraies images et les scénarios natifs sont documentés dans le [guide de non-régression](docs/NON-REGRESSION.md).

## Organisation du dépôt

| Dossier | Contenu |
| --- | --- |
| [`app/src`](app/src) | Interface TypeScript et affichage WebGL 2 |
| [`app/src-tauri`](app/src-tauri) | Application native, commandes et orchestration des traitements |
| [`app/wiki`](app/wiki) | Aide et vocabulaire intégrés à l’application |
| [`crates`](crates) | Bibliothèques Rust : images, E/S, analyse, aperçu, traitements, empilement et programmes externes |
| [`tools`](tools) | Génération d’images synthétiques et outils d’étude |
| [`scripts`](scripts) | Contrôles des installeurs, préparation de distribution et données |
| [`docs`](docs) | Architecture, décisions, plans et validations |

Les images astronomiques de travail, projets personnels, secrets, caches et fichiers compilés restent hors Git, ainsi que les maquettes et les instructions locales des agents de développement. Les images livrées avec l’application et les petites données de test nécessaires aux contrôles sont conservées avec leurs crédits.

## Documentation

- [Serveur MCP local](tools/hp-mcp/README.md) pour diagnostiquer les images, comparer des traitements et consulter les projets en lecture seule.
- [Architecture](docs/ARCHITECTURE.md) et [feuille de route](docs/ROADMAP.md).
- [Empilement](docs/PLAN-STACKING.md) et [parcours de traitement](docs/PARCOURS-UNIFIE-2026-12-18.md).
- [Livret des processus](docs/LIVRET-PROCESSUS.md) et [fiches pédagogiques](docs/fiches).
- [Non-régression](docs/NON-REGRESSION.md) et [distribution](docs/DISTRIBUTION.md).
- [Contribuer au projet](CONTRIBUTING.md).

## Licence et auteur

Conception et développement : **Arnaud de Villèle**.

Copyright © 2026 Arnaud de Villèle.

Le code source original de HelloPhotons est distribué sous **GNU General Public License, version 3 uniquement** (`GPL-3.0-only`), sauf mention contraire explicite. Vous pouvez l’utiliser, l’étudier, le modifier et le redistribuer dans les conditions de cette licence. Le logiciel est fourni sans garantie ; voir le texte complet dans [LICENSE](LICENSE).

Les composants tiers, images et catalogues conservent leurs licences respectives. En particulier, les images de l’Iris sont sous CC BY 4.0 et les extraits OpenNGC/HYG sous CC BY-SA 4.0. Les données Gaia téléchargées à l’usage sont soumises à des conditions distinctes, notamment une restriction commerciale ; elles ne sont pas placées sous GPL par ce dépôt. Voir [CREDITS.md](CREDITS.md) et les notices associées.
