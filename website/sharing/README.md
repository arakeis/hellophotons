# Aperçus de partage

La racine publique utilise les textes anglais demandés dans le HTML initial : titre SEO, description SEO, Open Graph et Twitter Cards. Les balises sociales restent en anglais pendant le changement de langue. Le titre de l’onglet et la description SEO suivent ensuite la langue du visiteur, comme auparavant ; le texte français est conservé explicitement dans `data-fr` pour éviter de mémoriser le nouveau texte anglais comme traduction française.

La langue d’affichage reste déterminée par le choix mémorisé, puis par la langue du navigateur (français ou anglais de repli). Le corps initial reste français. Il n’y a ni détection de robot ni redirection linguistique. Les chemins `/fr/` et `/en/` retournaient 404 lors de l’audit du 27 décembre 2026 ; aucun `hreflang` vers des pages inexistantes n’a été ajouté. Les deux domaines, avec et sans `www`, servent actuellement la page sans redirection ; la nouvelle URL canonique et `og:url` désignent `https://www.hellophotons.org/`.

## Image

`../images/og-image.jpg` est une composition de 1200 × 630 pixels, JPEG qualité 90, environ 143 Ko. Elle reprend le logo exact du site (intégré dans la source HTML), les couleurs du site et la véritable photo des Dentelles du Cygne après traitement déjà présentée dans le comparateur (`../assets/dentelles-apres-c981da11baab.png`). Aucun résultat scientifique n’est modifié : la composition recadre seulement la photo pour la communication. Pas de capture d’interface illisible à petite taille.

La source de la composition est `og-image.html`. Elle n’est pas destinée à être publiée. Le fichier JPEG est autonome : les robots ne doivent exécuter aucun script ni charger de police pour l’afficher.

## Refaire l’image et vérifier

Prérequis de développement : Node.js, Google Chrome et Playwright. Aucune dépendance de production ajoutée au site. Depuis la racine du dépôt :

```sh
npm install --prefix /tmp/hp-sharing-tools playwright@1 --no-audit --no-fund
PLAYWRIGHT_MODULE=/tmp/hp-sharing-tools/node_modules/playwright node scripts/render-website-sharing.cjs
PLAYWRIGHT_MODULE=/tmp/hp-sharing-tools/node_modules/playwright node scripts/check-website-sharing.cjs
```

`CHROME_BIN` permet de choisir un autre exécutable Chromium. `PLAYWRIGHT_MODULE` accepte aussi le chemin d’une installation Playwright existante. Le contrôle lance un serveur temporaire limité à la boucle locale, le ferme à la fin, puis conserve son rapport dans `target/diagnostics/website-sharing/check-local.json`.

Il teste les réponses sans JavaScript pour Discord, LinkedIn, Facebook, X et WhatsApp, avec préférences française et anglaise : absence de doublons, titres et descriptions exacts, URL canonique, image HTTP 200 de type JPEG identique au fichier attendu, décodage 1200 × 630. Il vérifie aussi sept configurations de langue du visiteur, le changement de langue, la persistance du choix et la stabilité des balises sociales. Le stockage désactivé fait partie des cas couverts.

## Publication et recette publique

Après validation du visuel par Arnaud et autorisation de mise en ligne :

1. Suivre la [préparation du site](../../docs/DISTRIBUTION.md#préparer-le-lot-et-le-site). Sauvegarder la page, les règles Apache et l’image précédente. Vérifier les changements en ligne avant remplacement.
2. Utiliser l’archive créée par `scripts/stage-website.py`, y compris `/.htaccess` et `/downloads/.htaccess`. Transférer `images/og-image.jpg` vers `/images/og-image.jpg`, vérifier sa réponse HTTPS et son type `image/jpeg`.
3. Remplacer `/index.html` par la page de l’archive. Conserver les téléchargements, les images du site et les services existants.
4. Vérifier les réponses sans paramètre de cache, avec et sans `www`, et les en-têtes HTTP. Relancer le contrôle public :

```sh
PLAYWRIGHT_MODULE=/tmp/hp-sharing-tools/node_modules/playwright node scripts/check-website-sharing.cjs --public
```

Le rapport est enregistré dans `target/diagnostics/website-sharing/check-public.json`. Le contrôle public est en lecture seule et ne publie aucun message sur un réseau social.

Un rendu dessiné localement est une simulation. La recette effective dans les réseaux doit être distinguée de la lecture de leur profil de robot : leur cache, leurs réglages et leurs règles d’affichage restent propres à chaque plateforme. Pour une ancienne URL déjà partagée, un rafraîchissement du cache peut être nécessaire ; utiliser les outils de réinspection des plateformes lorsqu’ils sont disponibles, puis constater un nouveau partage autorisé. Aucun message Discord n’est envoyé automatiquement.

## Résultat de l’audit et publication du 27 décembre 2026

La page publique initiale contenait un titre et une description français, sans Open Graph, Twitter Cards ni URL canonique. Le HTML était identique pour les robots francophones et anglophones. Le fichier `robots.txt` autorisait la racine et les images.

Après validation de la carte et autorisation explicite, l’image puis la page ont été publiées. Les réponses HTTPS avec et sans `www`, avec et sans paramètre, ont été comparées intégralement aux fichiers locaux ; l’image répond HTTP 200 avec `Content-Type: image/jpeg`. Les anciens chemins HTTP sans TLS avaient encore une copie antérieure dans le cache distinct de l’hébergeur juste après la publication ; les mêmes chemins avec un paramètre retournaient la nouvelle page. Aucune redirection ni configuration serveur n’a été modifiée.

Les preuves, les en-têtes HTTP et la sauvegarde se trouvent dans `target/diagnostics/website-sharing/`. Les styles et le corps de page avant le script ont aussi été comparés à la version précédente : ils sont strictement identiques.

La recette automatisée sur le site publié a réussi : dix combinaisons robot/langue sans JavaScript, décodage du JPEG et sept configurations de langue du visiteur, avec changement de langue et persistance du choix. Le rendu effectif dans chaque application sociale reste distinct de cette recette ; la proposition visuelle montrée à Arnaud était une simulation.
