# Catalogue initial des filtres

Complément demandé par Arnaud pendant l’implémentation du ticket #6, le 28 décembre 2026. **32 modèles et variantes**, huit fabricants. Sélection représentative pour l’astrophotographie ; aucune prétention à un classement de ventes ou à un inventaire exhaustif du marché.

Source de données unique : `crates/hp-analyze/src/filter-catalogue.json`, partagée par le moteur Rust et l’interface. Les noms génériques hérités restent dans `filter-rules.json` ; ils ne sont pas assimilés à un modèle fabricant doté de propriétés mesurées.

## Lecture des données

- Les valeurs sont des spécifications nominales annoncées, pas des mesures du filtre de l’utilisateur. Source et date de consultation conservées par fiche ; largeur ou centre manquants restent `null`.
- Les raies transmises, les fenêtres et la FWHM sont des notions distinctes. Par exemple L-eNhance comporte deux fenêtres et transmet Hα, Hβ et OIII ; il n’est pas décrit comme un pur Hα/OIII.
- Aucune courbe n’est reconstituée à partir d’une largeur, d’un dessin ou d’une liste de raies. `transmissionCurve` est `null` partout. Ces données ne sont pas injectées dans le profil spectral Gaia.
- Les variantes standard/rapides et les générations sont distinctes. Les spécifications d’une génération ne sont pas copiées sur une autre.
- Alias normalisés seulement pour la casse, la ponctuation et α ; pas de correspondance par sous-chaîne. Un alias partagé demande de préciser le modèle. « ALP-T », « Antlia Tri-Band », « SV220 » et « SV220 7nm » sont volontairement ambigus.
- Les catégories génériques CLS, UHC, LPS, L, UV/IR ne définissent ni fabricant ni largeur unique. Les caractéristiques chiffrées ne sont attribuées qu’aux modèles documentés. SHO/HOO sont des compositions, pas des produits optiques.
- `processingKind` indique le parcours actuellement utilisable, sans promettre une validité photométrique nouvelle. Les couples SII/OIII et SII/Hβ restent hors du parcours Hα/OIII ; les filtres à NIR ne deviennent pas un filtre UV/IR cut.

## Références fabricant

| Modèle | Caractéristiques documentées | Limites et source |
|---|---|---|
| Optolong L-eXtreme | Hα · 656.3 nm · FWHM 7 nm; OIII · 500.7 nm · FWHM 7 nm | Version standard, distincte de F2. [Fabricant](https://www.optolong.com/index.php/cms/document/detail/id/131.html) |
| Optolong L-eXtreme F2 | Hα · 656.28 nm · FWHM 7 nm; OIII · 500.7 nm · FWHM 7 nm | Version pour f/2 à f/3,3 annoncée par le fabricant. [Fabricant](https://optolong.com/cms/document/detail/id/276.html) |
| Optolong L-Ultimate | Hα · 656.3 nm · FWHM 3 nm; OIII · 500.7 nm · FWHM 3 nm | Le fabricant déconseille les optiques rapides. [Fabricant](https://optolong.com/cms/document/detail/id/250.html) |
| Optolong L-eNhance | Hα · FWHM 10 nm; Hβ + OIII · FWHM 24 nm | Deux fenêtres transmettent trois raies : Hα, Hβ et OIII. Pas une transmission Hα/OIII seule. [Fabricant](https://www.optolong.com/index.php/cms/document/detail/id/131.html) |
| Optolong L-Pro | Valeurs numériques inconnues dans la fiche consultée | Filtre antipollution à bandes larges ; largeurs numériques non renseignées dans la fiche consultée. [Fabricant](https://www.optolong.com/index.php/cms/document/detail/id/13.html) |
| Optolong L-Para | Hα · 656.3 nm · FWHM 10 nm; OIII · 500.7 nm · FWHM 10 nm | Modèle annoncé compatible avec les optiques rapides, dont f/2. [Fabricant](https://optolong.com/cms/document/detail/id/392.html) |
| Antlia ALP-T 5nm Ha OIII | Hα · FWHM 5 nm; OIII · FWHM 5 nm | Version Hα/OIII standard ; ne pas confondre avec SII/Hβ ou Highspeed. Les centres ne sont pas chiffrés ici sans lecture de la table fabricant. [Fabricant](https://www.antliafilter.com/pd.jsp?id=138) |
| Antlia ALP-T 5nm SII Hb | SII · 672.4 nm · FWHM 5 nm; Hβ · 486.1 nm · FWHM 5 nm | Deux raies SII/Hβ ; le parcours Hα/OIII ne convient pas. [Fabricant](https://shop.antliafilter.com/products/antlia-alp-t-dual-band-5nm-sii-h-beta-filter-2-inch-mounted) |
| Antlia Triband RGB Ultra | Valeurs numériques inconnues dans la fiche consultée | Première génération RGB à bandes larges. La fiche actuelle décrit surtout la génération II : largeurs et centres laissés inconnus. [Fabricant](https://www.antliafilter.com/pd.jsp?id=136) |
| Antlia Triband RGB Ultra II | Hα + NII + SII; OIII; Hβ + bleu | RGB antipollution à bandes larges, Hβ ajouté à la génération II. Le fabricant ne chiffre pas la FWHM ; utilisable dès f/2 selon sa fiche. [Fabricant](https://www.antliafilter.com/pd.jsp?id=136) |
| Askar Colour Magic C1 | Hα · 656.6 nm · FWHM 15 ± 3 nm; OIII · 500.7 nm · FWHM 35 ± 5 nm | Valeurs nominales du fabricant, dont le centre Hα publié à 656,6 nm. [Fabricant](https://www.sharpstar-optics.com/Products_1/98.html) |
| Askar Colour Magic C2 | SII · 672 nm · FWHM 15 ± 3 nm; OIII · 500.7 nm · FWHM 35 ± 5 nm | SII/OIII ; aucun parcours Hα/OIII déduit. [Fabricant](https://www.sharpstar-optics.com/Products_1/99.html) |
| Askar Colour Magic Super D1 | Hα · FWHM 8.5 ± 0.5 nm; OIII · 500.7 nm · FWHM 6.5 ± 0.5 nm | La fiche donne 656,3 nm dans le texte et 656,6 nm dans la table : centre Hα laissé inconnu. [Fabricant](https://www.sharpstar-optics.com/Products_1/30.html) |
| Askar Colour Magic Super D2 | SII · FWHM 8.5 ± 0.5 nm; OIII · FWHM 6.5 ± 0.5 nm | SII/OIII ; largeurs de la fiche fabricant. [Fabricant](https://gb.sharpstar-optics.com/Products_1/16.html) |
| IDAS NBZ-II | Hα · 656.3 nm · FWHM 9.5 ± 0.4 nm; OIII · 500.7 nm · FWHM 8 ± 0.4 nm | Données nominales. IDAS propose aussi des mesures propres à chaque numéro de série. [Fabricant](https://www.idasfilters.com/en/products/nbz-ii.html) |
| IDAS NBZ | Hα; OIII | Ancienne génération citée par IDAS ; ne pas lui attribuer les largeurs du NBZ-II. [Fabricant](https://www.idasfilters.com/en/products/nbz-ii.html) |
| IDAS HEUIB-II | Valeurs numériques inconnues dans la fiche consultée | Coupe UV/IR avec transmission Hα. Largeurs non chiffrées ici. [Fabricant](https://www.idasfilters.com/en/products/heuib-ii.html) |
| Astronomik L-1 UV-IR Block | Valeurs numériques inconnues dans la fiche consultée | Fenêtre la plus large. Limites numériques non publiées dans le texte consulté. [Fabricant](https://www.astronomik.com/en/) |
| Astronomik L-2 UV-IR Block | Valeurs numériques inconnues dans la fiche consultée | Fenêtre standard. Limites numériques non publiées dans le texte consulté. [Fabricant](https://www.astronomik.com/en/) |
| Astronomik L-3 UV-IR Block | Valeurs numériques inconnues dans la fiche consultée | Fenêtre la plus étroite. Limites numériques non publiées dans le texte consulté. [Fabricant](https://www.astronomik.com/en/) |
| Astronomik CLS-CCD | bleu-vert / blue-green · 450–520 nm; rouge / red · 640–690 nm | Antipollution avec blocage IR intégré. [Fabricant](https://www.astronomik.com/en/Light-Pollution/CLS-CCD/) |
| Baader UV/IR-Cut L CMOS | visible · 420–685 nm | Version optimisée CMOS, f/1,8 à f/15 annoncés. [Fabricant](https://www.baader-planetarium.com/en/baader-uv-ir-cut-l-filter-cmos-optimized.html) |
| Baader Neodymium Moon Skyglow | Valeurs numériques inconnues dans la fiche consultée | Antipollution au néodyme avec coupures UV sous 400 nm et IR au-dessus de 700 nm. Ne pas traiter cela comme une transmission uniforme. [Fabricant](https://www.baader-planetarium.com/en/baader-neodymium-%28moon-and-skyglow%29-filter.html) |
| ZWO Duo-Band | Hα · 656.3 nm · FWHM 15 nm; OIII · 500.7 nm · FWHM 35 nm | Modèle pour caméras couleur ASI ; verre de 1,85 mm. [Fabricant](https://www.zwoastro.com/product/duo-band-filters/) |
| ZWO UV IR CUT | Valeurs numériques inconnues dans la fiche consultée | Coupe UV/IR. Les limites numériques et la FWHM ne sont pas chiffrées dans la fiche consultée. [Fabricant](https://us.zwoastro.com/products/ircut-filters) |
| SVBONY SV220 7nm Ha OIII | Hα · 656.3 nm · FWHM 7 nm; OIII · 500.7 nm · FWHM 7 nm | Version Hα/OIII 7 nm. Le fabricant déconseille les rapports inférieurs à f/4. [Fabricant](https://www.svbony.com/products/sv220-dual-band-7nm-nebula-filter) |
| SVBONY SV220 3nm Ha OIII | Hα · FWHM 3 ± 1 nm; OIII · FWHM 3 ± 1 nm | Version 3 ± 1 nm ; blocage OD5 annoncé de 300 à 1 050 nm. [Fabricant](https://www.svbony.com/products/sv220-3nm-filter) |
| SVBONY SV220 7nm SII OIII | SII · 672 nm · FWHM 7 nm; OIII · 500.7 nm · FWHM 7 nm | Version SII/OIII, distincte de Hα/OIII malgré le même nom SV220. [Fabricant](https://www.svbony.com/products/7nm-oiii-sii-duo-band-filter) |
| SVBONY SV240 | Valeurs numériques inconnues dans la fiche consultée | Multibande transmettant aussi le proche infrarouge ; risque de halos signalé par le fabricant. Largeurs non attribuées ici sans table non ambiguë. [Fabricant](https://www.svbony.com/products/sv240-multi-narrowband-filter) |
| SVBONY SV260 | Valeurs numériques inconnues dans la fiche consultée | Antipollution à cinq fenêtres larges. Les limites 300–1000 nm sont le domaine de travail, pas une bande transmise uniforme. [Fabricant](https://www.svbony.com/products/sv260-multi-broadband-filter) |
| Optolong L-Quad Enhance | Valeurs numériques inconnues dans la fiche consultée | Quatre fenêtres larges antipollution ; la fiche ne chiffre pas leurs FWHM. [Fabricant](https://optolong.com/cms/document/detail/id/286.html) |
| Optolong UV/IR Cut | Valeurs numériques inconnues dans la fiche consultée | Coupe UV/IR ; limites numériques laissées inconnues ici. [Fabricant](https://optolong.com/cms/document/detail/id/146.html) |

## Points à compléter sans inventer

Les fiches Antlia consultées via le moteur de recherche n’ont pas toujours pu être ouvertes intégralement : pour l’ALP-T Hα/OIII standard, les centres restent inconnus ici malgré la connaissance des raies et de la largeur. La fiche actuelle du Triband RGB Ultra documente surtout la génération II : les paramètres manquants de l’original ne sont pas remplacés par ceux du II. Pour Askar Super D1, le texte donne Hα à 656,3 nm et la table à 656,6 nm : le centre reste inconnu tant que cette divergence n’est pas clarifiée. Les pages actuelles Astronomik donnent l’ordre des fenêtres L-1/L-2/L-3 mais pas leurs limites numériques dans le texte consulté.

Le SV230 évoqué pendant l’échange est un oculaire, pas un filtre ; il est exclu. SV220 Hα/OIII 3 nm, Hα/OIII 7 nm, SII/OIII 7 nm, SV240 et SV260 sont distingués. ZWO Duo-Band et UV IR CUT ont leurs propres fiches.

Le gestionnaire personnel, les révisions de bibliothèque et la copie complète des définitions dans les projets restent les sujets des tickets #7 et #8. Ce premier catalogue fournit reconnaissance et consultation ; il ne crée pas implicitement de filtre personnel.
