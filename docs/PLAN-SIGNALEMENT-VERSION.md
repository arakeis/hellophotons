# Signaler une nouvelle version — ticket #16

Travail du 30 décembre 2026 pour [le ticket #16](https://github.com/arakeis/hellophotons/issues/16). La maquette 54 a été validée par Arnaud (« ok, tu peux l’implémenter »), puis intégrée localement. Le cadrage ci-dessous est conservé comme contrat ; le bilan de validation figure à la fin. Aucun fichier public déployé et aucune installation remplacée.

## État constaté dans le dépôt

- La version courante est `0.3.0` dans `Cargo.toml`, `app/package.json` et `app/src-tauri/tauri.conf.json`. Elle est distribuée comme alpha sans suffixe SemVer. Le canal ne peut donc pas être déduit du numéro.
- `app/src/main.ts`, autour de `checkForUpdate`, possède déjà une recherche via `@tauri-apps/plugin-updater`, suivie d’une proposition d’installation. Elle dépend de `updater_configured`.
- `app/src-tauri/src/lib.rs` n’active cet installeur que si la configuration contient notamment une clé publique et des endpoints HTTPS. Sur Linux, il est réservé à l’AppImage. La configuration courante ne contient pas de section updater.
- `app/index.html` possède déjà `#update-available` dans la barre supérieure et `#check-update` / `#update-status` dans Réglages → À propos. Ces commandes sont cachées au départ. Le bouton supérieur ouvre actuellement l’aide puis lance la recherche interactive d’installation.
- `scripts/stage-release.mjs` produit un `latest.json` pour les paquets signés, avec URL et signatures des exécutables. Ce script exige les quatre cibles et une clé de vérification. Il ne convient pas à l’annonce des distributions alpha manuelles.
- `website/index.html` contient la section de téléchargement `#alpha`. `docs/DISTRIBUTION.md` décrit la publication manuelle et les cinq paquets actuels. `tools/suivi-php/apache/racine.htaccess` ne règle actuellement le cache que pour les fichiers HTML.
- `reqwest`, `serde_json` et `tauri-plugin-opener` sont déjà utilisés. `semver` figure dans `Cargo.lock` comme dépendance transitive ; son utilisation directe nécessitera une déclaration dans le manifeste de l’application.

Ces constats portent sur les fichiers locaux, pas sur une vérification du serveur public. Ne pas sonder une URL de fichier absent avant sa publication, conformément à la mémoire de diffusion.

## Comportement proposé

1. Après l’affichage de la fenêtre, vérifier en arrière-plan les annonces au maximum une fois par 24 h. Une recherche manuelle dans À propos contourne ce délai.
2. Afficher « Version {version} disponible » dans l’emplacement supérieur existant, sans fenêtre imposée et sans prendre le focus. Le clic ouvre À propos, où une seule action principale « Voir la nouvelle version » ouvre la page officielle dans le navigateur.
3. « Plus tard » masque le signalement automatique pour cette version, jusqu’à une version supérieure. La version reste consultable dans À propos ; une recherche manuelle peut la présenter à nouveau sans effacer le choix mémorisé.
4. Une réponse valide peut annoncer une nouvelle version ou confirmer que la version installée est la plus récente pour ce canal et cette cible. Une erreur affiche seulement, lors d’une recherche manuelle, « Impossible de vérifier les versions pour le moment. »
5. La vérification ne modifie ni projet, ni historique, ni `busy`, ni pixels. Un traitement en cours continue normalement. Aucun téléchargement de paquet ni installation ne découle de ce signalement.
6. La première version contenant ce mécanisme doit être installée manuellement. Les anciennes installations 0.3.0, qui ne contiennent pas le client, ne recevront pas rétroactivement une notification.

Textes anglais correspondants : « Version {version} available », « View the new version », « Later », « Unable to check for new versions right now. ». Employer les catalogues FR/EN et du texte brut, jamais du HTML issu du serveur.

### Coexistence avec l’installation signée

Le signalement fonctionne sur toutes les distributions prises en charge, y compris les DEB. Il ne dépend pas de `updater_configured`.

Extraire le parcours signé existant dans un contrôleur séparé en conservant ses protections, son téléchargement vérifié et ses tests. Le contrôle automatique d’annonce devient le seul propriétaire du signalement supérieur. Dans un build configuré pour l’installation signée, garder une action secondaire explicite dans À propos pour rechercher une mise à jour signée et suivre le parcours existant. Cette action ne s’affiche pas dans l’alpha non configurée. Aucun appel de téléchargement ou d’installation depuis « Voir la nouvelle version » ou depuis la recherche automatique. Les deux opérations ont des états et libellés distincts et ne peuvent pas lancer deux fenêtres concurrentes.

## Contrat du fichier d’annonce

URL proposée : `https://www.hellophotons.org/app-versions.json`. Source : `website/app-versions.json`. Le nom diffère volontairement du `latest.json` signé.

Exemple de contrat avec la version réellement publiée aujourd’hui ; ce bloc est documentaire, il n’est pas une annonce en ligne :

```json
{
  "schemaVersion": 1,
  "releases": [
    {
      "version": "0.3.0",
      "channel": "alpha",
      "targets": [
        "darwin-aarch64",
        "darwin-x86_64",
        "windows-x86_64",
        "linux-x86_64"
      ],
      "pageUrl": "https://www.hellophotons.org/#alpha"
    }
  ]
}
```

- `schemaVersion` vaut exactement `1`. Une autre version produit un état indisponible, jamais « à jour ».
- `releases` décrit les dernières versions effectivement publiées par canal et groupe de cibles. Une livraison partielle peut utiliser plusieurs entrées de versions différentes avec des cibles disjointes. Deux entrées pour un même couple canal/cible sont refusées.
- `channel` appartient à `alpha` ou `stable`. La version de l’application porte un canal défini au build, indépendant du numéro : `alpha` pour la distribution actuelle ; une future stable devra le déclarer explicitement. Aucun sélecteur de canal ajouté à l’interface dans ce ticket.
- Une installation alpha accepte les annonces alpha et stable ; une installation stable accepte uniquement stable. Après filtrage par canal et cible, retenir la version SemVer la plus élevée. À version égale, aucun signalement, même si le canal change.
- Une annonce `stable` avec un suffixe de préversion est invalide. Une annonce alpha peut conserver un numéro simple, comme la distribution actuelle.
- `targets` utilise les quatre identifiants ci-dessus. OS et architecture viennent du backend compilé ; ne pas déduire la cible du navigateur. Sur Rosetta, utiliser l’architecture du binaire installé. Une cible non prise en charge n’est jamais présentée comme « à jour ».
- `pageUrl` pointe vers une page officielle commune aux notes et téléchargements. Exiger HTTPS, le domaine exact `www.hellophotons.org` ou `hellophotons.org`, aucun identifiant, mot de passe ni port personnalisé. Aucune URL d’exécutable, commande ou signature dans ce contrat. Les pages versionnées pourront remplacer `#alpha` quand elles existeront.
- Une réponse sans entrée applicable donne « Aucune information de version pour cette installation », distinct de « à jour ».
- Les champs inconnus peuvent être ignorés pour permettre des ajouts compatibles ; les champs requis, doublons, versions et URL sont validés avant toute sélection.

### Comparaison des versions

Utiliser `semver::Version`, sans comparaison lexicographique ni découpage numérique fait maison. Exemples à couvrir : `0.10.0 > 0.9.0`, `0.4.0-alpha.10 > 0.4.0-alpha.2`, `0.4.0 > 0.4.0-rc.1`. Les métadonnées `+build` ne déclenchent pas une annonce à elles seules : comparer la précédence SemVer, en excluant explicitement les métadonnées de build. Refuser les numéros mal formés, y compris le préfixe `v`, dans le fichier de production.

## Découpage technique

| Emplacement | Travail prévu |
| --- | --- |
| `app/src-tauri/src/version_notice.rs` (nouveau) | Types du manifeste et de réponse, validation, sélection pure, client HTTP asynchrone et cible compilée. |
| `app/src-tauri/src/lib.rs` | Déclarer le module et la commande `check_version_notice`, sans verrou de projet ni changement de `AppState` de traitement. |
| `app/src-tauri/Cargo.toml` | Déclarer `semver` directement ; réutiliser les bibliothèques réseau et JSON présentes. |
| `app/src/ui/version-notice.ts` (nouveau) | Contrôleur testable, état de consultation, planification au lancement, action manuelle, fermeture, ouverture de page. Injecter horloge, stockage, IPC et ouverture d’URL pour les tests. |
| `app/src/ui/signed-update.ts` (nouveau) | Extraire le parcours signé existant et ses protections avant le raccordement des commandes. |
| `app/src/main.ts` | Raccorder les contrôleurs au démarrage et aux éléments existants ; limiter le diff aux raccordements nécessaires. |
| `app/index.html`, `app/src/style.css` | Présentation validée du signalement et de la section À propos, sans déplacement des commandes de traitement. |
| `app/src/i18n/{fr,en}/ui.json` et schémas concernés | Textes du nouveau parcours et états sans ambiguïté. |
| `website/app-versions.json` (nouveau) | Annonces réelles validées, préparées localement avant une publication autorisée. |
| `scripts/check-version-notice.mjs` (nouveau) | Vérifier le contrat et la cohérence de l’annonce à publier avec les versions du dépôt et la liste des paquets publiables. |
| `tools/suivi-php/apache/racine.htaccess` | Règle de cache ciblant uniquement `app-versions.json`, à publier ultérieurement avec le fichier. |
| `docs/DISTRIBUTION.md` | Ajouter la procédure d’annonce après mise en ligne des paquets. |

La version installée vient de `app.package_info().version` côté backend. Le canal est une constante explicite du build de l’application, initialement `alpha`, testée indépendamment du numéro. Ne pas changer les numéros de version pour réaliser ce ticket.

### Réseau et état local

- La commande contacte une URL constante ; aucune URL fournie par le frontend. Client asynchrone `reqwest` sans verrou moteur, avec connexion limitée à 3 s et durée totale de 8 s, lecture du corps comprise.
- Accepter uniquement HTTP 200 et un corps JSON d’au plus 64 Kio. Borner la lecture effective même sans `Content-Length`. Refuser les redirections pour l’endpoint canonique, les certificats invalides et les réponses non conformes. Exiger un type `application/json`, éventuellement avec charset.
- Requête GET sans projet, nom de fichier, identifiant utilisateur, cookie ni jeton. L’hébergeur reçoit les informations réseau habituelles ; ne pas ajouter de paramètres de suivi ou de télémétrie au fichier d’annonce.
- États IPC distincts : `available` (version, canal, URL validée), `current`, `unsupported` (cible ou annonce absente), `unavailable` (réseau ou fichier invalide). L’interface ajoute `idle` et `checking` localement.
- Une seule requête en cours partagée entre démarrage et clic manuel. Une erreur ne produit jamais `current`. Une erreur après un résultat valable de la session garde l’information disponible, mais signale l’échec du nouvel essai dans À propos.
- Mémoriser dans un espace `hp.versionNotice.v1` uniquement le dernier essai automatique et la dernière version masquée. Respecter les usages `localStorage` existants. Un stockage absent ou corrompu ne bloque pas la consultation ; une date future est ignorée. Pas de cache persistant d’annonce présenté comme actuel.
- Un nouvel échec automatique attend le prochain délai de 24 h ; le bouton manuel reste utilisable. Pas de boucle de requêtes ni de minuteur permanent pendant une session.
- Dans les modes `HP_AUTOTEST` et de contrat UI, injecter les réponses de test ou désactiver la recherche automatique avant tout appel réseau. Les tests ne contactent jamais le site public.
- Ouvrir la page avec `tauri-plugin-opener`, après validation du backend. Gérer aussi un refus d’ouverture. La permission HTTPS existante suffit ; aucune extension de droits prévue.

## Préparation de la présentation

La [maquette 54](../mockups/54-nouvelle-version.html) présente la barre supérieure et À propos avec la vraie photo de l’Iris, dans les états « nouvelle version », « plus tard », « à jour », « impossible de vérifier », « aucune information pour cette installation » et « recherche en cours ». Les versions et réponses y sont explicitement simulées, sans appel réseau, téléchargement ou installation. Sa présentation a été validée par Arnaud avant le code de l’interface.

Conserver l’image intacte, aucun bandeau sur la photo, aucune fenêtre automatique. Le signalement n’utilise pas le vert « traitement appliqué ». Le bouton principal ouvre le site ; « Plus tard » reste secondaire. Prévoir clavier, focus visible, petite fenêtre et agrandissement du texte. Valider le placement et les mots avec Arnaud avant le code d’interface, conformément à [la méthode du projet](../CLAUDE.md#image-vraie-interface-parlante-approche-validée-le-22122026).

Contrôle local de la maquette dans Chromium : 48 configurations (six états, français/anglais, largeurs 320, 390, 728 et 1 280 px), sans débordement horizontal ni erreur JavaScript. Images chargées, ouverture du panneau, masquage par « Plus tard » et par la croix, consultation après masquage, simulation du lien externe, fermeture par Échap et retour du focus vérifiés. Aucun appel HTTP effectué. Captures et rapport de contrôle dans `/private/tmp/hp-version-notice-54/`. Ces contrôles ne constituent pas une validation dans l’application Tauri.

## Ordre de réalisation et vérifications

1. **Contrat et sélection.** Ajouter types, validateur et comparaison pure. Tests Rust ciblés : versions numériques, préversions, métadonnées, canaux, cible absente, doublons, URL invalide et schéma inconnu.
2. **Maquette.** Présenter les états FR/EN avec une vraie image, obtenir la validation de la présentation avant son intégration. Le socle sans interface peut avancer indépendamment.
3. **Client et contrôleur.** Tests réseau locaux à transport injecté : succès, 404/500, redirection, réponse non JSON, corps trop grand avec ou sans taille annoncée, interruption et dépassement du délai. Tests du contrôleur : une requête concurrente unique, délai 24 h, stockage défectueux, fermeture par version, recherche manuelle et erreur après succès.
4. **Raccordement.** Conserver les protections signées ; vérifier qu’un clic d’annonce et la recherche automatique n’appellent jamais `download` ou `install`. Vérifier l’alpha sans updater, le mode signé configuré et le DEB. Compiler TypeScript/Vite, exécuter les tests UI et les tests Rust ciblés du nouveau module et du démarrage updater.
5. **Application réelle.** Contrôle macOS FR/EN, nouvelle version simulée via un transport de test réservé au développement, hors ligne, masquage puis redémarrage, recherche manuelle et calcul en cours sur une vraie série. Contrôler que la photo, les réglages et le focus actif sont conservés. Une simulation locale Windows/Linux ne vaut pas exécution native ; noter les systèmes réellement testés.
6. **Publication ultérieure.** Préparer le JSON correspondant aux seuls paquets effectivement prêts et valider sa cohérence. Sa publication et celle de l’application nécessitent une demande de diffusion distincte.

## Procédure de diffusion à ajouter

1. Publier les paquets et les notes, puis vérifier leur disponibilité et la page de téléchargement avant de préparer l’annonce. Ne pas annoncer une architecture dont le paquet manque.
2. Générer ou contrôler le JSON depuis les versions du dépôt et l’inventaire réel des paquets ; ne pas utiliser `stage-release.mjs`, qui reste dédié au manifeste signé.
3. Sauvegarder le fichier précédent s’il existe. Transférer le nouveau sous un nom temporaire, puis le remplacer par renommage pour éviter un JSON partiellement lu.
4. Servir `Content-Type: application/json` et `Cache-Control: no-cache` pour ce fichier précis. Vérifier les réponses HTTPS avec et sans www, ainsi que l’absence de redirection de l’endpoint canonique. Le client redemande une réponse fraîche ; il ne réutilise pas un 304 sans corps en l’absence de cache local.
5. Vérifier le fichier reçu, ses versions et ses URL ; garder la preuve de contrôle avec les diagnostics de la diffusion. En cas d’annonce erronée, restaurer le fichier précédent.

## Implémentation locale et validation

Le module natif `version_notice.rs`, le contrôleur `version-notice.ts` et sa vue sont intégrés. Le parcours signé a été extrait dans `signed-update.ts` et reste accessible uniquement dans les builds configurés. La barre réserve sa hauteur pour éviter tout déplacement à l’arrivée d’une réponse. À propos présente l’annonce immédiatement sous la marque et la version installée.

Le rappel masqué est transmis comme préférence locale à la commande native, sans être envoyé au site. Le backend compare cette version selon SemVer et réactive le rappel uniquement pour une version supérieure. La recherche automatique est désactivée avant tout accès réseau sous `HP_AUTOTEST` ou `HP_UI_CONTRACT` ; les scénarios natifs utilisent des réponses IPC explicitement simulées.

Contrôles réussis :

- Compilation TypeScript/Vite et 286 tests d’interface, dont les tests du nouveau contrôleur et du parcours signé extrait.
- Sept tests Rust du signalement : contrat, précédence SemVer, canaux/cibles, préférence de rappel, liens, erreurs HTTP et taille bornée, interruption d’un corps lent et fichier du site. Clippy strict réussi. Les deux tests de démarrage de l’updater passent également depuis une copie physique de leur exécutable hors du lien `target`, qui provoque la limitation Tauri déjà documentée.
- 72 configurations du composant compilé isolé dans Chromium, en FR/EN, à 728, 900 et 1 280 px, avec les tailles de lecture 100 %, 115 % et 130 %. Quatre réponses, aucun débordement horizontal du dialogue, hauteur de barre stable, aucun appel réseau ni erreur JavaScript.
- Huit parcours dans la vraie fenêtre Tauri macOS sur `M_51.fits`, quatre réponses dans chacune des deux langues. Focus, ouverture et fermeture d’À propos, masquage, nouvelle consultation et absence d’installation signée vérifiés. Les 49 152 octets de l’aperçu de contrôle (128 × 96 pixels) sont identiques avant/après ; empreinte du projet et historique inchangés. Les réponses d’annonce sont simulées, la lecture et le rendu de l’image sont réels.
- Fichier `website/app-versions.json`, versions du dépôt et liens de paquets contrôlés localement par `scripts/check-version-notice.mjs` et ses deux tests.

L’application installée et le site public restent inchangés. Le JSON et la règle de cache sont prêts pour une publication demandée séparément ; aucune URL publique absente n’a été sondée. Les plateformes Windows/Linux n’ont pas été exécutées dans cette validation. Le parcours de nouvelle version a aussi été rejoué en FR/EN sur le binaire final après les ajustements visuels. Les contrôles et captures sont conservés dans `target/diagnostics/version-notice-16/`.
