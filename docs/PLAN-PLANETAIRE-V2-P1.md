# Planétaire V2 — P1 · Ouvrir et inspecter

31 décembre 2026 · **P1 validé sur Mac pour les variantes SER retenues** · [Plan V2](PLAN-PLANETAIRE-V2.md) · [Critères de P0](PLAN-PLANETAIRE-V2-P0.md)

Arnaud a validé le parcours P0.4. Le premier lot P1 raccorde F22, F23 et F24 pour les captures SER. Le menu Fichier et le panneau de chargement proposent « Inspecter une vidéo planétaire… ». L’inspection se fait en lecture seule et ne remplace pas le projet en cours. L’action d’empilement viendra en P2.

## Ce que couvre le premier lot

- [Lecteur Rust](../crates/hp-planetary/src/video/ser.rs) indépendant de Tauri. Mono et Bayer RGGB 8 ou 16 bits, Bayer GRBG 8 bits, BGR 8 ou 16 bits par canal et RGB 16 bits par canal. Limite de 64 Mio par image brute. Les autres variantes sont refusées. Validation de la table des temps par blocs de 8 Kio, accès direct à une seule image à la fois. Si la dernière image manque ou est incomplète, l’interface demande confirmation avant de lire les images entières.
- [Aperçus](../crates/hp-planetary/src/inspect.rs) en RVB 8 bits, sans balance automatique, avec interpolation bilinéaire pour le Bayer. Les images du moteur gardent tous leurs octets. En 16 bits, l’aperçu utilise l’octet fort après interpolation éventuelle. Le calcul de la pile conserve les bits de poids faible. Le volet de détails permet d’inverser l’interprétation du drapeau sans changer la vidéo. La convention initiale suit les [usages documentés par Siril](https://siril.readthedocs.io/en/stable/file-formats/SER.html#specification-issue-with-endianness).
- [Commandes natives](../app/src-tauri/src/planetary.rs) et [contrôleur](../app/src/ui/planetary/controller.ts). Une seule capture active, identifiée par un UUID. Cette première réalisation simplifie les échanges prévus en P0. L’inspection renvoie les métadonnées. Une demande par position renvoie ensemble les huit octets de l’heure et le PNG. Pour le suivi automatique, deux coordonnées flottantes de quatre octets précèdent le PNG après l’heure. En lecture manuelle, le contrôleur donne la priorité à la dernière position demandée. Fermeture par identifiant, sans effet sur une nouvelle séance.
- Horodatage UTC affiché à la milliseconde, ticks conservés sans arrondi, heure UTC d’en-tête séparée. Quand la table est absente, partielle ou incohérente, l’heure par image reste inconnue.

## Extension couleur 16 bits du 1er janvier 2027

Les captures de la ZWO ASI290MC ont permis de vérifier trois variantes supplémentaires. Avec une profondeur de 16 bits, le code SER 8 désigne une mosaïque RGGB (deux octets par pixel), le code 100 un triplet RGB et le code 101 un triplet BGR (six octets par pixel). Seule la mosaïque nécessite un dématriçage. Le choix de l’ordre des octets concerne chaque échantillon, indépendamment de l’ordre des canaux.

Les essais locaux utilisent 48 images consécutives par variante, avec les dates d’origine. Pour chaque extrait, le moteur a effectué le classement, le calcul des six taux et l’empilement local pondéré de 12 images. Les fichiers restent hors Git. Ces vérifications sur Mac sont postérieures à la [qualification P5 sur quatre cibles](PLAN-PLANETAIRE-V2-P5.md).

## Contrôles du premier lot sur le Mac

Sept tests Rust, dont deux sur le corpus P0 hors Git. Empreintes du flux brut des sept SER courts conformes au [manifeste](PLAN-PLANETAIRE-V2-SER.json), rampes de 65 536 valeurs dans les deux ordres, trois planètes et cinq variantes structurelles. Compilation native et interface, Clippy strict sur le moteur et l’adaptateur, 288 tests d’interface.

Le scénario Tauri `HP_UI_CONTRACT=planetary` contrôle les positions initiale, médiane, finale, puis le retour au début. Il vérifie le décodage des miniatures, la mise en page des métadonnées, les requêtes rapprochées et la confirmation de récupération. Douze cas sur le corpus local, dont les tables partielles et la dernière image tronquée. Les rapports et la capture de fenêtre restent dans `target/diagnostics/planetary-p1/`.

```sh
cargo test -p hp-planetary -- --include-ignored
(cd app && npm test && npm run build)
cargo build -p hellophotons
HP_AUTOTEST="$PWD/target/diagnostics/planetary-p1/jupiter.json" \
HP_UI_CONTRACT=planetary HP_FILE="$PWD/target/diagnostics/planetary-p0/jupiter-robin-1200.ser" \
"${CARGO_TARGET_DIR:-target}/debug/hellophotons"
```

Sur le Mac M1 Pro 32 Gio, compilation de développement optimisée, une exécution à chaud par extrait de 1 200 images. Temps de la demande à la fin du décodage de l’aperçu dans la fenêtre, hors sélecteur. Le premier aperçu a pris 65 ms pour Jupiter, 90 ms pour Saturne et 38 ms pour Mars. Le 95ᵉ percentile de 40 sauts par vidéo a atteint respectivement 36, 37 et 25 ms. Les mesures incluent le sondage du test toutes les 10 ms. Elles ne couvrent pas les performances sur stockage froid.

Le test sur corpus suppose les acquisitions P0 présentes et le dossier de rapport créé. Sans le corpus, lancer simplement `cargo test -p hp-planetary`.

## Lecture AVI reportée (F04)

La lecture des AVI non compressés est reportée sans phase fixée. La commande « Inspecter une vidéo planétaire… » reste active pour les SER. Il n’existe pas de bouton AVI dédié à griser.

Conserver [AVI-01](PLAN-PLANETAIRE-V2-P0.md#cas-avi-et-fichiers-incomplets) pour vérifier plus tard la navigation dans les 620 positions du fichier I420, dont 418 images et 202 positions vides.

## Deuxième lot · Renseignements et provenance des temps

Le volet de détails affiche maintenant la caméra déclarée, l’observateur, l’instrument, l’UTC d’en-tête et l’heure locale d’en-tête, cette dernière sans fuseau supposé. L’heure de l’image provient uniquement d’une table UTC complète et ordonnée. Sa valeur brute en ticks et son affichage UTC restent consultables après correction.

L’utilisateur peut renseigner la caméra et le filtre, et ajouter un décalage signé aux heures des images. Aucun filtre n’est déduit du nom de fichier. Chaque modification exige un motif et conserve `field`, `original`, `value` et `reason`, conformément au contrat P0. Le décalage se saisit en secondes avec au plus sept décimales, point ou virgule, puis se convertit exactement en ticks entiers. Sans table UTC fiable, le décalage est désactivé et les heures restent inconnues. Le lecteur transmet les deux bornes de la table après validation de son ordre strict. Le formulaire refuse tout décalage qui ferait sortir une image des années 1 à 9999 et conserve les derniers réglages valides. Le bouton de rétablissement retire toutes ces modifications.

Les corrections restent en mémoire pendant l’inspection. Elles sont conservées lors de l’enregistrement d’une [séance P2](PLAN-PLANETAIRE-V2-P2.md). Le SER et le projet de traitement courant ne sont pas modifiés.

## Vérifications du lecteur et des ressources

Compilation TypeScript/Vite et 291 tests d’interface réussis, dont le formulaire en français et en anglais. Les six tests synthétiques et les deux tests Rust sur le corpus P0 passent sur le Mac M1 Pro en arm64 et en x86-64 sous Rosetta. Le contrôle couvre notamment une rupture d’ordre entre deux blocs de 1 024 dates. Sur les sept SER courts, les empreintes des pixels, les 21 échantillons centraux, les UTC d’en-tête et les bornes disponibles concordent avec le manifeste. La bibliothèque Rust compile pour Windows x64 (MSVC) et Linux x64 (GNU) et les tests passent le contrôle de types pour ces deux cibles. L’exécution native sur ces deux systèmes reste à vérifier.

La [sonde Rust](../crates/hp-planetary/examples/inspect_ser.rs) lit et rend 43 aperçus par fichier, de côté maximal 1 280 px. Elle teste aussi le rejet de la position suivant la dernière image. La mémoire résidente maximale du processus, hors Tauri, a atteint 4,06 Mio pour Jupiter, 4,80 Mio pour Saturne et 2,64 Mio pour Mars. Le maximum sur les sept SER courts a été de 10,56 Mio.

Le [contrôle des grands SER](../tools/planetary-p1/check_large.py) crée successivement deux fichiers temporaires sur APFS. Chacun représente 64 Gio de pixels, soit deux fois la RAM du Mac. Chaque accès vérifie l’indice, un octet témoin et l’heure exacte. Les fichiers sont clairsemés. Ces essais couvrent les offsets au-delà de 4 Gio et la mémoire du lecteur, sans mesurer le débit d’un disque rempli de données réelles.

| Images mono 8 bits | Taille brute par image | Pic résident | Budget P0 |
|---|---:|---:|---:|
| 65 536 de 1 024 × 1 024 | 1 Mio | 7,69 Mio | < 128 Mio |
| 1 024 de 8 192 × 8 192 | 64 Mio | 70,34 Mio | < 128 Mio |

Les commandes suivantes se lancent depuis la racine du dépôt, avec le dossier de compilation sur APFS.

```sh
cargo build -p hp-planetary --example inspect_ser
python3 tools/planetary-p1/check_large.py "${CARGO_TARGET_DIR:-target}/debug/examples/inspect_ser"
```

## Validation finale dans Tauri

Sur le Mac M1 Pro 32 Gio, les 21 cas ont donné le résultat attendu dans la fenêtre en français. Les 19 ouvertures couvrent dix acquisitions réelles, les deux rampes 16 bits, quatre variantes EDGE-01, une table aux deux dernières dates identiques et les deux SER de 64 Gio. La vidéo tronquée exige une confirmation avant de montrer ses sept images entières. L’en-tête tronqué et une mosaïque non prise en charge (identifiant 10) déclenchent chacun le message de refus prévu.

Le [scénario Tauri](../app/src/ui/planetary/autotest.ts) ouvre le volet, vérifie le refus sans motif, applique les modifications de caméra et de filtre et teste un décalage de −1,125 s quand les dates sont fiables. Il contrôle ensuite les heures brutes et corrigées en fin et en début de vidéo, puis le rétablissement des valeurs initiales. Les indices, dimensions et ticks des quatre aperçus de chaque rapport ont été comparés directement aux fichiers.

| Extrait de 1 200 images | Premier aperçu, premier passage | Navigation p95, premier passage | Premier aperçu à chaud | Navigation p95 à chaud |
|---|---:|---:|---:|---:|
| Jupiter | 67 ms | 180 ms | 60 ms | 37 ms |
| Saturne | 2 478 ms | 156 ms | 72 ms | 37 ms |
| Mars | 54 ms | 25 ms | 44 ms | 24 ms |

Chaque p95 correspond à la 38ᵉ durée sur 40 sauts triés. Le premier passage sur carte SD s’est fait sans maîtrise de l’état du cache. Pour le passage à chaud, chaque extrait a été lu séquentiellement avant le lancement de Tauri, sans copie sur disque. Les trois extraits respectent alors les [cibles P0](planetary-p0/references.md) de 1 s pour le premier aperçu et de 100 ms pour le p95. Les ralentissements du premier passage restent à caractériser sur stockage froid. Les mesures de mémoire ci-dessus concernent le lecteur seul.

Le périmètre SER de P1 permet d’engager P2. Les essais natifs Windows et Linux, le stockage froid et les performances sur de longues captures réelles restent à qualifier avant diffusion. Les variantes SER sans référence restent refusées. L’empilement relève de P2 et le projet de finition de P3.
