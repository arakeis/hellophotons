---
rubrique: Parcours
titre: Utiliser un logiciel externe
resume: HelloPhotons peut envoyer une image à un programme installé séparément. Les réglages affichent le chemin du programme et les outils disponibles.
mots: [CLI, RC Astro, NoiseXTerminator, BlurXTerminator, fichiers temporaires, processus]
---

## L’idée

Dans **Réglages → RC Astro**, HelloPhotons indique où il a trouvé le programme RC Astro, sa version et la disponibilité de chaque outil. NoiseXTerminator, BlurXTerminator et StarXTerminator partagent le même exécutable. Chacun a sa propre licence. Si l’exécutable est installé ailleurs, sélectionne-le avec **Choisir l’emplacement…**.

Une prévisualisation crée une copie temporaire de l’image, lance le programme avec les réglages choisis, puis lit son résultat. Quand tu appliques les mêmes réglages sur la même image, HelloPhotons réutilise le résultat affiché. Si le programme s’arrête en erreur ou si tu annules, l’image du projet reste telle quelle.

### Le parallèle avec PHP

`proc_open()` permet de démarrer un programme en lui passant des arguments. Le code de sortie dit si le programme s’est terminé correctement. HelloPhotons vérifie ensuite qu’il peut lire l’image attendue et qu’elle a conservé ses dimensions et ses canaux.

## Exercice

Choisis **NoiseXTerminator** dans l’étape de réduction du bruit et lance un aperçu. Observe le résultat dans la loupe, puis applique le réglage. Dans l’historique, retrouve le nom du moteur et l’intensité choisie.
