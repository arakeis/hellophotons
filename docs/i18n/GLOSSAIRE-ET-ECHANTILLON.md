# HelloPhotons et ByeByeDonut · glossaire et échantillon FR/EN

Lot 1 documentaire du [plan d’internationalisation](../PLAN-INTERNATIONALISATION.md), 23 décembre 2026. **Le français fait référence.** L’anglais est une proposition de rédaction pour les deux applications, leur aide hors ligne et leurs messages accessibles. Aucun écran n’a été réalisé ni validé dans ce lot.

Trois niveaux de lecture s’appliquent à la colonne française.

- **Source** désigne un texte relevé dans l’application ou la fiche citée. C’est le cas par défaut. Les paramètres entre accolades représentent des valeurs dynamiques. Le point médian peut réunir plusieurs textes voisins. Les numéros de ligne sont des repères de lecture au 23 décembre, sur un arbre de travail en évolution (base Git `5994bb4`). Des lignes d’un même tableau peuvent décrire des états incompatibles entre eux.
- **Validé** désigne une décision d’Arnaud plus récente, même si le code affiche encore autre chose. Les références principales sont la mémoire locale `CLAUDE.md` (entrées du 23 décembre sur le modèle d’écran et du 22 décembre sur le bilan et l’accueil, puis « Principes UX » et « Image vraie, interface parlante ») et le modèle local `mockups/34-modele-etape.html` (747–755). Le [plan de mise en code](../PLAN-NORME-ETAPES.md) reste distinct.
- **Proposition** désigne un nouveau texte ou un arbitrage à confirmer. Les tableaux de vocabulaire donnent des équivalences en contexte. Les exemples chiffrés de formatage sont pédagogiques. Le bilan de NGC 7023 est documenté séparément.

## 1. Les mots à employer

### De l’importation au bilan

Le choix **images, brutes, poses, nuit** a été validé le 22 décembre (`CLAUDE.md`, 93). Éviter « prises » seul. Voir [types et associations](../../app/src/ui/stack-model.ts) (3–9, 531–605), [récapitulatif](../../app/src/ui/stack-summary.ts) (80–111, 706–735), [calibration](../../app/wiki/dictionnaire/calibration.md) et [bilan](../../app/src/ui/stack-report.ts) (116–170, 205–240).

| Français | Anglais proposé | Sens dans HelloPhotons |
|---|---|---|
| Images | Images | Ensemble importé, calibrations comprises. |
| Brutes | Lights | Dans l’aide, *light frames*. Une brute du ciel peut être un FITS. *RAW* désigne un format ou des données brutes selon le contexte. |
| Une pose, 148 poses | One exposure, 148 exposures | Compter les poses du ciel. *Single exposure* pour le témoin face à l’empilement. |
| Temps de pose, temps de pose total | Exposure time, total exposure time | Distinguer la durée par pose, le cumul retenu et la durée du calcul (*processing time*). |
| Nuit, série, lot | Night, series, batch | Conserver la nuit d’observation attribuée. Un lot de flats peut couvrir une autre date. |
| Darks | Darks | *Dark frames* dans l’aide. Pour les brutes, vérifier notamment la durée d’exposition. |
| Flats | Flats | *Flat frames*. Servent à corriger les variations de réponse, le vignettage et les ombres de poussières. |
| Dark-flats | Dark flats | *Dark frames for flats* à la première explication. *Flat darks* comme synonyme de recherche. Garder la correspondance avec la durée des flats. |
| Bias (Offsets) | Bias frames | Le type s’affiche « Bias » dans le code. *Offset* peut aussi désigner un réglage de caméra. |
| Master dark, master flat, bibliothèque de calibrations | Master dark, master flat, calibration library | Un master combine des images de calibration. Conserver le type du master. |
| Calibration des brutes, dématriçage | Light frame calibration, debayering | *Demosaicing* comme synonyme. Une matrice de Bayer est un *Bayer pattern* lorsqu’on désigne RGGB, etc. |
| Aligner les étoiles, pose de référence | Align stars, reference exposure | *Registration* dans la fiche d’alignement. La résolution astrométrique (*plate solving*) détermine la position du champ sur le ciel. |
| Note de tri, poids, moyenne pondérée | Quality score, weight, weighted mean | La note estime la qualité d’une pose. Le poids règle sa contribution à la combinaison. |
| Empiler des images…, empilement, bilan | Stack images…, stacking ou stack, stacking report | *Stacking* pour le calcul, *stack* ou *stacked image* pour le résultat. *Integration* convient au détail technique. |
| À l’écart, contributions rejetées | Set aside, rejected samples | Le premier compte des poses entières. Le second compte des valeurs écartées lors de la combinaison des pixels. Aucun fichier supprimé. |
| Champ maximal, champ entier, traînée | Maximum field of view, full field, trail | Le bord peut provenir d’une seule pose. Ne pas attribuer une traînée à un satellite sans preuve. |

Les usages *lights*, *darks*, *flats*, *dark flats* et *biases* figurent dans [Siril, Manual pre-processing](https://siril.org/tutorials/tuto-manual/). La distinction entre sélection de poses, pondération et rejet de pixels suit [Siril, Stacking](https://siril.readthedocs.io/en/stable/preprocessing/stacking.html). Pour *plate solving*, voir [ASTAP, description du solveur](https://hnsky.org/astap.htm).

### Affichage, aperçu et traitement

Sources du parcours dans [steps.rs](../../crates/hp-process/src/steps.rs) (46–166), du badge dans [main.ts](../../app/src/main.ts) (606–632), de la comparaison dans [stack-home.ts](../../app/src/ui/stack-home.ts) (106) et du traitement dans [la fiche GHS](../fiches/03-etirement-ghs.md).

| Français | Anglais proposé | Ce que l’utilisateur peut en déduire |
|---|---|---|
| Image réelle (linéaire) | Linear image | Rendu linéaire de l’image courante, qui peut avoir déjà subi une correction. Éviter *original file*. |
| Affichage éclairci | Display stretch | Rendu temporaire. |
| Stretching à l’écran uniquement. Clique pour voir l’image linéaire. | The stretch only affects the display. Click to see the linear image. | Les pixels de travail restent linéaires. Terme « stretching » validé pour cet usage le 22 décembre. |
| même stretching des deux côtés | same display stretch on both sides | Courbe d’affichage commune pour juger la différence. |
| Réglages proposés | Suggested settings | Un réglage proposé ne prouve pas qu’un aperçu a été calculé. |
| Prévisualiser {engine}, Aperçu · {engine} | Preview {engine}, Preview · {engine} | Le premier lance le calcul. Le second annonce un résultat provisoire réellement disponible. |
| Appliquer les nouveaux réglages, Résultat appliqué | Apply new settings, Result applied | L’application change le résultat de travail. La coche atteste cette action. L’enregistrement et l’export restent distincts. |
| Étirer, Appliquer l’étirement | Stretch, Apply stretch | Transformation non linéaire de l’étape 7. Ne promettre aucune identité pixel à pixel avec l’aperçu. |
| Étirement automatique, Étirement personnalisé | Automatic stretch, Custom stretch | Légendes spécifiques validées pour comparer les rendus de l’étape 7. |
| Avant / après, Ajuster, 100 % | Before / after, Fit to window, 100% | « Ajuster » adapte le zoom. « Modifier » ouvre les réglages. |
| Passer, Continuer sans les appliquer | Skip, Continue without applying | Le premier marque l’étape comme passée. Le second poursuit avec le dernier résultat appliqué et garde le brouillon de session. |

La distinction entre vue et transformation est documentée dans [Siril, Main Toolbar](https://siril.readthedocs.io/en/stable/GUI/toolbar.html) et [Image stretching](https://siril.readthedocs.io/en/stable/processing/stretching.html). *Display stretch* est notre choix pour rendre cette distinction explicite. Le badge d’affichage et l’aperçu d’un traitement peuvent concerner la même image.

### Traitements et mesures

| Français | Anglais proposé | Précision |
|---|---|---|
| Charger et identifier, Recadrer | Load and identify, Crop | « Valider l’identification » devient *Confirm identification*. |
| Retirer les poussières | Remove dust spots | Titre validé de 2 bis. La fenêtre et le moteur gardent le nom ByeByeDonut. |
| Ombre, Halo clair, Ombre et halo | Dust shadow, Bright halo, Shadow and halo | Dans ByeByeDonut, distinguer empreinte sombre, empreinte claire et paire. *Dust donut* désigne la forme annulaire. Un halo stellaire n’établit aucune présence de poussière. |
| Corriger les aberrations, correction optique | Correct aberrations, optical correction | Étape 2 ter, distincte de l’accentuation des détails à l’étape 5. |
| Fond du ciel, fond de ciel, gradient, vignettage | Sky background, sky background, gradient, vignetting | Les deux variantes françaises sont conservées. Une pente décrit une variation. Des coins sombres peuvent suggérer un vignettage. |
| Régler les couleurs | Adjust colours | Titre validé de 4. « Équilibrer les couleurs » donne *Balance colours*, « Étalonner les couleurs » donne *Calibrate colours*. Réserver *calibration* à l’opération correspondante. |
| Améliorer la netteté, Réduire le bruit | Sharpen, Reduce noise | Premier titre validé de 5. *Sharpening* et *noise reduction* dans l’aide. |
| Séparer les étoiles, Sublimer l'objet, Finaliser et exporter | Separate stars, Enhance the target, Finish and export | La séparation permet une recomposition. Éviter *Delete stars*. |
| Caméra couleur (OSC), mono, bi-bande, bande étroite | One-shot colour camera (OSC), monochrome, dual-band, narrowband | RVB et LRVB deviennent RGB et LRGB à l’écran. HOO, SHO, Hα, O III et S II gardent leur identité. |
| Largeur des étoiles (FWHM), rapport signal/bruit (SNR) | Star width (FWHM), signal-to-noise ratio (SNR) | Dans l’aide, *full width at half maximum*. La PSF (*point spread function*) décrit le profil, la FWHM en mesure la largeur à mi-hauteur. |
| Étirement hyperbolique généralisé (GHS), point noir | Generalised hyperbolic stretch (GHS), black point | Conserver les sigles et les formules. |
| Recette, historique, variante, copie | Recipe, history, variant, copy | Distinguer les paramètres de rejeu, la chronologie, une branche de travail et un fichier copié. |

Voir les [fiches du dictionnaire](../../app/wiki/dictionnaire/) `osc`, `debayering`, `fwhm`, `snr`, `ghs`, `recette`, les [choix de correction](../../app/src/ui/graxpert-gradient.ts) et [les statuts Qt](../../tools/dust-lab/feedback_dialog.py) (79–87). Les intitulés sources « ByeByeDonut », « Couleurs » et « Netteté » restent visibles dans `steps.rs` (160, 78, 87). La décision du 23 décembre remplace ces trois titres uniquement.

Pour les ombres annulaires, voir [STScI, ACS Instrument Handbook, flat fields](https://www.stsci.edu/files/live/sites/www/files/home/hst/documentation/_documents/acs/acs_ihb_cycle28.pdf#page=47). Le halo clair est une catégorie propre à l’éditeur. Pour les mesures stellaires, voir [STScI, photométrie WFPC2](https://www.stsci.edu/files/live/sites/www/files/home/hst/instrumentation/legacy/wfpc2/_documents/wfpc2_tutorial_v30.pdf#page=56). Pour OSC, voir [Siril, Channel Extraction](https://siril.readthedocs.io/en/latest/processing/extraction.html). Les documentations publiques de cette note ont été consultées le **23 décembre 2026** pour vérifier l’usage des termes, sans consulter de code tiers.

## 2. Conventions rédactionnelles proposées

- Garder le tutoiement, l’infinitif sur les actions françaises et l’impératif anglais. En accord avec le [contrat proposé au lot 0](INVENTAIRE-ET-CONTRAT.md), employer pour cet échantillon les profils `fr-FR` et `en-GB`. Anglais britannique (*colour*, *centre*, *cancelled*), majuscule initiale seulement hors noms propres. Une idée par phrase. Garder « … » pour une action qui ouvre un choix ou une opération en cours, selon le contexte.
- Conserver *possible*, *estimated*, *about*, *may* et *check* là où le français exprime une réserve. « Non détecté » devient *not detected*. Une mesure absente ne vaut ni zéro ni absence prouvée du phénomène. Une alerte sur le fond après BlurXTerminator reste informative et laisse les actions disponibles.
- Traduire aussi les noms accessibles, infobulles, annonces de progression, textes de remplacement et raccourcis expliqués. Préserver la touche réelle, les noms de fichier et les libellés utilisateur. Une définition au survol reprend le résumé du mini-wiki.
- Utiliser des messages complets par langue avec paramètres nommés. Le paramètre numérique reste un nombre jusqu’au formatage. Les exemples ci-dessous n’imposent ni clé ni syntaxe de catalogue. Les directions et motifs connus sont traduits à partir de leur sens. Ne pas tester un libellé traduit pour piloter une action.
- Pour chaque compteur, prévoir zéro, un et plusieurs. Exemple proposé si le zéro est visible, « Aucune pose à l’écart » / *No exposures set aside*, « 1 pose à l’écart » / *1 exposure set aside*, « {count} poses à l’écart » / *{count} exposures set aside*. Le bilan masque aujourd’hui le lien à zéro. Garder ce comportement. En français, sans zéro dédié, employer le singulier pour les entiers 0 et 1, en anglais pour 1 seul, puis les règles de pluriel de la langue. Éviter « étoile(s) fiable(s) » et l’ajout mécanique d’un *s*.
- Conserver précision, signe, seuil, unité, ordre des axes et type de grandeur. Les espaces insécables lient valeur et unité. Séparer les milliers en français par une espace fine insécable. Une saisie ambiguë exige une correction visible. Ne jamais interpréter silencieusement une virgule décimale comme un séparateur de milliers.
- Affichage seulement. Laisser intacts dates machine, valeurs JSON, en-têtes FITS, identifiants de recette, extensions, chemins, noms de catalogue, matrices Bayer, empreintes et données des projets. Les textes techniques externes restent littéraux, avec un contexte localisé.

| Grandeur | FR | EN |
|---|---|---|
| Dimensions, température, intensité | 4 267 × 3 003 px · −10,5 °C · 42 % | 4,267 × 3,003 px · −10.5 °C · 42% |
| Échelle, angle, niveau | 1,25″/px · 2,5° · 850 ADU | 1.25″/px · 2.5° · 850 ADU |
| Durées, cumul | 0,025 s · 7 h 24 | 0.025 s · 7 h 24 min |
| Volume décimal, volume binaire | 7,6 Mo · 2 Gio | 7.6 MB · 2 GiB |
| Nuit, heure de mesure | 1er septembre 2026 · 23:07:12 UTC | 1 September 2026 · 23:07:12 UTC |
| Absence de donnée | Date inconnue · Filtre inconnu · — | Unknown date · Unknown filter · — |

Le bilan manipule actuellement une date française déjà formatée ([stack-report.ts](../../app/src/ui/stack-report.ts), 57–64, 80–95). Formater une ou plusieurs nuits à partir des dates du rapport. Ne pas découper le résultat traduit pour retrouver le jour. Conserver l’UTC quand il est indiqué, et distinguer taille estimée et volume mesuré.

## 3. Étape témoin · Retirer le gradient / Remove gradient

Étape 3 sur 10 · phase 1 / *Step 3 of 10 · Phase 1*. Elle couvre une mesure automatique, une reprise manuelle, un moteur externe, des résultats incertains et une réapplication. Le [parcours Rust](../../crates/hp-process/src/steps.rs) (66–74) la déclare franchissable. Le [panneau](../../app/src/ui/step-panel.ts) (449–452, 510–550, 671–721) distingue disponibilité, recommandation et blocage. « Passer » dépend de l’état. Le modèle générique illustré sur une étape facultative ne rend pas cette étape facultative dans tous les cas.

### Diagnostic et action dans les sources

Les branches viennent de [gradient.rs](../../crates/hp-process/src/gradient.rs) (104–165, 195–224, 313–350, 666–680). L’aide au choix et les boutons viennent du [panneau](../../app/src/ui/step-panel.ts) (615, 632–636, 1021–1065) et de [graxpert-gradient.ts](../../app/src/ui/graxpert-gradient.ts) (8–49).

| Contexte | Français source | Anglais proposé |
|---|---|---|
| HelloPhotons | Enlève la lueur de la pollution lumineuse qui éclaire un côté du ciel. | Remove the glow from light pollution on one side of the sky. |
| GraXpert | Corrige les variations de luminosité du fond de ciel. | Correct variations in sky background brightness. |
| Bloqué | Image déjà étirée | Image already stretched |
| Motif | Le gradient se retire sur l’image linéaire, avant l’étirement. | Remove the gradient while the image is still linear, before stretching it. |
| Avant ouverture | Mesure du ciel · Ouvre cette étape pour examiner le fond du ciel. | Background measurement · Open this step to examine the sky background. |
| Mesure | Mesure du ciel… | Measuring the sky background… |
| Recommandé / disponible | Gradient détecté / Gradient faible | Gradient detected / Weak gradient |
| Estimation | Écart estimé de {spread} % · {direction}. | Estimated difference of {spread}% · {direction}. |
| Directions possibles | plus clair en haut à gauche / plus clair au centre / fond presque uniforme | brighter at the top left / brighter in the centre / nearly uniform background |
| Mesure incertaine | Fond du ciel incertain | Uncertain sky background estimate |
| Coin manquant | Il manque des références fiables {corner}. Tu peux les indiquer avec « Choisir où mesurer ». | There aren’t enough reliable samples {corner}. Use “Choose where to sample” to add them. |
| Autre cas | L’image est conservée. Protège la nébulosité ou choisis tes références en mode manuel. | The image is unchanged. Protect the nebulosity or select your own samples in manual mode. |
| Pente seule | Pente détectée · vignettage possible | Linear gradient detected · possible vignetting |
| Limite | L’application peut corriger la pente du fond. Les coins sombres restent à vérifier avec les flats. | The app can correct the linear background gradient. Check the dark corners against your flats. |
| Action limitée | Corriger la pente | Correct linear gradient |
| Sans pente | Vignettage possible | Possible vignetting |
| Limite | Les coins sont plus sombres. L’application n’a pas trouvé de pente à corriger. Vérifie la correction par flats. | The corners are darker. The app found no linear gradient to correct. Check your flat-field correction. |
| Manuel bloqué | Mesures manuelles insuffisantes | Not enough manual samples |
| Reprise | Ajoute au moins trois points ou boîtes de ciel répartis sur l’image. Les mesures doivent former une surface. | Add at least three sky sample points or boxes across the image. They must span an area. |
| Manuel prêt | Modèle manuel prêt | Manual model ready |
| Vérification | Le modèle utilise tes mesures. Consulte l’onglet « Image » pour voir la correction avant de l’appliquer. | The model uses your samples. Open the “Image” tab to preview the correction before applying it. |
| Externe | Fond estimé par GraXpert | Background estimated by GraXpert |
| Mesure externe | GraXpert choisit automatiquement les zones de ciel à mesurer. | GraXpert automatically selects areas of sky to sample. |
| Indice | Les quatre coins sont plus sombres avant correction. | All four corners are darker before correction. |
| Couverture connue | Aucun flat n’a été utilisé. / Une partie des poses a été corrigée par flat. / Toutes les poses ont été corrigées par flat. | No flats were used. / Some exposures were flat-field corrected. / All exposures were flat-field corrected. |
| Réglages | Correction · Soustraction / Division · Lissage | Correction · Subtraction / Division · Smoothing |
| Soustraction | Pour retirer une lueur ajoutée par la Lune ou la pollution lumineuse. | Remove glow from moonlight or light pollution. |
| Division | Pour compenser une perte de lumière vers les bords. | Compensate for light falloff toward the edges. |
| Comparaison chiffrée | Écart maximal dans les coins | Maximum difference in the corners |

Pour un modèle automatique sans alerte de vignettage, le retrait est recommandé si l’écart interne dépasse 3,0 % avant arrondi. Le format Rust actuel emploie le point dans « Écart estimé ». La virgule française est une proposition de formatage. Localiser chaque position entière, par exemple « en bas à droite » / *at the bottom right*. La couverture inconnue n’ajoute aucune phrase sur les flats. La proposition de division exige à la fois un vignettage possible et l’absence établie de correction par flat. Voir [Siril, Background Extraction](https://siril.readthedocs.io/en/stable/processing/background.html) pour *sky background*, *samples*, *subtraction*, *division* et *vignetting*.

### Mesurer, voir et corriger

Sources dans [gradient-form.ts](../../app/src/ui/gradient-form.ts) (36–43, 108–136, 154–209), [main.ts](../../app/src/main.ts) (64–66, 447–520, 607–633, 766–768) et [gradient.rs](../../crates/hp-process/src/gradient.rs) (176–189). Le libellé « Gradient retiré » désigne deux choses selon leur emplacement.

| Français source | Anglais proposé |
|---|---|
| Moteur du gradient · Moteur intégré de HelloPhotons | Gradient removal engine · Built-in HelloPhotons engine |
| Options avancées · Intensité · Finesse du modèle | Advanced options · Strength · Model detail |
| Simple (plan incliné) / Normale (automatique) / Fine (si le ciel le permet) | Simple (tilted plane) / Normal (automatic) / Fine (if sky conditions allow) |
| Indiquer où mesurer · Mesure du ciel · Automatique / Manuel | Select sample locations · Sky sampling · Automatic / Manual |
| Placer des points · Clique sur du ciel vide, loin des étoiles brillantes. | Place points · Click on empty sky, away from bright stars. |
| Tracer des boîtes · Trace un rectangle dans une zone de ciel vide. | Draw boxes · Draw a rectangle in an area of empty sky. |
| Protéger une zone · Cette zone est exclue des mesures de ciel. La correction reste globale. | Protect an area · This area is excluded from sky sampling. The correction still applies to the whole image. |
| Tracer un rectangle / Tracer un contour / Fermer le contour | Draw a rectangle / Draw an outline / Close outline |
| Annuler le tracé / Annuler le dernier sommet / Annuler la dernière marque | Cancel outline / Undo last vertex / Undo last mark |
| Choisis un sommet qui évite de croiser le contour. | Choose a vertex that keeps the outline from crossing itself. |
| Le contour a atteint 64 sommets. Ferme-le ou annule un sommet. | The outline has reached 64 vertices. Close it or undo the last vertex. |
| Limite de 200 marques atteinte. | Limit of 200 marks reached. |
| Au clavier, les flèches déplacent le repère sur l’image. Maj accélère le déplacement. | Use the arrow keys to move the marker on the image. Hold Shift to move faster. |
| Image / Gradient retiré / Ciel détecté | Image / Gradient model / Sky samples |
| Recherche des zones de ciel… | Looking for sky samples… |
| Cercles gris clair · {count} zones candidates   Hachures · zones exclues | Light grey circles · {count} candidate areas   Hatching · excluded areas |
| Vert · mesures retenues / Bleu · références manuelles | Green · accepted samples / Blue · manual samples |
| Gris neutre · aucune correction   Plus clair · lumière retirée | Neutral grey · no correction   Lighter areas · light removed |
| Gradient retiré (intégré, réglage {mode}, {intensity} %) | Gradient removed (built-in engine, {mode} setting, {intensity}%) |
| Gradient retiré (GraXpert) | Gradient removed (GraXpert) |

L’onglet du modèle montre la variation signée autour d’un gris neutre. L’historique décrit le traitement appliqué. Deux messages distincts évitent d’annoncer un résultat appliqué dans l’onglet. Le « mode » de l’historique est ici la finesse (*simple*, *normal*, *fine*).

**Écarts à conserver visibles lors de la migration**

- Le code réunit « Effacer les marques et repasser en automatique » / *Clear marks and switch back to automatic mode*. La norme validée distingue « Effacer les marques » / *Clear marks* et « Rétablir les réglages automatiques » / *Restore automatic settings*. Le second garde le moteur choisi. La norme place le réglage principal avant les boutons. Proposition pour le gradient, montrer l’intensité ou le lissage selon le moteur.
- L’automatique sans modèle utilisable affiche encore « Continuer sans corriger » / *Continue without correcting*. La paire validée est « Choisir où mesurer » / *Choose where to sample* à gauche et « Passer » / *Skip* à droite.
- Dans `main.ts` (447–476), la condition d’aperçu intégré vérifie notamment le modèle disponible, sans tester le mode manuel. La légende « Aperçu de la correction · réglages manuels » / *Correction preview · manual settings* peut donc qualifier à tort un aperçu automatique. Proposition à confirmer en mode automatique seulement, « Aperçu de la correction · réglages automatiques » / *Correction preview · automatic settings*. Le code y désactive aussi le comparateur pendant cet aperçu. La cible validée prévoit la comparaison dès qu’un aperçu ou résultat est disponible.

### Parcours de référence en 23 états

**Validé pour le modèle général** (`mockups/34-modele-etape.html`, 748–755). **Proposition d’adaptation au gradient** pour les valeurs concrètes du titre et du moteur. La table suit l’ordre du modèle. Chaque ligne donne le texte déterminant, puis les actions ou la conséquence à préserver. Les motifs détaillés viennent du diagnostic ci-dessus. « Ensuite » / *Up next* est une ligne cliquable. « Étape suivante » / *Next step* est l’action après application ou passage. Pendant un calcul long, masquer la suite.

| État | Français | Anglais proposé | Effet attendu |
|---|---|---|---|
| 01 · Indisponible | Étape indisponible · L’image est conservée. | Step unavailable · The image is unchanged. | Action grisée, expliquer le prérequis. |
| 02 · Mesure | Mesure en cours · HelloPhotons · Les réglages proposés arrivent après la mesure. | Measuring · HelloPhotons · Suggested settings will appear after the measurement. | Attendre la mesure avant l’application. |
| 03 · Insuffisante | Mesure insuffisante · HelloPhotons · Choisir où mesurer / Passer | Insufficient data · HelloPhotons · Choose where to sample / Skip | Garder l’image et proposer le choix manuel. |
| 04 · Échec de mesure | Échec de la mesure · HelloPhotons · L’image n’a pas changé. | Measurement failed · HelloPhotons · The image is unchanged. | Cause lisible, application bloquée. |
| 05 · Moteur absent | Moteur indisponible · GraXpert | Engine unavailable · GraXpert | Prévisualisation externe grisée, raison accessible. |
| 06 · Externe à lancer | Réglages proposés · GraXpert · Prévisualiser GraXpert | Suggested settings · GraXpert · Preview GraXpert | Attendre le clic pour le calcul long. |
| 07 · Calcul d’aperçu | Aperçu en calcul · GraXpert · L’image affichée ne change pas encore. | Generating preview · GraXpert · The displayed image hasn’t changed yet. | Progression réelle et « Annuler » / *Cancel* si possible. |
| 08 · Aperçu prêt | Aperçu · {engine} · Compare et ajuste avant d’appliquer. | Preview · {engine} · Compare and adjust before applying. | « Retirer le gradient » / *Remove gradient* ou action limitée à la pente. |
| 09 · Avec alerte | Aperçu · {engine} · Vignettage possible | Preview · {engine} · Possible vignetting | Avertissement à côté de la mesure. Appliquer si le modèle le permet. |
| 10 · Échec d’aperçu | Échec de l’aperçu · GraXpert · Prévisualiser GraXpert | Preview failed · GraXpert · Preview GraXpert | Expliquer, permettre un nouvel essai. |
| 11 · Annulation | Calcul annulé : l’image n’a pas changé. | Calculation cancelled. The image is unchanged. | Revenir aux réglages, aucun succès annoncé. |
| 12 · Application | Application en cours · {engine} · Calcul en cours. Tu peux continuer à regarder l’image. | Applying changes · {engine} · Processing. You can keep viewing the image. | Afficher la progression, permettre l’arrêt effectif. |
| 13 · Échec d’application | Échec de l’application · {engine} · L’image n’a pas changé. | Couldn’t apply changes · {engine} · The image is unchanged. | Cause, action disponible pour réessayer. |
| 14 · Appliqué | Résultat appliqué · {engine} · Retirer le gradient : fait · Modifier | Result applied · {engine} · Remove gradient — done · Edit | Conserver le résultat. Modifier ouvre les réglages. |
| 15 · Modification externe | Réglages modifiés · GraXpert · Prévisualiser GraXpert / Annuler les modifications | Settings changed · GraXpert · Preview GraXpert / Discard changes | Retour possible au résultat appliqué sans recalcul. |
| 16 · Nouvel aperçu en calcul | Aperçu en calcul · GraXpert · Annuler | Generating preview · GraXpert · Cancel | « Annuler » vise le calcul en cours. |
| 17 · Nouvel aperçu prêt | Appliquer les nouveaux réglages / Annuler les modifications | Apply new settings / Discard changes | Revenir à « Ensuite » tant qu’un réglage attend. |
| 18 · Suite déjà faite | Appliquer et recalculer la suite | Apply and recalculate later steps | Cas général conditionnel. Ne l’offrir que si copie et recalcul sont réellement assurés. |
| 19 · Ancienne étape consultée | Résultat enregistré · Étape suivante | Saved result · Next step | Comparer si possible. « Ajuster dans une variante… » / *Adjust in a variant…* si disponible dans le code. |
| 20 · Dernière action passée | Étape passée · Réactiver cette étape | Step skipped · Reactivate this step | Retrouver les réglages sans appliquer de traitement. |
| 21 · Ancienne image absente | L’image de cette étape n’est plus dans l’historique. | The image for this step is no longer in the history. | Conserver le statut appliqué. Ne pas annoncer d’aperçu. |
| 22 · Passée avant d’autres actions | Réactiver dans une variante… | Reactivate in a variant… | La variante préserve la version actuelle. |
| 23 · Passée sans image de départ | Étape passée · L’image précédant cette étape n’est plus dans l’historique. | Step skipped · The image from before this step is no longer in the history. | Réactivation indisponible. |

La commande actuelle de réapplication du gradient est « Appliquer les nouveaux réglages » ([step-panel.ts](../../app/src/ui/step-panel.ts), 976–1019). La consultation d’une étape ancienne peut proposer une variante. Ne pas promettre un recalcul automatique de la suite sur le seul fondement de la norme.

- **Calcul** — Le [bouton actuel](../../app/src/ui/action-button.ts) (55–71) affiche « En cours… » sans mesure ou « En cours… {percent} % » avec mesure. La norme prévoit dix blocs avec pourcentage mesuré, ou dix blocs vides, indicateur animé et « En cours… » / *In progress…* sans chiffre. Ne pas annoncer une estimation comme un avancement mesuré.
- **Comparaison** — Aujourd’hui « Avant la correction du gradient » / *Before gradient removal* et « Aperçu GraXpert » / *GraXpert preview*. Cible validée « Avant · Retirer le gradient » / *Before · Remove gradient*, puis « Aperçu · GraXpert » / *Preview · GraXpert* ou « Après · Retirer le gradient » / *After · Remove gradient*. Masquer le badge d’aperçu redondant pendant la comparaison. « Disponible après l’aperçu » / *Available after preview* si la comparaison attend l’aperçu. Conserver C.
- **Accessibilité** — La [tuile](../../app/src/ui/step-tile.ts) (46–57) annonce « 3. Retirer le gradient : à faire / en cours / faite / passée ». En anglais, *3. Remove gradient — to do / current step / done / skipped*. Ici « en cours » indique l’étape sélectionnée, sans attester un calcul.
- **Navigation** — Avec le titre validé de 4, « Ensuite : 4. Régler les couleurs » / *Up next: 4. Adjust colours* et « Étape suivante : 4. Régler les couleurs » / *Next step: 4. Adjust colours*. Annoncer la destination effective. « Étape passée » est distinct d’un brouillon laissé à faire.

### Quitter avec des réglages en attente

[Dialogue actuel](../../app/src/ui/draft-navigation.ts) (3–24) et [panneau](../../app/src/ui/step-panel.ts) (696–703). Déclenchement validé le 23 décembre si un réglage a changé ou si l’utilisateur a demandé un aperçu sans l’appliquer. Un aperçu automatique seul ne déclenche aucune question.

| Français source | Anglais proposé |
|---|---|
| Réglages non appliqués | Unapplied settings |
| La suite utilisera le dernier résultat appliqué. Ton brouillon et les aperçus calculés restent disponibles pendant cette session. | Later steps will use the last applied result. Your draft and previews will remain available for this session. |
| Toujours continuer sans appliquer ni demander | Always continue without applying changes or asking |
| Rester ici / Continuer sans les appliquer / Appliquer ces réglages | Stay here / Continue without applying / Apply these settings |
| Redemander avant de quitter un aperçu | Ask again before leaving a preview |

Échap revient à « Rester ici ». Mémoriser le choix uniquement si la case est cochée et la poursuite sans application confirmée. Désactiver l’application si le calcul est impossible.

### Erreur Rust et contexte d’affichage

Cas réel de [graxpert.rs](../../app/src-tauri/src/graxpert.rs) (414–439) repris par [main.ts](../../app/src/main.ts) (1632–1650, 1784–1788).

| Origine | Français source | Anglais proposé |
|---|---|---|
| Commande Rust, moteur indisponible pour cette opération | GraXpert n’est pas disponible pour le gradient. | GraXpert is unavailable for gradient removal. |
| Présentation d’un échec d’aperçu | Aperçu GraXpert indisponible · {reason} | GraXpert preview unavailable · {reason} |
| Présentation d’un échec de traitement | Le traitement n'a pas abouti : {reason} | Processing failed. {reason} |
| Autre erreur Rust, [integrate.rs](../../crates/hp-stack/src/integrate.rs) (307–312) | Aucune pose ne s’aligne sur la référence. Vérifie la cible ou change de référence. | No exposures could be aligned with the reference. Check the target or choose a different reference exposure. |

Le diagnostic GraXpert ne précise ni désinstallation ni licence expirée. Pour une cause maîtrisée, transmettre un motif stable et ses paramètres, traduire le contexte et la cause une fois chacun. Garder la sortie brute d’un moteur externe dans le détail, sans la traduire ni exposer de secret. La valeur de commande `annulé` est aujourd’hui testée comme chaîne. La séparer des messages avant traduction pour éviter de convertir une annulation en erreur.

## 4. Bilan d’empilement réel

Reconstitution textuelle du cas [NGC 7023 du 21 décembre](../PLAN-STACKING.md) (115), avec les chaînes de [stack-report.ts](../../app/src/ui/stack-report.ts) (28–38, 116–170, 205–240, 244–305) et [stack-summary.ts](../../app/src/ui/stack-summary.ts) (80–111). Les 148 poses de 180 s donnent 26 640 s, soit 7 h 24. Le test documenté a conservé toutes les poses, sans dark ni flat. La maquette 31 intégrée le 22 décembre (`CLAUDE.md`, 81) montre le champ empilé seul. La comparaison d’une pose avec l’empilement appartient à l’accueil.

| Élément | Français | Anglais proposé |
|---|---|---|
| État, cible et filtre | Empilement terminé · NGC 7023 · Filtre L | Stacking complete · NGC 7023 · Filter L |
| Cumul et poses | 7 h 24 · 148 poses de 180 s | 7 h 24 min · 148 exposures of 180 s each |
| Alternative textuelle de l’image | Empilement de 148 poses de NGC 7023 | Stack of 148 exposures of NGC 7023 |
| Action accessible | Agrandir le champ entier | Enlarge full field |
| Champ entier | 4 267 × 3 003 px · Aperçu éclairci pour l’affichage. Les bords peuvent provenir d’une seule pose. | 4,267 × 3,003 px · This preview is stretched for display only. The edges may come from a single exposure. |
| Détails du calcul | Caméra · ASI294MC Pro · Calibration · Sans master | Camera · ASI294MC Pro · Calibration · No master frames |
| Inspection à la demande | Examiner l’image · Étoiles / Fond du ciel / Traînée | Inspect image · Stars / Sky background / Trail |
| Aide à l’inspection | Observe si les étoiles restent rondes jusque dans les coins. | Check whether the stars stay round all the way to the corners. |
| Détail et retour | Détails du calcul · Mesures et fichiers · Revoir l’empilement | Processing details · Measurements and files · Review stack |
| Actions | Enregistrer le FITS… / Poursuivre le traitement | Save FITS file… / Continue processing |

Les extraits d’inspection dépendent de leur disponibilité dans le rapport. « Aperçu indisponible » / *Preview unavailable* indique une vue manquante. « Non empilé · {reason} » / *Not stacked · {reason}* indique un échec du calcul concerné. Poursuivre ouvre le traitement du résultat sélectionné, distinct du projet d’empilement.

**Autre série, avec exclusions.** Sur IC 5070, le [contrôle de fiabilité](../PLAN-STACKING.md) (point 1) compte 246 brutes L, 233 empilées et 13 à l’écart. Le cumul de 7 h 46 est confirmé dans `CLAUDE.md` (81). Dans le détail, conserver le motif et les noms réels de chaque groupe.

| Français | Anglais proposé |
|---|---|
| 13 poses à l’écart | 13 exposures set aside |
| Seules les 233 poses empilées comptent dans les 7 h 46 de pose. Les fichiers d’origine sont intacts. | Only the 233 stacked exposures count toward the total exposure time of 7 h 46 min. The original files are unchanged. |

**Autres branches indépendantes des deux séries.** Motif possible dans [align.rs](../../crates/hp-stack/src/align.rs) (221), « Alignement imprécis sur les étoiles de contrôle. » / *The alignment was inaccurate at the stars used to check it.* Dans le [récapitulatif](../../app/src/ui/stack-summary.ts) (716–725), « Aucun flat dans tes images ni dans la bibliothèque. » / *No flats found in your images or the library.* « Les flats du projet sont introuvables. » / *The project’s flats could not be found.* Un flat « hors plage » est ici *outside the focal length range*. Distinguer une absence, un fichier manquant et une exclusion automatique. Les anciens motifs libres conservés dans le bilan restent lisibles tels quels si aucune donnée structurée ne permet de les traduire fidèlement.

## 5. Aide hors ligne · extrait délimité

[Retirer le gradient du ciel](../fiches/06-retirer-le-gradient.md), **uniquement** le titre et le résumé (3–4, 8), le paragraphe sur le vignettage (31) et la section « Choisir la correction dans GraXpert » (33–39). Le résumé sert également à l’infobulle. Intuition, schéma, développement mathématique et suite de la fiche sont hors échantillon.

| Français source | Anglais proposé |
|---|---|
| Retirer le gradient du ciel | Remove the sky background gradient |
| On mesure le ciel dans plusieurs zones, puis on ajuste une surface lisse. On soustrait sa variation en protégeant les zones où le ciel ne peut pas être mesuré. | We sample the sky in several areas, leaving out places where we can’t measure the background. We then fit a smooth surface and subtract its variation. |
| La pollution lumineuse ajoute du signal, donc on soustrait sa variation. Le **vignettage** atténue le signal reçu par l’optique. On le corrige en divisant par un flat normalisé lors de la calibration des brutes. [Documentation sur l’extraction du fond](https://siril.readthedocs.io/en/stable/processing/background.html) | Light pollution adds signal, so we subtract the variation it causes. **Vignetting** reduces the signal reaching the sensor through the optics. To correct it, we divide by a normalised flat when calibrating the light frames. [Background extraction documentation](https://siril.readthedocs.io/en/stable/processing/background.html) |
| Choisir la correction dans GraXpert | Choose a correction in GraXpert |
| Si une lueur éclaire un côté du champ, essaie **Soustraction**. Si les quatre coins sont assombris, la **Division** peut compenser une partie de la perte de lumière. Elle amplifie aussi le bruit des bords. Un bon flat reste préférable. [Calculs de GraXpert](https://graxpert.com/docs/10-algorithms/) | If a glow brightens one side of the field, try **Subtraction**. If all four corners are darker, **Division** may compensate for some of the light loss. It also amplifies noise at the edges. A good flat is still preferable. [GraXpert algorithms](https://graxpert.com/docs/10-algorithms/) |
| HelloPhotons propose **Division** quand il repère un vignettage possible et que le bilan confirme qu’aucune pose retenue n’a reçu de flat. Une image importée seule ne donne pas cette certitude. Tu peux toujours choisir le mode. | HelloPhotons suggests **Division** when it detects possible vignetting and the report confirms that none of the retained exposures were corrected with flats. An image imported on its own can’t confirm this. You can always choose the mode yourself. |
| Prévisualise les deux modes avec le même lissage. Le graphique indique le plus grand écart entre la médiane de chaque coin et celle de toute l’image, sur le vert ou en monochrome. Un chiffre faible indique un fond plus uniforme. Vérifie aussi les étoiles et les nébulosités faibles dans le comparateur avant de valider. | Preview both modes with the same smoothing. The chart shows the largest difference between a corner median and the median of the whole image, using the green channel or the monochrome image. A lower value indicates a more uniform background. Before applying the correction, also check the stars and faint nebulosity in the comparison view. |

Conserver les destinations des liens et les identifiants historiques, dont `06-retirer-le-gradient` comme nom de fichier sans extension. Traduire les titres affichés, résumés, renvois et mots de recherche. Le lien GraXpert conservé mène actuellement à une explication en allemand. Le texte anglais doit rester utilisable hors ligne sans ce lien. Hors extrait, la ligne 21 nomme « Zone à préserver » alors que l’interface affiche « Protéger une zone ». Signaler cette différence à la relecture du lot 7.

## 6. ByeByeDonut · édition et consentement

Sources dans [desktop.py](../../tools/dust-lab/desktop.py) (245, 588, 627, 776–779, 882–887, 1032), [point_list.py](../../tools/dust-lab/point_list.py) (12–17), [feedback_dialog.py](../../tools/dust-lab/feedback_dialog.py) (24–28, 42–43, 61–153, 178–205), [feedback.py](../../tools/dust-lab/feedback.py) (293–312) et [le protocole de contribution](../../tools/dust-lab/CONTRIBUTIONS.md) (3–37).

| Français source | Anglais proposé |
|---|---|
| Marquer un donut / Garder la correction | Mark a dust donut / Keep correction |
| À vérifier / À corriger / Exclu | Needs review / Selected for correction / Excluded |
| Les repères à vérifier restent hors de la copie et du partage. | Markers that need review are excluded from both the copy and sharing. |
| Aperçu dématricé. La copie garde la matrice de Bayer. | Debayered preview. The copy keeps the Bayer pattern. |
| Appliquer à HelloPhotons ({count}) | Apply to HelloPhotons ({count}) |
| Enregistrer une copie… / Enregistrer la copie ({count})… | Save a copy… / Save copy ({count})… |
| Partage facultatif · ByeByeDonut | Optional sharing · ByeByeDonut |
| Partager ce point pour entraîner ByeByeDonut ? | Share this point to train ByeByeDonut? |
| Partager ces {count} points pour entraîner ByeByeDonut ? | Share these {count} points to train ByeByeDonut? |
| Modèle {model} · {creator} | Model {model} · {creator} |
| Statut final des points. Choisis une ligne pour voir ses extraits. | Final status of each point. Select a row to view its image cutouts. |
| Validé / Créé / Invalidé | Accepted / Added / Rejected |
| Le partage inclut les extraits avant et après de chaque point, son statut et les réglages du modèle. Le fichier complet, son nom et ses en-têtes restent sur ton ordinateur. | Sharing includes before and after image cutouts for each point, its status and the model settings. The full file, its name and its headers stay on your computer. |
| Environ {size} Mo vers {host} | About {size} MB to {host} |
| Voir les extraits · point {number} / Masquer les extraits · point {number} | Show cutouts · point {number} / Hide cutouts · point {number} |
| Avant / Après | Before / After |
| Non merci / Partager ce point / Partager les {count} points | No thanks / Share this point / Share all {count} points |
| Envoi en cours… | Sending… |
| Sélection reçue. Merci ! / Cette sélection a déjà été reçue. | Selection received. Thank you! / This selection was already received. |
| Réception non confirmée. Tu peux réessayer manuellement. | Receipt not confirmed. You can try again manually. |
| Recette refusée. Réessayer enverra les deux extraits compressés. | Recipe rejected. Retrying will send both compressed cutouts. |
| Partage refusé par le serveur (HTTP {status}). | The server rejected the submission (HTTP {status}). |
| Le traitement est conservé. / Réessayer / Fermer | Your edits are preserved. / Retry / Close |

**Portée à préserver dans les deux langues**

1. Garder une correction dans l’éditeur, appliquer à HelloPhotons, enregistrer une copie autonome et partager sont quatre actions distinctes. Avec un serveur configuré, la demande unique suit l’application confirmée ou la vérification de la copie. Aucune demande à zéro point, après annulation ou passage de l’étape.
2. « Non merci » garde le focus par défaut. Avant l’envoi, Échap et fermeture refusent aussi. Seul un accord explicite envoie **toute la liste présentée**, y compris les points invalidés. Afficher le modèle, le nom et la version de l’application, l’hôte réel et le volume estimé. La ligne sélectionnée sert à examiner des extraits, sans restreindre le lot.
3. *Accepted* correspond à une détection automatique cochée, éventuellement ajustée. *Added* indique un ajout manuel coché. *Rejected* couvre tout point décoché, même manuel. Ces choix ne certifient ni une inspection individuelle ni un faux positif. Préserver `validated`, `created`, `invalidated` dans les données. Un repère à vérifier reste local.
4. Le protocole inclut les données nécessaires aux extraits avant/après, parfois reconstructibles par recette, et des métadonnées techniques dont l’origine et la géométrie locale. Ne pas promettre l’anonymat. Les étoiles peuvent rendre le champ reconnaissable et la destination peut voir l’adresse IP. Une réception incertaine reste incertaine. Un échec préserve le traitement et ne déclenche aucun nouvel envoi automatique.
5. Le bouton de visualisation utilise aujourd’hui le rang numérique tandis que la liste peut afficher une lettre. Conserver cette différence dans le relevé. Proposition à examiner sur la maquette, reprendre le repère visible dans le bouton pour éviter de confondre deux points, sans transmettre la lettre.

## 7. Choix de langue · proposition textuelle à maqueter

Le [plan accepté](../PLAN-INTERNATIONALISATION.md) fixe le comportement initial. Sans préférence, choisir le français pour un système francophone, y compris fr-CA et fr-CH, et l’anglais dans les autres cas. Le choix explicite mémorisé prévaut ensuite. L’éditeur intégré suit HelloPhotons. L’application autonome suit la même politique de sélection. L’anglais est la langue de repli pour un système inconnu. Pour une entrée anglaise manquante en cours de migration, le contrat du lot 0 propose le français avec signalement. Toute lacune FR/EN reste à corriger avant diffusion. Aucun écran obligatoire de premier lancement n’est prévu ici.

| Emplacement proposé | FR proposé | EN proposé |
|---|---|---|
| Réglages, libellé et nom accessible | Langue de l’application | App language |
| Retour au choix automatique | Suivre la langue du système | Use system language |
| Deux choix explicites, affichés dans leur propre langue | Français / English | Français / English |
| Explication du mode automatique | Français si ton système est en français, anglais sinon. | French if your system language is French, English otherwise. |
| Si le changement exige une relance | La langue changera au prochain démarrage de {app}. | The language will change the next time you open {app}. |

Le choix automatique explicite et sa formulation sont proposés pour rendre le retour au système compréhensible. Le texte de relance suppose que la préférence a bien été enregistrée. Préserver le projet ouvert et éviter une fermeture implicite. Ne pas montrer de délai si le changement est immédiat.

**Jalon visuel restant.** Comparer dans les réglages les deux variantes, choix automatique indiqué dans la liste ou expliqué sous le contrôle. Utiliser une vraie image d’Arnaud, par exemple NGC 7023, et M51 dans l’éditeur autonome. Montrer FR et EN en petite fenêtre avec texte agrandi, choix actif, focus clavier, noms accessibles et éventuel avis de relance. Vérifier la lisibilité des diagnostics longs, des légendes sur fond clair et sombre et du consentement avec un puis plusieurs points et un hôte long. Le dialogue de partage actuel est fixé à 526 px. Les images, états et temps doivent correspondre à des calculs réels. **Maquette avec images réelles → validation d’Arnaud → code autorisé séparément → contrôle dans les vraies fenêtres** sur séries réelles, dont une sans flats, des poses floues et des en-têtes incomplets.

## 8. Marques, crédits et licences à préserver

Relevé des mentions du projet, fondé sur [CREDITS.md](../../CREDITS.md), [LICENSE](../../LICENSE), [À propos et réglages](../../app/index.html) (143–155, 204–247), [les notices de ByeByeDonut](../../tools/dust-lab/LIRE-MOI.txt) et [le suivi de distribution](../DISTRIBUTION.md). Ce relevé sert à la traduction. La revue de diffusion reste séparée.

| Périmètre | Conserver en FR et EN |
|---|---|
| Identité | HelloPhotons, ByeByeDonut, © 2026 Arnaud de Villèle, Club Astro Vélizy, lien du club, versions et rôles exacts. « Conception et développement » / *Design and development*. Code original sous GPL-3.0-only sauf mention contraire. Garder le texte original de la licence. |
| Moteurs et logiciels | RC Astro, BlurXTerminator, NoiseXTerminator, StarXTerminator, mode *Correct Only*, GraXpert, StarNet, PixInsight. Les droits, l’installation et la disponibilité sont distincts. « Lire la licence StarNet » / *Read the StarNet licence*, « J’accepte cette licence StarNet » / *I accept this StarNet licence*. Conserver le texte fourni et l’action explicite. |
| Astrométrie | ASTAP CLI, Han Kleijn, MPL 2.0, liens de projet et de sources. Les catalogues sont téléchargés séparément. Bases D, crédit ESA et Gaia DPAC. |
| Données | OpenNGC, Mattia Verga, [notice](../../crates/hp-analyze/data/OPENNGC.md). HYG 4.1, David Nash / Astronexus et contributeurs, [notice](../../crates/hp-analyze/data/HYG.md). CC BY-SA 4.0 pour ces jeux. Gaia DR3, ESA, Gaia DPAC, CC BY-NC 3.0 IGO, liens de licence et de citation. Nancy G. Roman (1987), CDS VI/42 via Astropy 7.2.0 pour les limites de constellations. |
| Accueil | Pour les dix [images NASA, ESA/Hubble et ESA/Webb](../../app/public/welcome/CREDITS.md), conserver le crédit individuel intégral avec chaque image, les liens, les conditions NASA et JPL-Caltech et la mention CC BY 4.0 des images ESA concernées. Traduire séparément les noms usuels et descriptions. |
| Empilement | Reprendre sans traduction le [crédit des deux photos de l’Iris](../../app/public/stack/CREDITS.md), « Arnaud de Villèle — NGC 7023 (nébuleuse de l'Iris) — CC BY 4.0 ». Conserver lien de licence et indications de modification. |
| Bibliothèques | Rust, Tauri, TypeScript, WebGL 2, KaTeX, Qt, PySide6 et autres noms ou versions restent tels quels. Conserver la liste générée, les notices des paquets, celles de l’AppImage, les crédits de font8x8 et de jpeg-encoder. La phrase anglaise suivante reste identique dans les deux langues. |

> This software is based in part on the work of the Independent JPEG Group.

## 9. Arbitrages et verdict documentaire

- **Acquis** — Français de référence, règle de première ouverture, priorité au choix mémorisé, langue de l’éditeur intégré, distinction aperçu/application, décisions des 22 et 23 décembre, consentement facultatif et crédits inchangés.
- **À confirmer pour le pilote** — Anglais britannique, *dark flats* comme forme principale, *Accepted / Added / Rejected* pour les décisions finales, numéros intermédiaires en anglais. Conserver « 2 bis » et « 2 ter » facilite les renvois aux mêmes étapes dans les deux langues. Exemples proposés, *2 bis. Remove dust spots* et *2 ter. Correct aberrations*. Ne jamais afficher les identifiants internes 12 et 11 à leur place. Vérifier que les intitulés restent compréhensibles en contexte.
- **À trancher avant la nouvelle présentation** — Emplacement exact du sélecteur, option de retour au système, préférence propre à ByeByeDonut autonome et application au prochain lancement comme le propose le lot 0. Examiner séparément les écarts de légende automatique, de libellé de protection dans l’aide et de repère de point. Aucune correction française implicite.
- **Vérification du lot** — Relecture croisée des textes Rust, TypeScript, Qt et Markdown, des 23 états de référence et des deux bilans documentés. Liens de terminologie publique et sources du projet indiqués au fil du texte. Aucune traduction de sortie tierce, aucun essai natif ni modification de traitement dans ce lot.
- **Verdict** — Les cinq critères documentaires du lot 1 sont couverts. À relire par le coordinateur. La validation visuelle d’Arnaud et la recette bilingue restent à faire aux vagues prévues.
