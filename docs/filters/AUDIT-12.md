# Filtres et couleurs Gaia · Audit scientifique

> Cet audit décrit l’état initial au commit `f742a89`. Le [premier volet de l’implémentation](IMPLEMENTATION-12.md) corrige les divergences au transfert et protège l’application de la transmission. Le diagnostic sur la version corrigée doit désormais refuser les deux ordres contradictoires.

[Ticket #12](https://github.com/arakeis/hellophotons/issues/12) · [Catalogue](CATALOGUE.md) · [Étalonnage Gaia](../lots/LOT-16.md) · [Code examiné, f742a89](https://github.com/arakeis/hellophotons/tree/f742a8907f2ada412e5feb428fb3dd79863bc47c) · 30 décembre 2026

**Décision recommandée — conserver les méthodes actuelles et ne pas activer de nouvelle correction spectrale à ce stade.** Une courbe de filtre isolée ne donne pas les réponses rouge, verte et bleue du montage. Une fenêtre étroite peut aussi perdre de l’information dans le spectre stellaire Gaia, même si l’intégration numérique est précise.

## Le cas de Luc

Avec « Antlia Tri-Band », la résolution est ambiguë. Le choix reste ouvert et l’étape Couleurs attend une précision. Une fois la génération choisie, les deux fiches donnent la catégorie de traitement `light-pollution` et le choix explicite sur une image couleur donne `osc`. Cela rend Gaia possible si les autres conditions sont réunies. Ni les trois fenêtres de la première génération ni la présence de Hβ sur la seconde ne suffisent à valider un étalonnage spectral. Les deux fiches n’ont ni largeurs nominales attribuées ni points de transmission.

Pour une nouvelle séance, conserver le choix de génération et l’équilibrage existant. Présenter l’éventuel blanc solaire comme une estimation empirique. Réserver la mention « profil du montage vérifié » aux mesures effectivement qualifiées. Ce constat porte sur les métadonnées simulées et les fiches du catalogue. On ne connaît pas la réponse de l’équipement de Luc.

## Décisions par cas

Les verdicts concernent un **nouveau calcul**. Ils ne changent aucune ancienne recette. « Existant » décrit une méthode déjà disponible dans l’application. « À vérifier » signifie qu’il manque une preuve pour étendre son usage.

| Situation | Comportement actuel | Recommandation |
|---|---|---|
| RVB linéaire identifié OSC, champ résolu, large bande ou coupe UV/IR, sans profil | Gaia général sur les couleurs d’étoiles | Existant. Vérifier la qualité de l’ajustement au blanc solaire. |
| Même image et profil RVB effectif du montage connu, couverture suffisante | Gaia XP peut utiliser le profil importé | Existant. Utiliser le profil seul. Conserver la référence de blanc du chemin XP. |
| Profil ancien à 4 ou 5 colonnes, contenu du montage incertain | Le CSV reste utilisable tel quel | Conserver la lecture et le rejeu. Ne jamais ajouter automatiquement la courbe de la fiche. |
| Réponse RVB explicitement mesurée sans filtre et courbe indépendante validée | Aucune composition automatique avec la fiche | Candidat après contrôle des unités, du domaine, de la résolution et des références. Accord explicite avant un premier calcul. |
| Courbe seule, centres, largeurs, raies ou bornes seules | Données documentaires | Insuffisant pour XP instrumental. Une voie générale reste envisageable si le montage large bande est établi. |
| Antipollution à fenêtres multiples, dont les deux Antlia, le L-Quad et le SV260 | La catégorie autorise Gaia sous conditions | À vérifier individuellement. Les pics annoncés ou le nombre de fenêtres ne démontrent pas la fidélité des couleurs. |
| Filtre absent des métadonnées, inconnu, ambigu ou classé `multiband` | Sans précision, équilibrage intégré et Gaia bloqués | Garder le blocage. « Sans filtre » explicitement déclaré correspond à la large bande. |
| Hα/OIII bi-bande, HOO, SHO | Équilibrage des canaux possible, Gaia refusé | Conserver ces protections. Une composition n’est pas une réponse instrumentale. |
| Mono, image étirée, identité autre qu’OSC ou astrométrie absente | Gaia indisponible dans l’interface | Corriger le prérequis s’il est applicable. Le mono ne permet pas l’équilibrage RVB. |
| Lacune, bord manquant, signal d’un canal quasi nul, unités ou provenance incertaines | Certains CSV passent les contrôles de forme | Ne pas activer une nouvelle combinaison. Demander les données manquantes ou proposer une méthode déjà compatible. |

Sur les 33 fiches, **14 passent le seul critère de catégorie** de Gaia (7 UV/IR et 7 antipollution). Les 12 bi-bandes Hα/OIII et 7 multibandes n’y passent pas. Aucune des 33 ne contient une série de transmission réutilisable. Ces nombres décrivent le [catalogue](../../crates/hp-analyze/src/filter-catalogue.json), sans préjuger de la précision sur le ciel.

## Du bilan à la recette

1. **Empilement.** [reportFilterChoice](../../app/src/ui/stack-model.ts#L882) prend les choix du plan calculé en priorité. Le [transfert](../../app/src/main.ts#L1191) transmet une proposition commune au [projet natif](../../app/src-tauri/src/lib.rs#L281). Sans proposition, l’identification ordinaire reprend. Ouvrir le FITS seul ne transporte pas la fiche détaillée.
2. **Identité et réglages.** Le [choix explicite](../../app/src/ui/filter-model.ts#L240) préserve le mono, classe le bi-bande en `biband` et les autres choix couleur en `osc`. Le [moteur](../../app/src-tauri/src/project.rs#L1136) prend la catégorie de l’étape 4 si elle est fournie. Sinon il consulte le projet puis l’en-tête. Les anciens noms de composition ont un traitement spécifique. L’[interface](../../app/src/ui/step-panel.ts#L689) exige l’identité OSC. Le [contrôle natif](../../app/src-tauri/src/gaia.rs#L380) rejette une identité présente différente d’OSC, mais ne rejette pas son absence par ce seul contrôle.
3. **Équilibrage intégré.** Le [moteur couleur](../../crates/hp-process/src/color.rs#L198) ne multiplie aucune courbe de la fiche. Il mesure les rapports stellaires avec au moins six étoiles, ou le contraste des canaux en bande étroite. Une neutralisation du ciel seule est possible si le fond est mesurable et la catégorie résolue. La [correction](../../crates/hp-process/src/color.rs#L328) retire le fond, applique les gains et rétablit le fond propre à chaque canal ou celui du vert.
4. **Gaia sans profil.** [Appariement](../../app/src-tauri/src/gaia.rs#L66) à trois pixels, rejet des candidats multiples et des références déjà prises. La requête sélectionne G de 7 à 15. Le [blanc solaire](../../app/src-tauri/src/gaia_solar.rs) repose sur B−R = 1,005 mag dans le [catalogue GSPC](https://gaia.aip.de/metadata/gaiadr3/synthetic_photometry_gspc/). Régressions robustes des rapports logarithmiques rouge/vert et bleu/vert, dispersion contrôlée, au moins cinq références retenues, répartition autour du blanc, pente positive et gains entre 0,25 et 4.
5. **Gaia avec profil.** Le [lecteur XP](../../app/src-tauri/src/gaia_spectra.rs#L70) prend le flux de chaque spectre, sans propager son erreur. Le [calcul](../../app/src-tauri/src/gaia.rs#L73) compare les rapports synthétiques et observés en log₁₀, garde les écarts absolus sous 0,6 puis les écarts à la médiane jusqu’à 0,16 sur les deux axes. Au moins cinq références finales sont nécessaires après la détection initiale qui en exige six. Ces seuils rejettent des discordances. Ils ne mesurent pas la justesse physique du profil.
6. **Échec et rejeu.** Sur erreur Gaia hors annulation, [l’interface](../../app/src/main.ts#L1658) affiche le motif et revient à l’équilibrage intégré sans l’appliquer. La [recette Gaia](../../app/src-tauri/src/gaia.rs#L510) enregistre réglages, profil éventuel, méthode, gains, ciel, nombre d’étoiles et paramètres solaires éventuels. Le [laboratoire](../../app/src-tauri/src/laboratory/replay.rs#L39) réutilise gains et ciel sans requête Gaia. Une nouvelle prévisualisation peut recalculer la solution.

## Trois risques à traiter avant tout couplage

- **Transmission comptée deux fois.** Le [profil couleur](../../crates/hp-process/src/color_profile.rs) accepte `nm,r,v,b` et `nm,r,v,b,transmission`. Quatre colonnes deviennent cinq avec T = 1. Les canaux peuvent déjà décrire tout le montage. Même une cinquième colonne à 1 ne prouve rien sur le contenu des quatre premières. Aujourd’hui aucune courbe personnelle n’est ajoutée par le moteur. Pour une évolution, distinguer explicitement « montage complet », « réponse sans ce filtre » et « contenu inconnu ». Autoriser le produit uniquement dans le deuxième cas, après vérification des autres composants optiques.
- **Même révision, points différents.** Le [diagnostic](../../scripts/audit-gaia-filters.mjs) crée deux copies valides de même nom, identifiant et révision. À 500 nm, l’une transmet 90 %, l’autre 20 %. Le bilan propose la première, et l’ordre inverse change sa proposition. Les deux ont la même [clé de rappel du profil](../../app/src/ui/filter-profile.ts). C’est un risque de provenance avant même un éventuel produit spectral. Vérifier l’égalité des données effectives, des unités et de leurs conditions avant de retenir un profil commun. En cas d’écart, préserver les deux copies et demander une résolution.
- **Catégorie et réalité physique.** Le [formulaire](../../app/src/ui/color-form.ts#L195) permet de changer de catégorie et de rappeler un profil enregistré. Le moteur ne confronte pas systématiquement ce réglage à la fiche physique. Un changement de catégorie peut lever le blocage sur une image OSC. La sélection manuelle reste utile, mais elle n’apporte aucune preuve sur le spectre. Pour toute nouvelle voie, partager une même décision entre aperçu et calcul, expliquer les contradictions et faire confirmer les entrées avant l’exécution.

## Ce que mesure le calcul XP

La [distribution XP DR3](https://gaia.aip.de/metadata/gaiadr3/xp_sampled_mean_spectrum/) fournit un flux énergétique spectral en W·m⁻²·nm⁻¹ et ses erreurs. Les [343 échantillons](https://wiki.ivoa.net/internal/IVOA/InterOpOct2022Apps/tcxp.pdf#page=16) vont de 336 à 1 020 nm par pas de 2 nm. Pour chaque canal c, le moteur évalue la grandeur relative suivante.

```text
P_c(λ) = réponse_c(λ) × transmission(λ)
Q_c = Σ [a_i × λ_i × Fλ_i × P_c(λ_i)] / Σ [a_i × P_c(λ_i)]
m_c = −2,5 log10(Q_c)
```

Le facteur λ convertit l’énergie en nombre relatif de photons, à une constante commune près. Le pas est commun aux deux sommes. Les coefficients valent 1, avec ½ aux deux extrémités de la grille Gaia. Le dénominateur normalise chaque canal indépendamment. Un flux photonique constant donne donc trois valeurs identiques. Ce blanc diffère du blanc solaire de la voie générale. Une baisse uniforme de transmission s’annule dans ces rapports, mais diminue la lumière réellement reçue. Le calcul seul ne garantit donc pas un rapport signal/bruit suffisant.

Le CSV instrumental est limité à 64 Kio et 2 à 2 048 lignes croissantes dans le domaine, avec valeurs entre 0 et 1. Le moteur interpole séparément chaque colonne, met les poids à zéro hors des bornes du CSV et refuse les canaux de poids nul. L’interpolation du produit peut différer du produit des interpolations entre deux lignes. Une réponse strictement positive mais négligeable passe le contrôle.

La [courbe personnelle](../../crates/hp-analyze/src/filter_spectrum.rs) accepte jusqu’à 20 000 points, fractions ou pourcentages, avec une plage de longueurs d’onde beaucoup plus large. Le [repère de lacune](../../app/src/ui/filter-spectrum.ts#L142) de l’affichage vaut cinq fois le pas médian. C’est une aide visuelle. Pour calculer, convertir une seule fois les pourcentages, distinguer zéro mesuré et valeur manquante, contrôler le recouvrement par canal et refuser de combler un intervalle dont la contribution reste inconnue.

### Pas de 2 nm et résolution optique

L’[annexe B de l’étude de la collaboration Gaia](https://www.aanda.org/articles/aa/pdf/forth/aa43709-22.pdf#page=45) compare les spectres XP avec des spectres stellaires de résolution supérieure. À bande identique, elle recommande par prudence un rapport entre largeur de bande et largeur de la réponse instrumentale locale d’au moins **1,4** au voisinage des raies étudiées.

| Raie | Largeur instrumentale locale de l’étude | Largeur indicative après multiplication par 1,4 |
|---|---:|---:|
| Hα | 8,4 nm | 11,76 nm |
| Hβ | 12,6 nm | 17,64 nm |

Ces repères concernent les fenêtres effectives séparément. Ni leur somme ni la distance entre deux pics ne décrivent leur résolution. Ils ne constituent pas une garantie au-delà du seuil. Ne pas transposer les chiffres de Hβ à OIII, ni ceux de Hα à SII. Un continuum lisse peut donner de bons résultats sous le seuil. Une étoile ayant une forte absorption de Balmer peut se comporter autrement. Interpoler XP à 0,1 nm ne restaure aucune information spectrale perdue.

**Illustration analytique indépendante.** Prenons un continuum photonique plat avec une absorption gaussienne de largeur à mi-hauteur 1 nm et de profondeur 50 %, une bande gaussienne centrée de largeur W, puis un lissage gaussien d’aire unité de largeur L. Pour ces seules hypothèses, le signal moyen relatif vaut `S(L) = 1 − 0,5 / √(1 + W² + L²)`, largeurs exprimées numériquement en nm. À W = 5 et L = 8,4, le rapport `S(L)/S(0) − 1` atteint +5,23 % même avec une intégration exacte. Ce modèle pédagogique isole la perte de résolution. Il n’est ni la fonction instrumentale réelle de Gaia ni une mesure d’un filtre commercial.

## Mesures sur le moteur actuel

Le [banc Rust](../../crates/hp-process/examples/audit_gaia.rs) appelle réellement `ResponseProfile::from_csv`, `weights` et `magnitudes`. Les [résultats bruts](AUDIT-12.csv) sont synthétiques. Aucun profil commercial n’a été reconstitué.

- Caméra fictive à trois sensibilités triangulaires. Centres RVB de 626, 546 et 460 nm, distances du centre au premier zéro de 130, 140 et 100 nm. Trois continus photoniques proportionnels à `(λ/550)^p` avec p égal à −2, 0 ou 2. Le flux énergétique fourni au moteur est divisé par λ.
- Courbe large gaussienne centrée à 570 nm, FWHM de 220 nm. Seconde courbe égale à 1 moins une gaussienne de hauteur 0,95 centrée à 510 nm, FWHM de 42 nm. Pour les deux pics, maximum de deux gaussiennes de même largeur, l’une à 500,7 nm et l’autre décalée de 656,0 à 657,9 nm par pas de 0,1. Les profils complets donnent les valeurs sur tous les nœuds de la grille Gaia.
- Référence indépendante par intégration des fonctions complètes tous les 0,01 nm. Le doublement du pas à 0,02 nm modifie chaque rapport de moins de 0,00001 %. Les deux calculs normalisent chaque canal au même blanc photonique. Le banc vérifie aussi la neutralité du continuum plat.
- Mesure retenue pour chaque ligne — maximum de `100 × |rapport moteur / rapport de référence − 1|` sur R/V et B/V, les trois continus et les vingt décalages lorsqu’il y a deux pics. Il s’agit d’un écart de couleur synthétique avant ajustement des étoiles. Le maximum ne prédit pas l’erreur d’une acquisition particulière.

| Configuration | Écart maximal | Cause isolée ou simulée |
|---|---:|---|
| Bande large complète | 0,0022 % | Discrétisation |
| Encoche complète, transmission séparée | 0,0012 % | Discrétisation |
| Encoche déjà incluse dans les trois canaux | 0,0012 % | Même résultat avec les mêmes nœuds |
| Même encoche appliquée deux fois | 3,65 % | Produit répété, simulé pour une future combinaison |
| Échantillons entre 480 et 540 nm retirés, bornes conservées | 6,16 % | L’interpolation comble l’encoche |
| Bande large limitée à 480–700 nm | 9,67 % | Les ailes absentes sont traitées comme nulles |

| FWHM de chaque pic | 1 nm | 2 nm | 3 nm | 5 nm | 7 nm | 12 nm | 20 nm |
|---|---:|---:|---:|---:|---:|---:|---:|
| Écart maximal en % | 16,570294 | 1,041653 | 0,012645 | 0,003063 | 0,008453 | 0,011550 | 0,008887 |

**Lecture.** Sur les continus lisses testés, deux pics de 5 nm donnent un écart numérique d’environ 0,003 %. L’exemple analytique précédent montre pourquoi cela ne qualifie pas une bande Hα de 5 nm sur des étoiles à raies. Les deux expériences isolent des phénomènes différents. Leurs pourcentages ne s’additionnent pas. Aucun seuil universel de largeur ne découle de ce banc.

## Critères proposés pour la suite du ticket

Ces seuils sont des objectifs internes à valider avant activation. Ils ne représentent aucune garantie de Gaia.

1. **Qualité des entrées.** Exiger une réponse RVB documentée pour le montage, une transmission appliquée une seule fois et un domaine couvert sur chaque zone contributive. Si la part manquante ne peut pas être bornée avec une référence indépendante, classer le montage « à vérifier ». Contrôler les ailes, les fuites infrarouges, les conditions d’incidence et les différences de variante. Ne pas déduire une courbe d’une liste de raies ou de largeurs.
2. **Erreur numérique.** Viser au plus 0,5 % d’écart relatif sur chacun des deux rapports de canaux pour tous les spectres et décalages de référence. Un échec exclut la combinaison étudiée. La réussite sur continuums ne suffit pas pour autoriser les bandes étroites. Documenter séparément les écarts de discrétisation, de couverture et d’incertitude de mesure.
3. **Validation physique.** Comparer les mêmes réponses instrumentales appliquées à XP et à des spectres indépendants de résolution supérieure des mêmes étoiles. Inclure étoiles bleues à fortes raies de Balmer, solaires et rouges, avec des étoiles de validation distinctes de celles de l’ajustement. Par classe et par couleur, viser un biais médian absolu ≤ 0,01 mag et un 95ᵉ percentile des écarts absolus ≤ 0,03 mag. Consigner effectif, incertitude et rejets. En l’absence de données suffisantes, maintenir la restriction. Un bon ajustement sur les étoiles ayant servi au calcul ne valide pas les couleurs d’une nébuleuse en émission.
4. **Reproductibilité.** Figer les valeurs RVB et la transmission retenue ou son absence, leur unité, leur provenance, leurs empreintes de contenu, la version de méthode, le blanc, la grille, l’interpolation, les zones exclues, les références retenues et les gains. Le même résultat doit se rouvrir hors ligne sans rechercher le catalogue actuel. Exiger les mêmes pixels pour un ancien réglage rejoué sur le même moteur.
5. **Parcours.** Vérifier les conflits de fiches, le transfert natif, les profils historiques, les messages avant calcul et les solutions de repli en français et anglais. Une maquette validée précédera les changements d’interface.

**Suite recommandée.** Commencer par la comparaison des réponses effectives au transfert et la déclaration explicite du contenu des profils. Constituer ensuite un jeu de références indépendantes pour les profils large bande. Les modes à bande étroite restent hors des nouvelles combinaisons tant que leur exactitude n’est pas démontrée.

## Reproduire les contrôles

Depuis la racine du dépôt, sans requête au catalogue astronomique.

```sh
node --import ./app/tests/locale-fixture.mjs scripts/audit-gaia-filters.mjs
cargo run --locked -p hp-process --example audit_gaia
cargo test --locked -p hp-process --lib -- color:: color_profile::
cargo test --locked -p hellophotons --lib gaia
(cd app && node --import ./tests/locale-fixture.mjs --test tests/color-method.test.mjs tests/filter-choice.test.mjs tests/filter-project.test.mjs tests/filter-spectrum.test.mjs)
```

Bilan local du 30 décembre 2026 — 6 tests du moteur, 15 tests natifs ciblés et 24 tests d’interface réussis. La sélection native ignore par défaut quatre scénarios avec fichiers ou réseau. Le contrôle NGC 7023 a été lancé séparément sur la copie de diagnostic disponible. Il retrouve les 196 références et l’égalité exacte des pixels après réapplication des paramètres enregistrés.

```sh
HP_GAIA_IRIS=target/diagnostics/gaia-iris/iris.hellophotons cargo test --locked -p hellophotons --lib gaia::tests::iris_gaia_display -- --ignored --exact
```

Les deux scénarios Gaia en ligne et celui de l’ancien projet M51 à 69 mesures n’ont pas été relancés. Le contrôle NGC 7023 vérifie la reproductibilité du traitement existant. La validation externe des nouvelles combinaisons, l’essai sur le matériel de Luc et le parcours natif complet d’une future correction spectrale restent à faire. Aucune modification du moteur de traitement, des projets ni de l’interface dans cet audit.
