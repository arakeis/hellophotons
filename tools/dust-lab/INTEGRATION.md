# Poussières dans HelloPhotons

Proposition du 22 décembre 2026. Seule l’application autonome est implémentée. L’objectif est de proposer la même correction facultative à deux endroits du parcours et de ne l’appliquer qu’une fois, dans le projet de traitement.

## À la fin d’un empilement sans flat

Conserver le choix des calibrations, les exclusions, les contrôles du moteur et le FITS intégré tels quels. Dans le bilan, si des poses retenues sont sans flat, proposer « Vérifier les poussières après recadrage » avec le nombre de poses concernées. L’action principale « Poursuivre le traitement » reste la même. La proposition est un rappel, elle ne signifie pas qu’un défaut a été détecté.

1. Dans le bilan de `hp-stack`, rapprocher par empreinte les poses effectivement utilisées de `preparation.frames` et les `plan.groups[].lights`. Examiner le flat de `calibration.flat` dans chaque groupe. Ignorer les poses écartées. Si le rapprochement est incomplet ou ambigu, conserver l’état inconnu.
2. Transmettre à `stackInput` dans `app/src/ui/stack-model.ts` les nombres de poses retenues et de poses sans flat. Les associer au résultat vérifié par `process()` dans `app/src/ui/stacking.ts`. Un ancien bilan sans ces champs reste lisible. Le traitement peut rouvrir sans le disque des prises.
3. Si toutes les poses sont sans flat, présélectionner « Sans flat ». Pour une série mixte, préciser la proportion concernée et proposer aussi la recherche des halos clairs. Si toutes les poses ont un flat ou si l’information manque, laisser l’outil accessible à la demande. L’absence de bilan ne dit rien sur la calibration.

## Sur une image déjà empilée

Après l’identification et le recadrage (étape 2, effectué ou passé), rendre « Poussières » disponible avant la correction optique facultative et le retrait du gradient (étape 3). Pour un fichier importé, laisser choisir le mode selon le défaut visible. Un mauvais flat peut laisser à la fois un anneau clair et une ombre. Pour une image déjà traitée, permettre de revenir à l’état linéaire en conservant la recette précédente. Si cet état n’existe plus, indiquer qu’il faut repartir de l’empilement linéaire.

Lancer l’analyse à la demande sur les pixels à pleine résolution. Montrer les propositions, accepter les croix et rendre chaque zone désactivable. Réutiliser la comparaison de `app/src/ui/comparison.ts` avec une courbe d’affichage identique des deux côtés. Le contraste du fond et les repères servent uniquement à l’écran. Sans zone retenue, continuer sans modifier les pixels.

## Comment conserver une correction reproductible

- Enregistrer une opération facultative dans `crates/hp-process/src/steps.rs` sur le principe de `OPTICS`, sans renuméroter les étapes existantes. Dans `app/src-tauri/src/project.rs`, adapter la disponibilité, `last_image_step`, la source de l’aperçu et le rejeu. En particulier, `optics_available()` doit accepter une correction de poussières achevée après l’étape 2.
- À court terme, isoler l’analyse dans un processus local qui appelle `dust.inspect_image` sur l’image linéaire recadrée. Normaliser sa réponse en un objet versionné contenant les propositions et les résultats des clics, même sans croix. Transmettre un tampon ou un FITS temporaire privé depuis le décodeur de HelloPhotons. Aucun aller-retour par le rendu écran. Nettoyer aussi après annulation ou échec. Le prototype autonome lit les FITS uniquement.
- Dans les paramètres d’une entrée de recette (`crates/hp-core/src/recipe.rs`), garder la version du calcul, l’empreinte de l’état d’entrée, les dimensions, le repère des pixels, le mode, les croix et, par zone acceptée, centre affiné, rayon, signe et les 15 valeurs de `log_profile`. Origine au centre du premier pixel du tableau, indices à partir de zéro. Une nouvelle géométrie ou une autre source impose une nouvelle vérification. Pour modifier la sélection, repartir de l’état juste avant cette opération.
- Rejouer le gain directement en Rust, sans relancer le réseau. Pour chaque pixel à distance normalisée `d/R`, interpoler linéairement le profil aux rayons 0,05 à 1,45 par pas de 0,10. Garder la première valeur au centre et zéro au-delà du dernier point. Multiplier les canaux finis par le même facteur `exp(-profil)`. Vérifier finitude, bornes, dimensions, rayon et absence de recouvrement avant application. Garder les pixels hors masque intacts. Comparer les résultats au moteur V3 sur des jeux de référence avant de figer la version.

## Exploiter les brutes quand elles sont encore accessibles

Une future analyse pendant l’empilement pourrait mesurer les défauts fixes sur le capteur, avant alignement, séparément par configuration optique, filtre et nuit. Utiliser uniquement des poses dont l’identité est vérifiée. Masquer étoiles et pixels défectueux, normaliser le fond, comparer la stabilité d’un profil au même endroit du capteur et en suivant le ciel. Écarter les secteurs peu couverts. Si les déplacements sont insuffisants ou les résultats ambigus, garder le contrôle visuel. Ne jamais fabriquer un master flat à partir de cette seule mesure.

Pour retrouver une zone du résultat dans une brute, annuler le recadrage et les éventuels retournements, puis tenir compte de l’origine et de l’échelle de `preparation.bounds` selon le même calcul de centres de pixels que l’intégrateur. Inverser ensuite chaque `registration.transform` de `hp-stack`. Pour projeter une poussière du capteur vers le résultat, faire le chemin inverse et tenir compte des poids et de la couverture locale. Un décalage entre poses peut élargir ou dédoubler sa trace. Réestimer la correction sur le résultat final. Les mesures sur les poses apportent un indice facultatif, jamais une dépendance pour rouvrir le projet.

### Essai sur IC 443

Sur douze brutes vérifiées par empreinte, l’empilement sans flat donne quatre propositions automatiques et deux supplémentaires après pointage. La version de contrôle avec flats n’en donne aucune. Les six zones ont été choisies sur l’empilement, ce qui en fait un essai ciblé.

Pour chaque zone, on retrouve la position capteur médiane par inversion des alignements. On mesure sur les pixels verts la baisse de médiane dans la couronne de 0,40 à 0,95 rayon par rapport au voisinage de 1,20 à 1,65 rayon. Les six ombres sont présentes dans les douze brutes, avec une baisse médiane de 0,56 à 1,63 %. Les déplacements du ciel ne dépassent guère 21 pixels pour des rayons de 36 à 42 pixels. En suivant le ciel, on retrouve aussi presque toujours une baisse. La seule stabilité sur le capteur ne suffit donc pas à confirmer ces poussières.

## Vérifications avant intégration

1. Rejouer la même sélection sur IC 443 et vérifier l’accord avec la copie autonome, l’absence de changement hors masque, le retour arrière et la réouverture hors ligne.
2. Comparer le résultat à une référence empilée avec de bons flats, à poses et géométrie identiques. Mesurer aussi la préservation des étoiles et des filaments. Inclure une série avec flat décalé, des champs mono, des halos et des champs propres.
3. Couvrir les séries mixtes, les poses exclues, les anciens bilans, les rotations, les recadrages et les échelles différentes. Vérifier qu’ignorer l’outil reproduit le parcours actuel.
4. Si des essais avec de grands décalages et plusieurs instruments confirment l’intérêt des mesures sur les brutes, les proposer en complément du modèle sur l’empilement.
