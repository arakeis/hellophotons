# Audit des 32 filtres intégrés

[Ticket #11](https://github.com/arakeis/hellophotons/issues/11) · 30 décembre 2026 · [Relevé des 32 références et des sources](AUDIT-11.csv) · [Catalogue examiné au commit 7fe0eb6](https://github.com/arakeis/hellophotons/blob/7fe0eb6a513c33a1a91ca9b0dde46f23c8bccc50/crates/hp-analyze/src/filter-catalogue.json)

> Cet audit conserve le relevé de départ. Le [catalogue actuel](CATALOGUE.md) détaille les 14 premières révisions puis les [quatre arbitrages](CATALOGUE.md#quatre-arbitrages-du-30-décembre-2026). La séparation du SV240 porte le total à 33 fiches actives.

**Trois fiches peuvent gagner des caractéristiques chiffrées. Quatre requièrent un arbitrage sur la source ou la variante.** Les onze fiches classées « Préciser » gagneraient une meilleure référence, une condition d’usage ou une qualification des valeurs. Pour les quatorze autres, la recommandation est de conserver les champs actuels, y compris les inconnues. L’audit laisse le catalogue et les traitements inchangés.

Le [CSV](AUDIT-11.csv) détaille les huit fabricants, avec une ligne par identifiant. La colonne « bandes_catalogue_nm » décrit la version examinée. Les propositions sont séparées des valeurs déjà intégrées. Les longueurs d’onde, largeurs à mi-hauteur (FWHM), tolérances et bornes sont en nm. Un tiret indique une donnée absente. La révision 1 est celle de la fiche HelloPhotons. La version commerciale ou le format vérifié figurent dans les colonnes de référence et de conditions. Sans mention dans ces colonnes, la révision optique et les conditions de mesure sont inconnues.

## Premier lot proposé

| Fiche | Donnée à compléter | Preuve et limite |
|---|---|---|
| Askar Colour Magic Super D2 | Centres SII **672** et OIII **500,7** | Les tableaux [anglais](https://www.sharpstar-optics.com/Products_1/31.html) et [chinois](https://gb.sharpstar-optics.com/Products_1/16.html) concordent. Le catalogue commence par SII, le tableau par OIII. Conserver les largeurs et tolérances existantes. |
| IDAS NBZ d’origine | FWHM de **12 ± 0,4** sur chacune des fenêtres Hα et OIII | Les archives IDAS [en anglais](https://idas.uno/space/en/IDAS/nbz.htm) et [en japonais](https://idas.uno/space/optical-filter/NBZ/NBZ.htm) documentent la première génération. La source actuelle pointe sur le [NBZ-II](https://www.idasfilters.com/en/products/nbz-ii.html). Garder les centres du NBZ vides. |
| Antlia ALP-T 5 nm Hα et OIII standard | Centres Hα **656,3** et OIII **500,7** | Les tables indexées [2″](https://www.antliafilter.com/pd.jsp?id=138) et [36 mm](https://www.antliafilter.com/pd.jsp?fromColId=153&id=129) concordent sur les centres. Vérifier la table directement ou en conserver une référence stable avant intégration. Leurs transmissions maximales diffèrent. Écarter la version [Highspeed](https://www.antliafilter.com/pd.jsp?fromColId=120&id=126). |

## Quatre décisions à isoler

- **Antlia Triband RGB Ultra, première génération.** La [fiche commerciale actuelle](https://shop.antliafilter.com/products/antlia-triband-rgb-ultra-filter-ii-2-mounted) décrit le II et annonce l’ajout de Hβ. L’[essai de James Thompson de mai 2023](https://www.researchgate.net/publication/370542341_Test_Report_-_RGB_Ultra_to_GNB_Comparison-May2023) documente un exemplaire du premier modèle au spectromètre. Sa figure 2 correspond à une incidence normale. Rechercher la fiche fabricant d’époque. Conserver les deux choix lorsque l’acquisition indique seulement « Antlia Tri-Band », comme dans la simulation du cas de Luc.
- **SVBONY SV240.** Les FWHM publiées pour le [2″ W9191A](https://m.svbony.com/sv240-multi-narrowband-filter/) sont 24, 20 et 115. Celles du [1,25″ W9191B](https://m.svbony.com/sv240-narrowband-filter/) sont 25, 22 et 115. La [fiche actuellement liée](https://www.svbony.com/products/sv240-multi-narrowband-filter) couvre le 2″. Séparer les variantes avant de rattacher les chiffres aux fenêtres. Préserver la fiche générique des anciens projets et demander le format si une sélection précise est nécessaire.
- **Askar Super D1.** Pour Hα, la [même page](https://www.sharpstar-optics.com/Products_1/30.html) donne 656,3 dans le texte et 656,6 dans la table CWL. Garder le centre vide. Le 656,6 du [C1](https://www.sharpstar-optics.com/Products_1/98.html) est cohérent pour ce seul modèle.
- **Optolong L-eNhance.** Pour Hα puis Hβ + OIII, [AstroBackyard](https://www.optolong.com/index.php/cms/document/detail/id/131.html) cite 10 et 24. Le [second essai](https://optolong.com/cms/document/detail/id/196.html) rapporte 10 et 23 dans ses mesures puis 11 et 24 dans sa comparaison. La [fiche produit](https://optolong.com/cms/document/detail/id/16.html) ne tranche pas. Conserver la distinction entre deux fenêtres et trois raies. Qualifier la provenance des deux largeurs actuelles avant de les présenter comme spécifications nominales.

## Couverture vérifiée

Le catalogue contient 32 fiches et 27 URL distinctes. Les liens partagés concernent notamment les deux générations Antlia, les deux NBZ et la page d’accueil commune aux trois Astronomik. Les fiches sont datées du 28 décembre 2026. La date de contrôle du CSV correspond à cette revue des pages et des extraits indexés.

| Information présente dans le fichier | Fiches sur 32 | Fenêtres sur 40 |
|---|---:|---:|
| Au moins une fenêtre décrite | 20 | 40 |
| Centre | 12 | 23 |
| FWHM | 16 | 32 |
| Tolérance de FWHM | 6 | 12 |
| Bornes explicites | 2 | 3 |
| Courbe échantillonnée | 0 | — |

Ces lignes se recoupent. Onze fiches ont centre et FWHM sur toutes leurs fenêtres déclarées. Une valeur renseignée n’atteste pas une mesure. Par exemple, [ZWO](https://www.zwoastro.com/product/duo-band-filters/) donne des largeurs et des transmissions aux raies pour le Duo-Band. Pour les trois [Astronomik L](https://www.astronomik.com/en/Infrared-Special/UV-IR-Block-Filters/), le fabricant décrit l’ordre des largeurs et les usages sans donner de bornes dans le texte consulté. Le [CLS-CCD](https://www.astronomik.com/en/Light-Pollution/CLS-CCD/) et le [Baader CMOS](https://www.baader-planetarium.com/en/baader-uv-ir-cut-l-filter-cmos-optimized.html) publient des plages explicites.

## Courbes et redistribution

**Aucune série complète de points assortie d’une autorisation explicite de redistribution n’a été identifiée dans les sources examinées.** Ce constat reste limité aux pages produit, aux archives et aux ressources consultées, dont les rubriques de téléchargement [Optolong](https://www.optolong.com/index.php/cms/column/index/id/38.html), [Sharpstar](https://www.sharpstar-optics.com/download_list_1.html) et [IDAS](https://www.idasfilters.com/en/manuals.html). La disponibilité d’une image ou d’un rapport ne suffit pas pour l’intégration. Le statut « Autorisation non établie » laisse la question des droits ouverte.

- Le [NBZ-II](https://www.idasfilters.com/en/products/nbz-ii.html) donne accès à un relevé individuel par numéro de série. Aucun numéro n’a été utilisé. La disponibilité d’un export numérique et ses conditions restent à vérifier.
- Pour chaque série candidate, obtenir les points d’origine, les unités de transmission, le pas et le domaine spectral, la variante, les conditions d’incidence et les conditions de redistribution. Distinguer une mesure individuelle, une simulation en cône et une courbe nominale.
- Garder les transmissions ponctuelles, les plages de blocage et les limites de fonctionnement dans les notes tant que le modèle ne les distingue pas. Aucun dessin numérisé, aucune interpolation de bandes et aucun rapprochement automatique entre générations.

## Suite prévue lors de l’audit

1. Préparer les révisions D2 et NBZ, puis l’ALP-T après confirmation de la source. Vérifier les associations de raies, les tolérances, les alias partagés et les projets figés.
2. Qualifier les sources des autres fiches et traiter les variantes SV240. Vérifier les jeux de points seulement si une source réutilisable est obtenue.
3. Préparer la maquette de consultation des sources et des lacunes, puis contrôler des fiches complètes et partielles dans l’identification et l’empilement après validation. L’usage en photométrie relève du [ticket #12](https://github.com/arakeis/hellophotons/issues/12).
