# Finition après étirement — validation du 18 décembre 2026

[Plan d’origine](PLAN-FINITION-POST-ETIREMENT.md) · [Guide utilisateur](fiches/08-sublimer-objet.md)

## Décision sur le parcours

L’ordre reste **étirement GHS → séparation facultative → finition → export**. Essai sur les mêmes pixels linéaires sauvegardés, mêmes courbes GHS par objet et même CLI StarXTerminator 2.7.0. L’échange XISF utilise Float32 avec bornes 0 et 1, sans en-tête d’acquisition ni indication explicite de linéarité. Le CLI accepte le fichier. Son interprétation interne reste inconnue.

Sur NGC 6960, le détecteur trouve 39 sources après GHS puis séparation. Dans l’autre ordre, il atteint son plafond de 256. Au voisinage de (4515, 1135), l’essai linéaire laisse un centre sombre avec une frange colorée. Sur NGC 7000 le détecteur ne retient aucune source dans les deux cas. Il peut aussi retenir des nœuds de nébulosité. Ce comptage ne constitue donc pas une mesure absolue du nombre d’étoiles restantes.

Un étirement asinh indépendant du résidu signé, ajusté sur les étoiles intermédiaires, donne des valeurs proches du maximum dans les deux essais linéaires. Cet essai suffit pour écarter un changement par défaut, sans conclure que tout réglage linéaire serait moins bon. La séparation reste facultative. La correction automatique des halos reste écartée, car le résidu peut aussi contenir une partie du filament. Aucune nouvelle palette ni recomposition écran.

## Ce qui change

- La version `finishV2` mesure sur l’image entière la transition du fond, la présence de structures à plusieurs échelles et la cohérence des différences rouge-vert et bleu-vert. Elle utilise le guide linéaire de même géométrie pour la couleur quand le projet le permet. Sans ce guide, elle utilise l’image étirée. Les cartes de confiance sont des estimations sur 8 bits, les corrections restent flottantes. Les cartes de diagnostic ne sont jamais exportées.
- Les couches à trous de pas 2 à 8 et celles de pas 16 à 128 ont deux dosages. Le rapport entre les écarts médians à un et huit pixels adapte les propositions. Les échelles trop grandes pour l’image sont écartées. Le contraste négatif est davantage limité. Le fond défini à l’étirement ne subit aucun second réglage global.
- Les mesures sont partagées entre les curseurs et l’application. Une seule analyse de finition adaptative en cache, avec un plafond de 512 Mio pour les cartes conservées. Au-delà, elles sont recalculées. Le plafond ne limite pas la mémoire totale du traitement. Source, guide et profil déterminent la validité de ces cartes. Chaque réglage est ensuite calculé sur la source de l’étape.
- La version `starsV2` dose les épaules du profil selon le pic du voisinage 3 × 3 avec une atténuation commune aux trois canaux. Luminosité et saturation agissent sur la partie positive du calque. Les résidus négatifs sont conservés avec le dosage global. Quantité et taille à 100 %, réglages neutres et objet intact restituent exactement la référence. Les réglages sont communs aux étapes 9 et 10.
- Sans les nouveaux champs, les anciens calculs restent disponibles. Pour adopter la nouvelle finition sur une ancienne étape 9 ajustable, rétablir les réglages proposés. Sur un ancien projet séparé, modifier la luminosité ou la saturation des étoiles active le nouveau profil. Les brouillons et diagnostics restent en session. Le projet conserve les pixels appliqués et les réglages d’export.

## Comparaisons

Référence NGC 6960 tirée du dernier projet dirty-helene avec le nouveau fond. Référence NGC 7000 générée depuis le FITS et l’identification sauvegardée avec le moteur antérieur. GraXpert pour le gradient, NoiseXTerminator à 60 %, aucun BlurXTerminator, StarXTerminator après GHS, étoiles à 50 %, taille à 100 %. Pas de signature ni d’annotation. Les deux variantes repartent du même objet sans étoiles et du même calque pour chaque cible.

| Mesure | NGC 6960 | NGC 7000 |
|---|---:|---:|
| Dimensions | 5 577 × 5 549 | 2 100 × 3 789 |
| Filaments / structures larges | 87 / 91 % | 84 / 90 % |
| Préparation de la nouvelle analyse | 0,99 s | 0,30 s |
| Calcul séquentiel d’environ 795 000 pixels après préparation | 100 ms | 99 ms |
| Application seule sur analyse préparée | 0,48 s | 0,12 s |
| Pic résident du test avec ouverture, copies et exports | 8,13 Go | 2,31 Go |
| Projet de contrôle avec un état | 1,72 Go | 425 Mo |
| Moyenne RVB sombre avant toute finition, sur 255 | 32,358 | 31,707 |
| Ancienne finition | 32,318 | 31,695 |
| Nouvelle finition | 32,354 | 31,706 |
| Valeurs de canal à 255, ancienne → nouvelle | 166 → 0 | 0 → 0 |

Mesures PNG sur un pixel sur trois dans chaque direction, masque fixe défini avant finition par des canaux strictement entre 13 et 46. Ce sous-ensemble peut inclure du signal faible. Le comptage à 255 porte sur toutes les valeurs de canaux du PNG. Il ne prouve pas une récupération des hautes lumières déjà perdues. La nouvelle finition est plus retenue sur les zones brillantes. Le temps par curseur indiqué exclut transport, rendu graphique et calcul des étoiles.

## Contrôles et limites

- 74 tests moteur, 52 tests application et 22 tests interface réussis. Les tests de données externes sont lancés séparément. Cas synthétiques couleur large bande et mono, ciel bruité et filament connu, profils stellaires, compatibilité et identité. Les autres FITS locaux examinés portent un filtre LP.
- Deux tests réels d’ordre et deux tests de finition. Pour chaque projet, contrôle des pixels du moteur d’aperçu à 100 % par échantillonnage, égalité flottante après écriture et lecture FITS en mémoire, égalité des pixels recomposés et PNG identique octet par octet après sauvegarde et réouverture. Les fichiers de contrôle volumineux ont été supprimés après vérification. À l’étape 9, la taille des étoiles et la finition sont désormais calculées à pleine résolution avant la moyenne des pixels de chaque niveau de zoom, comme à l’export. L’affichage est quantifié. Juger les détails à 100 %.
- Test WebView macOS sur le petit projet sans séparation, diagnostic, brouillon, application, création d’une variante à partir de l’étirement, réouverture des deux fichiers et rétablissement. La variante retrouve le ciel à 15 % avec la finition à refaire. La sauvegarde conserve le réglage de finition à 127 %. Les boîtes de dialogue système de choix des fichiers de variante n’ont pas été automatisées. Réouverture native d’un ancien projet NGC 7000 séparé à 50 %.
- Contrôle natif supplémentaire sur NGC 7000 avec quantité 47 %, taille 68 %, luminosité 112 % et saturation 80 %. Les étapes 9 et 10 donnent des pixels identiques sur les deux fenêtres de 256 × 256 échantillonnées à 100 % et 25 %, y compris après réouverture. Sur l’image entière, l’écart absolu entre PNG et FITS flottant ramené à 255 vaut 0,333 en moyenne et 0,99974 au maximum. Les quatre réglages sont présents dans la recette et le projet rouvert.
- Pour rejouer ce contrôle, lancer le binaire avec `HP_AUTOTEST` désignant le rapport JSON, `HP_UI_STARS=1` et `HP_FILE` pointant sur le projet NGC 7000 séparé et terminé. Le mode de test empêche la suspension de la WebView quand la session macOS est verrouillée. Le fonctionnement normal de l’application reste inchangé.
- Reproduction depuis la racine avec `HP_CASE` égal à `helene` ou `ngc7000`, et `HP_REFERENCE` égal au chemin absolu du projet témoin avec séparation après GHS. Exécuter `cargo test -p hellophotons --lib separation_order -- --ignored --nocapture`, puis `cargo test -p hellophotons --lib finish_reference -- --ignored --nocapture`. Le premier test exige le CLI SXT sous licence. Les mesures sur cinq zones identiques avant/après, les recettes et les images de contrôle sont sous `target/diagnostics/finition`.
