# Correction optique native V3 : profils larges de M51

**Limite confirmée par le retour suivant :** le [contrôle sur la zone réellement affichée](AUDIT-APERCU-M51.md) trouve un effet inférieur à 1 % sur deux autres étoiles, très éloigné de BXT. Les mesures ci-dessous sont locales aux deux étoiles sélectionnées et ne démontrent pas une proximité générale avec BXT.

Le retour du 21 décembre 2026 montrait un aperçu visuellement presque inchangé sur les étoiles brillantes de M51. Le [correctif précédent](CORRECTION-OPTIQUE-M51.md) avait débloqué la mesure du champ, mais la V2 n’affinait aucun profil sur ce FITS. Le comptage de pixels différents vérifiait le fonctionnement du calcul et du comparateur ; il ne démontrait pas une amélioration visible.

## Cause

Les étoiles de ce champ débordent des petites fenêtres de mesure. Leurs ailes contaminent la couronne utilisée pour estimer le fond et le bruit. Sur les deux étoiles retrouvées dans les captures, le rapport pic/bruit calculé dans la couronne proche vaut environ 5,9 et 6,8 ; une couronne plus éloignée donne environ 18 et 15. Éloigner simplement la couronne ne suffit pas : la fenêtre des moments et la seconde passe restent trop petites.

## Adaptation

La recette `optics.integrated.v3` conserve le traitement à pleine résolution sur les champs suffisamment soutenus. Quand le nombre de références ne dépasse pas une par 256 × 256 pixels (minimum huit), le moteur examine aussi des moyennes locales sur des blocs de 2 et 3 pixels de côté. Le minimum de mesures, les critères de forme et les limites de correction ne sont pas abaissés.

Les échelles candidates sont départagées par le nombre de profils effectivement corrigés, puis par le nombre de références. Cette distinction évite de choisir une échelle qui détecte davantage d’étoiles mais ne peut pas traiter les grosses étoiles visibles. La recette conserve `analysisScale` et les nombres de références et de profils corrigés.

Le résidu entre l’image réduite et sa correction est interpolé puis ajouté à l’image originale. Les pixels originaux ne sont pas remplacés par l’image réduite. Les masques, valeurs non finies, voisinages saturés et bordures restent protégés. La partie négative du résidu ne crée pas de nouveau minimum local. Cette borne peut modifier légèrement la conservation de flux ; aucune conservation photométrique exacte n’est revendiquée.

Les anciens projets conservent leurs pixels appliqués. Un nouveau calcul utilise la V3 et est identifié comme tel, y compris dans le laboratoire de rejeu. Les recettes BXT et l’étape 5 restent inchangées.

## Mesure sur les étoiles des captures

FITS original de 3 002 × 2 994 pixels, sans recadrage. Positions depuis zéro : (1 208, 790) et (1 249, 808). Même étirement d’écran de la source, calculé comme dans l’application. Mesure dans une zone de 45 × 45 pixels : ciel médian à partir de 18 pixels, seuil à mi-hauteur entre ce ciel et le pic moyen des trois canaux, diamètre du disque de même aire. Ce diamètre apparent est discret et dépend du rendu ; il ne décrit pas à lui seul les ailes, les asymétries ou toute la qualité du champ.

| Étoile | Source | HP V3 | BXT Correct Only |
|---|---:|---:|---:|
| Haute, diamètre apparent | 15,88 px | 14,45 px | 14,32 px |
| Droite, diamètre apparent | 16,55 px | 14,88 px | 14,88 px |
| Haute, pic d’affichage moyen sur 255 | 228,33 | 239,67 | 246,00 |
| Droite, pic d’affichage moyen sur 255 | 232,33 | 243,00 | 251,00 |

Sur la V2 des captures, les diamètres et les pics d’affichage de ces deux étoiles restent identiques à ceux de la source avec cette mesure. Le retour utilisateur est donc confirmé. BXT concentre davantage le cœur sur ces deux étoiles. Des diamètres proches sur cet indicateur ne constituent pas une équivalence entre les moteurs. Face à la V2 installée lors des captures, le changement de BXT est nettement plus visible.

Sur l’image complète, HP V3 choisit l’échelle 3, avec 215 références et 20 profils affinés. La variation du flux vert dans une ouverture fixe de rayon 22 pixels, avec le fond de la source conservé, vaut environ −0,018 % et −0,003 % pour HP V3, contre +1,040 % et +0,456 % pour BXT. Ce contrôle local ne constitue pas un bilan photométrique global. Le CLI RC Astro 2.7.0 a été exécuté en mode Correct Only, avec les protections de l’application, en 24,3 s hors lecture initiale.

## Vérification

Douze tests optiques réussissent. La nouvelle régression sur des étoiles larges contrôle l’amélioration de forme, le gain au pic, le flux à 1 % près, l’absence d’anneau sous un ciel synthétique constant, les bordures, les masques et les voisinages saturés. Le test applicatif sur le recadrage réel contrôle aussi un gain d’au moins 5 % au pixel central des deux étoiles du retour visuel, et la réutilisation exacte du cache.

Les journaux, mesures et comparaisons locales sont dans `target/diagnostics/optics-m51-effect/`.

Le parcours natif aperçu/application/sauvegarde/réouverture a réussi sur M51, avec les mêmes rendus conservés et la recette V3 : aperçu en 420 ms. Une première exécution du scénario a échoué avant tout calcul (« Correction intégrée absente ») pendant le démarrage ; une relance du même bundle a réussi. Le journal de ce premier essai est conservé séparément. Les 59 tests applicatifs passent (18 essais conditionnels ignorés), ainsi que le test local M51 sur les deux étoiles.

Bundle signé localement et installé dans `/Applications/HelloPhotons.app`, sans fermeture de la session utilisateur. Signature, identité du binaire copié et réouverture d’un projet de contrôle vérifiées. Version active au prochain lancement. Empreinte du binaire installé : `ff882525680da9822dbb8b19797faee02953f4adbff8c682d58c393d8b65b2ff`.
