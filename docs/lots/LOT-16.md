# Lot 16 · Étalonner les couleurs avec Gaia

> Implémenté et vérifié avec Gaia DR3.

## État de la livraison

La requête est limitée par l’index HEALPix des identifiants Gaia. Les réponses sont triées par magnitude G puis par identifiant avant de retenir les 10 000 premières entrées. L’étalonnage est réservé aux images couleur linéaires à large bande. L’aperçu et le résultat appliqué affichent un graphique B − R des références retenues. Dans l’onglet « Étoiles de référence », le survol montre les couleurs mesurée et Gaia de l’étoile.

Après résolution du champ, l’étape Couleurs sélectionne Gaia par défaut sur les images compatibles. Si l’étalonnage échoue, l’équilibrage intégré est proposé avec la raison affichée. L’utilisateur garde la main sur l’application du traitement.

## Cache des références par champ · 24 décembre 2026

Les réponses du catalogue Gaia sont maintenant conservées sur disque, avec un plafond global de **128 Mio** (134 217 728 octets de contenu). Le cache se remplit à la demande : aucun catalogue complet n'est téléchargé. Les champs les moins récemment utilisés sont supprimés pour libérer la place, y compris celle de l'écriture temporaire. Une entrée est limitée à 4 Mio, largement au-dessus d'une réponse habituelle de 10 000 références.

La clé correspond à la requête exacte : zone céleste, sélection et type de photométrie. Un champ différent ou une requête spectrale ne réutilise pas les magnitudes B/V/R d'un autre champ. Les coordonnées célestes et la réponse CSV sont conservées sans transformation ; les positions en pixels sont recalculées avec l'astrométrie de l'image courante. Deux cadrages proches mais donnant des requêtes différentes restent deux entrées distinctes. Les réglages de couleur, les mesures des étoiles et les gains sont toujours calculés normalement.

L'étalonnage courant peut relire ces références sans réseau, y compris après redémarrage. Le mode avec profil spectral conserve aussi sa liste de références, mais les fichiers de spectres XP ne sont pas inclus dans ce cache et nécessitent encore un téléchargement. Les données Gaia DR3 sont figées ; le cache n'impose donc pas d'expiration périodique ni de rafraîchissement réseau à la lecture.

Le dossier est `gaia-fields-v1` dans le cache utilisateur de l'application fourni par Tauri, soit `~/Library/Caches/fr.boostedminds.hellophotons/gaia-fields-v1` sur macOS. Il peut être supprimé, application fermée, sans toucher aux projets. Les erreurs HTTP, réponses incomplètes et réponses vides ne sont pas conservées. Les entrées tronquées ou altérées sont ignorées et remplacées après une requête réussie. Écriture atomique et verrou de fichier protègent deux instances éventuelles. Un dossier indisponible ou occupé laisse l'étalonnage continuer en ligne.

Vérifications automatisées : requête HTTP locale puis relecture serveur arrêté, réponse et projection identiques, reprojection sur une autre astrométrie, éviction selon la dernière utilisation, plafond, corruption, panne de stockage, réponses HTTP invalides et protection entre instances. Les calculs de couleur et l'annulation réseau restent couverts par les tests Gaia existants. Aucun écran modifié, aucune installation implicite.

Résultat sur le Mac : `cargo test --locked -p hellophotons --lib`, **95 réussis, 23 ignorés** (scénarios réels et outils externes à lancer explicitement). Neuf nouveaux tests couvrent le cache et sa frontière réseau. Formatage ciblé et contrôle des espaces réussis. `cargo clippy --locked -p hellophotons --lib --tests --no-deps -- -D warnings` reste bloqué par quatre diagnostics préexistants : nombre d'arguments de `render_noise_ipc` et `run_step_ipc`, `then` dans le comparateur de `lib.rs`, fonctions après le module de tests de `native_message.rs`. Aucun diagnostic ne vise le cache ; ces travaux antérieurs sont conservés.

## Affichage après étalonnage · 22 décembre 2026

Sur NGC 7023 (148 poses, 196 références), le ciel d’origine était plus haut en bleu. Les trois courbes d’écran de l’entrée affichaient le fond neutralisé à 45, 44 et 0 sur 255. Le point noir du bleu masquait donc une partie du signal.

« Avant » garde le rendu du gradient. « Après » reprend la courbe existante du vert pour les trois canaux, sans recalculer la luminosité. Le vert sert de référence aux gains et à la neutralisation. Cette règle vaut pour Gaia et l’équilibrage intégré, dès l’aperçu puis pour les résultats linéaires suivants. À la réouverture, les anciennes courbes séparées sont liées uniquement sur les résultats linéaires déjà étalonnés. Les pixels, les gains et les anciens JPEG de la recette restent intacts.

Le test ci-dessous vérifie le fond à 44, 44 et 44 à l’écran, la concordance de l’aperçu avec le projet rouvert et l’identité des pixels avec le calcul des 196 références enregistrées.

```bash
HP_GAIA_IRIS=/chemin/copie-iris.hellophotons cargo test --release -p hellophotons --lib iris_gaia_display -- --ignored
```

## Révision du 21 décembre 2026 · blanc solaire

Sur M51, la première version traitait des écarts de magnitudes entre bandes comme des rapports RVB directement affichables. Elle imposait également une pente unitaire au rapport B − R. La recette enregistrait bien Gaia mais le formulaire perdait la méthode après application. Le sélecteur et les légendes du comparateur lisent maintenant la dernière action Couleurs, indépendamment des paramètres modifiables.

Sans profil importé, le point blanc choisi correspond à B − R = 0,653 + 0,352 = 1,005 mag dans le système Johnson–Cousins ([Ramírez et al., 2012](https://doi.org/10.1088/0004-637X/752/1/5)). On pose x = (B − R) du catalogue moins 1,005. Pour chaque canal C rouge ou bleu, on ajuste log10(flux C / flux vert) = a + b x. La pente est la médiane des pentes par paires séparées d’au moins 0,1 mag et l’ordonnée à l’origine est la médiane des valeurs corrigées de la pente. On rejette les résidus atypiques sur les deux canaux puis on refait les ajustements. Chaque gain vaut 10 à la puissance −a. Le vert garde un gain de 1. Le graphique montre la relation B − R déduite des deux ajustements.

Au moins cinq références et une dispersion de couleur suffisante sont nécessaires. De chaque côté de la couleur solaire, il faut au moins deux références, avec une tolérance de 0,1 mag. Un ajustement inversé ou des gains hors de [0,25 · 4] conduisent à proposer l’équilibrage intégré. Il s’agit d’un blanc de rendu sur les étoiles du champ. La couleur absolue de chaque objet étendu ne peut pas être déduite de ce seul contrôle.

La recette Gaia version 2 enregistre le blanc et la pente dans `gaiaSolar` ainsi que les gains et le fond. Le laboratoire conserve les gains des anciennes recettes. À la réouverture d’une étape 4 modifiable, « Prévisualiser le blanc solaire » permet de réutiliser les anciens couples étoile/catalogue et de repartir de l’image avant étalonnage. L’ancien résultat reste en place jusqu’à l’application. Les profils spectraux XP conservent leur calcul spécifique. Les instantanés Float32 internes des projets conservent maintenant aussi les valeurs finies hors de [0, 1] à la lecture. L’import XISF externe reste inchangé.

**Contrôle M51** sur une copie de la séance du 21 décembre. Le moteur retrouve exactement l’ancien résultat à partir de la source GraXpert et des gains enregistrés. La nouvelle régression conserve 68 des 69 références et mesure une pente B − R de 0,521. Gains rouge, vert et bleu de 1,0723, 1 et 0,9630. Le rapport R/B médian sur les 26 références à moins de 0,1 mag de la couleur solaire vaut 0,992. Dans l’anneau de rayons 65 à 200 px autour de (1480, 1500), après soustraction du fond médian au-delà de 900 px, le rapport des signaux médians R/B vaut 0,970 en entrée, 2,905 avec l’ancienne correction et 1,080 avec la nouvelle. Ce contrôle utilise les références de la séance, sans nouvelle requête à Gaia.

```bash
HP_GAIA_PROJECT=/chemin/copie-M51.hellophotons cargo test -p hellophotons --lib solar_ -- --include-ignored --nocapture
HP_UI_GAIA=1 HP_FILE=/chemin/copie-M51.hellophotons HP_AUTOTEST=/chemin/controle.json /Applications/HelloPhotons.app/Contents/MacOS/hellophotons
```

## But

Étalonner les couleurs en comparant **chaque étoile de l'image à sa vraie couleur**, mesurée par le satellite **Gaia** de l'ESA.
C'est la méthode « Étalonnage avec Gaia » du mockup 4, qui devient la méthode par défaut quand l'astrométrie a réussi.

## L'idée

- Grâce à l'astrométrie (lot 15), on sait quelle étoile du catalogue est quelle étoile de l'image.
- Gaia a mesuré la couleur de chaque étoile, sans atmosphère.
- Pour chaque étoile, on compare la couleur mesurée par ta caméra à la couleur attendue. On en déduit les facteurs qui corrigent la caméra et les filtres.
- C'est plus juste que le lot 7, qui supposait que les étoiles sont blanches en moyenne.

## Ce que tu verras à la démo

1. Étape 4 : méthode **Étalonnage avec Gaia** sélectionnée, action « Étalonner les couleurs ». L’« Équilibrage des couleurs » reste disponible.
2. Onglet **Étoiles de référence** : les étoiles retenues sont entourées et leur couleur mesurée et Gaia apparaît au survol.
3. Le graphique compare les indices B − R avant correction. La droite montre la réponse mesurée de la caméra en fonction de la couleur du catalogue.
4. Options avancées : nom de la caméra lu dans l’en-tête, type de filtre et **Profil spectral Gaia** importable.
5. L'historique note « Couleurs étalonnées (Gaia, 312 étoiles) ».

## Ce qui est construit
- L’archive Gaia DR3 fournit les magnitudes synthétiques B/V/R du champ dans le système Johnson-Kron-Cousins. Elles servent d’approximation des bandes de la caméra. [Catalogue de photométrie synthétique Gaia DR3](https://gaia.aip.de/metadata/gaiadr3/synthetic_photometry_gspc/)
- Les gains rouge et bleu par rapport au vert viennent de la régression au blanc solaire décrite plus haut pour la référence générale, ou de la médiane des écarts logarithmiques pour les profils spectraux.
- L’aperçu et l’application utilisent le même réglage de neutralisation du fond et le même filtre. Le résultat de l’aperçu est réutilisé si l’image, la solution astrométrique et ces réglages correspondent.

## Profil spectral par caméra et filtre

Le CSV utilise les colonnes `nm,r,v,b`, avec `transmission` en option pour un filtre externe. Les longueurs d’onde sont croissantes entre 336 et 1 020 nm. Les réponses et la transmission sont comprises entre 0 et 1. Le profil est mémorisé par caméra et filtre lorsque la caméra est renseignée dans l’en-tête. Le projet enregistre les courbes utilisées dans la recette, ce qui permet de le rouvrir sans le CSV.

HelloPhotons apparie d’abord les étoiles mesurées aux références Gaia qui disposent de spectres. Il télécharge les fichiers de l’archive publique qui contiennent le plus d’étoiles appariées, avec une limite de 96 Mio par calcul, puis extrait les spectres utiles. Les courbes de réponse et de transmission sont interpolées sur la grille Gaia de 2 nm. Le moteur convertit les flux d’énergie en flux de photons, les intègre sur les trois bandes et normalise chaque bande pour qu’une densité photonique constante donne un résultat neutre. L’absence de profil utilise la référence générale B/V/R. [Spectres échantillonnés Gaia DR3](https://gea.esac.esa.int/archive/documentation/GDR3/Gaia_archive/chap_datamodel/sec_dm_spectroscopic_tables/ssec_dm_xp_sampled_mean_spectrum.html) · [Archive publique des spectres](https://cdn.gea.esac.esa.int/?prefix=Gaia/gdr3/Spectroscopy/xp_sampled_mean_spectrum/)

Le FITS M8 de l’essai indique « LP » pour le filtre et son en-tête ne renseigne pas `INSTRUME`. Il sert à vérifier le parcours et les deux sources de données. Le profil synthétique du test ne caractérise pas le matériel qui a produit ce FITS.

## Hors du lot
- Étalonnage absolu du flux (photométrie scientifique) : hors du but de l'appli.

## Comment on vérifie
- Image de synthèse construite avec des étoiles Gaia et une dominante connue : facteurs retrouvés à 1 % près.
- Contrôle historique de la version 1 sur M8. Sur le même FITS couleur de M8, les deux traitements ont été calculés depuis l’image linéaire de départ. Deux requêtes successives ont retenu les mêmes 150 étoiles et produit les mêmes gains. Sur ces étoiles utilisées pour l’étalonnage, l’écart médian absolu de l’indice B − R à la référence Gaia était de 0,498 mag avec l’équilibrage intégré et de 0,144 mag avec Gaia. L’aperçu et l’image appliquée ont produit des pixels RGBA identiques sur le rendu de test de 400 × 640 pixels.
- Le scénario Chromium vérifie la sélection par défaut, le repli explicite lorsque Gaia est simulé inaccessible, le cas sans astrométrie, le changement de méthode au clavier et l’exclusion des filtres à bande étroite.
- Le parcours spectral a intégré 42 spectres Gaia sur M8 et retenu 27 étoiles après contrôle des mesures. Le test Chromium couvre l’import, le refus d’un fichier invalide, le retrait et le rappel du profil, ainsi que l’usage du même profil dans l’aperçu et l’application simulés. Un test Rust enregistre et rouvre un projet sans son CSV et vérifie que la recette restitue les courbes du profil.

Le test réel utilise le FITS linéaire et le fichier de solution TAN correspondant.

```bash
HP_REAL_GAIA=/chemin/image.fits HP_REAL_WCS=/chemin/image.wcs \
  cargo test -p hellophotons --lib real_gaia_ -- --ignored --nocapture
```

## Fiche pédagogique du lot
[Étalonner les couleurs avec Gaia](../../app/wiki/parcours/etalonner-avec-gaia.md)

## Ce qu'il me faut
Rien, si l'astrométrie du lot 15 marche sur tes images.

## Taille
M.
