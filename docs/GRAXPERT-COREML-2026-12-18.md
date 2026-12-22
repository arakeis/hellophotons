# Débruitage GraXpert accéléré sur Apple Silicon

## Diagnostic et principe

GraXpert installé : CLI 4.0.0, modèle de bruit 3.0.2. L’option d’accélération est activée dans ses préférences. Le gradient utilise Core ML, mais le modèle de bruit échoue à la création du plan MLProgram (erreur -7), puis notre intégration reprend sur le CPU.

La discussion publique du [ticket #232](https://github.com/Steffenhir/GraXpert/issues/232) renvoie à la description de la [PR #256](https://github.com/Steffenhir/GraXpert/pull/256) : sa solution consiste à borner la dimension de lot du modèle. La [documentation publique ONNX Runtime](https://onnxruntime.ai/docs/tutorials/mobile/helpers/make-dynamic-shape-fixed.html) fournit un outil de fixation des dimensions symboliques.

Nous avons appliqué cet outil à une **copie** du modèle, avec `batch_size=1`. L’entrée réelle du modèle est `gen_input_image`, de forme `[batch_size,256,256,3]`. Les 656 tenseurs de poids et tous les nœuds de calcul restent identiques. Aucun code GPL de GraXpert n’a été consulté ni modifié pour implémenter ce correctif.

Le lot 1 est volontaire : la dernière portion d’image contient toujours un lot complet de taille 1. Il n’est donc pas nécessaire de modifier GraXpert pour compléter les derniers lots.

## Intégration

- Le modèle officiel `3.0.2/model.onnx` est conservé.
- La copie utilise l’alias **local** `0.0.1` dans le dossier des modèles GraXpert. Ce n’est pas une version officielle ; l’alias numérique est imposé par la validation CLI `n.n.n`. Il reste inférieur aux versions officielles pour ne pas devenir le choix « latest ».
- Le fichier `hellophotons-model.json` identifie le modèle d’origine, les empreintes des deux fichiers, la taille du lot et la validation des poids/nœuds.
- Pour le CLI macOS installé, l’intégration vérifie les empreintes des deux modèles, le manifeste et les préférences : modèle 3.0.2 sélectionné et accélération activée. Elle ajoute alors `-ai_version 0.0.1 -batch_size 1 -gpu true` pour le bruit uniquement.
- Les préférences GraXpert ne sont pas modifiées. Sans copie valide, ou avec un autre modèle choisi, le comportement antérieur est conservé. Le repli CPU reste disponible en cas d’échec Core ML.
- La détection des capacités utilise aussi l’aide propre à `background-extraction`, car l’aide générale de GraXpert 4.0 ne présente plus ses arguments de gradient.

## Validation

Sur un extrait de 512 × 512 pixels du fichier dirty-helene, à l’intensité 60 % :

- création du plan Core ML et inférence réussies avec la copie à lot fixe ;
- poids et nœuds de calcul vérifiés identiques à l’original ;
- écart absolu moyen CPU/Core ML : `1,0245e-7` ; maximum : `3,1982e-6` ; percentile 99 : `5,6997e-7` ;
- les résultats CPU et Core ML ne sont donc pas strictement identiques, ce qui doit rester explicite ;
- huit tests du wrapper réussis, notamment les empreintes, les arguments selon moteur, le repli CPU et l’aide GraXpert 4.0.

Rapport local : `target/diagnostics/graxpert-coreml/validation-roi.json`. Le traitement complet sur 5 577 × 5 549 pixels et la réouverture de son projet sont contrôlés séparément avant livraison.

L’outil reproductible est `scripts/prepare_graxpert_coreml.py` (Python 3.11+, paquets ONNX et ONNX Runtime). Il refuse un modèle source dont l’empreinte diffère de celle validée, ne remplace pas un alias occupé et contrôle les poids et nœuds avant publication atomique de la copie. Versions utilisées ici : ONNX 1.24.0 et ONNX Runtime 1.32.0.

Validation intégrale réussie : GraXpert gradient et bruit sur dirty-helene, sans RC Astro, étoiles conservées. Traitement, export et contrôle après réouverture en 260,5 s ; PNG identique octet par octet après réouverture. Le débruitage a utilisé la copie à lot fixe via Core ML. L’ancienne exécution CPU en doublon a été arrêtée après validation du correctif.
