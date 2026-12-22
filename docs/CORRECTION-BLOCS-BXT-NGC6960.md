# Plaques dans le fond de NGC 6960 : enquête et correction

18 décembre 2026. Cas de référence : dirty-helene, mosaïque linéaire 5 577 × 5 549, BXT 2.7.0. Les fichiers d’origine sont conservés.

## Origine établie et limites du diagnostic

La séparation des étoiles révèle fortement les plaques ; elle ne suffit pas à en expliquer l’apparition. Les cartes de médianes de fond des instantanés montrent une augmentation des irrégularités entre l’entrée et la sortie de la netteté BXT complète (étape 5). La finition native accentue ensuite ce relief. Le premier passage Correct Only avait déjà produit les bandes de bord, reproduites dans les pixels du résultat externe. Une expérience isolée de Correct Only sur la source confirme aussi une variation lente du fond : le défaut n’est donc pas limité à la deuxième passe. La carte correspondante est conservée dans les diagnostics.

La taille seule n’est pas identifiée comme une limite de BXT. Le caractère mosaïque est pertinent : les profils d’étoiles et les conditions du fond peuvent varier entre panneaux, mais l’assemblage n’a pas été refait pour démontrer sa contribution exacte. Le détail interne du moteur propriétaire n’a pas été inspecté.

Les expériences sur les mêmes pixels permettent de distinguer :

- Calcul CPU : ne résout pas les plaques observées.
- Recouvrement SXT augmenté : ne retire pas les défauts déjà présents en entrée de séparation.
- Recouvrement BXT de 20 à 50 % : améliore les raccords mais ne suffit pas à garantir un fond régulier.
- Marge réfléchie : évite le traitement du bord utile comme une extrémité de l’image, puis est retirée sans perte de cadrage.
- Protection photométrique du fond : réduit les décalages lents introduits par BXT et conserve les corrections ponctuelles dans les tests.

## Sources publiques consultées

Le [manuel RC Astro](https://www.rc-astro.com/blurxterminator-technical-manual/) décrit les tuiles, leur estimation locale de PSF, le recours possible à une PSF manuelle et le cas des mosaïques. Il recommande notamment Correct Only sur les panneaux avant assemblage. Le [CLI documente le recouvrement](https://www.rc-astro.com/stand-alone-rc-astro-tools/), et [l’annonce de la suite unifiée](https://www.rc-astro.com/pixinsight-rc-astro-suite-alpha-release/) confirme que le recouvrement et le périphérique de calcul sont configurables.

Des témoignages décrivent des [carrés colorés après BXT](https://www.cloudynights.com/forums/topic/966262-blurxterminator-leaving-colour-artefacts/) et un [ancien problème spécifique aux modèles Mac](https://www.cloudynights.com/forums/topic/907071-weird-square-artifact-in-pixinsight-blurx/). Ils constituent des pistes, pas la preuve qu’un ancien correctif s’applique au CLI actuel. L’[historique officiel](https://www.rc-astro.com/version-history/) consulté présente la version 2.7.0 ; aucune nouvelle version particulière n’a été supposée résoudre ce cas.

Aucun code de logiciel de traitement tiers n’a été lu ou copié.

## Correction dans HelloPhotons

Les deux modes de BXT, Correct Only et complet, partagent maintenant :

1. Une marge réfléchie de 64 pixels, retirée après traitement : dimensions et cadrage utiles inchangés.
2. Un recouvrement explicite de 50 % entre tuiles.
3. Une protection du fond développée dans HelloPhotons : on mesure le résidu sortie moins entrée dans des cellules de 32 pixels, par médiane robuste, puis on lisse uniquement cette carte de biais et on interpole sa composante lente. Cette composante est soustraite au résultat. L’image elle-même n’est pas floutée et ses détails ne sont pas remplacés par une moyenne.

Cette dernière étape est un post-traitement de notre intégration, pas un paramètre natif BXT. Elle vise la conservation de la photométrie lente, pas la reconstruction du modèle propriétaire. Les paramètres `tileOverlap`, `borderPadding` et `preserveBackground` sont inscrits dans la recette des deux passes.

Une autre erreur a été corrigée : le calque d’étoiles est une différence signée. Sa lecture normalisée lors de la réouverture écrêtait les valeurs négatives. Il est désormais reconstruit depuis les deux images de référence, puis partagé entre les instantanés pour éviter les copies mémoire. Cela restitue la même recomposition après sauvegarde.

## Détection des blocs

Le diagnostic utilise la différence entre les cartes de fond en entrée et en sortie, afin de ne pas confondre une vraie nébulosité présente en entrée avec une variation créée par le traitement. Une recherche de ruptures régulières et rectangulaires peut compléter cette mesure. Une variation du fond n’est cependant pas, à elle seule, une preuve universelle d’artefact.

La protection photométrique fait déjà cette analyse du résidu pour le corriger. Il n’existe pas encore d’alerte dans l’interface qui classerait automatiquement un résultat comme « blocs détectés » avec un score validé. Ce point n’est pas présenté comme acquis.

## Validation

- 4 tests du nouveau traitement : identité, dimensions impaires, annulation et incohérence de dimensions, maintien d’un gradient existant, réduction de décalages par grandes tuiles et conservation des corrections ponctuelles d’étoiles.
- Tests de l’adaptateur : marge répétée sur petite image impaire ; programme factice contrôlant le recouvrement, les dimensions transmises et l’identité des pixels recadrés.
- Test de projet : résidus d’étoiles négatifs conservés après réouverture et mémoire partagée entre instantanés.
- Recalcul réel complet depuis le FITS source : deux passes BXT protégées, gradient et couleurs, NXT 60 %, GHS, SXT, finition 52 % / 40 %, recomposition des étoiles à 100 %.
- Le projet corrigé a été rouvert par le code de chargement réel, puis réexporté. Son PNG est strictement identique octet par octet au PNG écrit avant sauvegarde. La conversion de contrôle par TIFF a été écartée, car elle ne donnait pas une comparaison identique ; la vérification porte directement sur les PNG générés par notre même encodeur.
- Aucun essai visuel du nouveau binaire dans une session utilisateur n’a été imposé. La vérification de l’interface après lancement reste distincte de cette validation des pixels.

Le résultat est vérifié sur cette mosaïque et sur les cas synthétiques. Cela ne garantit pas l’élimination de tous les artefacts BXT possibles sur d’autres acquisitions.

Validation finale : 44 tests automatiques de l’application, 67 tests des traitements et 10 tests de l’interface réussis, plus le cas réel de réouverture et export strictement identique, soit 122 vérifications réussies. Les autres essais conditionnels n’ont pas été lancés. Le binaire est compilé, signé localement, vérifié et installé dans `/Applications/HelloPhotons.app`, actif au prochain lancement.

## Fichiers corrigés

- [Image PNG propre](/Users/apple/Downloads/NGC6960-corrige.png).
- [Projet corrigé](/Users/apple/Downloads/dirty-helene-corrige.hellophotons).
- [Recette corrigée](/Users/apple/Downloads/NGC6960-corrige.recette.json).
- [Aperçu réduit](/Users/apple/Documents/Claude/HelloPhotons/target/diagnostics/dirty-helene-pipeline/final-corrige-1500.png).

L’export de contrôle est sans annotations, avec les quantités et tailles d’étoiles à 100 % du projet enregistré ; les derniers réglages de décorations du PNG utilisateur n’étaient pas enregistrés dans sa recette. Ils n’ont pas été inventés. Le projet original et le PNG original n’ont pas été écrasés.
