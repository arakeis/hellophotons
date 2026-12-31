# Planétaire V2 — P5 · Qualification et préparation des paquets

31 décembre 2026 · [Plan V2](PLAN-PLANETAIRE-V2.md) · [Notes de version provisoires](NOTES-PLANETAIRE-V2.md)

**P5 en cours.** La référence est le moteur CPU. Les résultats ci-dessous concernent le Mac testé. Les fenêtres et les paquets Windows, Linux et Mac Intel restent à qualifier. La version technique reste 0.3.5 pendant ces essais locaux. Aucun tag ni canal de mise à jour V2.

## Ce qui a été vérifié sur les images

Les [trois extraits P0](PLAN-PLANETAIRE-V2-P0.md) contiennent chacun 1 200 images SER RGGB 8 bits. Les 1 200 images ont été classées dans chaque cas. Pour comparer à réglage constant, la pile finale utilise les 300 meilleures avec alignement local et pondération. Ce choix de banc ne constitue pas un conseil sur les réglages.

| Objet et caméra déclarée | Pixels | Vidéo | Projet P3 autonome | Netteté à 25 % | Baisse du grain à 25 % |
|---|---:|---:|---:|---:|---:|
| Jupiter · AA26CTEC | 640 × 480 | 351,57 Mio | 4,92 Mio | 97,4 % | 55,1 % |
| Saturne · ZWO ASI183MC | 640 × 640 | 468,76 Mio | 6,49 Mio | 97,6 % | 55,3 % |
| Mars · ZWO ASI678MC | 352 × 352 | 141,81 Mio | 2,13 Mio | 98,9 % | 58,9 % |

La [comparaison P2](PLAN-PLANETAIRE-V2-P2.md) estime la netteté par rapport au meilleur des six essais et le grain par rapport à l’essai à 5 %. Les deux mesures portent sur la zone centrale des aperçus alignés globalement. Elles ne démontrent pas à elles seules la présence d’un détail. Sur Mars, l’alignement local n’a pas amélioré la mesure indépendante de P2. Vérifier les deux moitiés en [finition P3](PLAN-PLANETAIRE-V2-P3.md). Les tailles de projet proviennent des fichiers sauvegardés par le scénario natif P3, hors séance et exports. Le projet embarque la pile, sa provenance et les réglages. La vidéo reste à part.

| Autres acquisitions ou essais | Portée du contrôle | Limite |
|---|---|---|
| Jupiter mono 8, RGGB 8 et BGR 24 | Lecture et empreintes des pixels, 100, 30 et 50 images respectivement | Pas de banc de finition par caméra |
| Lune mono 16 et 8, Soleil mono 8 | Lecture, 20, 20 et 10 images | Aucun traitement de surface étendue qualifié |
| Mars GRBG 8 | Lecture des 125 images | Comparaison des pixels du dématriçage sur mire |
| Séries des trois planètes | 6 prises par objet, 50 images retenues par prise, UTC et APNG contrôlés en [P4](PLAN-PLANETAIRE-V2-P4.md) | Extraits successifs du même SER par objet |
| Champ, globe et RVB | P4 compare les projections sur Jupiter, dont des images Hubble et des mires. P5 relit la recette FITS et les UTC | Angles de test, RVB synthétique. Le bord de Jupiter peut perdre du détail |

Le [manifeste SER](PLAN-PLANETAIRE-V2-SER.json) précise les sept acquisitions courtes. La limite de lecture est de 64 Mio par image brute. Les deux ordres du mono 16 sont aussi testés sur des rampes. Aucune nouvelle variante SER, aucun AVI ni correction automatique par darks et flats. La PSF de test est synthétique.

## Temps et mémoire du moteur

MacBook Pro à puce M1 Pro, 32 Gio, macOS 27.3.1 arm64. Un passage par version, par acquisition, avec un processus distinct en profil release. La lecture préalable de l’empreinte réchauffe le cache du système. Les durées excluent l’interface, la vérification des sources par Tauri et les écritures. Le pic résident couvre le processus entier mesuré par `/usr/bin/time -l`. Il ne décrit pas la mémoire du lecteur de séries.

| Objet | Analyse avant → après | Six essais avant → après | Pile avant → après | Pic avant → après |
|---|---:|---:|---:|---:|
| Jupiter | 2,290 → 2,279 s | 2,382 → 1,608 s | 1,982 → 1,968 s | 28,2 → 27,1 Mio |
| Saturne | 2,564 → 2,560 s | 2,286 → 0,907 s | 2,428 → 2,413 s | 37,9 → 34,5 Mio |
| Mars | 1,129 → 1,115 s | 0,842 → 0,532 s | 0,776 → 0,773 s | 16,1 → 15,0 Mio |

Le [calcul des essais](../crates/hp-planetary/src/trials.rs) dématrice la zone utile en conservant la phase Bayer et les voisins nécessaires à l’interpolation. Les six mesures, les empreintes des aperçus RVB et les pixels flottants de la pile finale concordent exactement avec la [référence avant optimisation](../tools/planetary-p5/reference.json). Un seul passage ne permet pas de conclure sur les petits écarts de temps. Aucune accélération GPU activée. Il faudrait mesurer les transferts et les calculs ensemble, puis vérifier les pixels et le classement sur chaque plateforme avant de la proposer.

## Incidents et reprise

- L’identité au chemin, la taille et la date sont vérifiées pour les lectures et les résultats en cache. Une nouvelle comparaison, une pile ou une sauvegarde à partir de l’analyse vérifie aussi le SHA-256 complet du SER. Ce parcours supplémentaire est annulable et peut coûter du temps sur disque externe. Les tests couvrent le déplacement, le remplacement et la réécriture à taille et date conservées.
- Une séance se rouvre hors ligne. Pour reprendre le tri après déplacement, sélectionner la vidéo d’origine. Un autre contenu est refusé. Un projet de finition se rouvre sans SER. Une ancienne recette ciel profond est rouverte puis rétablie après annulation.
- Une mire tronquée conserve 79 images complètes sur 80 après confirmation. Deux SER creux de 64 Gio sur APFS ont chacun subi 43 accès espacés. Pics de 6,59 Mio pour 65 536 images de 1 024² et 70,27 Mio pour 1 024 images de 8 192². Ces tests exercent les offsets et la mémoire de lecture. Ils ne mesurent pas un traitement de 64 Gio en continu.
- Le lot remplace son index par un fichier synchronisé après chaque capture. Une interruption laisse le dernier index enregistré marqué interrompu. Le [test de panne](../app/src-tauri/src/planetary/tasks/session/finish/series/tests.rs) injecte un disque plein au milieu d’une écriture, vérifie l’index précédent octet par octet puis rejoue l’écriture. Il faut relancer les prises manquantes. La première écriture doit avoir réussi pour disposer d’un index.
- Un chemin absent et une erreur d’espace sont simulés. Le retrait physique d’un disque en cours de transfert, une coupure électrique et la saturation d’un vrai volume restent à vérifier.

## Matrice système

| Système | Résultats | À compléter |
|---|---|---|
| macOS arm64 | 469 tests Rust réussis, 33 ignorés par défaut, dont les deux contrôles du corpus rejoués avec succès. Clippy strict et 298 tests JavaScript réussis. DMG de test vérifié sur Mac arm64 | Contrôle visuel des réglages d’accessibilité et VoiceOver |
| macOS x86_64 | 8 tests de la chaîne planétaire sous Rosetta | Mac Intel natif, fenêtre et DMG |
| Windows x86_64 MSVC | Vérification croisée du moteur et de ses cibles de tests | WebView2, fenêtre native et NSIS |
| Linux x86_64 GNU | Même vérification croisée | WebKitGTK, fenêtre native, DEB et AppImage |

Les contrôles Tauri utilisent une fenêtre de 800 × 600, soit 800 × 568 utiles sur le Mac. La comparaison vérifie les deux courbes et le passage par chaque taux avec le zoom actif. Le lecteur vérifie les flèches, Début et Fin, la conservation du focus après chargement et les vues Centre et Bord. Le mode de réduction des animations coupe les transitions du parcours. Une lecture explicitement demandée reste disponible. Une fenêtre masquée ne permet pas de juger visuellement la fluidité.

Sur Jupiter, les deux langues affichent un graphique de 357 × 110 pixels et conseillent 25 %. Le test de tri retire volontairement une image avant de comparer, ce qui donne 299 images retenues. Le banc de performances et le test de finition travaillent sans cette exclusion, avec 300 images. La vérification de la finition annule le premier calcul au signal de progression, contrôle que l’aperçu reste inchangé et vérifie les deux groupes après relance.

### Paquet Mac local

Les deux séries de contrôles Tauri ont réussi sur le même binaire en français et en anglais. Le scénario sans corpus a validé 10 exécutions et celui avec corpus en a validé 12, dont la relecture indépendante des cinq vues APNG sélectionnées et des deux exports FITS par langue.

Le paquet arm64 de 44,29 Mio a passé la vérification stricte de sa signature ad hoc. Le [contrôle de l’installeur](../scripts/test-macos-installer.py) a vérifié le DMG de 26,43 Mio, monté le volume en lecture seule, copié l’application dans un dossier temporaire puis éjecté le volume. Depuis la copie, WebKit a retrouvé le cadrage, le zoom, le comparateur, les paramètres d’étoiles et l’historique de l’ancien projet. Le rapport `macos-runtime.json` contient l’empreinte du DMG. Ce build local est sans signature Developer ID et sans notarisation.

## Reproduire les essais

Depuis la racine, préparer le [corpus P0](PLAN-PLANETAIRE-V2-P0.md), les séances de [P3](PLAN-PLANETAIRE-V2-P3.md) et les lots de [P4](PLAN-PLANETAIRE-V2-P4.md). Les acquisitions et les rapports détaillés restent hors Git. Le banc de performances nécessite macOS et Python 3.11 ou plus récent.

```sh
cargo test --locked --workspace
cargo test --locked -p hp-planetary --test corpus -- --ignored
cargo clippy --locked --workspace --all-targets -- -D warnings
(cd app && npm test)
cargo build --locked --release -p hp-planetary --examples
python3 tools/planetary-p1/check_large.py target/release/examples/inspect_ser
python3 tools/planetary-p5/measure.py target/diagnostics/planetary-p5/optimized.json \
  --reference tools/planetary-p5/reference.json
```

Le [contrôle en fenêtre](../tools/planetary-p5/window.py) accepte un exécutable ou un paquet .app. Sans corpus, il génère une mire et teste la récupération, l’annulation, les six taux, la finition et l’ancienne recette dans les deux langues. Avec `--corpus`, il utilise Jupiter pour les courbes et la finition. Il ajoute les séries, avec relecture des FITS et décodage indépendant par FFmpeg. Les rapports sont isolés dans un nouveau dossier à chaque exécution.

```sh
export CARGO_TARGET_DIR="$PWD/target/p5-candidate"
(cd app && npm run tauri build -- --bundles app)
bundle="$CARGO_TARGET_DIR/release/bundle"
app="$bundle/macos/HelloPhotons.app"
# Signature ad hoc de ce build de test uniquement
codesign --force --sign - "$app/Contents/MacOS/hp-astap"
codesign --force --sign - "$app"
codesign --verify --deep --strict "$app"
python3 tools/planetary-p5/window.py "$app" --corpus
mkdir -p "$bundle/dmg"
disk="$bundle/dmg/HelloPhotons-P5-test-arm64.dmg"
hdiutil create -volname "HelloPhotons P5 test" -srcfolder "$bundle/macos" -format UDZO "$disk"
python3 scripts/test-macos-installer.py arm64 "$disk" "$bundle/dmg/macos-runtime.json"
```

Le [workflow des installeurs](../.github/workflows/installers.yml) inclut désormais le test sans corpus lors d’un lancement manuel non signé. Il produit un bilan par cible avec l’empreinte du binaire. Le workflow a passé actionlint 1.7.9. Aucun lancement distant dans cette passe. Avant de conclure P5, récupérer les résultats des quatre cibles, contrôler aussi le corpus en fenêtre sur les systèmes manquants et vérifier les paquets selon la [procédure de distribution](DISTRIBUTION.md). Signature de distribution, publication et installation restent séparées.
