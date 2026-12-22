# NGC 6960 — image finale et sauvegarde dirty-helene

Examen du 18 décembre 2026, sans modification de l’image, du projet ou de l’application.

## Fichiers examinés

- [PNG exporté](/Users/apple/Downloads/NGC6960.png).
- [Recette jointe](/Users/apple/.t3/userdata/attachments/7a16eed8-8bc8-462d-9dbc-57d4c73cbaed-cec6661a-a0e9-423c-8158-1546dd43545f-json.json).
- [Projet sauvegardé](/Users/apple/Downloads/dirty-helene.hellophotons), manifeste lu sans rouvrir ni modifier la session de l’application.

## Parcours constaté

Le recadrage garde toute l’image, 5 577 × 5 549 pixels, sans rotation ni miroir. Viennent ensuite BlurXTerminator Correct Only, le retrait natif du gradient à 100 % en mode automatique (plan), l’équilibrage HOO avec neutralisation du fond et gain rouge d’environ 1,33, BlurXTerminator complet (étoiles 50 %, objet 50 %), NoiseXTerminator à 60 %, GHS avec courbes séparées, StarXTerminator, puis la finition native (contraste 52 %, saturation 40 %, palette naturelle) et l’export PNG.

## Constats visuels

Les bandes de bord sont conservées dans le PNG final : bande supérieure claire/colorée et liseré magenta à droite. Cela confirme leur transmission au-delà de l’aperçu. Le défaut de la première passe BXT avait été reproduit indépendamment ; la présence d’une deuxième passe BXT ne permet pas, à elle seule, de quantifier sa contribution supplémentaire.

Les annotations sont très présentes, notamment la grande ellipse et les grands libellés. Il s’agit d’un constat de lisibilité ; leur justesse astrométrique n’a pas été vérifiée ici. La simple inspection du PNG ne permet pas d’attribuer avec certitude le grain ou les petits résidus du fond à une étape précise.

## Sauvegarde et reproductibilité

Le manifeste du projet indique l’étape 9. Ses 11 entrées de recette correspondent exactement aux 11 premières entrées de la recette jointe ; celle-ci comporte une douzième entrée, l’export PNG. Les annotations et la signature visibles dans le PNG ne sont pas présentes dans l’espace de travail enregistré : catalogue désactivé, signature vide, étoiles à 100 % en quantité et taille, formats PNG et TIFF sélectionnés.

La sauvegarde contient donc bien les traitements jusqu’à la finition native, mais elle précède les derniers choix de finalisation/export. Les fichiers d’origine n’ont pas été modifiés pour tenter de les synchroniser.

L’entrée d’export de la recette ne stocke que les formats et chemins des fichiers. Elle omet la quantité/taille des étoiles et les options d’annotations/signature. Ces informations ne peuvent pas être retrouvées de façon certaine dans cette recette, même si certaines sont visibles dans l’image. Pour une reproduction fidèle, les paramètres de finalisation devraient aussi être enregistrés dans l’entrée d’export.

## Suites identifiées, non implémentées ici

- Intégrer la protection des bords au chemin BXT commun aux aperçus et applications, avec contrôle du mode Correct Only et du mode complet. Voir le [diagnostic des bords](/Users/apple/Documents/Claude/HelloPhotons/docs/DIAGNOSTIC-BORDS-BLURXTERMINATOR.md).
- Enregistrer tous les paramètres de finalisation dans la recette exportée.
- Distinguer une sauvegarde du projet avant export d’une sauvegarde incluant les derniers choix de finalisation ; ne pas présenter cette version comme identique au PNG final.
