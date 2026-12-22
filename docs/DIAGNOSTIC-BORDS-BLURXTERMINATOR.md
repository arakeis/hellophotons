# Bords anormaux dans l’aperçu BlurXTerminator — 18 décembre 2026

Diagnostic effectué sur le FITS NGC 6960 fourni localement : 5 577 × 5 549 pixels, trois canaux. Le projet utilisateur et la session ouverte sont restés inchangés.

## Résultat

Le défaut existe dans les pixels du résultat de l’appel externe « Correct Only », reproduit avec le même adaptateur que l’application et le CLI RC Astro 2.7.0. Ce n’est donc pas un défaut limité au curseur avant/après ou à la carte graphique. Appliquer le résultat actuel conserverait ces bandes.

Sur le bord droit, la correction produit des écarts rouges et bleus positifs et un écart vert négatif, d’où le liseré magenta. Sur le bord supérieur, les premiers pixels présentent une remontée de luminosité et une perturbation colorée. Ces anomalies décroissent vers l’intérieur de l’image. Elles ne figurent pas dans les médianes de bord de la source. L’éclaircissement d’écran les rend très visibles, mais ne les crée pas.

## Vérification d’une solution

Un second calcul du même mode a été exécuté avec une marge réfléchie de 64 pixels de chaque côté, puis la marge a été retirée. Les dimensions originales et tous les pixels de cadrage sont conservés : aucun recadrage supplémentaire de l’image utile.

Sur ce cas, les profils de bord redeviennent réguliers et les captures montrent la disparition de la bande supérieure et du liseré magenta. Cela confirme un problème lié aux conditions de bord de ce traitement. Le fonctionnement interne du logiciel propriétaire n’a pas été inspecté ; le détail de sa cause interne n’est pas établi.

Il reste à intégrer ce traitement de marge dans l’adaptateur, garantir les mêmes chemins pour aperçu/application et vérifier d’autres images et dimensions. Le changement de contexte et de découpage des calculs peut aussi modifier légèrement le résultat à l’intérieur ; cet essai ne prouve pas une identité des pixels intérieurs entre les deux exécutions. Aucune correction du produit n’a été installée pendant ce diagnostic.

## Pièces conservées

Chaque capture comprend trois panneaux de même largeur, dans cet ordre : source, résultat actuel, résultat expérimental avec marge. Tous utilisent exactement la même courbe d’affichage calculée sur la source.

- [Bord supérieur](/Users/apple/Documents/Claude/HelloPhotons/target/diagnostics/optics-edges-ngc6960/top-before-normal-padded.png).
- [Bord droit](/Users/apple/Documents/Claude/HelloPhotons/target/diagnostics/optics-edges-ngc6960/right-before-normal-padded.png).
- [Mesures du résultat actuel](/Users/apple/Documents/Claude/HelloPhotons/target/diagnostics/optics-edges-ngc6960/edges.json).
- [Mesures avec marge réfléchie](/Users/apple/Documents/Claude/HelloPhotons/target/diagnostics/optics-edges-ngc6960/edges-64.json).
- [Outil de reproduction](/Users/apple/Documents/Claude/HelloPhotons/app/src-tauri/examples/optics_edges_probe.rs).

Les deux fichiers FITS temporaires de résultats ont été supprimés après mesure et capture pour éviter de conserver environ 708 Mio inutiles. Le FITS source est intact.

## Reproduction

Depuis la racine du projet, en présence du CLI installé et activé :

```sh
HP_EDGE_PADDING=0 cargo run -p hellophotons --example optics_edges_probe -- /Users/apple/Downloads/20261218_708872e-dirty_Helene_NGC_6960_image_StackMosaicOnly.fits target/diagnostics/optics-edges-ngc6960
HP_EDGE_PADDING=64 cargo run -p hellophotons --example optics_edges_probe -- /Users/apple/Downloads/20261218_708872e-dirty_Helene_NGC_6960_image_StackMosaicOnly.fits target/diagnostics/optics-edges-ngc6960
```

L’outil appelle uniquement l’interface publique du programme externe et nos propres bibliothèques. Aucun code de traitement tiers n’a été lu ou copié.
