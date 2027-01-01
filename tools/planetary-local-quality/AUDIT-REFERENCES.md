# Audit initial des références scientifiques du 1er janvier 2027

Ces observations décrivent le code avant les corrections du commit `ae5b666`.
Les numéros de ligne sont ceux de la version examinée. Pour connaître les
attributions retenues et les adaptations actuelles, consulter les
[références du projet](../../docs/REFERENCES-SCIENTIFIQUES.md).
L’expérience multizone fait l’objet d’une [étude séparée](RECHERCHE.md).

1. **Priorité haute — GHS : attribution à corriger et automatisation à distinguer.**
   [ghs.rs:3](../../crates/hp-process/src/ghs.rs) attribue les équations à « Mike Cranfield et Dave Shelley ». Les sources officielles consultées identifient **David Payne et Mike Cranfield** : [historique GHS](https://ghsastro.co.uk/information/), [tutoriel Siril](https://siril.org/fr/tutorials/ghs/). La [documentation des équations, §5](https://www.ghsastro.co.uk/doc/tools/GeneralizedHyperbolicStretch/GeneralizedHyperbolicStretch.html) correspond bien aux paramètres et transformations implémentés.
   À l’en-tête, proposer : « Équations GHS : documentation officielle, §5 ; origine et tutoriel : David Payne et Mike Cranfield. »
   À [auto_params:343](../../crates/hp-process/src/ghs.rs), préciser : « Automatisation HelloPhotons inspirée du tutoriel : cibles par objet, dichotomie sur la médiane et plafonnement du point noir propres à cette implémentation. » Le commentaire actuel « d’après la méthode publiée » masque cette distinction.

2. **Priorité haute — Déconvolution : références disponibles, régularisation insuffisamment reliée.**
   [deconvolution.rs:505](../../crates/hp-process/src/deconvolution.rs) combine boucle multiplicative, divergence régularisée, coefficient dépendant du bruit, support multiéchelle et seuillage de la correction. [LOT-11](../../docs/lots/LOT-11.md) cite Richardson/Lucy ; le [livret](../../docs/LIVRET-PROCESSUS.md) mentionne déjà Dey. Sources vérifiées : [Richardson, 1972](https://doi.org/10.1364/JOSA.62.000055), [Lucy, 1974](https://doi.org/10.1086/111605), [Dey et al., 2006](https://doi.org/10.1002/jemt.20294).
   Ajouter avant `solve` : « Base Richardson–Lucy ; régularisation apparentée à RL-TV de Dey et al. Adaptations HelloPhotons : discrétisation 2D, coefficient borné selon bruit/luminance, support et seuillage multiéchelle. » Éviter de présenter l’ensemble comme une reproduction exacte de Dey.

3. **Priorité haute — Drizzle : article fondateur absent des commentaires et simplifications à expliciter.**
   [integrate.rs:780](../../crates/hp-stack/src/integrate.rs) décrit `pixfrac=0,8`, mais sans référence. Le code dépose une empreinte carrée dans les axes de sortie, après dématriçage, avec agrandissement ×2 et normalisation par surface pour chaque projection. Il ne projette pas le polygone tourné complet du pixel.
   Source scientifique vérifiée : [Fruchter et Hook, 2002](https://doi.org/10.1086/338393). Une documentation technique DrizzlePac existe déjà dans la [recherche multinuit](../../docs/RECHERCHE-STACKING-MULTINUITS.md).
   Compléter le commentaire : « Adaptation simplifiée du principe Drizzle de Fruchter et Hook : grille ×2, pixfrac fixe, gouttes alignées sur les axes de sortie après dématriçage ; pas de correction générale de distorsion. »

4. **Priorité moyenne — Ondelettes et débruitage : source existante, variante maison à nommer.**
   Le filtre B3 `[1,4,6,4,1]/16` de [local_contrast.rs:12](../../crates/hp-process/src/local_contrast.rs), réutilisé par le débruitage, et ses différences d’échelles ne renvoient à aucune publication. [LOT-10](../../docs/lots/LOT-10.md) et le livret contiennent déjà les références. [Starck et Murtagh, 1998](https://doi.org/10.1086/316124) traite bien du support multirésolution et de l’estimation du bruit ; [la synthèse de 2009](https://arxiv.org/abs/0903.3383) complète le contexte.
   Ajouter au filtre : « Décomposition à trous, filtre B3 séparable sans décimation ; références dans LOT-10. Bords prolongés par répétition. »
   À [denoise.rs:267](../../crates/hp-process/src/denoise.rs) : « Variante HelloPhotons : estimation MAD par bande sur zones de ciel, composantes luminance/chroma, seuils et protection interéchelles empiriques ; ne reproduit pas l’estimateur itératif complet de 1998. »

5. **Priorité moyenne — PSF de Moffat : modèle publié et estimateur maison confondus par omission.**
   [psf.rs:13](../../crates/hp-analyze/src/psf.rs) implémente le profil et sa conversion FWHM ; `measure` ajoute une grille discrète de paramètres et des critères de sélection propres au projet. Moffat 1969 figure déjà dans LOT-11. [Référence bibliographique vérifiée](https://scixplorer.org/abs/1969A%26A.....3..455M/abstract).
   Ajouter avant `moffat` : « Profil circulaire de Moffat (1969), paramétré ici par FWHM et bêta. » Avant `measure` : « Ajustement et critères de fiabilité HelloPhotons : grille finie, score normalisé et agrégation médiane ; limites décrites dans LOT-11. »

6. **Priorité moyenne — Correction optique locale : relier les études et les choix écartés.**
   [optics.rs:1](../../crates/hp-process/src/optics.rs) et [optics/psf.rs:365](../../crates/hp-process/src/optics/psf.rs) ne renvoient ni aux publications consultées ni aux essais locaux. Pourtant [CORRECTION-OPTIQUE-NATIVE](../../docs/CORRECTION-OPTIQUE-NATIVE.md) les inventorie ; [V4](../../docs/CORRECTION-OPTIQUE-NATIVE-V4.md) explique les ailes mal contraintes du Moffat elliptique ; [V5](../../docs/CORRECTION-OPTIQUE-PSF-V5.md) décrit la reconstruction amortie. [Coma Off It](https://arxiv.org/abs/2212.02594) est bien une référence pertinente sur les PSF variables, sans établir l’identité des algorithmes.
   Ajouter à l’en-tête un renvoi vers ces études ; avant `local` : « PSF empirique locale retenue après les limites observées des profils globaux/elliptiques ; références distinctes de la cible et refus d’extrapolation. Voir analyses M51 et V4/V5. »

7. **Priorité moyenne — Empilement : distinguer littérature et rejet expérimental.**
   [integrate.rs:1195](../../crates/hp-stack/src/integrate.rs) possède une bonne explication opérationnelle, mais les tolérances de relief, seuils d’effectif et planchers n’ont aucun renvoi vers leur justification. La recherche multinuit cite déjà [Gruen et al.](https://arxiv.org/abs/1401.4169) et [Zackay et Ofek](https://arxiv.org/abs/1512.06872), sources vérifiées. Cela ne suffit pas à leur attribuer les formules présentes.
   Ajouter : « Rejet automatique HelloPhotons : dispersion normalisée par pose, plancher de quantification et tolérance au relief stellaire. Paramètres empiriques ; littérature et objectifs comparés dans RECHERCHE-STACKING-MULTINUITS. » Ne pas qualifier les poids actuels d’optimaux au sens de Zackay/Ofek.

8. **Priorité secondaire — Alignement planétaire : provenance documentaire suffisante, renvoi manquant.**
   [global.rs:66](../../crates/hp-planetary/src/global.rs), [local.rs:15](../../crates/hp-planetary/src/local.rs) et [quality.rs:267](../../crates/hp-planetary/src/quality.rs) emploient corrélation normalisée, ajustement parabolique, grille résiduelle et énergie de gradient normalisée. Ces choix sont explicités dans [P2:36](../../docs/PLAN-PLANETAIRE-V2-P2.md). Aucun emprunt scientifique précis n’est établi.
   Ajouter aux en-têtes : « Méthode et seuils expérimentaux HelloPhotons décrits dans PLAN-PLANETAIRE-V2-P2 ; comparaisons P0 indépendantes de l’implémentation. » Ne pas attribuer ces algorithmes à PSS ou OpenCV du seul fait des comparaisons. Même principe pour [l’alignement stellaire par votes](../../crates/hp-stack/src/align.rs) : aucune raison confirmée de le nommer RANSAC.

9. **Priorité secondaire — Couleurs et calibration : quelques renvois ciblés.**
   [color_boost.rs:28](../../crates/hp-process/src/color_boost.rs) nomme Fritsch–Carlson et les matrices Ottosson, mais sans liens ; ils existent dans [la fiche finition](../../docs/fiches/08-sublimer-objet.md). Compléter par ces liens, notamment [Fritsch–Carlson, 1980](https://doi.org/10.1137/0717021).
   [gaia_solar.rs:36](../../app/src-tauri/src/gaia_solar.rs) nomme Theil–Sen sans référence bibliographique ; [Sen, 1968](https://doi.org/10.1080/01621459.1968.10480934) est vérifié. Commentaire proposé : « Estimateur de pente de type Theil–Sen ; exclusion des paires proches en couleur et rejet conjoint des canaux propres à HelloPhotons. » La référence solaire Ramírez est **déjà correctement citée**.
   Pour [calibrated:652](../../crates/hp-stack/src/integrate.rs), un renvoi à la recherche multinuit sur l’ordre calibration/dématriçage et les limites des substitutions de masters serait utile ; aucune citation obligatoire pour la simple soustraction/division.

10. **Priorité secondaire — Gradient et poussières : documenter l’origine interne, sans attribution artificielle.**
    [gradient.rs:582](../../crates/hp-process/src/gradient.rs) réalise ajustements polynomiaux, rejet MAD et validation croisée. Proposition : « Sélection et garde-fous HelloPhotons décrits dans LOT-06 ; ajustement polynomial avec écrêtage itératif, sans revendication d’un algorithme publié particulier. »
    [hp-dust/lib.rs:180](../../crates/hp-dust/src/lib.rs) applique un profil logarithmique radial/harmonique par gain achromatique. Ajouter : « Modèle empirique ByeByeDonut ; définition, plafonds et limites dans tools/dust-lab/README.md. Correction multiplicative estimée, ne remplace pas une calibration par flats. » L’étude locale documente déjà ces limites ; aucune source externe manquante n’est démontrée.

Les références réellement à compléter sont donc surtout **l’article Drizzle et la bibliographie Theil–Sen**. Pour le reste, le travail utile consiste principalement à relier le code aux sources existantes et à identifier clairement les adaptations HelloPhotons.
