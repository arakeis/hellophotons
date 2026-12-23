# Récepteur de contributions pour www.hellophotons.org

Le seul point d’entrée est `POST https://www.hellophotons.org/v1/feedback`. Les deux applications l’utilisent après validation et accord explicite. Le protocole est celui de [ByeByeDonut](../dust-lab/CONTRIBUTIONS.md). PHP vérifie la reconstruction des extraits sans démon ni framework. Les originaux et leurs en-têtes restent chez l’utilisateur.

## Déploiement LWS avec protection Apache

La configuration par défaut garde les données hors de la racine publique. Le site LWS utilise une variante explicite lorsque la racine FTP correspond au site. Dans cette variante les fichiers restent dans l’arborescence web. Une modification des règles Apache pourrait donc exposer des données déjà stockées. Privilégier un emplacement extérieur dès que l’hébergement le permet.

1. Créer `bbd-private/library` à la racine. Transférer les deux fichiers `.htaccess` contenant uniquement `Require all denied`, ainsi que les deux témoins `access-check.txt` avant tout secret. Vérifier par HTTPS que les deux témoins et un fichier .bin factice par répertoire donnent 403 sur les domaines avec et sans www. Effacer les fichiers factices et garder les témoins texte. Ne jamais tester la suppression des protections sur le site en service.
2. Placer dans `bbd-private` les fichiers `receiver.php`, `storage.php`, `database.php`, `blocks.php` et `format.php`. Les scripts CLI, les exemples et les tests restent sur le poste de travail. Utiliser les modes 0700 pour les dossiers privés et 0600 pour les fichiers privés si PHP est exécuté par le compte du site.
3. Déployer le contenu de `public/v1` dans `v1`, en mettant `const LWS_STORAGE = true;` dans **la copie LWS** de `feedback.php`. Ne pas modifier le routeur de la racine. Conserver les fichiers cachés de `v1`. Le serveur exige une racine exacte et rejette les liens symboliques sur la bibliothèque, les témoins et les règles. À chaque demande de réception il vérifie les deux règles locales. Au premier envoi authentifié, puis après 24 h lors d’un nouvel envoi, PHP vérifie aussi les quatre témoins HTTPS via cURL. Un échec empêche l’écriture, avec HTTP 503. Il n’y a pas de surveillance réseau pendant les périodes sans envoi.
4. Configurer le compte LWS et ses jetons uniquement dans `bbd-private/config.php`. Pour MySQL distant, le DSN doit utiliser le nom DNS LWS qui correspond à l’IP indiquée par le panneau et au certificat. Utiliser `'ssl_ca' => __DIR__ . '/ca.pem'` avec un bouquet d’autorités de confiance à jour. PDO vérifie le certificat et le récepteur vérifie qu’un chiffrement est actif. Ne pas désactiver la validation TLS. Le cache PHP peut retarder la prise en compte des révocations.
5. Contrôler que GET sur `/v1/feedback` renvoie 405 et un POST au type accepté sans jeton renvoie 401. Contrôler que les fichiers privés, .htaccess et .user.ini ne sont pas téléchargeables. Si une protection disparaît, arrêter la collecte et mettre à l’abri les données existantes. Les tests de protection locaux se lancent avec `php tests/storage.php`.

## Préparer le mutualisé hors racine publique

Prévoir PHP 8.2 ou ultérieur en 64 bits, PDO MySQL, JSON, zlib, un stockage privé persistant avec verrous de fichiers fiables et MySQL 8 avec InnoDB. Essais locaux avec PHP 8.4 et MySQL 9.6. Les fichiers de routage fournis ciblent Apache 2.4 et PHP CGI/FastCGI. Vérifier la configuration de l’hébergeur avant de mettre en ligne.

1. Importer [schema.sql](schema.sql) une fois avec un compte d’administration, après sauvegarde. Il crée quatre nouvelles tables préfixées `bbd_`. Vérifier l’absence de conflit de noms. Préférer une base séparée si l’hébergeur ne permet pas de limiter les droits par table.
2. Placer **uniquement** le contenu de `public/v1/`, fichiers cachés compris, dans le répertoire `v1/` du site. Conserver les règles existantes du site. Si son routeur intercepte toutes les URL, exclure ce chemin avant les autres règles. Le serveur doit exécuter `feedback.php` par réécriture interne. Le client refuse les redirections.
3. Placer `bbd-private/` à côté de la racine publique, hors de toutes les racines et alias web. Créer `bbd-private/library/`. Donner au processus PHP le droit de lecture sur le code et d’écriture sur la seule bibliothèque. Utiliser des dossiers privés mode 0700 et des fichiers mode 0600 sur un hébergement par utilisateur. Si possible, isoler le compte système de celui du CMS. Une compromission d’un autre site sous le même compte peut aussi exposer ces données.
4. Copier `config.example.php` en `config.php` dans le dossier privé. Renseigner un compte MySQL dédié et choisir une connexion locale par socket. Pour une base distante, faire configurer une connexion privée avec TLS et validation du certificat avant activation. Garder les identifiants hors Git et hors du dossier public.
5. Avec le frontal de l’hébergeur, imposer HTTPS, un plafond de corps de 64 Mio ou moins, une limite de fréquence par IP et des délais de lecture. Protéger également les requêtes sans authentification qui peuvent déjà occuper le frontal. Interdire la journalisation du corps et de l’en-tête Authorization. Vérifier les journaux d’accès, leur durée de conservation et l’absence de cache. Définir les règles de conservation et de suppression des extraits avant collecte.

Exemple de disposition pour une racine nommée `public_html` :

```text
compte/
  bbd-private/
    config.php
    blocks.php
    database.php
    storage.php
    format.php
    receiver.php
    library/
  public_html/
    v1/
      .htaccess
      .user.ini
      feedback.php
```

Le décalage entre les deux répertoires est fixé par `dirname(__DIR__, 2)` dans le point d’entrée. Adapter ce chemin si nécessaire. Vérifier que `open_basedir` autorise le dossier privé et que PHP reçoit `HTTPS=on`, le nom d’hôte exact et le jeton Bearer. Ne jamais accepter un en-tête de proxy fourni directement par un client pour annoncer HTTPS. Sur un autre frontal, reproduire la réécriture, le plafond et le transfert du jeton. Confirmer que PHP respecte [enable_post_data_reading](https://www.php.net/manual/fr/ini.core.php#ini.enable-post-data-reading) dans ce seul répertoire. Les fichiers `.user.ini` et les fichiers cachés ne doivent pas être téléchargeables.

### Droits du compte de réception

Adapter la base et le compte à l’hébergeur. Réserver la consultation et la validation à un autre compte. Ces droits sont ceux du banc de test.

```sql
GRANT SELECT, UPDATE ON ma_base.bbd_capacity TO 'receiver'@'localhost';
GRANT SELECT, INSERT, UPDATE ON ma_base.bbd_limits TO 'receiver'@'localhost';
GRANT SELECT(batch), INSERT ON ma_base.bbd_batches TO 'receiver'@'localhost';
GRANT INSERT(batch, position_in_batch, origin, decision, scene, after_hash, byte_offset, plane_bytes, details)
  ON ma_base.bbd_points TO 'receiver'@'localhost';
```

### Délivrer un accès révocable

Depuis un poste de confiance, créer un fichier neuf pour une installation. La commande affiche uniquement l’empreinte à insérer entre apostrophes dans la liste `token_hashes` du fichier de configuration serveur.

```sh
php bbd-private/issue-token.php "$HOME/feedback.json"
```

Transmettre ce fichier en privé et le placer sur le Mac dans `~/Library/Application Support/ByeByeDonut/feedback.json`. Les deux applications le partagent. Pour les autres plateformes, voir le [guide du client](../dust-lab/CONTRIBUTIONS.md). Retirer l’empreinte pour révoquer un accès, en tenant compte du cache PHP. La liste vide bloque tous les envois. Ne jamais intégrer de jeton commun dans une application distribuée. Cette procédure manuelle vise un groupe pilote. Prévoir un mécanisme d’inscription pour une distribution large.

## Réception et coûts

- Le contrôle du jeton précède la connexion MySQL. Le client envoie un lot brut ou compressé avec une longueur explicite. Le serveur vérifie le JSON, les champs autorisés, les dimensions, le modèle, le statut calculé, le consentement déclaré et la taille exacte des pixels. Il refuse les pièces jointes libres et les encodages de contenu HTTP. Un jeton autorisé ne garantit ni l’authenticité du ciel ni la pertinence des annotations.
- Par défaut, 6 tentatives par minute et 256 Mio par jour UTC par jeton, décomptés avant compression pour les lots valides. Les doublons et les corps invalides consomment aussi ce budget. Deux réceptions authentifiées simultanées au maximum sur un volume partagé avec `flock`. Aucun verrou de transaction pendant le transfert. Le lot comporte au plus 200 points et 2 Mio de métadonnées.
- Les blocs sont écrits dans un seul fichier privé de nom aléatoire par lot. Les blocs compressés restent compressés sur disque. Les images ne sont jamais interprétées comme du code, redimensionnées ni publiées. La base contient les paramètres, les positions de lecture, les empreintes des plans et les décisions. L’insertion groupe les points par 25.
- Une transaction réserve le budget global, vérifie le doublon et indexe le lot entier. Le plafond initial de 2 Gio porte sur les tailles effectivement transmises des lots acceptés, en-têtes de format compris. Adapter `bbd_capacity.max_bytes` au quota réel. Réserver une marge pour deux fichiers simultanés, les tampons du frontal et de PHP, les index MySQL et les sauvegardes. Contrôler l’espace disponible indépendamment du compteur.
- HTTP 201 signale un nouveau lot, 200 un lot identique déjà reçu. Les deux réponses portent `{"received":true}`. Une demande invalide produit 400, 401, 403, 404, 405, 411, 413 ou 415. Un écart de reconstruction donne 422. Une limite par jeton donne 429, une indisponibilité 503 et un budget global épuisé 507. Aucun détail interne ne revient au client.
- En cas d’erreur avant validation SQL, le fichier est retiré. Un arrêt brutal ou une perte de connexion pendant le COMMIT peut laisser un fichier sans index. En maintenance, suspendre les entrées, attendre la fin des écritures, sauvegarder ensemble base et bibliothèque, puis rapprocher les noms `LOWER(HEX(file_id))` de `bbd_batches` des fichiers `.bin`. Isoler les orphelins avant toute suppression. Après une purge de lots, recalculer `used_bytes` par somme de `size_bytes`.

## Compression sans perte

Mettre le récepteur à jour avant les clients, y compris `storage.php` et `blocks.php` pour la réception et l’export. La base conserve son schéma. Les anciens lots bruts restent lisibles. Le nouvel identifiant de lot dépend du JSON et des empreintes des plans reconstitués, indépendamment de la compression. Il diffère des identifiants du prototype PHP initial. Un lot déjà enregistré par ce prototype peut donc être enregistré une seconde fois après mise à jour.

Les trois variantes commencent par la longueur du JSON (entier non signé de 32 bits en ordre réseau), puis le JSON v1.

- `application/vnd.byebyedonut.feedback-v1` conserve les plans bruts avant puis après, point par point.
- `application/vnd.byebyedonut.feedback-v1-packed` ajoute la longueur totale des pixels originaux sur quatre octets, puis les blocs de chaque point. Chaque bloc porte sa longueur compressée sur quatre octets suivie d’un flux zlib indépendant. Les longueurs sont en ordre réseau.
- Dans la variante `-packed`, un bloc contient jusqu’à 128 Kio de l’avant et autant de différences bit à bit (XOR) avec l’après. Dans chaque moitié, les octets de même poids des flottants de 32 bits sont regroupés du moins significatif au plus significatif. Le dernier bloc s’arrête à la fin de chaque point. Aucune conversion de précision.
- `application/vnd.byebyedonut.feedback-v1-recipe` reprend la longueur totale décompressée des deux plans et ajoute un octet avant chaque point. La valeur 0 annonce les blocs de la paire au format précédent. La valeur 1 précède les 32 octets de SHA-256 de l’après et les blocs compressés de l’avant seul, avec le même regroupement par poids. Le serveur rejoue le profil radial v1 (ellipse et halo décalé compris), ou recopie l’avant pour un point décoché. Un profil directionnel actif exige la paire. Toute divergence de l’empreinte reconstituée entraîne le rejet du lot. Le client attend un clic sur Réessayer pour envoyer les paires après un refus 415 ou 422.
- Le serveur vérifie la limite de 64 Mio avant et après compression, la longueur attendue selon les dimensions, le nombre de blocs et la fin exacte de chaque flux. Le décodeur lit au plus 1 Kio comprimé à la fois et contrôle la taille produite à chaque lecture. L’index `byte_offset` désigne le début du point dans le fichier, `plane_bytes` la longueur d’un plan décompressé. Le champ `settings.compression` vaut `xor-zlib-v1` ou `recipe-v1` pour les fichiers compressés.

Archiver le décodeur avec la base et la bibliothèque. Garder la recette v1 inchangée pour les anciens lots. Les paramètres JSON exigent `serialize_precision=-1`. À l’export, les empreintes des deux plans sont comparées à celles de MySQL avant de rendre un extrait disponible. Un changement de plateforme ou de bibliothèque mathématique peut modifier un arrondi et interrompre l’export. Pour conserver des paires indépendantes du décodeur, les exporter sur la plateforme de réception et sauvegarder également ces fichiers.

## Constituer le corpus

La décision de l’utilisateur et l’admission dans le corpus sont indépendantes. Les points entrent en attente (`pending`), y compris les détections invalidées qui peuvent être utiles comme contre-exemples. Une création manuelle décochée garde son origine `manual`. Un point simplement laissé coché ne suffit pas à démontrer la qualité d’une correction.

Sur une copie privée de la base et de la bibliothèque, consulter les lots avec un compte de revue. Les scripts en ligne de commande peuvent rester sur le poste de travail. Aucune page d’administration n’est exposée.

```sql
SELECT HEX(p.batch), p.position_in_batch, p.origin, p.decision, p.review,
       b.client, b.detector, b.app_version, b.received
FROM bbd_points p JOIN bbd_batches b ON b.batch=p.batch
WHERE p.review='pending' ORDER BY b.received, p.position_in_batch LIMIT 100;
```

Avec un compte de lecture dans la configuration de la copie privée, extraire un point pour examen dans un nouveau dossier. Remplacer les arguments par les valeurs de la requête.

```sh
php bbd-private/export.php examen EMPREINTE_HEXA NUMERO
```

Après examen, le responsable du corpus renseigne `approved` ou `rejected` pour ce point. Exemple de requête à paramètres liés :

```sql
UPDATE bbd_points SET review=? WHERE batch=UNHEX(?) AND position_in_batch=? AND review='pending';
```

La commande suivante exporte uniquement les exemples approuvés. Elle vérifie les empreintes des deux plans et écrit `before.f32`, `after.f32` et `metadata.json` au format du laboratoire. Écarter l’export entier si la commande échoue. Contrôler les valeurs non finies et les doublons de champs avant entraînement. Garder les points du même lot ou du même extrait avant dans la même partition d’évaluation.

```sh
php bbd-private/export.php corpus
```

## Vérifier sans accès au site

Depuis ce dossier, utiliser l’environnement Python de ByeByeDonut, PHP avec PDO MySQL et les binaires MySQL locaux. Le test démarre une instance MySQL jetable sans réseau, un PHP local sur port aléatoire et simule la terminaison TLS. Il ne valide ni le routage Apache ni le certificat du site.

```sh
python tests/integration.py
# Avec le champ NGC 6960 à quatre zones
python tests/integration.py "$HOME/Pictures/HelloPhotons/Exemples/NGC 6960.fits"
```

Avant ouverture, vérifier sur une préproduction la protection des répertoires privés, un échec sans jeton, les limites du frontal, un lot synthétique valide puis sa réémission. Contrôler le reçu, la taille et la lecture des extraits. Les recommandations de stockage suivent les guides OWASP sur les [dépôts de fichiers](https://cheatsheetseries.owasp.org/cheatsheets/File_Upload_Cheat_Sheet.html) et les [API REST](https://cheatsheetseries.owasp.org/cheatsheets/REST_Security_Cheat_Sheet.html).
