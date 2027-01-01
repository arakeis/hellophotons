# Planétaire V2 — P5 · Qualification et préparation des paquets

31 décembre 2026 · [Plan V2](PLAN-PLANETAIRE-V2.md) · [Notes de version provisoires](NOTES-PLANETAIRE-V2.md)

**P5 terminé pour le périmètre automatisé.** La [qualification du commit `12e2b27`](https://github.com/arakeis/hellophotons/actions/runs/53047706416) a réussi sur les quatre cibles. Les 48 scénarios en fenêtre et les cinq paquets de test sont validés. Le moteur CPU reste la référence. La candidate planétaire V2 conserve le numéro technique 0.3.5 pendant ces essais. Aucun tag, aucune signature de distribution ni publication de version.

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
- Le [test de reprise](../app/src-tauri/src/planetary/tasks/session/finish/series/tests/recovery.rs) fait quitter un processus après le premier projet, sans annulation ni fermeture du lot. Le parent supprime le premier SER, rouvre l’index interrompu et combine le premier projet autonome avec la vidéo restante dans un nouveau lot. Les deux prises sont présentes et le premier aperçu est identique.
- Sur le Mac, le même fichier de tests crée un volume HFS+ temporaire de 64 Mio et le remplit jusqu’au refus d’écriture du système. La sauvegarde du projet et le remplacement de l’index signalent le manque d’espace. L’ancien index reste identique et aucun fichier partiel n’apparaît. Les écritures réussissent après libération d’espace. Une fois le volume éjecté, la vidéo est signalée absente et le projet local conserve le même aperçu. L’essai couvre le volume absent à la réouverture. Il ne couvre ni le retrait physique pendant une écriture ni une coupure de courant.

## Matrice système

| Système natif | Zone Web utile | Parcours FR et EN | Paquets et réouverture |
|---|---:|---:|---|
| [macOS 15.8.3 Apple Silicon](https://github.com/arakeis/hellophotons/actions/runs/53047706416/job/164262271591) | 800 × 572 | 12 / 12 | DMG arm64 validé |
| [macOS 15.8.3 Intel](https://github.com/arakeis/hellophotons/actions/runs/53047706416/job/164268269056) | 800 × 572 | 12 / 12 | DMG x86_64 validé sans Rosetta |
| [Windows Server 2025 x64](https://github.com/arakeis/hellophotons/actions/runs/53047706416/job/164262271557) | 800 × 580 | 12 / 12 | NSIS validé avec WebView2 |
| [Ubuntu 22.04 x86_64](https://github.com/arakeis/hellophotons/actions/runs/53047706416/job/164262271212) | 800 × 575 | 12 / 12 | DEB et AppImage validés avec WebKitGTK sous Xvfb |

Le [relevé de qualification](PLAN-PLANETAIRE-V2-P5.json) conserve les douze scénarios communs aux quatre cibles, les six heures moyennes UTC de Jupiter et les empreintes des fichiers. Les quatre bilans concordent exactement sur les heures. Les empreintes SHA-256 des cinq paquets téléchargés correspondent aux rapports des installeurs.

### Parcours commun aux quatre cibles

Le scénario `--sample` demande une fenêtre de 800 × 600. La zone Web utile varie selon la barre de titre. Le scénario vérifie six parcours en français et en anglais, avec la même application à chaque fois.

1. Confirmer la récupération du SER tronqué et vérifier la dernière image complète.
2. Trier une mire de 480 images, empiler 120 images en alignement local et annuler un calcul.
3. Afficher les deux courbes, tester les six taux en zoom et rouvrir la séance.
4. Rouvrir l’ancienne recette de ciel profond et rétablir son étirement.
5. Modifier les quatre niveaux de détail, annuler puis relancer la comparaison des moitiés, sauvegarder et rouvrir le projet.
6. Construire, fermer et rouvrir la série de Jupiter. Déplacer le zoom au clavier et le recentrer. Parcourir les piles avec les flèches, Début et Fin. Vérifier le point d’entrée unique dans la chronologie, le libellé de la pile exclue et l’ordre de lecture. Contrôler le focus à l’ouverture de la comparaison, après chaque calcul et au retour. Comparer Centre et Bord, puis exporter l’animation et les FITS.

La [capture publique MONO-01](PLAN-PLANETAIRE-V2-SER.json) de Jupiter a été réalisée le 20 avril 2015 avec une ZWO ASI174MM, en mono 8 bits, 640 × 480. Le test renseigne « R » d’après le nom du fichier. Le filtre réel reste à confirmer. Le test vérifie l’empreinte de la source, puis découpe ses 96 premières images en six extraits contigus de 16 images. Les pixels et les horodatages sont copiés à l’identique. Les extraits sont fournis en ordre inverse. Chaque pile retient quatre images. Le [contrôle indépendant](../tools/planetary-p4/review.py) recalcule les heures UTC à partir des indices retenus, décompresse les cinq vues de l’APNG, vérifie leur cadence et leurs métadonnées, puis relit la provenance et les pixels valides des deux FITS. Les angles de dérotation sont des valeurs de test. L’essai RVB utilise trois mires monochromes distinctes.

### Portée des essais

Les parcours planétaires utilisent la copie extraite du DMG sur Mac et les exécutables de compilation sous Windows et Linux. Les tests des installeurs vérifient séparément la réouverture de la recette ciel profond après installation NSIS, installation DEB et montage FUSE de l’AppImage. Les machines de test sont temporaires.

Les premiers essais Mac cherchaient le paquet intermédiaire que Tauri supprime après avoir créé le DMG. Le test utilise désormais l’application copiée depuis le disque monté en lecture seule. Sous Windows et Linux, Tauri marque les exécutables selon le format de distribution. Sur une copie en mémoire, rétablir ce marqueur suffit à retrouver l’empreinte du binaire testé pour NSIS et le DEB. Pour l’AppImage, la section de code `.text` correspond à celle du DEB. Les tables de symboles et de liaison diffèrent.

Les mesures du temps de traitement, de la mémoire et du stockage sur les trois grandes acquisitions restent propres au Mac local.

### Accessibilité et fluidité

Les quatre cibles ont exécuté les contrôles de clavier et de lecture du commit `12e2b27`. Ce commit reprend l’application de `7ae11db` et ajoute les mesures de cadence au bilan archivé. Sur Mac Intel, [le premier essai](https://github.com/arakeis/hellophotons/actions/runs/53047706416/job/164262271595) a réussi les douze scénarios, puis le service de stockage de GitHub a dépassé le délai d’attente. Seule cette cible a été relancée. Ses mesures et son DMG proviennent du [second essai](https://github.com/arakeis/hellophotons/actions/runs/53047706416/job/164268269056).

- **Clavier.** Avec le focus sur Zoom ×2, les quatre flèches déplacent l’image agrandie. La chronologie a un seul arrêt de tabulation. Gauche et droite changent de pile, Début et Fin rejoignent les extrémités. Le focus passe sur Retour à l’ouverture de la comparaison, sur Vue entière après calcul et sur Comparer les corrections au retour.
- **Informations accessibles.** Chaque pile indique son numéro, son heure et son inclusion. La pile affichée est marquée comme courante. Pendant la lecture, les changements de numéro ne déclenchent plus d’annonce automatique. Les commandes répétées de la liste précisent la pile concernée.
- **Cadence.** Le lecteur calcule l’échéance suivante à partir de la précédente pour éviter d’ajouter le temps de dessin à chaque intervalle. Si une échéance entière est dépassée, il reprend depuis l’image affichée sans sauter la suivante.

#### Cadence sur les quatre cibles

La lecture de MONO-01 visait 6 images/s. Les huit parcours ont mesuré chacun dix intervalles entre dessins, avec la vue Web déclarée visible. Les cinq piles retenues défilent dans l’ordre sans afficher la pile exclue. La cadence moyenne est le nombre d’intervalles divisé par leur durée totale. La dernière colonne donne le maximum des deux langues.

| Système | Français | Anglais | Plus long intervalle |
|---|---:|---:|---:|
| macOS Apple Silicon | 5,99 im/s | 6,00 im/s | 179,0 ms |
| macOS Intel | 6,01 im/s | 6,00 im/s | 172,0 ms |
| Windows | 5,97 im/s | 5,99 im/s | 182,1 ms |
| Ubuntu sous Xvfb | 6,01 im/s | 6,01 im/s | 172,0 ms |

Ces mesures courtes portent sur les mises à jour du canevas. Elles ne mesurent ni le rafraîchissement physique de l’écran ni la perception des mouvements. Les contrôles vérifient l’ordre et la validité des mesures sans imposer de seuil de performance.

#### Contrôles complémentaires sur le Mac local

Le [banc d’accessibilité](../tools/planetary-p5/accessibility.cjs) utilise les composants de l’application et les aperçus de Jupiter de P4. Les réponses du moteur, dont le classement et les valeurs des courbes, sont simulées. Il vérifie huit vues avec axe, la navigation au clavier, la largeur utile et la réduction des animations. Le mode réduit conserve la lecture déclenchée volontairement. Les échelles simulées de 100, 125, 150 et 200 % font varier la zone utile de 800 × 568 à 400 × 284 pixels CSS.

La mesure de lecture échantillonne la pile courante au rafraîchissement de la page avec `requestAnimationFrame`. Elle couvre 30 intervalles par parcours à 6 images/s et contrôle l’ordre des cinq piles retenues. Le [scénario natif](../app/src/ui/planetary/series-autotest.ts) consigne séparément les intervalles entre dessins du canevas et la visibilité de la fenêtre dans `playback`.

Sur le Mac Apple Silicon, les 298 tests JavaScript et les 12 parcours Tauri de `--corpus` ont réussi en français et anglais. Les deux parcours de série ont vérifié le focus après les calculs de champ, de globe et de RVB, ainsi que l’ordre des piles. La relecture indépendante retrouve les cinq vues de l’animation et les fichiers FITS attendus.

Sur les pages actives des deux moteurs isolés, axe-core 4.14.1 n’a signalé aucune violation au cours des 128 audits des vues ouvertes. Les 16 parcours combinent deux langues, quatre échelles et deux moteurs. Les 480 intervalles observés respectent l’ordre des piles. L’exclusion de la deuxième pile est conservée.

| Moteur isolé | Navigation entre boutons | Cadence moyenne par parcours | Plus long intervalle |
|---|---|---:|---:|
| Chrome 159.0.8154.113 | Tab | 6,00 im/s | 166,8 ms |
| WebKit 27.2 | Option + Tab | 6,00 à 6,02 im/s | 172 ms |

Lors du test local avec le corpus, la session du Mac était verrouillée. Dans Tauri, le document indiquait `hidden`. Les six premiers intervalles ont duré au total 1 003 ms en français et 1 001 ms en anglais. Les quatre suivants ont ralenti, avec un maximum de 367 ms. Sur dix intervalles, les moyennes sont de 4,35 et 4,15 images/s. Ces chiffres décrivent le dessin en arrière-plan dans le scénario de test. L’application interrompt normalement la lecture quand la fenêtre devient masquée.

La restitution vocale avec VoiceOver, la fluidité perçue sur écran physique et les réglages réels de mise à l’échelle du bureau restent hors du périmètre automatisé.

### Paquet Mac local

Sur le Mac M1 Pro, la suite initiale a donné 469 tests Rust réussis, 33 ignorés par défaut dont les deux contrôles du corpus rejoués avec succès, Clippy strict et 298 tests JavaScript réussis. Les deux tests supplémentaires de reprise sont passés séparément. Huit tests de la chaîne de traitement x86_64 ont aussi réussi sous Rosetta.

Avec l’extrait couleur JUP-01 de 1 200 images, les deux langues affichent un graphique de 357 × 110 pixels et conseillent 25 %. Le test de tri retire volontairement une image avant de comparer, ce qui donne 299 images retenues. Le banc de performances et le test de finition travaillent sans cette exclusion, avec 300 images.

Deux séries de contrôles Tauri ont réussi sur le premier binaire en français et en anglais. Le scénario sans corpus a validé 10 exécutions et celui avec corpus en a validé 12, dont la relecture indépendante des cinq vues APNG sélectionnées et des deux exports FITS par langue.

Le premier paquet arm64 de 44,29 Mio a passé la vérification stricte de sa signature ad hoc. Le [contrôle de l’installeur](../scripts/test-macos-installer.py) a vérifié le DMG de 26,43 Mio, monté le volume en lecture seule, copié l’application dans un dossier temporaire puis éjecté le volume. Depuis la copie, WebKit a retrouvé le cadrage, le zoom, le comparateur, les paramètres d’étoiles et l’historique de l’ancien projet. Le rapport `macos-runtime.json` contient l’empreinte du DMG. Le test des séries MONO-01 a ensuite réussi depuis une copie temporaire du DMG produit avec `--bundles dmg` (26,12 Mio). Ces builds sont sans signature Developer ID et sans notarisation.

## Reproduire les essais

Depuis la racine, préparer le [corpus P0](PLAN-PLANETAIRE-V2-P0.md), les séances de [P3](PLAN-PLANETAIRE-V2-P3.md) et les lots de [P4](PLAN-PLANETAIRE-V2-P4.md). Les acquisitions et les rapports détaillés restent hors Git. Le banc de performances nécessite macOS et Python 3.11 ou plus récent.

```sh
cargo test --locked --workspace
# Sur Mac, inclure le test qui monte un volume de travail temporaire
cargo test --locked -p hellophotons --lib series::tests::recovery -- --include-ignored
cargo test --locked -p hp-planetary --test corpus -- --ignored
cargo clippy --locked --workspace --all-targets -- -D warnings
(cd app && npm test)
cargo build --locked --release -p hp-planetary --examples
python3 tools/planetary-p1/check_large.py target/release/examples/inspect_ser
python3 tools/planetary-p5/measure.py target/diagnostics/planetary-p5/optimized.json \
  --reference tools/planetary-p5/reference.json
```

Pour l’audit isolé, préparer les lots P4 avec leurs aperçus dans `target/diagnostics/planetary-p4/cases.json`. Les outils de test sont installés dans un répertoire temporaire, hors des dépendances de l’application. La première commande de test utilise Chrome installé sur le poste.

```sh
(cd app && npm run build)
audit_dir=$(mktemp -d)
npm install --prefix "$audit_dir" --ignore-scripts --no-audit --no-fund axe-core@4.14.1 playwright-core@1.66.1
export NODE_PATH="$audit_dir/node_modules" PLAYWRIGHT_BROWSERS_PATH="$audit_dir/browsers"
node tools/planetary-p5/accessibility.cjs
node "$NODE_PATH/playwright-core/cli.js" install webkit
node tools/planetary-p5/accessibility.cjs --webkit
```

Le [contrôle en fenêtre](../tools/planetary-p5/window.py) accepte un exécutable ou un paquet .app. Sans corpus, il génère une mire et teste la récupération, l’annulation, les six taux, la finition et l’ancienne recette dans les deux langues. Avec `--sample`, il ajoute six extraits de la capture publique MONO-01 et les contrôles de série. Si elle est absente, le script télécharge uniquement cette capture et vérifie son empreinte avant de la découper. Avec `--corpus`, il utilise Jupiter pour les courbes et la finition. Il ajoute les séries, avec relecture des FITS et décodage indépendant par FFmpeg. Les rapports sont isolés dans un nouveau dossier à chaque exécution.

```sh
export CARGO_TARGET_DIR="$PWD/target/p5-candidate"
(cd app && CI=true npm run tauri build -- --bundles app)
bundle="$CARGO_TARGET_DIR/release/bundle"
dmg="$bundle/dmg"
python3 scripts/macos_dmg.py arm64 "$bundle/macos/HelloPhotons.app" "$dmg/HelloPhotons.dmg"
python3 scripts/test-macos-installer.py arm64 "$dmg/HelloPhotons.dmg" \
  "$dmg/macos-runtime.json" --planetary
```

Le [workflow des installeurs](../.github/workflows/installers.yml) exécute `--sample` lors d’un lancement manuel non signé. Il produit un bilan par cible avec les empreintes du binaire et du SER, les heures moyennes des six prises et les dimensions de la zone Web. Pour chaque langue, `playback` indique la visibilité du document, la cadence demandée et les intervalles en millisecondes entre les dessins. Les images et les vidéos restent exclues des bilans. Le workflow a passé actionlint 1.7.9. La [procédure de distribution](DISTRIBUTION.md) reste distincte de ces contrôles.
