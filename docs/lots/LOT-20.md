# Lot 20 · Diffusion

> Chaîne de construction prête, diffusion publique en attente.

## État de la livraison

Le workflow définit les builds de test macOS Apple Silicon et Intel, Windows et Linux à l’envoi d’un tag de version ou sur lancement manuel. Il vérifie la version du tag et les paquets de chaque cible. Le déclenchement sur GitHub reste à vérifier. La variante signée se déclenche manuellement et prépare un manifeste et les fichiers de distribution dans les artefacts de CI. Au lancement, un build configuré cherche une nouvelle version et demande l’accord avant de l’installer. Sur macOS Apple Silicon, le scénario HTTPS local a installé la version 0.1.1 sur une copie jetable et a testé le refus d’une archive modifiée et d’une version annoncée incompatible avec la signature.

Le scénario Windows de la CI vérifie aussi l’installation NSIS et la réouverture d’un projet autonome dans WebView2. Le fichier synthétique a passé la réouverture et le rétablissement de son étirement sous Linux. L’exécution complète sous Windows reste à faire.

La même vérification part des DMG dans la matrice macOS. Elle a réussi le 18 décembre 2026 avec les deux candidates reconstruites et signées ad hoc, en arm64 natif et en x86-64 sous Rosetta, avec la session verrouillée. Les deux applications ont aussi rouvert le projet autonome M8 et rétabli son étirement GHS.

Sous Linux, le scénario HTTPS local a installé l’AppImage signée 0.1.1 à la place d’une copie de la 0.1.0. Les refus ont laissé le fichier intact. L’AppImage 0.1.1 a ensuite passé le test de réouverture et de rétablissement sous Ubuntu avec FUSE.

Les DMG Apple Silicon et Intel ont passé les contrôles d’intégrité. Le DMG Apple Silicon porte une signature ad hoc. Les paquets DEB et AppImage x86_64 ont été produits dans un environnement Ubuntu 22.04 amd64 isolé. Le DEB du code courant et son AppImage montée avec FUSE ont rouvert le projet M8 et rétabli l’étirement sous Ubuntu x86-64 émulé par QEMU. L’inventaire de l’AppImage relie 250 fichiers aux paquets de build et fournit 131 notices pour la revue. Un installeur Windows x64 de test a été produit avec GNU/LLVM et NSIS. Les vérifications natives sur Mac Intel et Windows, le build MSVC, la revue des licences du paquet AppImage, la signature Developer ID, la notarisation et la publication restent à valider. Voir [le suivi de distribution](../DISTRIBUTION.md).

Les dix images de l’accueil et leurs fiches affichent les liens vers la source et les conditions d’usage. « Aide et crédits » donne accès à la licence et aux consignes de citation de Gaia DR3. Les liens ont été testés dans Chromium. Les points ouverts sur les droits de tiers et l’usage commercial de Gaia sont consignés dans le [dossier de diffusion](../DISTRIBUTION.md#images-et-données-astronomiques).

## But

Rendre HelloPhotons **installable par n'importe qui**, sur macOS, Windows et Linux, avec des mises à jour automatiques. C'est la V1.

## Ce que tu verras à la démo

1. Une page de téléchargement (sur GitHub, dans un premier temps) avec trois installeurs :
   - macOS : fichier `.dmg`, signé avec Developer ID et notarisé par Apple ;
   - Windows : installeur `.msi` ou `.exe`, signé si possible ;
   - Linux : `.AppImage` et `.deb`.
2. Au lancement, l'appli vérifie s'il existe une nouvelle version et propose de l'installer (mise à jour **signée**, vérifiée avant installation).
3. Un numéro de version visible dans « À propos ».

## Ce qui est construit
- Construction des installeurs par l'intégration continue (GitHub Actions) à chaque version marquée.
- **Signature macOS** : certificat « Developer ID » et notarisation Apple (nécessite un compte Apple Developer, 99 $ par an).
- **Signature Windows** : certificat de signature de code (coût annuel à étudier) ; sans lui, Windows affiche un avertissement.
- **Mises à jour** : module officiel de Tauri, fichiers publiés sur GitHub Releases, signés avec une clé dédiée (à garder hors du dépôt).
- Notes de version générées à partir de la roadmap.
- **Vérifications avant diffusion** (backlog) :
  - marques (INPI, EUIPO) et domaine retenu `hellophotons.org` (23/12/2026) ;
  - licences de tout ce qui est appelé ou intégré (GraXpert, StarNet, Gaia, OpenNGC, images d'accueil) ;
  - avis d'un juriste avant toute commercialisation.

## Hors du lot
- Publication dans le Mac App Store ou le Microsoft Store : après la V1.
- Site web dédié : après la V1.

## Comment on vérifie
- Installation sur un Mac sans outils de développement, avec validation de la signature et de la notarisation par Gatekeeper.
- Installation sur Windows et Linux (machines virtuelles).
- Mise à jour d'une version 1.0.0 vers 1.0.1 de test.

## Fiche pédagogique du lot
[Signer une application](../../app/wiki/parcours/signer-une-application.md) explique le rôle des clés et de la notarisation.

## Ce qu'il me faut
- Un compte Apple Developer (99 $ par an) à ton nom ou à celui de ta société.
- Ta décision sur le certificat Windows.
- Le résultat des vérifications de marque.

## Taille
M.
