# Netteté ciel profond — recherche du 18 décembre 2026

> Étude historique du 18/12/2026. Pour le moteur actuel, voir [LOT-11](lots/LOT-11.md) et les [sources et adaptations](REFERENCES-SCIENTIFIQUES.md#déconvolution-et-psf). La recette V2 du 30/12 utilise six tours fixes et un dosage final ; les descriptions de force fractionnaire ci-dessous concernent le calcul historique, toujours utilisé pour le rejeu V1.

Étude de documentations publiques et du moteur HelloPhotons. Aucun code source de logiciel tiers n’a été consulté. Les pistes de recherche sont distinguées ci-dessous de la première amélioration du moteur, autorisée puis implémentée le 18 décembre.

## Cas reproduit : NGC 7000

Le projet de travail a été sauvegardé avant l’analyse. Les instantanés immédiatement avant et après l’étape 5 ont été extraits sans modifier les pixels de travail. Le test utilise les flottants conservés dans le fichier, y compris les rares valeurs supérieures à 1 ; le lecteur XISF générique les écrête et ne convient donc pas à cette comparaison exacte.

- Image : 2 100 × 3 789 pixels, couleur, après correction optique BlurXTerminator, gradient et équilibrage des couleurs.
- PSF mesurée : Moffat circulaire, FWHM 1,8 pixel, bêta 2,8, 59 étoiles retenues.
- Force : 16 %, protection des étoiles activée.
- Recalcul : écart maximal **nul** avec l’instantané enregistré, sur tous les échantillons flottants.
- Courbe d’affichage avant/après : identique.
- Zoom mémorisé : 22,22 pixels d’écran par pixel source, soit environ 2 222 %. Le rendu au plus proche voisin rend les pixels particulièrement visibles à ce grossissement.
- Dans les 20 zones de fond de 96 × 96 pixels les moins lumineuses de la grille de diagnostic, le rapport médian des estimations robustes de bruit après/avant vaut 0,9992 à 16 %. Cela ne démontre ni l’absence d’artefacts locaux, ni la préservation des détails ; cela ne confirme pas une forte amplification généralisée du bruit du fond.

Reproducteur : `app/src-tauri/examples/sharpness_probe.rs`. Résultats locaux reproductibles : `target/diagnostics/sharpness/raw-baseline/measurements.json`. Les fichiers de diagnostic restent hors Git. Ces mesures ne constituent pas un classement des logiciels, qui n’ont pas été exécutés sur une image commune.

## Limites du moteur actuel confirmées par lecture

- Une seule PSF circulaire pour toute l’image ; l’ellipticité et les variations dans le champ sont ignorées.
- Le curseur commande simultanément le mélange final et le nombre entier d’itérations : 16 % utilise une itération, 17 % en utilise deux. Cette structure introduit des changements de régime ; leur gêne visuelle reste à mesurer.
- Régularisation locale fixe et sélection par intensité du pixel par rapport à une estimation globale du ciel/bruit ; pas de détection multiéchelle des structures significatives.
- Protection des étoiles fondée sur la luminosité et un voisinage en croix très court ; pas de masque progressif couvrant explicitement leurs ailes et les anneaux.
- La force initiale de 50 % ne dépend pas de la FWHM, du bruit ou d’une correction optique antérieure.
- Les tests synthétiques existants ne suffisent pas à juger une nébuleuse bruitée avec des étoiles de 1,8 pixel.

## Enseignements des logiciels

### Siril — documentation officielle

La documentation distingue estimation de la PSF, régularisation et restauration. Elle permet une PSF stellaire non circulaire, un paramètre de régularisation, un maximum d’itérations et un critère d’arrêt fondé sur la différence entre estimations successives. Elle avertit qu’un nombre excessif d’itérations augmente bruit et anneaux. Les méthodes aveugles existent aussi, mais ne sont pas un premier choix évident lorsque des étoiles fiables sont disponibles.

**Piste HelloPhotons :** séparer force perçue et convergence, arrêter prudemment le calcul, améliorer la sélection des étoiles et estimer l’allongement. Un critère de convergence seul ne garantit pas la qualité et doit être complété par des mesures de bruit et d’artefacts.

Source : https://siril.readthedocs.io/en/stable/processing/deconvolution.html

### StarTools — documentation officielle SVDecon

SVDecon utilise des échantillons d’étoiles répartis dans le champ pour modéliser un flou variable. La documentation explique le suivi de l’évolution du signal, utilisé pendant la régularisation pour distinguer bruit et structures. Elle décrit aussi la qualité des échantillons et leur rééchantillonnage durant les itérations. Son usage après étirement repose sur ce suivi spécifique : il ne faut pas transposer cet ordre directement dans HelloPhotons.

**Piste HelloPhotons :** commencer par des PSF locales et une carte de confiance ; intégrer une protection du bruit pendant les itérations. Le suivi complet du signal est une évolution architecturale bien plus vaste.

Sources : https://www.startools.org/modules/sv-decon et https://www.startools.org/modules/sv-decon/usage/recommended-workflow

### BlurXTerminator — manuel officiel RC Astro

Le manuel expose des réglages distincts pour les étoiles, leurs halos et les structures non stellaires. Il recommande notamment une correction seule avant calibration précise des couleurs, puis une passe de netteté après calibration. Il met en garde contre le surtraitement des régions pauvres en étoiles avec PSF automatique ; une taille manuelle mesurée sur les étoiles peut y être préférable. Cette documentation décrit le comportement du produit, pas son algorithme propriétaire.

**Piste HelloPhotons :** conserver la séparation correction optique / netteté ; envisager des protections ou intensités distinctes étoiles / objet et un repli vers une PSF mesurée lorsqu’une estimation locale manque de références. L’intégration du moteur externe complet constitue une autre voie, distincte de l’amélioration du moteur natif.

Source : https://www.rc-astro.com/blurxterminator-technical-manual/

### MaxIm DL — documentation officielle Diffraction Limited

Le modèle de bruit module l’action selon les régions : les parties essentiellement bruitées sont moins déconvoluées. Le logiciel propose aussi une zone de test et le suivi de convergence. Les réglages de gain et le modèle de Poisson supposent des données et métadonnées cohérentes ; un empilement calibré et transformé n’est pas assimilable sans précaution à une exposition brute.

**Piste HelloPhotons :** mesurer la confiance locale dans le signal et tester simultanément une région de fond et une région détaillée ; ne pas dépendre aveuglément du gain FITS.

Sources : https://cdn.diffractionlimited.com/help/maximdl/HID_MAXE_NOISE.htm et https://cdn.diffractionlimited.com/help/maximdl/HID_MAXE_RUN.htm

### PixInsight — documentation publique de son usage

La page officielle de Deconvolution n’a pas pu être ouverte avec l’outil de recherche. Les descriptions publiques concordantes de son utilisation présentent Richardson–Lucy régularisée, une protection du bruit par ondelettes et une protection globale et locale contre les anneaux autour des étoiles. Ces constats proviennent de documentation d’usage, pas d’une inspection du logiciel ni de son code.

**Piste HelloPhotons :** conserver les structures significatives à plusieurs échelles et traiter explicitement les anneaux pendant les itérations, avec un support stellaire progressif.

Sources : https://astrodoc.ca/wp-content/uploads/2017/06/Sky-and-Telescope-July-2017-Deconvolution-article.pdf et https://jonrista.com/the-astrophotographers-guide/pixinsights/proper-use-of-regularized-richardson-lucy-deconvolution/

## Priorités proposées

1. **Socle de validation et curseur continu.** Cas synthétiques bruités, nébulosité connue, étoiles saturées et PSF étroite ; continuité du curseur, conservation du flux, anneaux, biais du ciel, cohérence aperçu / calcul complet et remplacement d’un réglage déjà appliqué.
2. **Protection adaptative du bruit et des étoiles.** Support multiéchelle des structures, masque stellaire progressif, contrôle des anneaux à chaque itération. Réglage initial prudent dépendant des mesures, avec possibilité de conserver l’image si le gain attendu est faible.
3. **PSF plus réaliste.** Ajustement elliptique avec prise en compte de l’intégration sur les pixels et confiance du modèle ; puis variations spatiales seulement lorsque les étoiles couvrent suffisamment le champ. À 1,8 pixel de FWHM après correction optique, ne pas promettre un gain important sans validation.
4. **Réglages séparés étoiles / objet**, si les essais démontrent un bénéfice et sans multiplier les réglages obligatoires.

Commencer par 1 et 2. Ajouter davantage d’itérations ou changer seulement Richardson–Lucy pour une autre méthode ne répondrait pas à lui seul aux limitations observées. Comparer les candidats à 100 % et 200 %, avec la même courbe d’affichage, sur NGC 7000 et plusieurs images indépendantes. Les mesures de bruit/FWHM doivent être accompagnées d’un examen des détails : une baisse de bruit ou des étoiles plus fines peuvent masquer une perte d’information.

## Publications utilisables en salle blanche

- Lucy (1974), méthode itérative de restauration : https://doi.org/10.1086/111605
- Starck et al. (2002), revue des méthodes astronomiques, régularisation et limites : https://doi.org/10.1086/342606
- Dey et al. (2006), Richardson–Lucy régularisée par variation totale, contexte microscopie : https://pubmed.ncbi.nlm.nih.gov/16586486/
- STARRED (2024), restauration séparant sources ponctuelles et structures diffuses, piste de recherche plus ambitieuse : https://doi.org/10.3847/1538-3881/ad4da7

## Première amélioration implémentée

- Force continue : la dernière itération est pondérée par sa fraction, puis le mélange final suit la force. Le passage de 16 à 17 % ne déclenche plus une itération entière supplémentaire.
- Support du signal mesuré sur deux échelles B3 déjà lissées. La confiance dépend du contraste structurel par rapport au bruit et du signal lissé au-dessus du ciel ; elle n’est plus décidée à partir de la seule intensité du pixel.
- À chaque tour, régularisation de la correction : sa composante fine subit un seuil doux lié au bruit mesuré, sa composante lisse est conservée. Le support spatial pondère ensuite la mise à jour.
- Protection radiale autour des pics brillants et des plateaux saturés, avec rayon lié à la PSF. Elle agit pendant les itérations, y compris dans les ailes. Les cœurs saturés sont conservés ; les étoiles brillantes non saturées gardent une correction faible.
- Marges de calcul élargies pour contenir le support cumulé des nouveaux filtres. Les tuiles restent ancrées dans l’image entière, indépendamment de la loupe.

La PSF reste circulaire et globale ; il n’y a pas encore de critère d’arrêt adaptatif ni de réglage séparé étoiles / objet. Les deux réglages existants et la force initiale de 50 % sont conservés.

### Vérifications

Les 63 tests du moteur passent, avec un benchmark normalement ignoré. Huit tests de netteté couvrent la stabilité du bruit fin dans les halos, la force nulle et l’annulation, la continuité aux cinq changements d’itération, un fond gaussien bruité, des filaments floutés à FWHM 1,8 et 3,4 pixels, les rapports RGB, le flux, les étoiles saturées et la concordance exacte loupe / image entière sur une frontière de tuiles en RGB bruité.

Sur les filaments synthétiques à vérité connue, l’erreur quadratique après/avant vaut respectivement 0,284 et 0,259 au réglage testé. La variance du fond isolé après/avant vaut 1,000002. La protection ramène la modification absolue des ailes de l’étoile saturée à 0,299 de celle du calcul sans protection. Ces cas contrôlés ne garantissent pas la qualité de toutes les images réelles.

NGC 7000 a été recalculée aux forces 0, 1, 8, 16, 17, 25, 33, 34, 50 et 100 %, sur la même source avec la même courbe d’affichage. À 16 %, le rapport médian de bruit du fond vaut 1,0000 ; à 100 %, 0,9992. Le résultat à faible force est plus conservateur que l’ancien moteur. Il préserve le grain coloré déjà présent dans la source : ce traitement ne remplace pas l’étape de réduction du bruit. Les sorties et mesures sont dans `target/diagnostics/sharpness/stable-halos/`.

Les anciens projets conservent leurs instantanés ; l’amélioration s’applique lorsqu’on recalcule la netteté. La validation esthétique sur les images de l’utilisateur reste nécessaire.

### Correction complémentaire des halos

La première amélioration ne suffisait pas : le frein de variation totale gardait un coefficient constant de 0,025. Son effet absolu croissait avec la luminosité, ce qui pouvait faire osciller le grain près des étoiles. Le produit luminosité × coefficient est désormais plafonné à 0,15 fois le bruit mesuré, en complément de la régularisation des corrections fines.

Un nouveau test ajoute du bruit à une étoile connue et compare les résidus fins dans son halo à ceux du calcul sans bruit, afin de ne pas confondre changement du profil et amplification du grain. Il échouait avant cette correction : pour FWHM 1,8 pixel et force 100 %, l’énergie des résidus fins était multipliée par 4,80. Elle vaut maintenant 0,855 fois celle de la source ; à 50 %, 0,944. Le test vérifie aussi FWHM 3,4 pixels et les deux forces. Cette limite numérique est un garde-fou propre à notre implémentation ; elle ne prétend pas reproduire l’algorithme d’un logiciel tiers.

Le benchmark de 26 MP a été exécuté séparément : environ 5,9 secondes à la force proposée sur ce Mac avec les nouveaux supports et marges. La correction complémentaire ne change pas le nombre de convolutions.

### Protection cohérente du profil des étoiles brillantes

Le contrôle visuel d’une seconde étoile dans la coupe de NGC 7000 a révélé un liseré sombre persistant. Le masque initial freinait davantage le cœur que les ailes ; cette différence pouvait creuser leur flux. Un test dédié, fond à 0,01943, pic stellaire à environ 0,733, bruit à 0,000032 et FWHM de restauration 1,8 pixel, reproduisait cette perte : la rétention minimale des ailes tombait à 21 % à force 50.

La protection des sources ponctuelles brillantes couvre maintenant le cœur et les ailes ensemble jusqu’à trois FWHM, puis décroît progressivement jusqu’à cinq FWHM. Les étoiles les plus brillantes sont presque conservées lorsque la protection est cochée. Un contrôle des courbures sur les deux axes évite de confondre une crête de nébulosité avec une étoile. Le même test conserve désormais au moins 97,99 % du flux local des ailes. Les 63 tests du moteur passent. Les filaments synthétiques restent restaurés : erreur quadratique relative 0,283 et 0,251 pour FWHM 1,8 et 3,4 pixels. Les nouveaux résultats NGC 7000 sont dans `target/diagnostics/sharpness/protected-profiles/`.

Le comparatif agrandi de l’étoile désignée (source / précédente force 50 / profil protégé force 50) a été montré dans le fil et validé par Arnaud le 18/12/2026 : « c’est bien mieux ». La validation porte sur cette correction et cet exemple.
