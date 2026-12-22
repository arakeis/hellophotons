# Lot 17 · Annotation et signature

> Implémenté.

## État de la livraison

Le champ combine OpenNGC avec 347 étoiles brillantes nommées du catalogue HYG. Le moteur projette les ellipses orientées à partir de leurs dimensions et angles dans le catalogue. Le panneau propose aussi les cercles et les repères simples, avec mise à jour de l’aperçu quand un réglage change. Le PNG de M8 a été contrôlé visuellement, le FITS annoté relu pixel par pixel et l’image propre comparée à l’original étiré. Le survol ou le focus d’un nom ouvre le résumé du mini-wiki quand le catalogue correspond à une fiche. L’export permet de choisir l’image annotée, l’image propre ou les deux.

## But

À l'étape 10 :
- **annoter** l'image avec le nom des objets du champ (galaxies, nébuleuses, amas, étoiles brillantes) ;
- ajouter une **signature** (ton nom, la date, le matériel).

## Ce que tu verras à la démo

1. Étape 10, section **Annotation des objets** (visible si l'astrométrie a réussi) :
   - cocher les catégories (galaxies, nébuleuses, amas, étoiles nommées) ;
   - limite de luminosité (pour ne pas surcharger) ;
   - style : cercles ou ellipses à la taille de l'objet, ou simples repères avec nom ;
   - aperçu en direct sur l'image.
2. Section **Signature** :
   - texte (ton nom par défaut, mémorisé), date, matériel lu dans l'en-tête ;
   - position (coin), taille, opacité ;
   - aperçu en direct.
3. À l'export, deux choix : image annotée, image propre, ou les deux (deux fichiers).
4. Un nom d'objet survolé dans l'aperçu ouvre son résumé du mini-wiki quand la fiche existe.

## Ce qui est construit
- **Catalogue d’objets** du ciel profond basé sur OpenNGC et complété par les étoiles nommées les plus brillantes de HYG, sous CC BY-SA 4.0.
- Projection des objets sur l'image grâce à la solution WCS du lot 15 (positions, tailles et orientations des ellipses).
- **Placement des noms** : on évite qu'ils se chevauchent ou sortent de l'image.
- **Rendu du texte** dans le moteur avec les glyphes de `font8x8` pour partager le placement et le dessin entre l’aperçu et l’export.
- La signature et les annotations sont des **calques** : l'image reste propre tant qu'on n'exporte pas.

## Hors du lot
- Logo graphique dans la signature : backlog.
- Grille de coordonnées sur l'image : backlog.

## Comment on vérifie
- Image de synthèse avec une solution WCS connue : les cercles tombent sur les objets à 2 pixels près.
- Pas de chevauchement de noms sur un champ chargé.
- Export : l'image exportée est identique à l'aperçu.
- Démo sur tes vrais FITS.

## Fiche pédagogique du lot
[Placer un nom sur le ciel](../fiches/11-placer-un-nom-sur-le-ciel.md), avec un exercice de conversion des angles en pixels.

## Ce qu'il me faut
Le texte de signature que tu veux par défaut.

## Taille
M.
