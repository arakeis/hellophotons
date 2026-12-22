# Lot 14 · Étape 8 · Séparer les étoiles (et les remettre à l'étape 10)

> Implémenté, StarXTerminator vérifié sur macOS.

## État de la livraison

StarNet est branché sur son exécutable autonome et reste verrouillé avant acceptation du texte de licence de l’installation. Le test réel de ce moteur requiert cette acceptation. La séparation StarXTerminator et la recomposition à quantité et taille maximales ont été testées.

## But

- Étape 8 (**facultative**) : séparer l'image en deux calques, **l'objet sans étoiles** et **les étoiles seules**.
- Étape 9 : travailler l'objet sans étoiles (les étoiles ne grossissent pas).
- Étape 10 : **remettre les étoiles**, avec un dosage de leur quantité et de leur taille.

## L'idée

- Les étoiles et l'objet n'ont pas besoin des mêmes traitements. Pousser le contraste de la nébuleuse fait gonfler les étoiles.
- On sépare donc les deux, on travaille l'objet seul, puis on recompose.
- La séparation se fait par un réseau de neurones (StarNet), appelé comme plugin externe.

## Étude préalable (à faire au début du lot)
- **StarNet** : licence de l'exécutable et des poids du réseau, usage dans un logiciel public, ligne de commande sur macOS (Apple Silicon), Windows et Linux, formats acceptés.
- **StarXTerminator** : ne s'utilise qu'à l'intérieur de PixInsight ; à priori pas appelable. À confirmer.
- Je te présente le résultat avant de coder l'appel.

## Ce que tu verras à la démo

1. Étape 8 : moteur StarNet (si installé), « Séparer les étoiles » et « Passer ». Ignorée par défaut pour les amas (règle du type d'objet).
2. Après la séparation, deux onglets s'ouvrent au-dessus de l'image : **Sans étoiles** et **Étoiles seules** (mockup 8).
3. Étape 9 : « On travaille sur l'objet sans étoiles », avec la phrase du mockup.
4. Étape 10 : une section **Remettre les étoiles**, visible seulement si les étoiles ont été séparées :
   - **Quantité** (0 à 100 %) ;
   - **Taille** : réduction des étoiles ;
   - aperçu en direct.
5. L'historique note la séparation, puis la recombinaison avec ses réglages.

## Ce qui est construit
- Plugin `stars.starnet` (lot 12), qui produit l'image sans étoiles ; les étoiles seules = image d'origine moins image sans étoiles.
- **Projet à deux calques** : le moteur garde l'objet et les étoiles ; l'étape 9 agit sur l'objet ; l'étape 10 recompose.
- **Recombinaison** par fusion « écran » (screen), qui évite de brûler les étoiles sur un fond clair : 1 − (1 − objet) × (1 − quantité × étoiles).
- **Réduction des étoiles** : une érosion morphologique douce du calque d'étoiles (on rogne le bord de chaque étoile), dosée par le curseur.
- Le composant d'onglets des lots 6 et 7 est réutilisé.

## Hors du lot
- Moteur intégré de séparation (notre propre réseau de neurones) : après la V1.
- StarXTerminator, si l'étude le confirme appelable : après la V1, avec RC Astro.

## Comment on vérifie
- Recomposer sans aucun traitement redonne l'image d'origine (à l'arrondi près).
- Quantité 0 : objet seul ; taille 0 : étoiles d'origine.
- Avec un faux StarNet en intégration continue, puis le vrai sur ton Mac.

## Fiche pédagogique du lot
[Séparer les étoiles](../../app/wiki/parcours/separer-les-etoiles.md)

## Ce qu'il me faut
StarNet installé sur ton Mac, si l'étude de licence est bonne.

## Taille
M.
