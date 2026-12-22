# Retours du parcours du 21 décembre 2026

## Corrections

- Captures 1 et 8, et netteté BXT : une seule action « Prévisualiser », remplacée par l’application quand le résultat est prêt. Après changement des réglages BXT, le clic demande un nouvel aperçu. Le gestionnaire relit l’état au clic plutôt que de conserver l’action du rendu précédent.
- Capture 2 : conservation de la progression ambre par segments et du pourcentage, avec annulation. Le texte précise que l’aperçu BXT calcule l’image entière et sera réutilisé à l’application.
- Captures 3 à 5 : invalidation des anciennes couches de détail lors du rafraîchissement. Les nouveaux traitements linéaires conservent l’éclaircissement visible de leur source, au lieu de recalculer une courbe susceptible de masquer le gradient ou de changer les couleurs du « avant ». Aperçu et application des couleurs utilisent cette même courbe. Les pixels scientifiques et les anciens projets ne sont pas réécrits.
- BXT : un aperçu absent du cache ne doit plus être remplacé silencieusement par l’image non traitée.
- Capture 6 : protection stellaire de la déconvolution également fondée sur le contraste local. Un centile global dominé par la nébuleuse pouvait laisser les étoiles sans protection. Test de régression : sur une étoile synthétique plus faible que cette nébulosité, les ailes étaient creusées jusqu’à une rétention locale de 8,9 % du signal au-dessus du fond. La version corrigée passe le seuil de conservation de 95 %. Ce cas reproduit un mécanisme d’anneau ; il ne certifie pas la disparition de tous les contours sur l’image réelle.
- Capture 9 : StarNet est présent dans `/usr/local/bin/starnet2`, sa licence dans `/usr/local/share/doc/starnet2/LICENSE.txt`. Le message masquait le chemin quand la licence n’était pas acceptée. Affichage distinct du chemin et de l’état, saisie directe, retour à la détection automatique et sélecteur initialisé sur le chemin macOS. Aucune acceptation de licence effectuée pour l’utilisateur.

## Constats et limites

- Capture 7 : le CLI RC Astro 2.7.0 indique déjà `auto → gpu`. Le recouvrement de 50 % et la marge de 64 pixels sont conservés pour protéger les raccords. Aucun gain de vitesse sur l’image complète n’est revendiqué. La prévisualisation est le traitement complet, pas une vignette.
- Sur une zone centrale de 512² du FITS original dirty-helene, le vrai CLI BXT modifie 92 161 pixels d’écran en Correct Only et 111 077 en netteté (21 % étoiles, 88 % objet), avec un éclaircissement identique avant/après. Durées locales : 2,64 s et 2,33 s ; réutilisation du cache sans nouveau processus, sous 3 ms, incluant la comparaison rendue. Cela ne constitue pas un temps extrapolable au champ complet et ne reproduit pas toute la chaîne des captures.
- Capture 10 : la sauvegarde de secours de la session porte un zoom de 5,20688, soit environ 521 %, des étoiles à 35 % et une taille à 59 %. Ce grossissement amplifie le manque de piqué apparent. La netteté réelle du résultat complet et les contours après séparation/réintégration restent à examiner à 100 % ; ils ne sont pas déclarés corrigés par le seul changement de protection de la déconvolution intégrée. La recette de cette session a finalement appliqué BXT à l’étape 5, puis le débruitage intégré.

## Correction des aberrations sans IA

La déconvolution avec une PSF mesurée est une méthode classique sans réseau neuronal. Une PSF variable dans le champ permet de modéliser des aberrations locales ; cela demande suffisamment d’étoiles de référence et une régularisation. Le moteur intégré actuel mesure une PSF de Moffat symétrique globale pour la netteté : il ne remplace pas encore le Correct Only de BXT pour la coma et l’astigmatisme locaux. Aucun nouveau moteur d’aberrations n’est ajouté ici.

Références : [Richardson–Lucy et PSF connue, documentation CIAO](https://cxc.harvard.edu/ciao4.17/ahelp/arestore.html), [déconvolution avec PSF variable, publication](https://arxiv.org/abs/astro-ph/0208247), [documentation du CLI RC Astro](https://www.rc-astro.com/stand-alone-rc-astro-tools-installation-instructions/).

## Vérifications

- 54 tests automatiques de l’application réussis, hors scénarios conditionnels.
- 9 tests de déconvolution réussis, dont le nouveau cas d’ailes stellaires ; bruit, filaments, continuité et équivalence loupe/image complète conservés.
- 22 tests de l’interface et du wiki réussis.
- Vrai CLI BXT : Correct Only, netteté, différence visible à 100 % et réutilisation de l’aperçu vérifiés sur la zone réelle de 512².
- Le scénario natif des brouillons a réussi : il vérifie aussi l’unicité des boutons aux étapes 2 bis, 5 BXT et 8, puis le retour à l’aperçu après modification BXT. Réouverture/rétablissement également vérifiés depuis l’application installée. Les rapports sont dans `target/diagnostics/review-20261221-*`.
- Compilation de la dernière interface embarquée vérifiée, signature locale contrôlée et installation effectuée sans fermeture de la session utilisateur. La mise à jour sera active au prochain lancement.

Les projets et le FITS de l’utilisateur ont uniquement été lus pour ce diagnostic. Aucun traitement n’a remplacé sa session active.
