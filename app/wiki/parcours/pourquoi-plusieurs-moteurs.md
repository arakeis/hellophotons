---
rubrique: Parcours
titre: Pourquoi plusieurs moteurs ?
resume: Deux moteurs peuvent partir des mêmes pixels et produire des résultats différents. L’aperçu permet de les comparer avant d’appliquer un traitement.
mots: [GraXpert, moteur intégré, modèle entraîné, gradient]
---

Pour retirer un gradient, HelloPhotons prélève des mesures du fond et ajuste une surface qui décrit la variation de lumière dans l’image. Tu peux choisir des zones de mesure ou exclure une partie de la nébuleuse. Si le fond est incertain, les mesures proposées sont à vérifier.

GraXpert peut estimer ce fond avec un modèle entraîné sur des images. Il propose aussi un moteur de réduction du bruit. Selon l’image, la correction peut lisser davantage certaines zones. Regarde une zone sombre et une structure faible pour voir ce que chaque moteur conserve. [Documentation GraXpert](https://graxpert.com/)

## Exercice

Sur une image avec une nébuleuse étendue, lance un aperçu avec chaque moteur à l’étape du gradient, avant d’en appliquer un. Déplace le séparateur sur le bord de la nébuleuse et observe si sa forme reste lisible.
