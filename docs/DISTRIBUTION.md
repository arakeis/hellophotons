# Construire les installeurs

## Alpha 0.4.0 du 1er janvier 2027

Les [cinq installateurs](https://www.hellophotons.org/#alpha) proviennent du [workflow GitHub 53194929472](https://github.com/arakeis/hellophotons/actions/runs/53194929472). Les deux DMG (macOS 13 ou ultérieur), l’EXE Windows x64, le DEB et l’AppImage Linux x64 ont passé les tests d’installation et de réouverture de projet sur les quatre plateformes. Les applications Mac ne sont pas notarisées et l’EXE Windows est non signé. [Notes de version](ROADMAP.md#040)

Le tag signé `v0.4.0+build.2` pointe sur [4554f11](https://github.com/arakeis/hellophotons/commit/4554f116b2d209623825fb9ace461b2888457125). Il reprend le code applicatif de `8ed12e7`, avec les correctifs d’empilement postérieurs au premier tag `v0.4.0`. La première génération n’a pas été diffusée sur le site. [CI](https://github.com/arakeis/hellophotons/actions/runs/53194929342)

Le [lot GitHub 18424945977](https://github.com/arakeis/hellophotons/actions/runs/53194929472/artifacts/18424945977) a pour SHA-256 `47e6e2d99cb2dd1b1ca2d906d017cbe8e7a19480e79356d9476295be9c68c43e`. Le dossier `/downloads/alpha-0-4-0/` regroupe les cinq installateurs, les sources, l’inventaire et les notices de l’AppImage ainsi que la [liste des huit empreintes](distribution/v0.4.0/SHA256SUMS.txt). Le [fichier d’annonce](https://www.hellophotons.org/app-versions.json) couvre les quatre cibles alpha. L’installation reste manuelle.

## Alpha 0.3.5 du 30 décembre 2026

La version 0.3.5 propose cinq installeurs et une archive des sources. Le dossier `/downloads/alpha-0-3-5/` contient aussi les empreintes SHA-256, l’inventaire et les notices de l’AppImage. [Téléchargements](https://www.hellophotons.org/#alpha) · [Notes de version](ROADMAP.md#035)

Les sources et les paquets correspondent au tag `v0.3.5` (commit `2a08ec8`). L’installeur NSIS, le DEB et l’AppImage proviennent des builds GitHub. Les deux DMG ont été construits sur le Mac à partir de l’archive des sources du tag. Les deux DMG finaux ont reçu une signature ad hoc et ont passé l’essai de montage, de copie et de réouverture sur Apple Silicon, en natif et sous Rosetta pour Intel. [Builds](https://github.com/arakeis/hellophotons/actions/runs/52843944495) · [CI](https://github.com/arakeis/hellophotons/actions/runs/52843936670)

Le fichier d’annonce public couvre les quatre cibles alpha. La 0.3.5 est la première version distribuée qui le consulte. Les personnes équipées d’une version antérieure doivent installer la 0.3.5 manuellement. [Fichier d’annonce](https://www.hellophotons.org/app-versions.json)

### Contrôle du 31 décembre 2026

**Page.** Les lectures HTTPS de `hellophotons.org/` et `www.hellophotons.org/` ont rendu exactement les 69 914 octets de la copie locale d’Arnaud avant correction. SHA-256 `01e240404eedd45c4073a29e6eaf5015ffe7777426744ffaada95a53a28d7196`. La [dernière page Git](https://github.com/arakeis/hellophotons/blob/ef8d8ec887ded4e9854ae6e128e85aea9bc00d2c/website/index.html) avait pour SHA-256 `c8686605addd1be08721cd97b87867730f4eb2febd920d0f5b213655586954c8`. Le diff sans contexte comptait 11 blocs, 28 lignes ajoutées et 25 retirées. Ils concernaient la description, la typographie, la navigation, le titre « Traitez vos photos du ciel », les présentations, les nouveautés et les avertissements. La correction conserve ces retouches et ne change que la mention du minimum Mac et l’aide d’installation dans la zone de téléchargement.

**Transport.** Les deux hôtes répondaient en HTTP 200 sans redirection et en HTTPS sans HSTS. La préparation locale ci-dessous ne change pas la production.

**Origine des fichiers.** La [copie de référence 0.3.5](distribution/v0.3.5/SHA256SUMS.txt) reproduit l’archive de diffusion contrôlée le 30 décembre. Son SHA-256 est `19e63c424c8baef94be129f8eeff5a6a62b3f9973016c8df844479e57b3fe956`. Le 31, les deux listes HTTPS, les huit fichiers locaux, les huit téléchargements depuis www et le rapport de mise en ligne des deux hôtes concordent. Les 1 469 fichiers issus du dépôt dans l’archive des sources correspondent au [tag v0.3.5](https://github.com/arakeis/hellophotons/tree/v0.3.5), hors les deux relevés ajoutés à l’empaquetage. Les ZIP conservés pour Linux et Windows ont les empreintes des artefacts GitHub 18279969135 et 18278618491. Les deux rapports locaux de réouverture portent bien les empreintes des DMG diffusés. Il s’agit d’un contrôle rétrospectif. La signature de la référence dépendra du commit qui l’incorporera.

**Échec GitHub.** Lors du [run 52843944495](https://github.com/arakeis/hellophotons/actions/runs/52843944495), le [job ARM](https://github.com/arakeis/hellophotons/actions/runs/52843944495/job/163584359465) a été annulé avant toute étape, sans runner attribué, de 21 h 30 min 32 s à 21 h 45 min 33 s UTC. Les annotations GitHub signalent un manque de capacité macOS arm64 et l’échec de plusieurs tentatives d’attribution. Aucun journal d’exécution n’existe pour ce job. Intel, Windows et Linux ont réussi. L’artefact [Intel](https://github.com/arakeis/hellophotons/actions/runs/52843944495/job/163584358854) est distinct du DMG local publié. Si l’incident revient sur une prochaine version, relancer les jobs en échec sur le même tag après accord. Attendre la réussite des quatre cibles et de l’assemblage. Le workflow du tag historique reste inchangé.

### Minimum macOS et ouverture de l’alpha

La 0.3.5 déclare 10.13 dans les deux `Info.plist`. Sur les copies de diffusion, `otool -l` relève 11.0 pour l’application ARM et son auxiliaire, 10.13 pour l’application Intel et 10.8 pour son auxiliaire. La cible Vite `safari15` règle la syntaxe compilée. Elle ne fournit pas les API du WebKit système. Le code emploie notamment [dialog et structuredClone](https://webkit.org/blog/12445/new-webkit-features-in-safari-15-4/), [inert](https://webkit.org/blog/12669/new-webkit-features-in-safari-15-5/), [les requêtes de conteneur](https://webkit.org/blog/13152/webkit-features-in-safari-16-0/) et [roundRect](https://caniuse.com/mdn-api_canvasrenderingcontext2d_roundrect) dans le mini-wiki.

Le minimum commun retenu est **macOS 13.0 Ventura**, qui [fournit WebKit de Safari 16.1](https://webkit.org/blog/13399/webkit-features-in-safari-16-1/) dès l’installation. Des versions antérieures mises à jour peuvent disposer de WebKit 16. Leur fonctionnement n’est pas garanti. La [configuration Tauri](../app/src-tauri/tauri.conf.json) et le contrôle de paquet alignent les prochains lots. Un essai sur Ventura reste à faire. Les DMG 0.3.5 en ligne conservent leurs métadonnées et leur ancien texte.

Aide Mac en [français](../README.fr.md#première-ouverture-sur-mac) et en [anglais](../README.md#first-launch-on-mac) · [Gatekeeper depuis macOS 15](https://developer.apple.com/news/?id=saqachfa) · [Procédure et délai Apple](https://support.apple.com/fr-fr/guide/mac-help/mh40616/mac). Les instructions d’exception sont réservées aux copies alpha vérifiées. En cas d’alerte sur une bêta signée, arrêter la diffusion et examiner la signature.

## Alpha 0.3.0 du 30 décembre 2026

La version **0.3.0 alpha** de [HelloPhotons](https://www.hellophotons.org/#alpha) propose deux DMG (Apple Silicon et Intel), un installeur Windows x64, un DEB et une AppImage Linux x64. Les versions Mac ne sont pas notarisées. L’installeur Windows n’est pas signé. Cette distribution se télécharge manuellement, sans manifeste de mise à jour automatique. [Notes de version](ROADMAP.md#030)

Dans `/downloads/alpha-2026-12-30/`, les fichiers préfixés par `HelloPhotons-0.3.0-alpha-20261230-` se terminent par `macos-arm64.dmg`, `macos-x64.dmg`, `windows-x64-setup.exe`, `linux-x64.deb`, `linux-x64.AppImage` ou `source.tar.gz`. Le dossier contient également `linux-x86_64-appimage-inventory.json`, `linux-x86_64-appimage-notices.tar.gz` et les empreintes des huit fichiers dans `SHA256SUMS.txt`.

La page utilise la copie du DMG Apple Silicon dans `/downloads/alpha-2026-12-30-arm64/` pour éviter une réponse 404 mise en cache sur la première adresse. Le nom et le SHA-256 sont identiques.

Les [quatre builds du commit `bfee62e`](https://github.com/arakeis/hellophotons/actions/runs/52825203342) ont réussi. L’EXE, le DEB et l’AppImage publiés proviennent de cette matrice. L’application Intel provient du build GitHub et la version Apple Silicon a été compilée sur Mac à partir de l’archive des sources. Les deux applications Mac ont reçu une signature locale ad hoc. Les DMG finaux ont passé les contrôles de signature, de copie et de réouverture du projet sur Apple Silicon, en natif et sous Rosetta pour Intel.

L’archive des sources inclut le code de l’application, les modèles, les licences et les instructions de compilation. Elle est accessible sans compte GitHub. Les liens de la 0.2.0 restent valables dans `/downloads/alpha-2026-12-26/`.

## Préparer le lot et le site

Les scripts préparent des fichiers locaux. La décision de publier, de signer un commit ou de lancer une CI reste distincte.

1. Pour une alpha, utiliser le run du tag. Pour une bêta publique, lancer manuellement **Installeurs HelloPhotons** sur le tag exact avec `signed` activé. Le lot signé est requis pour la bêta. Après réussite, relever le numéro du run et vérifier le commit du tag. La date utilisée pour les noms des alphas est celle du commit.
   Si une alpha **encore inédite** doit être reconstruite après une correction, conserver le tag initial et signer un nouveau tag de la forme `vX.Y.Z+build.2` sur la révision corrigée. Fournir ce tag complet à l’import. Le suffixe identifie le build GitHub uniquement. La version de l’application, les noms de fichiers et la référence immuable `docs/distribution/vX.Y.Z/` restent communs à toutes les générations. Après diffusion, changer de version.
2. Depuis la racine, avec Python 3.9+, Node 22+ et GitHub CLI en lecture, récupérer **uniquement** l’artefact `HelloPhotons-distribution` dans un dossier neuf. Utiliser les variables du tag, du numéro de run et du mode (`alpha` ou `signed`) de cette diffusion.

   ```sh
   python3 scripts/release_reference.py "$TAG" "$RUN_ID" "$MODE" "$LOT"
   ```

   Le [script d’import](../scripts/release_reference.py) vérifie le dépôt, le workflow, le succès du run, le tag, le commit, l’unicité et le [SHA-256 du ZIP GitHub](https://docs.github.com/en/rest/actions/artifacts). Il vérifie les noms exacts et chaque empreinte avant de créer `docs/distribution/vX.Y.Z/SHA256SUMS.txt`. Une référence différente bloque l’import. Pour un autre jeu d’octets, attribuer une nouvelle version. Relire la référence et les rapports du run, joindre la référence au commit signé de diffusion et vérifier sa signature avec une clé de confiance. Conserver le numéro du run, le commit et l’identifiant de l’artefact. Le dépôt est privé, la liste hébergée avec les paquets ne suffit pas à en authentifier l’origine.
3. Vérifier les éventuels changements intervenus en ligne depuis la dernière publication. Sauvegarder la page, les deux règles Apache et l’annonce avant tout remplacement. Réconcilier les différences, en particulier les changements éditoriaux. Actualiser les liens et les notes, puis préparer l’archive. Pour une simple correction du site sans remplacement des paquets, omettre `--packages "$LOT"`.

   ```sh
   node --test scripts/check-version-notice.test.mjs
   python3 scripts/stage-website.py "$ARCHIVE_ZIP" --packages "$LOT"
   python3 scripts/test-website-https.py
   ```

   [L’archive web](../scripts/stage-website.py) inclut explicitement [/.htaccess](../website/.htaccess) et [/downloads/.htaccess](../tools/suivi-php/apache/downloads.htaccess), les images, la page et l’annonce. Elle contrôle les liens par rapport aux références Git et, si fourni, le lot complet. Le test HTTPS utilise Apache macOS, OpenSSL et un certificat jetable sur boucle locale. Il couvre les deux hôtes, le compteur, les erreurs, le cache et l’annonce.
4. Si la mise en ligne a été demandée, transférer aussi les fichiers cachés de l’archive. Ne jamais remplacer la racine par le seul modèle de cache `tools/suivi-php/apache/racine.htaccess`. Conserver les autres règles, services et anciens téléchargements. Apache doit disposer de `mod_rewrite` et `mod_headers` et constater le TLS via `HTTPS=on`. En présence d’un proxy TLS, vérifier la configuration de l’hébergeur avant d’activer les règles. Aucun en-tête de protocole fourni par le visiteur n’est utilisé. [Héritage des réécritures](https://httpd.apache.org/docs/2.4/mod/mod_rewrite.html#rewriteoptions) · [HSTS](https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/Strict-Transport-Security).
5. Contrôler immédiatement les deux hôtes. HTTP doit répondre 308 vers HTTPS en conservant chemin et requête, y compris sous `/downloads/`. HTTPS doit servir directement la page et l’annonce en 200 avec `Strict-Transport-Security: max-age=31536000`, sans engagement des autres sous-domaines. En cas de retour arrière, maintenir TLS et servir `max-age=0` en HTTPS pour révoquer HSTS chez les clients qui reviennent.
6. Transférer les paquets, les empreintes et les images avant la page. Contrôler la présence par la liste distante avant toute première requête, puis télécharger en HTTPS, avec et sans www, et comparer chaque fichier à la référence Git. Le compteur redirige les DMG et EXE vers `?fichier=1`. N’accepter que HTTPS et le même hôte. Terminer par la page, le contrôle FR/EN et [l’annonce](#préparer-et-publier-une-annonce). Pour le parcours signé, placer les fichiers du manifeste à l’URL prévue et remplacer `latest.json` seulement après vérification des paquets.

## Construction des paquets

Le workflow **Installeurs HelloPhotons** prépare un DMG pour macOS Apple Silicon et Intel, un exécutable NSIS pour Windows x64, et des paquets AppImage et DEB pour Linux x64. L’envoi d’un tag de version, par exemple `v0.1.0`, déclenche les builds de test. Le numéro du tag doit correspondre à la version indiquée dans `app/src-tauri/tauri.conf.json`. Chaque cible vérifie la présence de ses paquets avant leur dépôt dans les artefacts de CI. Les builds de distribution signés se lancent manuellement depuis GitHub Actions. [Déclencheurs sur tags dans GitHub Actions](https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax#onpushbranchestagsbranches-ignoretags-ignore)

Sur Mac, Tauri construit le bundle. Le [script de création du DMG](../scripts/macos_dmg.py) place ensuite l’application, le lien Applications, les licences et `READ-ME-LIRE-MOI.txt` à la racine du volume. Pour un essai local natif avec les dépendances de l’interface déjà préparées, depuis la racine du dépôt, choisir un dossier neuf.

```sh
(cd app && npm run tauri build -- --bundles app)
lot="$(mktemp -d)"
python3 scripts/macos_dmg.py "$(uname -m)" target/release/bundle/macos/HelloPhotons.app "$lot/HelloPhotons.dmg"
python3 scripts/test-macos-installer.py "$(uname -m)" "$lot/HelloPhotons.dmg" "$lot/macos-runtime.json"
```

Le test monte le DMG final après signature et, le cas échéant, notarisation. Il contrôle l’aide, le lien, les licences, la version, les architectures et les minima Mach-O de l’application et de son auxiliaire. La CI exige des tests natifs sur les deux architectures. L’assemblage compare les SHA-256 des cinq paquets aux rapports de réouverture, ainsi que l’archive de mise à jour macOS en mode signé. Il refuse les fichiers absents, vides, en double, renommés ou de la mauvaise architecture. Le lot inclut [les sources de la révision testée](../scripts/release-sources.sh) et les empreintes calculées après assemblage. Aucun réempaquetage manuel après le test.

Les commandes Tauri de développement et de construction préparent [ASTAP CLI](../app/scripts/astap.mjs) hors ligne. Les quatre ZIP d’origine sont conservés dans le dépôt. Le [manifeste](../app/vendor/astap/manifest.json) identifie la version, ses sources publiées, les URL de provenance et les empreintes des archives et des exécutables. Après vérification du ZIP, le script extrait le seul exécutable avec unzip (tar sous Windows), vérifie ses octets et sa version avant signature, puis le copie dans le dossier de préparation ignoré par Git.

Pour changer de version, contrôler les notices MPL, la disponibilité des sources correspondantes, la provenance des quatre archives, la version de chaque exécutable et les conditions des catalogues. Actualiser le dossier de version, le manifeste et les crédits. Le test ASTAP de l’interface vérifie les quatre cibles sans réseau. Les empreintes identifient les fichiers distribués par l’auteur. Elles ne démontrent pas la reproductibilité de sa compilation depuis les sources. [Crédits](../CREDITS.md#astrométrie) · [Lot 15](lots/LOT-15.md)

Le 31 décembre, deux DMG temporaires issus de copies des applications 0.3.5 avec `Info.plist` ajusté ont passé le scénario local, sur Apple Silicon et sous Rosetta. Un DMG Apple Silicon construit en mode développement avec le nouveau code a également passé le test de montage, de copie et de réouverture. Les tests d’assemblage avec clés Minisign temporaires et la vérification du workflow par actionlint ont réussi. L’exécution sur GitHub, le parcours Developer ID, Ventura et un Mac Intel natif restent à vérifier.

Le lancement du DMG de test a révélé un arrêt immédiat quand la configuration de mise à jour était absente. La candidate actuelle enregistre le plugin uniquement sur un build configuré. Les deux modes sont couverts par des tests Rust. Le binaire de la candidate reconstruite est resté lancé pendant le contrôle. La session macOS verrouillée a empêché le contrôle visuel de la fenêtre.

La matrice macOS monte chaque DMG en lecture seule, copie l’application dans un dossier temporaire et vérifie l’architecture du binaire. Dans la WebView, le scénario rouvre le projet synthétique, vérifie ses réglages d’affichage et rétablit son étirement. Le rapport `macos-runtime.json` associe le résultat à l’empreinte du DMG et indique si Rosetta a été utilisée.

Le 18 décembre 2026, les applications arm64 et x86-64 ont été reconstruites avec Tauri, signées ad hoc et empaquetées localement avec `hdiutil`. Le scénario a réussi depuis les deux DMG sous WebKit avec la session verrouillée, en arm64 natif et en x86-64 sous Rosetta. Les deux applications ont également rouvert le projet M8 de 2 180 × 3 683 pixels et rétabli son étirement GHS sans le FITS d’origine. Les DMG, les empreintes et les rapports sont regroupés dans `target/verified-macos-current/v1-current.Vkci5A/`.

Le contrôle visuel et VoiceOver restent à exécuter sur les prochains paquets. [Runners macOS Intel et Apple Silicon](https://docs.github.com/en/actions/reference/runners/github-hosted-runners#standard-github-hosted-runners-for-private-repositories)

Les paquets Linux x86-64 du code courant ont été reconstruits puis vérifiés le 18 décembre 2026 dans Ubuntu 22.04.5, avec un noyau x86-64 5.15.0-208 émulé par QEMU et un affichage Xvfb. Le DEB a été installé avec `dpkg`. L’AppImage a été lancée après la désinstallation du DEB et le noyau a enregistré le montage `fuse.HelloPhotons_0.1.0_amd64.AppImage`. Les deux paquets ont rouvert le projet M8 de 2 180 × 3 683 pixels sans le FITS d’origine, puis rétabli l’étirement GHS. [Prérequis FUSE](https://docs.appimage.org/user-guide/troubleshooting/fuse.html)

| Paquet testé | SHA-256 |
| --- | --- |
| `HelloPhotons_0.1.0_amd64.deb` | `59ce47ee2535191cbbf4a5328d6f2b64b5d19222025eb2268fb430e4e5e5e3a3` |
| `HelloPhotons_0.1.0_amd64.AppImage` | `83470c7e1d759bbbc3df9bdd5d52b5402b25fa9ad56377d932c3322e9ec545eb` |

Les paquets, les deux rapports de réouverture et le relevé du montage sont conservés dans `target/verified-linux-current-amd64/`. L’empaquetage local a utilisé le plugin AppImage de linuxdeploy extrait avec QEMU.

La tâche Linux de la matrice installe le DEB sur le runner, ouvre le projet synthétique de 32 × 24 pixels sous Xvfb et rétablit l’étirement. Elle désinstalle le DEB, puis répète le scénario avec l’AppImage et vérifie que le noyau signale son montage FUSE. Le script a passé les deux essais sous Ubuntu 22.04.5 x86‑64 émulé. Le rapport `target/verified-linux-current-amd64/linux-runtime.json` associe les résultats aux empreintes des deux paquets vérifiés. Le script s’exécute sur un Ubuntu de test sans installation HelloPhotons existante, avec Xvfb, xauth, FUSE 2 et les dépendances du DEB.

Sur Ubuntu sans session graphique, installer `xdg-utils`, `shared-mime-info` et `libfile-mimeinfo-perl`. Ce dernier fournit `mimetype`, qui permet à `xdg-mime` de reconnaître l’extension `.hellophotons` dans la base MIME partagée.

```bash
python3 scripts/test-linux-installers.py chemin/HelloPhotons_0.1.0_amd64.deb \
  chemin/HelloPhotons_0.1.0_amd64.AppImage linux-runtime.json
```

Le contrôle `cargo-deny --locked check licenses` passe sur le code courant. Dans l’AppImage testée, 250 fichiers correspondent à des paquets de build. 76 ont la même empreinte SHA-256 et 174 conservent le même identifiant de build ELF. L’inventaire relève aussi 33 liens symboliques, 5 répertoires vides et 13 fichiers propres à HelloPhotons ou produits par l’empaquetage, dont les scripts de lancement, les caches GTK et les schémas compilés. Les rapports se trouvent dans `target/verified-linux-current-amd64/origins/`.

Le build Linux conserve l’inventaire JSON avec les empreintes de l’AppImage, du runtime et de l’archive de notices, les liens symboliques et les correspondances avec les paquets binaires et sources de l’environnement de build. L’archive `appimage-notices.tar.gz` contient les 99 notices de l’AppImage testée, les 32 notices complémentaires sous `build-system/` et les 17 textes de licence référencés sous `usr/share/common-licenses/`. Le contenu et les empreintes ont été vérifiés avec la candidate Linux dans son environnement de build. Le résultat est conservé dans `target/verified-linux-current-amd64/exact-build-notices/`.

Le runtime embarqué dans cette candidate indique la révision `fedfad51acc2860b2916a1eef32ba4a500ff31ef`. Le lanceur `AppRun.wrapped` correspond octet pour octet au binaire `AppRun-x86_64` utilisé lors du build. La revue des licences et la mise à disposition des sources requises restent ouvertes. [Runtime AppImage et notices de ses dépendances](https://github.com/AppImage/type2-runtime/blob/fedfad51acc2860b2916a1eef32ba4a500ff31ef/LICENSE) · [Crédits et sources des composants](../CREDITS.md)

Pour refaire l’inventaire, lancer sur la machine de build Linux avec `squashfs-tools` et `binutils` installés.

```bash
python3 scripts/appimage-inventory.py chemin/HelloPhotons_0.1.0_amd64.AppImage inventaire-linux
```

Pour retrouver les versions sources Ubuntu, utiliser l’inventaire et l’horodatage de l’archive correspondant au build. Le script vérifie les signatures des fichiers `InRelease` avec le trousseau Ubuntu et les empreintes des index avant de produire le relevé des fichiers sources, leurs URL figées et leurs SHA-256. Il signale les versions absentes dans le rapport. [Vérification de l’archive Ubuntu](https://documentation.ubuntu.com/security/software-integrity/archive-verification/) · [Service Ubuntu Snapshot](https://snapshot.ubuntu.com/)

```bash
python3 scripts/appimage-ubuntu-sources.py inventaire-linux/appimage-inventory.json jammy 20261218T000000Z sources-linux --verify-downloads
```

Les 97 versions sources Ubuntu relevées dans l’AppImage figurent dans les index signés de l’instantané testé. Les 97 descripteurs `.dsc` ont les empreintes des index signés et listent les mêmes fichiers sources. Avec `--verify-downloads`, le script vérifie aussi la taille et l’empreinte SHA‑256 de chaque téléchargement en flux. Les 311 fichiers ont passé cette vérification le 18 décembre 2026. Le résultat par fichier se trouve dans `target/verified-linux-current-amd64/source-downloads/appimage-source-downloads.json`. La vérification n’extrait ni ne conserve les archives téléchargées.

Le runtime embarqué correspond au binaire publié par AppImage et à l’artefact x86‑64 du même build. Les 16 seuls octets différents se trouvent dans la section `.digest_md5`. Le journal du build et les symboles de débogage attestent la présence de libfuse 3.15.0 avec le correctif AppImage, squashfuse 0.5.2, musl 1.2.5-r11, zlib 1.3.2-r1, zstd 1.5.6-r2 et mimalloc 2.1.7-r0. Le rapport `target/verified-linux-current-amd64/sources/appimage-runtime-origin.json` associe ces versions aux empreintes relevées. [Build x86‑64 en amont](https://github.com/AppImage/type2-runtime/actions/runs/39320578745/job/118293253809) · [Runtime publié](https://github.com/AppImage/type2-runtime/releases/tag/continuous) · [Recette de libfuse et squashfuse](https://github.com/AppImage/type2-runtime/blob/fedfad51acc2860b2916a1eef32ba4a500ff31ef/scripts/common/install-dependencies.sh)

Le binaire `AppRun.wrapped` correspond à l’asset repris par Tauri et à l’asset publié par AppImageKit pour la révision `5735cc5bed206497cddfbd2a75e1982c2606c35d`. [Miroir Tauri](https://github.com/tauri-apps/binary-releases/releases/tag/apprun-old) · [Révision AppImageKit](https://github.com/AppImage/AppImageKit/commit/5735cc5bed206497cddfbd2a75e1982c2606c35d)

L’archive de la candidate contient aussi huit textes de licence sous `appimage-components/`, pour le runtime, ses six bibliothèques et AppRun. Le relevé joint indique les versions, les liens vers l’amont et les empreintes des textes. Les notices sont jointes quand l’inventaire reconnaît les binaires. Une autre révision est signalée comme non reconnue dans l’inventaire. La version vérifiée de l’archive est conservée dans `target/verified-linux-current-amd64/packaging-notices/`.

### Calculs externes

Les traitements GraXpert, RC Astro et StarNet ont un délai d’inactivité de deux minutes par mégapixel arrondi au supérieur, avec un minimum de 30 minutes et un maximum de deux heures. Seule une progression supérieure au dernier maximum relance ce délai. Une relance sur le processeur dispose de sa propre fenêtre. Les sondes de compatibilité et le solveur ASTAP, sans progression exploitable, conservent leurs délais totaux. La marge de calcul pour les phases silencieuses est un choix de fonctionnement. Elle ne prédit pas la durée réelle du traitement.

L’application regroupe le lanceur et ses descendants dans un Job Windows ou un groupe de processus Unix surveillé par un canal lié au parent. Les échanges temporaires sont verrouillés dès leur création. Après un arrêt forcé, le lancement suivant peut retirer les fichiers d’échange reconnus dans les répertoires marqués et abandonnés. Le test `cargo test -p hp-external --test shutdown` vérifie l’annulation, la perte du parent et la coexistence avec une autre instance.

Le moteur conserve en mémoire les 64 derniers Kio de chaque flux. Les diagnostics d’échec utilisent les codes de retour [documentés par ASTAP](https://hnsky.org/astap.htm) et un ensemble limité de causes reconnues. Les sorties brutes restent privées.

## Installeur Windows x64

Le binaire Windows x64 d’essai a été compilé depuis macOS avec GNU/LLVM et empaqueté avec NSIS 3.11. Le contenu de l’installeur comprend le binaire x64 et son chargeur WebView2. La matrice de diffusion utilise Windows avec MSVC. L’installation et le rendu avec WebView2 sur Windows restent à vérifier.

La tâche Windows exécute l’installeur NSIS en mode silencieux dans un dossier temporaire, puis lance l’exécutable installé. Comme les tâches macOS et Linux, elle doit afficher un projet synthétique autonome de 32 × 24 pixels, retrouver son centre, son zoom, son comparateur, son affichage linéaire et le dosage des étoiles, puis rétablir son instantané étiré sans le FITS source. Ce scénario a réussi sous macOS arm64, sous Rosetta et sous Ubuntu x86‑64 émulé avec le DEB et l’AppImage montée avec FUSE. La CI dépose `windows-runtime.json` avec le résultat et les empreintes des deux exécutables. Les contrôles d’installation, de délai et de rapport divergent ont été testés avec des processus simulés. L’essai Windows dans WebView2 reste à effectuer. [Installeur Windows Tauri](https://tauri.app/distribute/windows-installer/)

### Compiler et tester sous Windows

La cible de distribution Windows est `x86_64-pc-windows-msvc` avec un installeur NSIS `.exe`. Vous pouvez utiliser une VM Windows x64 locale sur SSD. Installer Visual Studio Build Tools 2022 avec **Développement Desktop en C++**, **MSVC v143 x64/x86** et un **SDK Windows 11**, puis le runtime Microsoft Edge WebView2, Rust stable x64 MSVC et Node.js 22. Vérifier que `curl.exe` et `tar.exe` sont accessibles. [Prérequis Windows de Tauri](https://v2.tauri.app/start/prerequisites/#windows)

Depuis la racine du dépôt, ouvrir PowerShell et charger l’environnement x64 avec `Launch-VsDevShell.ps1`. Adapter le chemin si Build Tools est installé ailleurs. [Environnement de développement Visual Studio](https://learn.microsoft.com/en-us/visualstudio/ide/reference/command-prompt-powershell?view=vs-2022)

```powershell
& "${env:ProgramFiles(x86)}\Microsoft Visual Studio\2022\BuildTools\Common7\Tools\Launch-VsDevShell.ps1" -Arch amd64 -HostArch amd64 -SkipAutomaticLocation
Get-Command cl.exe, link.exe, rc.exe, curl.exe, tar.exe
rustc -vV # Vérifier que host vaut x86_64-pc-windows-msvc

Set-Location app
npm.cmd ci
npm.cmd run tauri build -- --bundles nsis
Set-Location ..
```

Le script prépare ASTAP CLI et vérifie l’empreinte de son archive. L’installeur est produit dans `target/release/bundle/nsis/`.

Le [workflow Installeurs HelloPhotons](../.github/workflows/installers.yml) construit cette même cible sur `windows-latest`. Sur un tag de version correspondant à `tauri.conf.json` ou sur lancement manuel en mode test, il produit l’installeur et lance le scénario ci-dessous. En cas de succès, l’artefact `HelloPhotons-windows-x86_64` contient l’installeur et `windows-runtime.json`.

#### Vérifier l’installation

Pour rejouer le test, travailler depuis une copie du dépôt sur le disque de Windows et utiliser PowerShell 7.4 ou ultérieur dans une VM ou un compte de test. Dans la VM UTM, la politique PowerShell a refusé le lancement d’un script non signé depuis le lecteur optique et a permis son exécution depuis le disque local. L’installation silencieuse utilise un dossier temporaire et inscrit l’association `.hellophotons` dans le registre.

```powershell
$installer = Get-Item -Path target/release/bundle/nsis/*.exe
./scripts/test-windows-installer.ps1 -Installer $installer.FullName -Report target/release/bundle/nsis/windows-runtime.json
```

Le scénario vérifie l’association de fichiers, la réouverture d’un projet autonome dans WebView2 et le rétablissement de son étirement. Un premier installeur d’essai a été produit en compilation croisée depuis macOS. Le job Windows du 23 décembre a été bloqué avant son démarrage par la facturation GitHub Actions. [Job Windows du 23 décembre](https://github.com/arakeis/hellophotons/actions/runs/51354072883/job/158656906496)

#### Compiler depuis un Mac Apple Silicon

Le Mac peut compiler HelloPhotons et assembler l’installeur. Windows reste nécessaire pour tester l’installation. Procédure utilisée le 25 décembre 2026 avec Rust 1.100.1, LLVM 20.1.8, NSIS 3.13, le SDK Windows 10.0.26100 et le CRT 14.44 extraits par [xwin](https://github.com/Jake-Shadle/xwin) 0.10.0.

```bash
brew install llvm@20 makensis
rustup target add x86_64-pc-windows-msvc

SDK=/chemin/sans/espace/vers/le/SDK   # contient crt/ et sdk/
LLVM=$(brew --prefix llvm@20)/bin
export CC_x86_64_pc_windows_msvc=$LLVM/clang-cl CXX_x86_64_pc_windows_msvc=$LLVM/clang-cl
export AR_x86_64_pc_windows_msvc=$LLVM/llvm-lib PATH="$PATH:$LLVM"
export CFLAGS_x86_64_pc_windows_msvc="--target=x86_64-pc-windows-msvc /imsvc$SDK/crt/include /imsvc$SDK/sdk/include/ucrt /imsvc$SDK/sdk/include/shared /imsvc$SDK/sdk/include/um /imsvc$SDK/sdk/include/winrt"
export CXXFLAGS_x86_64_pc_windows_msvc="$CFLAGS_x86_64_pc_windows_msvc"
export INCLUDE="$SDK/crt/include;$SDK/sdk/include/ucrt;$SDK/sdk/include/shared;$SDK/sdk/include/um;$SDK/sdk/include/winrt"
export CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER=$(rustc --print sysroot)/lib/rustlib/aarch64-apple-darwin/bin/rust-lld
export CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS="-Lnative=$SDK/crt/lib/x86_64 -Lnative=$SDK/sdk/lib/um/x86_64 -Lnative=$SDK/sdk/lib/ucrt/x86_64"

cd app && npm ci
npm run tauri build -- --target x86_64-pc-windows-msvc --bundles nsis
```

L’installeur se trouve dans `target/x86_64-pc-windows-msvc/release/bundle/nsis/`. Le copier dans Windows et lancer le test ci-dessus.

#### VM Windows x64 sur Apple Silicon

Réserver cette VM émulée au test de l’installeur. Le 24 décembre, l’installateur Visual Studio y a échoué (`0x80131506`, `0x80131505`), `rustc` 1.101.0 s’y est arrêté sur une erreur interne et une compilation avec Rust 1.100.1 sur `STATUS_ACCESS_VIOLATION`. La cause n’est pas établie. Désactiver « Forcer le multicœur » dans UTM 5.0.9 n’y change rien, car QEMU 10.0.12 continue d’exécuter les cœurs virtuels en parallèle, et `rustc` 1.101.0 plante toujours. `rustc -vV` fonctionne avec Rust 1.100.1. Le script de test appelle cette commande, il faut donc définir `RUSTUP_TOOLCHAIN=1.100.1` avant de le lancer.

Les outils invités d’UTM permettent de lancer des commandes et de lire les journaux avec `utmctl exec`. Le test ouvre une fenêtre WebView2. Le lancer dans la session de l’utilisateur, par exemple avec une tâche planifiée `schtasks /it`.

Le paramètre `-TimeoutFactor` du script de test multiplie ses délais (de 1 à 20, 1 par défaut), sans changer les contrôles.

État au 25 décembre 2026 pour l’installeur 0.1.0 compilé sur Mac (SHA-256 `6e990ae35c227056d45963404ae56eea4a94aa34aff75f958bbda06ace8d93eb`). **Il n’est pas validé et ne doit pas être publié.**

- Réussi dans la VM : l’installation NSIS et l’affichage de la fenêtre HelloPhotons dans WebView2.
- Non obtenu : la réouverture du projet. La fenêtre est restée sur « No image open » pendant plus de dix minutes et l’essai a été interrompu à la main. Dans un second lancement, animations Windows coupées, la page n’a pas répondu en plusieurs minutes à une requête minimale de l’outil de débogage. La cause n’est pas établie. Le rendu WebGL sans carte graphique sur un processeur émulé est l’hypothèse à vérifier en premier.

Cet installeur contenait encore l’ancien éditeur ByeByeDonut en Python, retiré depuis.

Installeur refait le même jour sans Python ni Qt : 20 Mo, SHA-256 `c43f1f5073b9a7f5aae1bac972a15343d44bee6f3c562ac80b61f18bd2b2037c`. Compilé, **jamais lancé sous Windows**, donc à ne pas publier non plus. Il se trouve dans `target/diagnostics/windows-0.1.0-sans-python-non-valide/`.

Installeur 0.2.0 du 26 décembre : 21,4 Mo, SHA-256 `067ff5e379cc292a389ae45777c2ef00bda75e6854392472511a033a82560a43`, compilé depuis les sources de la 0.2.0 publiée (`eeb9e45`). Publié sur le site à la demande d’Arnaud, qui l’a ensuite essayé sur un vrai PC : installation et lancement réussis, premier essai concluant. Le [contrôle de réouverture sous Windows](https://github.com/arakeis/hellophotons/actions/runs/52817808491) a réussi le 30 décembre sur le commit `9e77b92`. Le fichier et son journal de compilation sont dans `target/diagnostics/windows-0.2.0/`.

L’installeur et les journaux de ces essais sont conservés localement dans `target/diagnostics/windows-0.1.0-non-valide/`.

#### Conserver les fichiers vérifiés

Après un test réussi, conserver l’installeur NSIS et son fichier `windows-runtime.json` dans `installer-artifacts/<version>/windows-x86_64/`. Ce dossier local est exclu de Git. Depuis la racine du dépôt, ces commandes vérifient l’empreinte avant la copie pour la release.

```powershell
$report = 'target/release/bundle/nsis/windows-runtime.json'
$result = Get-Content -LiteralPath $report -Raw | ConvertFrom-Json
if ($result.runtime.passed -ne $true -or (Get-FileHash -LiteralPath $installer.FullName).Hash -ne $result.installerSha256) {
    throw 'Le rapport ne valide pas cet installeur.'
}
$version = (Get-Content -LiteralPath app/src-tauri/tauri.conf.json -Raw | ConvertFrom-Json).version
$destination = New-Item -ItemType Directory -Force "installer-artifacts/$version/windows-x86_64"
Copy-Item -LiteralPath $installer.FullName, $report -Destination $destination.FullName
```

## Ouverture des projets depuis le système

L’association de `.hellophotons` est définie dans la [configuration de l’application](../app/src-tauri/tauri.conf.json). Elle ne concerne ni les FITS, ni les recettes JSON, ni les bilans d’empilement. Les scénarios des installeurs utilisent un nom de projet avec espaces et accents. Ils vérifient la restauration des réglages et de l’historique sans passer le chemin par `HP_FILE`.

- **macOS** — Le DMG contient un éditeur du type `fr.boostedminds.hellophotons.project`. Le test ouvre le document via Launch Services en ciblant la copie temporaire de l’application. Les demandes du Finder attendent que la fenêtre soit prête et suivent la confirmation habituelle des modifications en cours.
- **Windows** — Le test NSIS contrôle l’association dans le registre et la présence du chemin de fichier entre guillemets, puis lance l’exécutable installé avec le document en argument.
- **Linux** — Le DEB fournit le type `application/x-hellophotons` via [la déclaration MIME](../app/src-tauri/linux/hellophotons.xml). Le test vérifie la détection du type et le lanceur du bureau. L’AppImage accepte le même argument. Une AppImage portable utilisée sans intégration au bureau ne modifie pas les associations de la machine.

Les contrôles ne remplacent pas une application par défaut déjà choisie par l’utilisateur. Voir la [configuration des associations Tauri](https://v2.tauri.app/reference/config/#fileassociation) et le [format de la base MIME partagée](https://specifications.freedesktop.org/shared-mime-info/latest/ar01s02.html).

## Distribution signée

### Textes français et anglais

La configuration des futurs paquets déclare English et French pour NSIS (avec choix explicite) et les ressources en/fr d'InfoPlist.strings pour macOS. Le type Linux comporte déjà les deux descriptions. Les identifiants des associations restent inchangés. Contrôles de source : `node --test scripts/bundle-languages.test.mjs`. Le contrôle du paquet effectivement reconstruit et des interfaces système reste nécessaire ; voir [le suivi FR/EN de distribution](i18n/DISTRIBUTION-FREN.md).

La préparation conserve `latest.json` et son champ `notes` unique. Lorsqu'une feuille de route est fournie, elle exige pour la même version une entrée sous `## Notes de version` et une entrée sous `## Release notes`. Le champ `notes` contient les deux langues, anglais puis français, sans modifier les URL, signatures ou noms des artefacts.

`release-notes.md` contient la page de téléchargement bilingue utilisée par le workflow. Les fichiers supplémentaires `release-notes.en.md` et `release-notes.fr.md` permettent de reprendre chaque langue séparément. Les deux pages pointent vers les mêmes cinq paquets et la même archive de notices. Les notices et textes de licence eux-mêmes ne sont pas traduits par ce script.

Contrôle ciblé sans outil de signature : `node --test scripts/release-text.test.mjs`. La suite d'assemblage complète reste `node --test scripts/stage-release.test.mjs` et demande `minisign` dans le `PATH`.

La variante signée utilise les variables de dépôt suivantes.

- `HP_UPDATE_ENDPOINT` désigne l’adresse HTTPS de `latest.json` consultée par les versions installées.
- `HP_UPDATE_DOWNLOAD_BASE` désigne le dossier HTTPS de la version qui recevra les fichiers préparés.
- `HP_UPDATE_PUBKEY` contient la clé publique Tauri. La clé privée est stockée en secret dans `TAURI_SIGNING_PRIVATE_KEY`.

La tâche de préparation assemble les installeurs et leurs signatures dans l’artefact `HelloPhotons-distribution`. Elle exige les quatre cibles de la matrice et génère le manifeste `latest.json` et le texte de la page GitHub Releases dans `release-notes.md`, à partir des notes de la [feuille de route](ROADMAP.md). Le manifeste et la page utilisent les mêmes noms de fichiers, composés de la version, de la plateforme et de l’extension. Ces noms évitent les espaces que GitHub peut modifier au téléversement. La tâche joint l’inventaire et les notices Linux après avoir vérifié que les empreintes de l’archive de notices et de l’AppImage correspondent à l’inventaire. [Noms des fichiers GitHub Releases](https://docs.github.com/en/rest/releases/assets)

Avant de générer le manifeste, la tâche vérifie les quatre fichiers de mise à jour avec Minisign et la clé publique configurée pour Tauri. La version annoncée doit figurer dans le commentaire signé de chaque fichier. L’assemblage échoue si le paquet ou ce commentaire a été modifié, ou si la version signée est différente. [Vérification avec Minisign](https://jedisct1.github.io/minisign/#verifying-a-file) · [Mises à jour signées dans Tauri](https://v2.tauri.app/plugin/updater/)

Pour rejouer les tests d’assemblage signés depuis la racine du dépôt, mettre `minisign` dans le `PATH` et lancer `node --test scripts/stage-release.test.mjs`. Les contrôles alpha se lancent avec `node --test scripts/stage-alpha.test.mjs`. Les tests génèrent leur propre clé.

Le contenu de `release-notes.md` sert de corps à la page de téléchargement. Les URL publiées pour `latest.json` et pour ses fichiers doivent être accessibles aux installations clientes sans connexion à GitHub. À la publication, vérifier les URL effectivement exposées par GitHub et celles annoncées dans le manifeste. La variante signée vérifie la présence d’une nouvelle version au lancement et attend l’accord de l’utilisateur avant de l’installer. La version annoncée doit correspondre à la version couverte par la signature. [Fichiers GitHub Releases](https://docs.github.com/en/rest/releases/assets) · [Documentation Tauri](https://v2.tauri.app/plugin/updater/)

Sur Linux, la mise à jour intégrée est réservée à l’AppImage. Les installations DEB se mettent à niveau avec le gestionnaire de paquets.

## Essai local de la mise à jour

`bash scripts/test-signed-update.sh` part de la candidate macOS locale 0.1.0, construit un bundle 0.1.1 avec une clé de test et utilise un serveur HTTPS sur l’interface de boucle locale. Il vérifie l’installation de la version valide sur une copie jetable et contrôle le refus d’une archive modifiée ainsi que d’une version annoncée différente de la version signée. Le test utilise une autorité de certification temporaire limitée à son client HTTPS.

Sous Linux, le même script prend deux AppImages déjà construites, versions 0.1.0 et 0.1.1. Il signe l’artefact 0.1.1 avec une clé jetable, vérifie les refus avant remplacement et contrôle que le fichier installé est identique à l’AppImage téléchargée et conserve son mode exécutable.

```bash
bash scripts/test-signed-update.sh chemin/HelloPhotons_0.1.0_amd64.AppImage chemin/HelloPhotons_0.1.1_amd64.AppImage
```

Le test Linux a remplacé une copie jetable de l’AppImage 0.1.0, après avoir ignoré une annonce à la version installée et refusé une archive modifiée ainsi qu’une version annoncée différente de la version signée. Le fichier installé était identique à l’AppImage 0.1.1 téléchargée et avait conservé ses permissions. La même AppImage 0.1.1 a été lancée avec FUSE sous Ubuntu x86-64 émulé et a rétabli l’étirement du projet synthétique. Le paquet et les rapports des essais sont conservés dans `target/verified-linux-signed-update/`. Les clés et le serveur étaient réservés aux essais locaux.

### Bêta publique macOS

Le [script de signature](../scripts/build-signed-macos.sh) utilise un trousseau temporaire sur le runner Mac. Configurer les secrets Apple dans GitHub, exclusivement pour ce parcours. Fournir l’identité complète Developer ID Application, le certificat PKCS#12 encodé en base64, son mot de passe, le compte Apple, le mot de passe d’application et l’identifiant d’équipe. Les noms sont dans [le workflow](../.github/workflows/installers.yml). Le certificat et le trousseau sont retirés après usage. Le parcours de test ne nécessite aucune de ces données.

Tauri signe et notarise le bundle avec le runtime durci. Le script signe le DMG final, exige le statut `Accepted` de `notarytool` et agrafe le ticket. Le [contrôle macOS](../scripts/test-macos-installer.py) exige la chaîne Developer ID de l’équipe, l’horodatage sécurisé et le runtime durci de HelloPhotons et de `hp-astap` dans les deux copies. Il valide les tickets du DMG et des applications, exécute `syspolicy_check distribution`, compare les deux paires de CDHash et enregistre les SHA-256. La signature de mise à jour Tauri est vérifiée séparément. Un test réel depuis un téléchargement placé en quarantaine reste requis avant la bêta. Aucun de ces contrôles n’atteste la notarisation de l’alpha existante.

[Configuration macOS Tauri](https://v2.tauri.app/reference/config/#macconfig) · [Signature Tauri](https://v2.tauri.app/distribute/sign/macos/) · [Signature Apple](https://developer.apple.com/documentation/xcode/creating-distribution-signed-code-for-the-mac/) · [Notarisation Apple](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution).

## Images et données astronomiques

L’accueil et les fiches du mini-wiki affichent le crédit de chaque image avec les liens vers sa source et ses conditions d’utilisation. Le relevé par fichier figure dans les [crédits des images](../app/public/welcome/CREDITS.md). Les éventuels droits de tiers sur les images distribuées via la NASA restent à examiner lors de la revue de diffusion. [Conditions NASA](https://www.nasa.gov/nasa-brand-center/images-and-media/) · [Conditions ESA/Hubble](https://esahubble.org/copyright/) · [Conditions ESA/Webb](https://esawebb.org/copyright/)

OpenNGC et HYG sont embarqués avec leurs notices. L’étalonnage Gaia télécharge les données du champ pendant le traitement. L’ESA publie ces données sous licence CC BY-NC 3.0 IGO et prévoit une autorisation préalable pour un usage commercial. La revue de diffusion doit donc traiter l’usage de Gaia et les logiciels installés séparément. [Crédits du projet](../CREDITS.md) · [Licence Gaia](https://www.cosmos.esa.int/web/gaia-users/license) · [Conditions du centre de données de l’ESA](https://www.cosmos.esa.int/web/esdc/terms-and-conditions)

## Vérification du nom

Domaine retenu par Arnaud le 23 décembre 2026 : `hellophotons.org`. Le récepteur de contributions utilise `https://www.hellophotons.org/v1/feedback`.

Le 18 décembre 2026, le registre RDAP du `.com` a renvoyé un enregistrement pour `hellophotons.com`. Le registre RDAP du `.app` a renvoyé une réponse 404 pour `hellophotons.app`. Ce résultat indique l’absence de fiche publique à cette date. Ces vérifications historiques précédaient le choix de `hellophotons.org`. [Registre RDAP .com](https://rdap.verisign.com/com/v1/domain/hellophotons.com) · [Registre RDAP .app](https://pubapi.registry.google/rdap/domain/hellophotons.app)

### Usages proches repérés le 18 décembre 2026

| Nom | Produit ou dossier repéré |
|---|---|
| Photon by Aftershoot | Éditeur photo RAW de bureau avec accompagnement pendant la retouche. Deux index secondaires signalent la demande américaine `50005520`, déposée le 21 juillet 2026 pour des logiciels téléchargeables de traitement d’images en classe 9. Son statut actuel reste à confirmer dans le registre américain. [Produit Aftershoot](https://getphoton.com/) · [Notice Justia](https://trademarks.justia.com/500/05/photon-by-50005520.html) · [Notice Trademarkia](https://www.trademarkia.com/photon-by-aftershoot-50005520) · [Dossier USPTO](https://tsdr.uspto.gov/#caseNumber=50005520&caseSearchType=US_APPLICATION&caseType=DEFAULT&searchType=statusSearch) |
| Photon Studio | Éditeur d’images de bureau distribué par Tenzen Studio. [Produit Tenzen Studio](https://www.tenzen.studio/photon/) |
| Photon Camera | Application de prise de vue RAW pour iPhone éditée par LateNiteSoft. [Produit LateNiteSoft](https://latenitesoft.com/) |

Ces usages donnent des noms précis à intégrer à la recherche de similarité pour HelloPhotons. Les termes à vérifier comprennent `HelloPhotons`, `Hello Photons`, `HelloPhoton`, `Hello Photon`, ainsi que les combinaisons avec `Photon` ou `Photons` pour des logiciels téléchargeables de traitement d’images. La classe 9 couvre notamment les programmes informatiques téléchargeables. [Classification de Nice, classe 9](https://nclpub.wipo.int/enfr/pdf-download.pdf?classNumber=9&dateInForce=20260101&lang=enfr&tab=&viewMode=flat#page=9)

La consultation de DATA INPI a rencontré une vérification d’accès. Les interfaces TMview et Global Brand Database n’ont pas fourni de résultats interrogeables dans cette session. La disponibilité du nom en France et dans l’Union européenne reste à établir par une recherche dans les registres et une analyse des produits et services associés aux marques proches. [Recherche de marques INPI](https://www.inpi.fr/ressources/propriete-intellectuelle/rechercher-une-marque-base-marques) · [Guide de recherche EUIPO](https://www.euipo.europa.eu/en/trade-marks/before-applying/availability) · [Global Brand Database](https://branddb.wipo.int/)

## Signalement des nouvelles versions (ticket #16)

Le client de signalement consulte `https://www.hellophotons.org/app-versions.json` en lecture seule. La source locale est [website/app-versions.json](../website/app-versions.json). Ce fichier est distinct de `latest.json`, réservé aux mises à jour signées. Le signalement ne télécharge ni n’installe de paquet. Le canal du client est déclaré explicitement dans `app/src-tauri/src/version_notice.rs` (`Alpha` pour la distribution actuelle) ; il ne se déduit pas de `0.3.0`.

Le schéma 1 décrit `releases`, avec pour chaque entrée une version SemVer sans préfixe `v`, un canal `alpha` ou `stable`, les cibles disponibles et une `pageUrl` HTTPS sur le site officiel. Une cible ne figure qu’une fois par canal. Les cibles sont `darwin-aarch64`, `darwin-x86_64`, `windows-x86_64` et `linux-x86_64`. Une alpha reçoit les annonces alpha et stable ; une stable reçoit uniquement les stables. Les préversions sont comparées selon SemVer et les métadonnées de build n’annoncent pas à elles seules une nouvelle version.

Au lancement, la vérification s’effectue au maximum une fois par 24 h. Une recherche manuelle dans À propos contourne ce délai. « Plus tard » masque le rappel jusqu’à une version supérieure, sans retirer l’information d’À propos. Les préférences sont locales, sous `hp.versionNotice.v1` ; aucun projet ni fichier d’image n’est transmis. Une erreur de réseau ou de contrat reste distincte d’une confirmation « à jour ».

### Préparer et publier une annonce

1. Préparer les paquets et notes de version et contrôler leur disponibilité avant l’annonce. Une livraison partielle conserve les versions précédentes pour les cibles encore indisponibles ; ne pas annoncer un paquet simplement prévu.
2. Mettre à jour `website/app-versions.json` et les liens de téléchargement du site. Lancer `node scripts/check-version-notice.mjs`, puis `node --test scripts/check-version-notice.test.mjs`. Le contrôle compare les trois versions du dépôt et les liens des paquets annoncés ; il ne contrôle pas leur disponibilité publique. Le validateur Rust contrôle également le JSON pendant ses tests.
3. Lors d’une diffusion explicitement demandée, sauvegarder l’annonce précédente si elle existe. Transférer le nouveau JSON sous un nom temporaire puis le remplacer par renommage. Pour la première publication, vérifier les fichiers via la liste FTP avant de sonder leurs URL publiques.
4. Conserver les deux fichiers Apache de [l’archive web](#préparer-le-lot-et-le-site), y compris la règle de cache de `app-versions.json` à la racine. Elle fournit `Cache-Control: no-cache` et `Content-Type: application/json; charset=utf-8` ; ne pas mettre ce JSON sous les règles de comptage des téléchargements.
5. Vérifier le fichier et ses en-têtes sur les deux hôtes HTTPS. L’adresse canonique avec www doit répondre directement en 200, sans redirection ; le client refuse les redirections, les autres statuts et les corps de plus de 64 Kio. Vérifier aussi la page annoncée et ses paquets. En cas d’erreur, restaurer le JSON précédent.

L’annonce correspond aux paquets effectivement disponibles. La compilation et les tests ne la publient pas. Les anciennes installations ne contenant pas le client doivent d’abord être mises à niveau manuellement.

### Contrôles de développement

`cargo test -p hellophotons --lib version_notice --no-default-features` couvre le contrat, les versions, canaux et cibles, le masquage, les URL et les réponses HTTP locales (dont les erreurs et la limite de lecture). `npm test` couvre le contrôleur, ses préférences, les requêtes concurrentes et les protections du parcours signé extrait.

Dans l’application, `HP_UI_CONTRACT=version_notice`, `HP_AUTOTEST=CHEMIN_RAPPORT`, `HP_FILE=CHEMIN_FITS` et `HP_VERSION_NOTICE_SCENARIO=available|current|unsupported|unavailable` lancent un contrôle natif avec une vraie image. La recherche automatique est désactivée et les réponses IPC sont simulées, sans connexion au site. Le contrôle compare les octets d’aperçu et le projet avant/après, vérifie le focus, le parcours À propos et le masquage. Les autres contrôles sous `HP_AUTOTEST` ou `HP_UI_CONTRACT` restent également sans connexion automatique au fichier de versions.
