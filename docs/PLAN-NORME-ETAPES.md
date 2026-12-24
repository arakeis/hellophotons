# Mettre les étapes à la norme

Pour concevoir l’aide visuelle d’une étape, consulter la [charte graphique des aides au traitement](charte-assistance/README.md).

Plan du 23 décembre 2026, validé par Arnaud le même jour. Lots 1 à 6 validés. Lot 7 codé et vérifié dans la version d’essai Mac.

Objectif : les 12 écrans qui suivent l’empilement se comportent de la même façon, quel que soit leur état. Les textes, les boutons et l’ordre des blocs suivent le modèle d’écran validé le 23 décembre 2026.

Les lots se font l’un après l’autre, car presque tous touchent `step-panel.ts` et `main.ts`. Chaque lot se termine par une démonstration.

## Lot 1 · Les bases

Peu de changements visibles.

- Réparer le test de fermeture de la fenêtre. Six cas échouent parce que le test ne fournit pas la variable `current`, utilisée depuis par le gestionnaire.
- Lancer tous les tests d’interface dans la CI. Elle n’exécute aujourd’hui que `project-name.test.mjs`.
- Appliquer l’étirement et la réduction du vert ensemble, en un seul calcul et une seule entrée d’historique. Aujourd’hui, réappliquer l’étirement efface le vert.
- Vérifier l’annulation juste avant d’enregistrer un résultat.
- Rendre l’annulation de Gaia rapide pendant l’attente du réseau.
- Ne plus envoyer de pourcentage inventé pour StarNet (10 puis 90 %) et ASTAP (15 puis 90 %).
- À l’export, respecter « Image propre » dans l’aperçu.

Ce qui a été fait :

- L’étirement et le vert sont calculés et enregistrés ensemble. La recette garde ses deux actions, `stretch.ghs` puis `stretch.green`, pour rester lisible par les anciennes versions. L’historique les montre sur une seule ligne grâce au paramètre `withStretch`.
- Un vert déjà réglé reste appliqué quand l’étirement est refait. L’aperçu montre les deux réglages à la fois. Il est arrondi à 8 bits, le résultat reste calculé en flottant.
- Le vert appliqué ne disparaît plus de l’image au retour sur l’étape 7.
- Pendant un calcul sans mesure, le bouton affiche « En cours… » sans chiffre. Le téléchargement du catalogue ASTAP garde son vrai pourcentage.
- Un clic sur « Exporter » pendant l’aperçu de la finition n’est plus perdu : l’export démarre juste après.
- Le lot 3 exploite les événements de progression mesurés de StarNet.

Scénario natif : créer le petit projet avec `HP_CONTRACT_PROJECT=chemin.hellophotons cargo test -p hellophotons --lib write_contract_project -- --ignored`, puis lancer l’application avec `HP_UI_CONTRACT=1`, `HP_FILE` et `HP_AUTOTEST`.

## Lot 2 · Boutons, bandeau et messages

- Séparer trois notions aujourd’hui mélangées : une étape à faire, un réglage changé, un aperçu demandé.
- Comparer les réglages à ceux qui sont appliqués ou proposés, au lieu d’un simple drapeau « modifié ».
- Créer un module sans affichage, `step-status.ts`. Il reçoit l’état et rend le bandeau, le bouton principal, le bouton de droite, le message et la suite. Le panneau et le bandeau l’utilisent en même temps.
- « Modifier », « Annuler les modifications », suite grise tant qu’un réglage attend, un seul message.
- « Choisir où mesurer » et « Passer » quand la mesure ne suffit pas.
- Question en quittant seulement si un réglage a changé ou si un aperçu a été demandé.
- Nouveaux titres : « Retirer les poussières », « Régler les couleurs », « Améliorer la netteté ».
- Étape 8 : retrouver le moteur réellement appliqué et signaler un moteur absent.

Le lot 2 distingue les réglages réellement modifiés, l’aperçu demandé et l’étape à faire. La ligne « Ensuite » annonce les poussières après le recadrage et la séparation des étoiles après l’étirement quand les outils sont disponibles, selon la décision d’Arnaud. Le panneau s’appuie sur `step-status.ts` pour afficher le bandeau, les actions et la suite.

Le scénario natif vérifie la navigation avec et sans brouillon, le retour à l’intensité appliquée, l’annulation sans nouvel historique ni changement de pixels, et le moteur enregistré à l’étape 8. Les instantanés des scénarios du lot 1 et du lot 2 ont les mêmes pixels. Les PNG générés à partir des deux images finales de référence sont identiques octet pour octet. Réouverture de NGC 6960 vérifiée.

## Lot 3 · Les dix blocs

- Un seul composant pour l’aperçu sur l’image entière et l’application. Ni pour les mesures, ni pour la loupe, ni pour les aperçus redessinés à chaque curseur.
- « En cours… » sans chiffre quand la progression n’est pas mesurée.
- « Annuler » seulement s’il arrête vraiment le calcul. L’export ne peut pas être arrêté : pas de bouton.
- Un même message après une annulation.

Les blocs se remplissent par tranches de 10 %. StarNet utilise le nombre de tuiles d’inférence terminées annoncé par son flux JSON. Avant la première mesure ou si le moteur ne fournit aucun événement compatible, les dix blocs restent vides. ASTAP perd son pourcentage dès le début de la résolution du champ, après le téléchargement éventuel du catalogue. L’export affiche « En cours… ».

Le scénario natif vérifie les dix blocs, l’affichage indéterminé, la fin du téléchargement ASTAP, la disponibilité d’« Annuler » et le message après arrêt. Sur le FITS réel NGC 6960, une correction optique a été annulée en cours de calcul, puis relancée. L’aperçu et le résultat appliqué concordent au centre et dans les quatre coins. Les deux projets du scénario de référence gardent les mêmes pixels que ceux du lot 2.

## Lot 4 · Les réglages

- Réglage principal visible avant les boutons.
- Rangée « Moteur » identique partout, avec la raison si un moteur est grisé.
- « Rétablir les réglages automatiques » en première ligne des options avancées.
- Après application, le diagnostic décrit le résultat et non le problème d’avant.
- Vert par le bouton principal. Retrait de « Appliquer la réduction » et de « Prévisualiser la finition ».
- Étape 1 : résolution du champ dans les options avancées.

À l’étape « Sublimer », Arnaud conserve quatre réglages directs quand les étoiles sont séparées : contraste, saturation, quantité d’étoiles et taille des étoiles. Les réglages fins des étoiles restent repliés. Le bloc « Comprendre la finition » est retiré du panneau. L’aide reste accessible par la fiche du mini-wiki.

Le rétablissement reprend les propositions du moteur sélectionné. Les marques du gradient ont leur propre commande. Le bouton principal de l’étirement peut appliquer le vert seul ou avec les réglages d’étirement. Le diagnostic d’une étape appliquée reprend le résultat enregistré.

Le scénario natif vérifie le placement des réglages, le rétablissement du bruit avec le même moteur et l’application du vert par le bouton principal. NGC 6960 a été rouvert. Seize instantanés du scénario sont identiques au lot 3. La session Mac était verrouillée lors du contrôle des captures.

## Lot 5 · La zone image

- Une seule règle pour « Avant / après », sa raison quand il est grisé, ses légendes et le badge.
- Étape 5 avec HelloPhotons : comparaison dans la loupe, la grande image ne montrant pas l’aperçu.
- Aperçu externe terminé : le comparateur s’ouvre, y compris à l’étape 6.
- Contrôle sur d’anciens projets.

Le comparateur utilise l’aperçu calculé ou le résultat de l’étape sélectionnée. L’export prend l’image courante pour référence. Le badge d’aperçu laisse la place à la légende de droite quand la séparation est ouverte. L’aperçu de netteté HelloPhotons se compare dans la loupe. Un résultat appliqué reste comparable dans la grande image si ses deux vues sont disponibles. Les projets antérieurs gardent leur réglage de séparation et l’étirement personnalisé retrouve son aperçu automatique de référence.

Sur une copie de l’ancien projet NGC 6960, la comparaison de l’étirement a repris la séparation enregistrée à 37 %. Sur le FITS réel, l’aperçu optique a été comparé au résultat appliqué dans cinq zones. Les seize instantanés du scénario de référence gardent les mêmes pixels qu’au lot 4. La session Mac était verrouillée lors du contrôle des captures.

## Lot 6 · L’aperçu automatique de l’étape 2 ter

Livré seul, car c’est la partie la plus délicate.

- Durée mesurée sur M1 Pro, moteur V6 seul, médiane de cinq passages : 1,8 s pour 31 Mpx, 1,2 s pour 12 Mpx. Durée complète et mémoire à mesurer dans l’application.
- « Passer » et la suite restent utilisables pendant ce calcul.
- Changer d’étape arrête le calcul, et le traitement suivant attend cet arrêt.
- BlurXTerminator attend toujours un clic.

Arnaud confirme HelloPhotons comme moteur par défaut de l’étape à faire, même si BlurXTerminator est installé. Un choix explicite reste disponible dans le brouillon de l’image, et un résultat déjà appliqué garde son moteur. L’aperçu apparaît dans la grande image avec son badge. « Avant / après » permet de l’examiner. La correction est enregistrée par le bouton d’application.

L’application réutilise un aperçu déjà calculé pour la même image. Si l’utilisateur choisit « Ensuite », « Passer » ou une autre étape pendant l’aperçu automatique, la navigation attend la fin de la demande d’annulation. Le scénario natif vérifie séparément « Ensuite », qui laisse l’étape à faire, et « Passer », qui l’inscrit comme passée.

Le scénario dans la version Mac signée vérifie aussi que BlurXTerminator attend le clic. Sur les FITS de NGC 6960, le délai mesuré entre l’ouverture de l’étape et l’affichage complet est de 1,9 s sur 12 Mpx et 2,8 s sur 31 Mpx. Le processus natif a utilisé au pic respectivement 112 Mo et 259 Mo de plus qu’avant l’aperçu. Les pixels de l’aperçu et du résultat appliqué concordent dans les cinq zones contrôlées. Les seize instantanés du scénario de référence gardent les mêmes pixels qu’au lot 5. La session Mac était verrouillée lors du contrôle des captures.

## Lot 7 · Textes et contrôle final

- Mini-wiki et documents qui citent les anciens boutons. « En savoir plus » ouvre les fiches [Retirer les poussières](../app/wiki/parcours/retirer-les-poussieres.md) et [Corriger les aberrations](../app/wiki/parcours/corriger-les-aberrations.md) à leurs étapes respectives.
- Parcours complet dans la vraie fenêtre, sur un petit projet, sur la mosaïque NGC 6960 et sur un ancien projet.
- Installé dans `/Applications/HelloPhotons.app` le 23 décembre après accord. L’ancienne application a été sauvegardée et sa signature vérifiée. Le parcours sur l’extrait NGC 6960 a été rejoué depuis l’installation. Ses exports PNG et FITS correspondent octet pour octet à ceux de la version d’essai, avant et après réouverture.

Pour rejouer le parcours natif, lancer le binaire avec `HP_UI_CONTRACT=walkthrough`, `HP_FILE` pointant sur un FITS linéaire et `HP_AUTOTEST` désignant le rapport JSON. Le scénario ouvre les fiches 2 bis et 2 ter depuis leurs étapes, utilise les moteurs intégrés et exporte un PNG et un FITS avant et après sauvegarde et réouverture. Il passe les poussières et la séparation des étoiles, qui demandent un éditeur ou un moteur externe. Chaque scénario écrit dans un dossier de contrôle neuf.

La version d’essai Mac est signée localement. Les deux parcours partent d’un extrait de 1 024 × 1 024 px et de la mosaïque complète de NGC 6960. Le contrôle de compatibilité rouvre aussi un projet antérieur avec une correction ByeByeDonut déjà enregistrée. Sur les deux FITS, le PNG et le FITS exportés sont identiques octet pour octet après réouverture et au rejeu avec le lot 6. Les seize instantanés du test des brouillons et des variantes ont les mêmes pixels que ceux du lot 6. Quatre scénarios natifs, 323 tests Rust et 167 tests d’interface ont réussi. Les rapports et les fichiers de contrôle sont dans `target/diagnostics/norme-lot7`. La session macOS verrouillée a empêché la capture de la fenêtre.

## Contrôles à chaque lot

- Tests d’interface et tests Rust.
- Scénarios automatiques dans la vraie fenêtre, mis à jour quand un texte change.
- Images exportées identiques avant et après, sauf le changement voulu du vert au lot 1.
- Captures des états modifiés.

