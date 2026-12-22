---
rubrique: Dictionnaire
titre: Recette
resume: La liste de toutes les étapes faites sur l'image, avec leurs réglages. Elle permet de savoir et de refaire ce qui a été fait.
mots:
  - historique
  - réglages
  - projet
---

Quand tu appliques un traitement, la recette garde le nom de l’étape, celui du moteur et les paramètres utilisés. Par exemple, elle indique quel moteur a retiré le gradient et à quelle intensité. La recette peut accompagner l’image à l’export sous forme de fichier JSON.

Le fichier contient aussi des **aperçus SD**. Ouvre **Console technique → Aperçus SD** pour parcourir les résultats avec les flèches. **Ouvrir une recette…** permet de consulter un autre fichier JSON sans changer le projet. Une ancienne recette peut ne contenir aucune image.

Les JPEG ont un grand côté de 960 pixels maximum. Avant l’étirement, ils reprennent l’affichage éclairci. L’aperçu final montre le rendu préparé pour l’export avec les étoiles et les annotations choisies. Si tu partages la recette, ces images sont visibles. Pour juger la finesse d’une étoile, utilise le projet à 100 %.

Le projet `.hellophotons` garde aussi des instantanés d’image. L’application recharge les pixels d’un instantané pour retrouver exactement l’état enregistré, même si le moteur d’origine a changé de version. **Revenir ici** réutilise un instantané disponible.

## Garder un seul fichier

Utilise **Projet → Enregistrer le projet** (⌘ S ou Ctrl S). Le fichier `.hellophotons` regroupe l’image de travail en pleine résolution, les instantanés disponibles, la recette, ses mesures et les aperçus SD. À l’étape 10, coche « Exporter une copie JSON » uniquement si tu souhaites une recette séparée.

## Choisir le nom du projet

Le modèle de **Réglages → Nom des nouveaux projets** propose par exemple `NGC6960_2026-12-18_HOO_3h45.hellophotons`. Les champs inconnus sont omis. La date désigne le début de la première nuit de prise de vue. Une pose horodatée avant midi appartient à la nuit précédente. La durée cumulée est arrondie à la minute, ou exprimée en secondes en dessous d’une minute. Après empilement dans HelloPhotons, un identifiant court distingue deux intégrations de la même cible.

Clique sur les champs pour les insérer dans le modèle. Tu peux modifier le nom proposé dans la fenêtre d’enregistrement. Les exports reprennent ensuite le nom choisi. Les doublons sont numérotés à partir de `_02`.

## Exercice

Tu veux transférer ton travail sur un autre ordinateur et reprendre la finition. Quel fichier emportes-tu ?

<details>
<summary>Vérifier</summary>
Emporte le projet `.hellophotons`. La recette JSON décrit les actions. Le projet contient aussi les images nécessaires à la reprise.
</details>
