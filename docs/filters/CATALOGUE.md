# Catalogue des filtres intégrés

[Ticket #11](https://github.com/arakeis/hellophotons/issues/11) · [Catalogue partagé entre Rust et l’interface](../../crates/hp-analyze/src/filter-catalogue.json) · [Audit initial](AUDIT-11.md) · [Relevé initial par modèle](AUDIT-11.csv)

Les **32 références auditées donnent 33 fiches actives** chez huit fabricants. Le 30 décembre 2026, 17 fiches passent en révision 2 et les deux formats du SV240 entrent séparément en révision 1. Les 14 autres fiches restent en révision 1 du 28 décembre. La révision désigne la fiche HelloPhotons, indépendamment de la génération commerciale.

## Enrichissement du 30 décembre 2026

- Pour l’**Antlia ALP-T standard 5 nm**, les tableaux [2″ monté](https://cdn.shopify.com/s/files/1/0927/8806/4537/files/7af4fe2b-07bf-46d1-8426-6cab854a6985.png?v=1742194674) et [36 mm non monté](https://cdn.shopify.com/s/files/1/0927/8806/4537/files/7af4fe2b-07bf-46d1-8426-6cab854a6985_9bc71f8b-2502-415e-b9e7-571f947bac83.png?v=1742195103) ont pu être lus directement après l’audit. Les centres concordent. Les pics dépendent du format et restent en note.
- Pour l’**Askar Super D2**, le catalogue présente SII avant OIII. Le tableau du fabricant les présente dans l’ordre inverse.
- Pour l’**IDAS NBZ d’origine**, les archives de cette génération donnent les deux largeurs et leur tolérance. Elles remplacent le lien vers le NBZ-II.
- **Onze autres fiches** ont reçu des précisions en français et en anglais sur les raies, les transmissions ponctuelles, les conditions d’usage ou les sources. Leurs champs numériques restent identiques.

Un projet avec une [définition sauvegardée](IMPLEMENTATION-8.md) conserve ses données et sa révision. Un nouveau choix utilise la fiche actuelle. Les catégories de traitement restent inchangées.

## Quatre arbitrages du 30 décembre 2026

### Antlia Triband RGB Ultra d’origine

La fiche commerciale d’origine reste introuvable dans les sources consultées. L’[essai de James Thompson du 5 mai 2023](https://www.researchgate.net/publication/370542341_Test_Report_-_RGB_Ultra_to_GNB_Comparison-May2023) décrit trois fenêtres sur un exemplaire à incidence normale (figure 2). La fiche indique la nature indépendante de l’essai. Aucun chiffre n’est généralisé à la série. [Antlia attribue l’ajout de Hβ au II](https://shop.antliafilter.com/products/antlia-triband-rgb-ultra-filter-ii-2-mounted). « Antlia Tri-Band » continue à proposer les deux générations, comme dans le cas de Luc.

### SVBONY SV240

Les tables SVBONY du [2″](https://m.svbony.com/sv240-multi-narrowband-filter/) et du [1,25″](https://m.svbony.com/sv240-narrowband-filter/) donnent deux triplets distincts. [SVBONY Japon](https://www.svbony.jp/blog/svbony-exhibits-at-hoshi-fes-2025-special-offers-and-new-products) confirme le code W9191A et les trois largeurs du 2″. Les tableaux ne nomment pas la fenêtre correspondant à chaque largeur. L’attribution du 2″ proposée dans un commentaire client ne suffit pas pour l’établir. Les triplets restent en note, dans l’ordre publié. La moyenne entre 830 et 870 nm ne définit pas les bords de la fenêtre infrarouge.

Les noms « SV240 » et « SVBONY SV240 » proposent les deux variantes. Le diamètre ou la référence W9191A ou W9191B précise le choix. Les poses et les flats doivent partager le même modèle pour être associés. La fiche historique `svbony-sv240` reste lisible dans les copies enregistrées. Aucun de ses projets ne reçoit automatiquement un diamètre.

### Askar Colour Magic Super D1

Les tableaux CWL [chinois](https://gb.sharpstar-optics.com/Products_1/17.html) et [anglais](https://www.sharpstar-optics.com/Products_1/30.html) du D1 concordent sur **656,6 nm** pour Hα. Le texte chinois le confirme. La description anglaise indique 656,3 nm. La fiche retient la valeur nominale des tableaux et signale la divergence. Aucune valeur du C1 n’a été utilisée pour trancher.

### Optolong L-eNhance

[Optolong](https://www.optolong.com/cms/document/detail/id/16.html) décrit deux fenêtres pour trois raies et annonce jusqu’à 90 % de transmission. La fiche produit consultée ne spécifie pas les deux FWHM. Pour Hα puis Hβ + OIII, [AstroBackyard](https://optolong.com/cms/document/detail/id/131.html) cite 10 et 24 nm. Le [second essai](https://optolong.com/cms/document/detail/id/196.html) rapporte 10 et 23 nm sur son exemplaire au spectrophotomètre, puis cite 11 et 24 nm dans la comparaison. Les deux champs de largeur restent donc inconnus en révision 2. Les projets qui ont enregistré la révision 1 conservent 10 et 24 nm.

## Couverture

| Champ renseigné | Fiches sur 33 | Fenêtres sur 43 |
|---|---:|---:|
| Fenêtre décrite | 21 | 43 |
| Centre ou raie de référence | 14 | 28 |
| Largeur dans le champ `fwhmNm` | 16 | 32 |
| Tolérance sur la largeur | 7 | 14 |
| Deux bornes | 2 | 3 |

Quatorze fiches renseignent le centre et la largeur de toutes leurs fenêtres déclarées. Ce décompte porte sur les champs du catalogue. Les trois fenêtres qualitatives de l’Antlia d’origine viennent de l’essai indépendant. Aucun centre ni aucune largeur ne leur est attribué. ZWO donne des largeurs de bande sans préciser la méthode à mi-hauteur. Les triplets SV240, pics et domaines de travail cités en note restent hors décompte.

## Consultation dans HelloPhotons

Les [caractéristiques du filtre](IMPLEMENTATION-11.md) s’ouvrent depuis l’identification et l’inventaire d’empilement. Les sources sont conservées dans la définition enregistrée avec le projet. Un lien externe nécessite une connexion. La consultation, les comparaisons et les schémas fonctionnent hors ligne.

## Lecture des données

- Les valeurs décrivent des spécifications ou des repères documentaires. Aucune mesure individuelle du filtre de l’utilisateur n’est incluse. Chaque fiche conserve ses sources et sa date de revue. Les valeurs inconnues restent à `null`.
- Une fenêtre peut transmettre plusieurs raies. Le L-eNhance en transmet trois dans deux fenêtres. Les paires SII/OIII et SII/Hβ restent hors du parcours Hα/OIII.
- Aucune série de points avec autorisation de redistribution établie n’a été identifiée dans les sources examinées. Les 33 champs `transmissionCurve` restent à `null`. Aucun tracé n’est numérisé ou reconstitué. Le profil spectral Gaia reste inchangé.
- « ALP-T », « Antlia Tri-Band », « SV220 », « SV220 7nm » et « SV240 » demandent de préciser le modèle. Les noms génériques hérités figurent dans `filter-rules.json`. Les compositions SHO et HOO restent distinctes des produits optiques.

## Références et limites

Toutes les longueurs d’onde, largeurs et tolérances sont exprimées en nanomètres. La colonne « Rév. » indique la révision de la fiche.

| Modèle | Rév. | Fenêtres (nm) | Précisions et sources |
|---|---:|---|---|
| Optolong L-eXtreme | 2 | Hα · 656,3 · FWHM 7<br>OIII · 500,7 · FWHM 7 | Version standard, distincte du F2. Les longueurs d’onde correspondent aux raies visées. Les centres mesurés sont inconnus. [Produit](https://www.optolong.com/cms/document/detail/id/100.html) · [Coffret L2](https://optolong.com/cms/document/detail/id/485.html) |
| Optolong L-eXtreme F2 | 1 | Hα · 656,28 · FWHM 7<br>OIII · 500,7 · FWHM 7 | Version pour f/2 à f/3,3 annoncée par le fabricant. [Source](https://optolong.com/cms/document/detail/id/276.html) |
| Optolong L-Ultimate | 1 | Hα · 656,3 · FWHM 3<br>OIII · 500,7 · FWHM 3 | Le fabricant déconseille les optiques rapides. [Source](https://optolong.com/cms/document/detail/id/250.html) |
| Optolong L-eNhance | 2 | Hα<br>Hβ + OIII | Deux fenêtres pour trois raies. Optolong annonce jusqu’à 90 % de transmission. Les essais publiés divergent sur les largeurs. Les FWHM nominales restent inconnues. [Fiche produit](https://www.optolong.com/cms/document/detail/id/16.html) · [AstroBackyard · Comparaison](https://optolong.com/cms/document/detail/id/131.html) · [Ariel L. Cappelleti · Essai](https://optolong.com/cms/document/detail/id/196.html) |
| Optolong L-Pro | 2 | Non détaillées | Dans le domaine de 380 à 750 nm, le L-Pro laisse passer Hα, Hβ, OIII et SII et atténue certaines raies de pollution lumineuse. Largeurs des fenêtres inconnues. [Source](https://www.optolong.com/index.php/cms/document/detail/id/13.html) |
| Optolong L-Para | 1 | Hα · 656,3 · FWHM 10<br>OIII · 500,7 · FWHM 10 | Modèle annoncé compatible avec les optiques rapides, dont f/2. [Source](https://optolong.com/cms/document/detail/id/392.html) |
| Antlia ALP-T 5nm Ha OIII | 2 | Hα · 656,3 · FWHM 5<br>OIII · 500,7 · FWHM 5 | Version standard Hα/OIII, distincte des versions Highspeed et SII/Hβ. Pics Hα et OIII respectifs de 92 % et 88 % en 2″ monté, de 90 % et 82 % en 36 mm non monté. [2″](https://shop.antliafilter.com/products/antlia-alp-t-dual-band-5nm-ha-oiii-filter-2-mounted) · [36 mm](https://shop.antliafilter.com/products/antlia-alp-t-dual-band-5nm-ha-oiii-filter-b4836-36mm-unmounted) |
| Antlia ALP-T 5nm SII Hb | 1 | SII · 672,4 · FWHM 5<br>Hβ · 486,1 · FWHM 5 | La paire SII/Hβ reste hors du parcours Hα/OIII. [Source](https://shop.antliafilter.com/products/antlia-alp-t-dual-band-5nm-sii-h-beta-filter-2-inch-mounted) |
| Antlia Triband RGB Ultra | 2 | Hα<br>OIII<br>bleu | Première génération. En 2023, James Thompson a mesuré trois fenêtres sur un exemplaire à incidence normale, dans le bleu, autour d’OIII et autour de Hα. Les centres et largeurs nominaux restent inconnus. La génération II ajoute Hβ. [James Thompson · Mai 2023](https://www.researchgate.net/publication/370542341_Test_Report_-_RGB_Ultra_to_GNB_Comparison-May2023) · [Antlia · Ajout de Hβ sur le II](https://shop.antliafilter.com/products/antlia-triband-rgb-ultra-filter-ii-2-mounted) |
| Antlia Triband RGB Ultra II | 2 | Hα + NII + SII<br>OIII<br>Hβ + bleu | La génération II ajoute Hβ à 486,1 nm. En 2″, Antlia annonce des pics supérieurs à 92 % sur Hα, NII, SII, OIII et Hβ. Utilisable jusqu’à f/2. Centres et largeurs inconnus. [Source](https://shop.antliafilter.com/products/antlia-triband-rgb-ultra-filter-ii-2-mounted) |
| Askar Colour Magic C1 | 1 | Hα · 656,6 · FWHM 15 ± 3<br>OIII · 500,7 · FWHM 35 ± 5 | Valeurs nominales du fabricant, dont le centre Hα publié à 656,6 nm. [Source](https://www.sharpstar-optics.com/Products_1/98.html) |
| Askar Colour Magic C2 | 1 | SII · 672 · FWHM 15 ± 3<br>OIII · 500,7 · FWHM 35 ± 5 | La paire SII/OIII reste hors du parcours Hα/OIII. [Source](https://www.sharpstar-optics.com/Products_1/99.html) |
| Askar Colour Magic Super D1 | 2 | Hα · 656,6 · FWHM 8,5 ± 0,5<br>OIII · 500,7 · FWHM 6,5 ± 0,5 | Les tableaux techniques anglais et chinois d’Askar indiquent un centre Hα de 656,6 nm. Le texte chinois le confirme. Le texte anglais mentionne 656,3 nm. [Tableau chinois](https://gb.sharpstar-optics.com/Products_1/17.html) · [Tableau anglais](https://www.sharpstar-optics.com/Products_1/30.html) |
| Askar Colour Magic Super D2 | 2 | SII · 672 · FWHM 8,5 ± 0,5<br>OIII · 500,7 · FWHM 6,5 ± 0,5 | Askar signale un essai à f/1,9. La paire SII/OIII ne convient pas à la séparation Hα/OIII. [Source](https://www.sharpstar-optics.com/Products_1/31.html) |
| IDAS NBZ-II | 1 | Hα · 656,3 · FWHM 9,5 ± 0,4<br>OIII · 500,7 · FWHM 8 ± 0,4 | Données nominales. IDAS propose aussi des mesures propres à chaque numéro de série. [Source](https://www.idasfilters.com/en/products/nbz-ii.html) |
| IDAS NBZ | 2 | Hα · FWHM 12 ± 0,4<br>OIII · FWHM 12 ± 0,4 | NBZ de première génération, distinct du NBZ-II et du NBZex. IDAS annonce au moins 80 % de transmission en Hα vers f/2. Centres inconnus. [Archive EN](https://idas.uno/space/en/IDAS/nbz.htm) · [Archive JP](https://idas.uno/space/optical-filter/NBZ/NBZ.htm) |
| IDAS HEUIB-II | 2 | Non détaillées | Transmission supérieure à 90 % en Hα à 656,3 nm. Atténuation entre 600 et 650 nm, coupure des UV sous 400 nm et des IR à partir de 680 nm. [Source](https://www.idasfilters.com/en/products/heuib-ii.html) |
| Astronomik L-1 UV-IR Block | 2 | Non détaillées | Fenêtre la plus large de la série L. Conseillée pour les instruments sans aberration chromatique, notamment les télescopes à miroirs sans réducteur. Bornes inconnues. [Produit](https://www.astronomik.com/en/Astronomik-L-1-UV-IR-Block-2-M48/10161200) · [Comparaison](https://www.astronomik.com/en/Infrared-Special/UV-IR-Block-Filters/) |
| Astronomik L-2 UV-IR Block | 2 | Non détaillées | Fenêtre standard de la série L. Conseillée pour les lunettes apochromatiques à focale native, les télescopes à miroirs avec réducteur et les RASA. Bornes inconnues. [Produit](https://www.astronomik.com/en/Astronomik-L-2-UV-IR-Block-2-M48/10162200) · [Comparaison](https://www.astronomik.com/en/Infrared-Special/UV-IR-Block-Filters/) |
| Astronomik L-3 UV-IR Block | 2 | Non détaillées | Fenêtre la plus étroite de la série L. Conseillée pour limiter les halos bleus avec les lunettes ou objectifs moins bien corrigés. Bornes inconnues. [Produit](https://www.astronomik.com/en/Astronomik-L-3-UV-IR-Block-2-M48/10163200) · [Comparaison](https://www.astronomik.com/en/Infrared-Special/UV-IR-Block-Filters/) |
| Astronomik CLS-CCD | 1 | Bleu-vert · 450–520<br>Rouge · 640–690 | Antipollution avec blocage IR intégré. [Source](https://www.astronomik.com/en/Light-Pollution/CLS-CCD/) |
| Baader UV/IR-Cut L CMOS | 1 | visible · 420–685 | Version optimisée CMOS, f/1,8 à f/15 annoncés. [Source](https://www.baader-planetarium.com/en/baader-uv-ir-cut-l-filter-cmos-optimized.html) |
| Baader Neodymium Moon Skyglow | 1 | Non détaillées | Antipollution au néodyme avec coupures UV sous 400 nm et IR au-dessus de 700 nm. Ne pas traiter cela comme une transmission uniforme. [Source](https://www.baader-planetarium.com/en/baader-neodymium-%28moon-and-skyglow%29-filter.html) |
| ZWO Duo-Band | 2 | Hα · 656,3 · largeur 15<br>OIII · 500,7 · largeur 35 | Pour caméras couleur ASI, verre de 1,85 mm. ZWO annonce plus de 80 % à 656,3 nm et plus de 90 % à 495,9 et 500,7 nm. Les valeurs de 15 et 35 nm sont des largeurs annoncées sans précision sur la mesure à mi-hauteur. [Source](https://www.zwoastro.com/product/duo-band-filters/) |
| ZWO UV IR CUT | 1 | Non détaillées | Coupe UV/IR. Les limites numériques et la FWHM ne sont pas chiffrées dans la fiche consultée. [Source](https://us.zwoastro.com/products/ircut-filters) |
| SVBONY SV220 7nm Ha OIII | 2 | Hα · 656,3 · FWHM 7<br>OIII · 500,7 · FWHM 7 | Version Hα/OIII 7 nm. Pics supérieurs à 94 % à 656,3 nm et à 90 % à 500,7 nm. SVBONY déconseille les optiques plus rapides que f/4. [Produit](https://www.svbony.com/products/sv220-dual-band-7nm-nebula-filter) · [Tableau](https://m.svbony.com/sv220-dual-band-7nm-nebula-telescope-filter-1-25-inch) |
| SVBONY SV220 3nm Ha OIII | 1 | Hα · FWHM 3 ± 1<br>OIII · FWHM 3 ± 1 | Version 3 ± 1 nm. Blocage OD5 annoncé de 300 à 1 050 nm. [Source](https://www.svbony.com/products/sv220-3nm-filter) |
| SVBONY SV220 7nm SII OIII | 1 | SII · 672 · FWHM 7<br>OIII · 500,7 · FWHM 7 | Version SII/OIII, distincte de Hα/OIII malgré le même nom SV220. [Source](https://www.svbony.com/products/7nm-oiii-sii-duo-band-filter) |
| SVBONY SV240 2″ (W9191A) | 1 | Non attribuées | SVBONY annonce trois FWHM de 24, 20 et 115 nm sans les associer explicitement aux fenêtres. Le filtre transmet Hβ, OIII, Hα et le proche infrarouge. Transmission moyenne supérieure à 95 % entre 830 et 870 nm. Risque de halos. [2″](https://m.svbony.com/sv240-multi-narrowband-filter/) |
| SVBONY SV240 1.25″ (W9191B) | 1 | Non attribuées | SVBONY annonce trois FWHM de 25, 22 et 115 nm sans les associer explicitement aux fenêtres. Le filtre transmet Hβ, OIII, Hα et le proche infrarouge. Transmission moyenne supérieure à 98,2 % entre 830 et 870 nm. Risque de halos. [1,25″](https://m.svbony.com/sv240-narrowband-filter/) |
| SVBONY SV260 | 2 | Non détaillées | Cinq fenêtres larges dans un domaine de travail de 300 à 1 000 nm. La transmission dépasse 85 % sur certaines raies OIII et SII. Les limites de chaque fenêtre restent inconnues. [Produit](https://www.svbony.com/products/sv260-multi-broadband-filter) · [Transmission](https://www.svbony.com/blog/sv260-high-light-transmission-filter) |
| Optolong L-Quad Enhance | 2 | Non détaillées | Le L-QEF comporte quatre fenêtres larges. Optolong annonce plus de 90 % de transmission sur Hβ, OIII, Hα et SII. Les largeurs individuelles sont inconnues. [Source](https://optolong.com/cms/document/detail/id/286.html) |
| Optolong UV/IR Cut | 1 | Non détaillées | Coupe UV/IR. Bornes inconnues. [Source](https://optolong.com/cms/document/detail/id/146.html) |

## Points ouverts

À réexaminer si de nouvelles sources paraissent, notamment la fiche Antlia d’époque, l’association des largeurs SV240 aux fenêtres, les FWHM nominales du L-eNhance et les bornes des trois Astronomik L. L’ajout de courbes exige des points d’origine et des conditions de redistribution vérifiables.
