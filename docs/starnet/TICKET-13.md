# StarNet · Ticket #13

30 décembre 2026 · [Ticket](https://github.com/arakeis/hellophotons/issues/13) · [Maquette 48](../../mockups/48-activer-starnet.html)

**État.** Maquette simplifiée validée et intégrée dans les sources de HelloPhotons en français et en anglais.

## Diagnostic de l’alpha 0.2.0

- `app/src-tauri/src/star_layers.rs::star_engines` cherche `starnet2` dans PATH et trois chemins fixes ; le chemin manuel prend la priorité. Un ancien chemin manuel invalide empêche la recherche automatique. Le programme est reconnu par son nom et son existence, sans interrogation de sa version, de ses capacités ni de son aptitude à démarrer.
- `terms` cherche deux noms de fichier près du programme, dans un dossier de documentation relatif, puis dans deux emplacements globaux. Une archive portable avec licence déplacée ou renommée peut être privée du bouton d’accord. À l’inverse, la licence globale de `/usr/share/doc` ou de `C:\Program Files` peut être retenue pour un programme indépendant, sans vérifier leur correspondance.
- La reconnaissance du texte repose sur les mots `starnet` et `license`, pas sur une provenance officielle ou un texte complet connu.
- Le navigateur ne conserve que l’empreinte dans `hp.starnetLicense`. Il manque la date, la version applicable et une identité structurée. Le contrôle par empreinte avant traitement existe déjà : il faut le conserver et l’étendre au nouveau mécanisme de résolution.
- L’interface mélange chemin, état de détection et accord dans une phrase. En cas d’échec de la commande, elle affiche « introuvable » ; il faut distinguer l’erreur technique.
- Le programme reçoit déjà les options `--input`, `--output` et `--machine-progress`. Le fait qu’un ancien StarNet fonctionne dans Siril ne prouve pas sa compatibilité avec ces échanges. Les prérequis de l’image, du projet et de StarXTerminator restent distincts de l’accord StarNet.

La configuration de la personne ayant signalé le problème est inconnue. **Cause du signalement non établie** : version exacte de HelloPhotons, système, chemin et version StarNet, état affiché et dimensions/état de l’image manquent. Ne pas présenter ces risques confirmés dans le code comme une reproduction de son incident.

## Vérification officielle

Sources consultées le 30 décembre 2026 :

- [Présentation des CLI](https://starnetastro.com/cli-tools/) : StarNet2 2.6.2 sur les quatre plateformes ; les générations anciennes ont des capacités différentes.
- [Emplacements des installeurs](https://starnetastro.com/documentation/cli-installers/) : `/usr/local/bin` et `/usr/local/share/doc/starnet2` sur Mac ; `C:\Program Files\StarNet2\bin` sur Windows. Les archives restent portables, avec modèles et bibliothèques conservés. Les installeurs ont leur propre accord, à respecter.
- [Format du flux officiel](https://starnetastro.com/cli-tools/latest-versions/) et [JSON](https://starnetastro.com/cli-tools/latest.json) : version, build, plateforme, URL, taille et SHA-256 des paquets. Le flux donne les dernières versions, pas une table universelle des licences des versions antérieures.

Les quatre archives officielles ont été téléchargées via les URL du flux, puis vérifiées par taille et SHA-256 avant lecture de leur documentation.

| Paquet | Taille | SHA-256 de l’archive |
| --- | ---: | --- |
| macOS ARM64 2.6.2 build 0242 | 127 977 753 octets | `dfeb471e983a9de1233b439a8c56d3e373ed26e37c85aababe737187d164d20f` |
| macOS x64 2.6.2 build 0242 | 151 943 354 octets | `e0af667ae9d1a0e6d869d5fdef1738aa2c9077dc62bcbada706a88d9cc6a524a` |
| Windows x64 2.6.2 build 0242 | 192 822 891 octets | `fbd5c7bdbbbee0cdbabf101b2c7ac2af3d33e3c477f9585f38f98b882f1551a0` |
| Linux x64 2.6.2 build 0242 | 151 481 786 octets | `066a7683f0321ae8400d3bc1023a48747ac228e1d14e76b5d39c4e48cbce4920` |

Leur `LICENSE.txt` propre à StarNet est identique octet par octet, ainsi qu’au fichier installé sur ce Mac : révision **2026-09-07**, SHA-256 `0c94b892390f7a24c3717ed2169537443009ce5ea9e4727c20ab8060b36dbb6b`.

La licence autorise sous conditions l’appel du CLI installé séparément. La section 2 impose notamment l’identification du produit, la présentation de l’accord complet et l’acceptation affirmative avant activation ; un même texte ne demande pas de nouvel accord, un texte révisé en demande un. Les sections 2 et 5 encadrent strictement la redistribution et dirigent les téléchargements vers les sources officielles. La section 9 rattache les conditions à la copie distribuée ; de nouvelles conditions ne remplacent pas rétroactivement celles d’une ancienne copie.

En conséquence, prévoir un manifeste versionné reliant **produit + plateforme + version/build + provenance vérifiée + empreinte du texte**, sans prendre la licence de la dernière version pour une ancienne installation. Conserver localement le texte officiel récupéré pour sa lecture hors ligne. Le repli réseau télécharge directement le paquet officiel exact en temporaire, contrôle l’archive et n’en lit que les conditions ; il n’installe ni ne publie le programme. Une récupération peut peser environ 128 Mo sur Mac ARM64 ou 193 Mo sur Windows. L’interface indique la taille et permet d’annuler le téléchargement. Une source officielle fournissant directement le texte pourrait alléger cette étape si elle est identifiée et vérifiée ultérieurement. Aucun miroir ni redistribution publique des exécutables, modèles ou archives. Le texte présent dans la maquette sert à la revue privée du parcours ; aucun embarquement dans une distribution publique décidé ici.

Sur le Mac, `starnet2 --version` répond 2.6.2 et `--machine-info` fournit le schéma `starnetastro.cli.machine-info.v1`, produit `starnet2`, build `0242`, CoreML, entrées/sorties FITS et suivi machine. Son document décrit un minimum de 512 pixels de côté, ou 256 avec `--upsample`. Ces commandes d’information n’effectuent pas de séparation. Aucun essai natif Windows réalisé ; la vérification d’archive n’en tient pas lieu.

Preuves locales dans `target/diagnostics/starnet-13/` : flux JSON, archives, provenance par plateforme, licence et contrôles de maquette. Les notices des bibliothèques du paquet ne doivent jamais être confondues avec la licence du produit.

## Maquette simplifiée

Dans Réglages → Logiciels externes, la ligne StarNet affiche le problème rencontré et une seule action. **Configurer StarNet…** regroupe les problèmes d’installation. **Activer StarNet…** regroupe les problèmes de licence. Quand StarNet est prêt, la ligne affiche son état. **Détails** donne accès au chemin, à la version et à la relecture des conditions acceptées.

Le panneau d’activation ouvre la licence complète si elle est vérifiée. Il propose d’abord de la récupérer si elle manque. La sélection manuelle d’un fichier reste soumise à vérification. La licence s’affiche en anglais avec sa révision. L’activation demande un clic explicite et « Pas maintenant » laisse StarNet désactivé. Les problèmes propres à l’image resteront à l’étape « Séparer les étoiles ».

Le menu « Exemple » permet d’essayer sept cas. Les actions de la maquette sont simulées, avec le texte officiel vérifié du CLI 2.6.2 pour l’exemple de lecture.

### Vérification de la maquette

Sept cas vérifiés aux largeurs 360, 728 et 1 280 pixels. Navigation au clavier, refus, récupération simulée, activation et relecture vérifiés hors ligne. Le texte affiché correspond exactement à la licence extraite des deux archives. Rapport local `target/diagnostics/starnet-13/mockup-simplified-checks.json`.

## Comportement intégré

La carte StarNet reprend la présentation des licences RC Astro. La ligne StarNet2 affiche le statut et l’action utile à droite. Une licence active s’affiche en vert avec le même libellé que RC Astro.

- La détection privilégie les emplacements habituels puis le PATH. Le programme peut être choisi à la main. Le CLI doit démarrer, s’identifier et annoncer les échanges FITS flottants utilisés par HelloPhotons. Un modèle présent à l’emplacement attendu est requis.
- Les versions stables StarNet2 2.x à partir de la 2.6.2 peuvent être reconnues si le numéro de build est numérique, le protocole machine v1 est compatible et les options, formats, modèle et conditions sont vérifiés. Le panneau affiche la version et le build détectés. Un nouveau paquet doit fournir le texte de licence connu dans sa propre installation. Une empreinte inconnue suspend l’activation.
- La récupération d’une licence absente et le recours au cache sont réservés au paquet vérifié **StarNet2 2.6.2, build 0242**. Les archives officielles macOS ARM64, macOS x64, Windows x64 et Linux x64 ont été vérifiées par taille et SHA-256. Elles contiennent toutes exactement la licence du 7 septembre 2026. La table indique quelle archive s’applique à chaque variante. Une nouvelle version doit être vérifiée avant d’ajouter sa correspondance.
- Le texte fourni à côté de l’exécutable ou dans la documentation de son installation est contrôlé par son empreinte. S’il manque pour le paquet vérifié ci-dessus, on peut sélectionner le fichier authentique ou récupérer l’archive officielle depuis StarNet. HelloPhotons vérifie l’archive, en lit la licence et ne conserve que ce texte en cache local. Un fichier contradictoire du paquet prend la priorité sur le cache et suspend l’activation.
- L’acceptation explicite conserve la date UTC, l’empreinte, la révision, le produit et la version du CLI dans les données locales de HelloPhotons. Une ancienne empreinte isolée n’est pas convertie en reçu daté. Un accord est réutilisable lorsque les conditions vérifiées restent les mêmes. L’exécutable et la licence sont revérifiés avant d’utiliser un aperçu ou de lancer une séparation.
- Les réglages actualisent la disponibilité de l’étape 8 dans le projet ouvert. L’étirement, l’ordre des traitements et le minimum de 256 pixels de chaque côté relèvent de l’étape « Séparer les étoiles ».

## Vérification de l’intégration

Compilation TypeScript/Vite, 272 tests d’interface et 118 tests Rust réussis, dont trois nouveaux contrôles StarNet. Les 23 tests Rust marqués comme manuels restent ignorés. Sur macOS, lancer les tests depuis le chemin physique du volume. Tauri refuse le lien symbolique `target` dans le test de l’installeur signé.

Le contrôle d’interface avec un CLI simulé vérifie en français et en anglais l’affichage du texte complet, le refus, l’acceptation et la relecture. Le scénario `HP_UI_STARNET` isole les données du test dans le dossier du rapport. Le parcours natif macOS vérifie la détection du vrai CLI, le refus, un accord de test isolé, sa relecture en anglais après redémarrage, le blocage d’un texte contradictoire et la récupération officielle suivie de sa conservation locale sans accord implicite. Les rapports locaux sont dans `target/diagnostics/starnet-13/`.

Le signalement d’origine reste à reproduire avec sa configuration. Le paquet Windows a été audité et le test natif Windows reste à faire.
