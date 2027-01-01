# Backlog — HelloPhotons

Légende : 🔴 haute · 🟠 moyenne · 🟢 basse

## Conception
- 🟠 Plugin externe StarNet (séparation des étoiles).
- 🟠 Nom du projet : HelloPhotons. Vérifier les marques proches dans les registres INPI et EUIPO avant la diffusion publique, notamment les logiciels photo Photon by Aftershoot et Photon Studio. Les résultats RDAP des domaines et les usages proches sont consignés dans le [dossier de diffusion](DISTRIBUTION.md#vérification-du-nom).

## Fonctionnel
- 🔴 Étirement GHS automatique : dichotomie sur un niveau médian avec cible, SP et b choisis selon l’objet ; point noir plafonné et seconde passe éventuelle. La pente droite et l’absence de second pic étaient des intentions initiales, pas des critères implémentés. Sources : documentation GHS, méthode proposée par Dave Payne et développée avec Mike Cranfield ; [détails et adaptations](REFERENCES-SCIENTIFIQUES.md#ghs) (documentation seulement, pas de code tiers). ✅ Validé (lot 3, 17/12/2026).
- 🔴 Architecture de plugins (internes et externes) — à poser dès le départ.
- 🔴 Pré-analyse de l'image et astrométrie au chargement. ✅ Pré-analyse et reconnaissance de l'objet par l'en-tête validées (lot 2, 17/12/2026). Astrométrie (résolution du champ) : plus tard.
- 🔴 Format XISF (PixInsight) : ouvrir et enregistrer des fichiers .xisf, en plus du FITS. Lecture : entiers 8/16/32 bits et flottants 32/64 bits, mono ou couleur, compression zlib, LZ4, Zstandard (avec ou sans brassage d'octets), mots-clés FITS. Écriture : flottants 32 bits, mots-clés FITS conservés. Codé à partir de la norme publique XISF 1.0 (demande du 17/12/2026). ✅ Codé le 17/12/2026 : lecture complète, écriture en flottants 32 bits non compressés, bouton « Enregistrer… ». Vérifié le 17/12/2026 sur le texte intégral de la norme (révision 2, octobre 2026), avec un test sur l’exemple officiel. **Validé** par Arnaud le 17/12/2026 : un fichier enregistré par l’appli s’ouvre bien dans PixInsight.
- ✅ Gradient intégré (lot 6), démo validée le 17/12/2026.
- 🔴 Plugin externe GraXpert (gradient, bruit).
- 🟢 Vignettage résiduel : étudier une correction par division avec une référence fiable, en dehors du moteur de gradient du lot 6.
- 🟠 Plugins externes RC Astro. NoiseXTerminator est intégré en option et vérifié sur macOS au lot 10. BlurXTerminator est intégré en mode « Correct Only » après le recadrage et vérifié sur macOS avec NGC 7000. StarXTerminator reste prévu au lot 13.5.
- ✅ Mini-wiki, source des infobulles, validé pour la V1 au lot 9. Les constellations et leur visibilité selon le lieu sont prévues au lot 19.
- 🟠 Écran d'accueil : au lancement, la zone centrale montre une belle image HD (5 NASA + 5 ESA, hémisphères nord et sud), une nouvelle à chaque démarrage, avec crédits, description et lien vers une fiche du mini-wiki sur l'objet (demande du 17/12/2026). ✅ Codé le 17/12/2026 : 10 images (licences vérifiées, voir `app/public/welcome/CREDITS.md`), fiche de l'objet au centre. Les fiches alimentent la rubrique « Objets » du mini-wiki depuis le lot 9.
- [Lot 10 · Réduire le bruit](lots/LOT-10.md) · le contrôle du lissage et la reprise du débruitage après la finition sont codés et vérifiés sur NGC 7000. Validation de la démo par Arnaud en attente.
- 🟢 Export : redimensionner pour le web, profils couleur autres que sRGB (Adobe RGB, Display P3), profil ICC intégré au JPEG et au TIFF.
- 🟢 Recadrage : réglage des seuils de détection des bords en options avancées, si des images réelles le demandent.
- 🟢 Recadrage : rotation fine en degrés (avec interpolation), recadrage centré sur l'objet grâce à l'astrométrie.
- 🟢 Icône de l'appli : piste « la galaxie » choisie le 17/12/2026. ✅ Formats macOS, Windows et Linux générés.
- 🟢 Lieu de l'utilisateur (pour dire si une constellation est visible chez lui).
- 🟢 Étoiles doubles (version ultérieure).
- 🟢 [Stacking (V2)](PLAN-STACKING.md).

## Pistes pour les versions suivantes de l’empilement

Idées reportées le 21 décembre 2026, hors première version de l’empilement.

- **Carte de couverture prévisionnelle.** Afficher après alignement le nombre de poses couvrant chaque zone du champ maximal pour repérer les bords moins couverts et anticiper le recadrage.
- **Graphe de traitement manipulable.** Étudier le déplacement libre des blocs et la création ou modification de liens à la souris. Conserver les contrôles de compatibilité et l’explication des conséquences d’un changement.

## Pédagogie
- 🔴 Fiche pédagogique par traitement (intuition → maths → pseudo-code → code → exercice).

## Cas d’usage — compléter la calibration après un premier calcul

Retour utilisateur transmis par Arnaud le 31/12/2026 :

> « j'ai ajouté des lights, ça a calculé, puis j'ai voulu ajouter mes darks et biais, mais un peu galère. Et ça a recalculé tout. J'aurais aimé pouvoir ajouter les masters au moment ou les sommes sont affichées. »

**Statut : parcours validé et intégré localement.** [Implémentation et vérifications](IMPLEMENTATION-REPRISE-CALIBRATION.md). Accès depuis le bilan, import incrémental, choix des groupes, préparation visuelle des masters et annonce du recalcul. Le premier résultat et les choix sont conservés. Le moteur actuel recalcule la géométrie et les projections du plan modifié ; le réemploi contrôlé des transformations reste une optimisation distincte. À la demande d’Arnaud, le gradient reste hors de ce parcours.

**Besoin.** Après avoir importé ses brutes (lights) et obtenu un premier résultat, l’utilisateur veut compléter sa calibration sans perdre son travail ni chercher comment revenir en arrière.

**Parcours retenu :**

1. Depuis le bilan de l’image empilée, accéder directement à l’ajout de masters de calibration ou de prises de darks, flats et bias (offsets) pour les préparer.
2. Vérifier les associations et la compatibilité avec les brutes ; expliquer ce qui sera utilisé et les éventuelles incompatibilités avant de lancer un calcul.
3. Annoncer les opérations à refaire et celles qui peuvent être conservées. Recalculer les seules opérations affectées lorsque leurs dépendances le permettent ; ne pas promettre de calibrer correctement une image déjà empilée en lui appliquant simplement les masters.
4. Lancer explicitement le recalcul et conserver le premier résultat pour pouvoir comparer ou revenir au résultat précédent.

**Critères de validation proposés :** sur une vraie série, partir des lights seules, obtenir un premier résultat, puis ajouter des masters existants ; refaire le parcours avec des darks et bias bruts. Vérifier que l’accès est trouvable depuis l’écran concerné, que les reprises annoncées correspondent aux calculs réalisés et que le premier résultat reste accessible. Inclure un master incompatible.

Références : [plan de l’empilement](PLAN-STACKING.md), [parcours unifié](PARCOURS-UNIFIE-2026-12-18.md). Maquette sur de vraies images et validation d’Arnaud avant toute modification d’écran.

**Proposition du 31/12/2026 :** [maquette 57 — ajouter des masters depuis les sommes](../mockups/57-ajouter-masters-depuis-sommes.html). Accès depuis le bilan, choix des groupes concernés, annonce des calculs à refaire et des choix conservés, cas incompatible. Photo issue du bilan réel IC 5070 ; masters et associations d’exemple, aucun calcul. Validation d’Arnaud attendue avant intégration. Le parcours proposé conserve la sélection à l’ajout, contrairement à l’import actuel qui relit toutes les sources et réinitialise cette sélection.

À la demande d’Arnaud, ajout d’un schéma du parcours complet : brutes et masters de calibration → calibration → alignement → empilement → master final vérifié. L’origine des masters se consulte dans le détail. Le schéma indique les étapes à refaire et le nombre de poses concernées selon la nuit choisie, tout en rappelant la conservation de la première somme.

**Révision visuelle validée par Arnaud :** le schéma abstrait de la maquette 57 est écarté. [Maquette 58 — stacking en images](../mockups/58-stacking-en-images.html) : piles de lights, darks, flats et bias, vues réelles d’AE Aurigae et d’un dark issues des maquettes 27/28, flats et bias explicitement illustrés. Calibration, alignement figuré et image empilée réelle rendent le parcours visible. Les lots se combinent en masters. Termes retenus : « image empilée », « Empilement 1 » et « Créer un nouvel empilement ». Intégration autorisée puis réalisée localement.

**Étude complémentaire :** [reprise après ajout de calibration](ETUDE-REPRISE-CALIBRATION-STACKING.md). Les pixels calibrés, dématricés et projetés des poses modifiées sont à refaire, puis l’intégration affectée. Les transformations géométriques pourraient être réutilisées après contrôle, séparément des gains et des poids ; cette optimisation n’est pas implémentée ni qualifiée. Deux tests natifs ciblés réussis. La maquette 58 montre désormais les lots bruts se combiner en masters, avec choix entre prises brutes et master existant ; les représentations de masters restent explicitement schématiques.

## Retour distinct — compréhension du gradient

Extrait du même retour utilisateur transmis le 31/12/2026 :

> « Pour le gradient aussi, j'ai eu quelques difficultés à comprendre. »

**Statut : conservé pour plus tard, hors de l’étude de l’empilement à la demande d’Arnaud.** La difficulté précise reste à identifier avant de choisir une évolution d’interface.

**Besoin à préciser :** comprendre ce qui est proposé, ce que montre l’aperçu et comment comparer puis appliquer la correction. Faire expliquer par l’utilisateur l’effet de la proposition et la différence entre aperçu et résultat appliqué.

Référence : [fiche du gradient](fiches/06-retirer-le-gradient.md).

## À vérifier
- 🟠 Revoir les conditions de diffusion des images et des outils externes (GraXpert et RC Astro) avant diffusion publique. Vérifier les conditions d’autorisation de l’ESA pour l’usage commercial de Gaia et obtenir un avis juridique avant toute commercialisation. [Dossier de diffusion](DISTRIBUTION.md#images-et-données-astronomiques)

## Réduire l’excès de vert après l’étirement

- Traitement, suggestion et réglage manuel implémentés. Le parcours macOS a vérifié la suggestion sur une image de synthèse, le comparateur, le retour à 0 %, le cas monochrome et l’absence de suggestion en bi-bande. Démo sur des images réelles à valider.
- Après avoir appliqué ou réappliqué l’étirement, analyser l’image obtenue. Chercher un excès de vert par rapport au rouge et au bleu dans plusieurs zones de fond de ciel fiables et dispersées. Une région isolée ou un fond mal échantillonné ne suffit pas à déclencher la suggestion.
- Si l’excès est net en couleur naturelle, afficher « Dominante verte détectée » et proposer « Réduire l’excès de vert » près de l’image, même si le panneau a déjà avancé à l’étape suivante. C’est une suggestion. La correction est appliquée après validation de l’utilisateur.
- En l’absence de suggestion, garder le réglage dans **Étirer → Options avancées**, après l’étirement. Intensité ajustable, luminosité préservée et aperçu comparant l’image étirée avant et après correction. À 0 %, l’image est identique.
- En bande étroite ou avec des couleurs assignées, garder le réglage sur demande. Le vert ou le cyan peut faire partie du rendu recherché. Sur une image monochrome, masquer l’option. [Réduction du bruit vert dans Siril](https://siril.readthedocs.io/en/stable/processing/colors.html#remove-green-noise) · [Guide des palettes dans Siril](https://siril.org/fr/tutorials/rgb_composition/)
- Vérifier sur une dominante diffuse, un témoin sans dominante, une structure verte ou cyan localisée et un champ avec peu de fond fiable. Le seuil initial exige un excès dans au moins trois quarts du champ et sur deux tiers des mesures de fond retenues. À confronter aux images de la démo.
