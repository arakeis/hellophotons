# Crédits

## Code de HelloPhotons

Copyright © 2026 Arnaud de Villèle. Sauf mention contraire explicite, le code source original
de HelloPhotons est sous [GNU General Public License, version 3 uniquement](LICENSE)
(`GPL-3.0-only`), sans garantie dans les conditions de cette licence.

La licence du code ne remplace pas celles des bibliothèques, programmes externes, images et
données ci-dessous. Leurs notices et conditions restent applicables.

## Bibliothèques

« À propos de HelloPhotons → Crédits et licences → Licences des bibliothèques » affiche les versions et les licences déclarées par les dépendances Rust et JavaScript de l’application de bureau. La liste est générée depuis le graphe résolu de Cargo et le fichier de verrouillage npm. Les licences Rust sont contrôlées par `cargo deny check licenses`.

L’AppImage Linux contient aussi des bibliothèques système, dont GTK 3 et WebKitGTK, avec leurs notices dans `usr/share/doc`. L’archive de notices préparée pour la diffusion inclut les textes associés au runtime et au lanceur AppImage quand leurs versions sont identifiées. [Dossier de diffusion](docs/DISTRIBUTION.md) · [GTK 3](https://docs.gtk.org/gtk3/index.html) · [WebKitGTK 4.1](https://webkitgtk.org/reference/webkit2gtk/2.39.1/)

## Mentions demandées par les licences

- **JPEG** : l'export JPEG utilise la bibliothèque `jpeg-encoder`.
  *This software is based in part on the work of the Independent JPEG Group.*
- **Ajustement des poussières** : l'algorithme de moindres carrés bornés de `crates/hp-dust-detect/src/fit.rs`
  est adapté de [SciPy](https://github.com/scipy/scipy), © 2001-2002 Enthought, Inc. et 2003-2024 SciPy Developers,
  sous [licence BSD à trois clauses](crates/hp-dust-detect/LICENSE-SCIPY.txt).
- **Recherche des poussières** : le réseau de `crates/hp-dust-detect/data/lost-v5.bin` est le nôtre. Il a
  été entraîné sur des poussières simulées et sur des images publiques, non distribuées ici :
  [Moana Project](https://erellaz.com/moana/open-datasets/), Erellaz, CC BY 4.0 ;
  [Université de Bath](https://doi.org/10.15125/BATH-01225), Peter Sloan, 2023, CC BY 4.0 ;
  [ESO](https://archive.eso.org/cms/eso-data-access-policy.html), TRAPPIST et SPECULOOS, CC BY 4.0 ;
  [Deneb](https://deneb.science/), Luis Conti, CC0.
- **Accueil général** · Les photos d’Arnaud de Villèle, la séquence de Saturne du télescope Hubble
  et les polices Inter et Outfit sont documentées dans
  [les crédits de l’accueil](app/public/home/CREDITS.md).
- **Images du mini-wiki** · NASA, ESA/Hubble et ESA/Webb. Crédits et conditions dans
  [`app/public/welcome/CREDITS.md`](app/public/welcome/CREDITS.md).
- **Images de l'accueil de l'empilement** : nébuleuse de l'Iris (NGC 7023), © 2026 Arnaud de Villèle,
  sous CC BY 4.0. Fichiers et attribution dans
  [`app/public/stack/CREDITS.md`](app/public/stack/CREDITS.md).

## Astrométrie

[ASTAP CLI 2026.12.12](https://hnsky.org/astap.htm) de Han Kleijn, programme autonome distribué sous [MPL 2.0](https://www.mozilla.org/MPL/2.0/). [Sources publiées pour v2026.12.12](https://sourceforge.net/p/astap-program/code/ci/4e4287875307ee7d1d75eb747b0a3b13d4de4b2d/tree/) · [Archives et empreintes](app/vendor/astap/manifest.json) · [Catalogues d’étoiles ASTAP](https://sourceforge.net/projects/astap-program/files/star_databases/) téléchargés séparément. Les bases D utilisent des données Gaia, crédit ESA et Gaia DPAC.

## Données astronomiques

- [OpenNGC](https://github.com/mattiaverga/OpenNGC), Mattia Verga, sous CC BY-SA 4.0. Les conversions et colonnes retenues sont décrites dans [la notice du jeu de données](crates/hp-analyze/data/OPENNGC.md).
- Étoiles brillantes nommées issues de HYG 4.1, David Nash / Astronexus et ses contributeurs, sous CC BY-SA 4.0. [Notice du jeu de données](crates/hp-analyze/data/HYG.md)
- **Gaia DR3**, crédit ESA, Gaia DPAC. L’étalonnage consulte la photométrie synthétique B/V/R et, lorsqu’un profil spectral est utilisé, les spectres BP/RP échantillonnés. [Licence CC BY-NC 3.0 IGO](https://www.cosmos.esa.int/web/gaia-users/license) · [Crédits et citations Gaia DR3](https://gea.esac.esa.int/archive/documentation/GDR3/Miscellaneous/sec_credit_and_citation_instructions/)
- Limites des constellations issues de Nancy G. Roman (1987), [CDS VI/42](https://cdsarc.cds.unistra.fr/viz-bin/Cat?VI/42), à partir des tables de données [Astropy 7.2.0](https://github.com/astropy/astropy/tree/v7.2.0/astropy/coordinates/data). Les limites de déclinaison et une ascension droite représentative sont dérivées des cellules des frontières officielles. Les sélections d’étoiles et d’objets dérivées de HYG 4.1 et OpenNGC sont distribuées sous CC BY-SA 4.0. [Sources et génération](docs/lots/LOT-19.md#données-des-constellations).
- Le texte incrusté utilise les glyphes publics fournis par [font8x8](https://crates.io/crates/font8x8).
