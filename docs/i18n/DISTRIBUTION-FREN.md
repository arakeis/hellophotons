# Distribution FR/EN — travaux du coordinateur

23/12/2026. Travail indépendant des fichiers réservés aux agents A1, A5 et A6.

## Réalisé

- `scripts/stage-release.mjs` produit une page bilingue et deux pages séparées (`release-notes.en.md`, `release-notes.fr.md`).
- Les libellés système, instructions AppImage/DEB et liens de notices sont disponibles dans chaque langue.
- Le manifeste Tauri conserve son champ `notes` unique et son schéma. Avec une feuille de route fournie, les notes FR et EN de la même version sont obligatoires ; l'absence de traduction provoque un échec avant la création du dossier de sortie.
- `docs/ROADMAP.md` contient les notes anglaises 0.1.0 correspondant aux notes françaises existantes. Les autres modifications utilisateur du fichier sont conservées.
- Les URL, noms des paquets, signatures et textes légaux ne sont pas modifiés pour la traduction.

## Preuves

- `node --test scripts/release-text.test.mjs` : 3 tests réussis, version exacte et séparation des langues, parité des liens et présence des notes de la version configurée.
- `node --check scripts/stage-release.mjs` : réussi.
- `git diff --check` : réussi.
- Premier essai de `node --test scripts/stage-release.test.mjs` : outil `minisign` absent (`spawn minisign ENOENT`) pendant la création des fixtures.
- Puis copie temporaire du [binaire officiel Minisign 0.12 pour macOS](https://github.com/jedisct1/minisign/releases/tag/0.12), extraite dans `/tmp/hellophotons-minisign-tools`, sans installation système. `codesign --verify --strict` réussi. Version compatible avec les clés Ed25519 des fixtures existantes.
- `PATH="/tmp/hellophotons-minisign-tools:$PATH" node --test scripts/stage-release.test.mjs scripts/release-text.test.mjs` : **10 tests réussis**, aucun échec ni test ignoré. Les contrôles de signature existants restent exécutés avec le véritable outil.

## Reste à vérifier

Vérifier les métadonnées des paquets et les ressources Qt avec les agents responsables. Aucun paquet publié, installé ou téléversé dans ce lot.

Le MCP reste une interface séparée en lecture seule : identifiants d'outils, schémas et données machine à conserver. Sa présentation humaine et ses notices devront être explicitement traitées lors de l'intégration finale, sans prétendre qu'une traduction de la fenêtre modifie la langue de son client.

## Métadonnées des paquets

Le coordinateur a ajouté les langues English/French au NSIS, avec sélecteur explicite et anglais en repli. La description d'association par défaut est « HelloPhotons project » ; nom interne, extension, UTI et MIME restent identiques. Le descripteur Linux conserve son texte anglais et sa variante française existants.

Sur macOS, `Info.plist` ajoute les localisations en/fr et la région de développement anglaise. Les deux `InfoPlist.strings` sont inclus dans `Contents/Resources/<langue>.lproj` via `bundle.macOS.files`, avec les descriptions française et anglaise. La localisation de ces noms suit les [ressources InfoPlist.strings décrites par Apple](https://developer.apple.com/documentation/uniformtypeidentifiers/defining-file-and-data-types-for-your-app) et la [résolution du nom de type de document](https://developer.apple.com/documentation/appkit/nsdocumentcontroller/displaynamefortype:). Les options du paquet ont été vérifiées dans le schéma Tauri installé (`app/node_modules/@tauri-apps/cli/config.schema.json`).

`node --test scripts/bundle-languages.test.mjs` : 2 tests réussis, identifiants d'association inchangés et ressources FR/EN parsées par `plutil`. `plutil -lint` réussit sur les trois fichiers Apple. Ces contrôles ne prouvent pas encore le contenu du paquet reconstruit, le choix réel de langue dans Finder ou l'installeur Windows. Reprendre ces points lors de l'assemblage/recette finale ; ne pas tester en remplaçant les associations choisies par l'utilisateur.

## Résultat de l’intégration du 24/12/2026

Les métadonnées et ressources du paquet Mac final et de ses deux variantes Qt ont été vérifiées par A8 ; douze tests de distribution passent. Voir [recette finale](REVUE-ET-RECETTE-FINALE.md). Le coordinateur vérifie la signature stricte et l’empreinte de l’exécutable remis. Les limites Finder, sélecteurs, installeurs Windows/Linux/Intel, notarisation et diffusion demeurent explicites. Le MCP demeure une interface séparée en français, sans propagation de la langue de la fenêtre ni changement de protocole ; aucune couverture anglaise de ses descriptifs n’est revendiquée.
