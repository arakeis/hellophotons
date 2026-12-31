# Planétaire V2 — P1 · Ouvrir et inspecter

31 décembre 2026 · Branche `planetary` · [Plan V2](PLAN-PLANETAIRE-V2.md) · [Critères de P0](PLAN-PLANETAIRE-V2-P0.md)

Arnaud a validé le parcours P0.4. Le premier lot P1 raccorde F22, F23 et F24 pour les captures SER. Le menu Fichier et le panneau de chargement proposent « Inspecter une vidéo planétaire… ». L’inspection se fait en lecture seule et ne remplace pas le projet en cours. L’action d’empilement viendra en P2.

## Ce que couvre le premier lot

- [Lecteur Rust](../crates/hp-planetary/src/video/ser.rs) indépendant de Tauri. Mono 8 et 16 bits, Bayer RGGB et GRBG 8 bits, BGR 8 bits par canal. Limite de 64 Mio par image brute. Les autres variantes sont refusées. Validation de la table des temps par blocs de 8 Kio, accès direct à une seule image à la fois. Si la dernière image manque ou est incomplète, l’interface demande confirmation avant de lire les images entières.
- [Aperçus](../crates/hp-planetary/src/inspect.rs) en RVB 8 bits, sans balance automatique, avec interpolation bilinéaire pour le Bayer. Les images du moteur gardent tous leurs octets. En mono 16 bits, le rendu utilise l’octet fort. Le volet de détails permet d’inverser l’interprétation du drapeau sans changer la vidéo. La convention initiale suit les [usages documentés par Siril](https://siril.readthedocs.io/en/stable/file-formats/SER.html#specification-issue-with-endianness).
- [Commandes natives](../app/src-tauri/src/planetary.rs) et [contrôleur](../app/src/ui/planetary/controller.ts). Une seule capture active, identifiée par un UUID. Cette première réalisation simplifie les échanges prévus en P0. L’inspection renvoie les métadonnées. Une demande par position renvoie ensemble les huit octets de l’heure et le PNG. Aucun cache de jetons d’aperçu. Le contrôleur ne garde que la dernière position demandée, prioritaire sur les vignettes. Fermeture par identifiant, sans effet sur une nouvelle séance.
- Horodatage UTC affiché à la milliseconde, ticks conservés sans arrondi, heure UTC d’en-tête séparée. Quand la table est absente, partielle ou incohérente, l’heure par image reste inconnue.

## Contrôles sur le Mac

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

## Suite de P1

Compléter l’identification caméra et filtre, les corrections de temps et leur provenance, puis les contrôles de mémoire sur de très grands fichiers. Vérifier les autres plateformes. La qualification des variantes non couvertes, l’empilement et la création du projet de finition restent ouverts.
