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

### Construire l’application

Sur macOS, depuis `app/` :

```bash
npm run tauri build -- --bundles app
```

Le bundle est produit dans `target/release/bundle/macos/`. Les installeurs DMG, NSIS, DEB et AppImage et les conditions de signature sont décrits dans le [guide de distribution](docs/DISTRIBUTION.md).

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
node --test tests/*.test.mjs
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
