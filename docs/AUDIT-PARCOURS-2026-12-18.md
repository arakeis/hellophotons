# État des lieux des aperçus et du parcours — 18 décembre 2026

Cet audit décrit l’interface du 18 décembre. Les intitulés et le comportement actuels sont dans la [norme des étapes du 23 décembre](PLAN-NORME-ETAPES.md).

Périmètre : code courant de HelloPhotons, incluant les corrections installées pour le prochain lancement. La session existante n’a pas été redémarrée. Il s’agit d’un audit du code et des tests, pas d’une validation visuelle exhaustive de tous les moteurs sur une image réelle. Aucun comportement produit n’a été modifié pendant cet audit.

## 1. Ce qui est appelé « prévisualisation »

Il faut distinguer trois choses actuellement :

- L’éclaircissement d’écran de l’image linéaire : il rend les pixels visibles sans effectuer le traitement de l’étape. Le badge « Prévisualisation » concerne cet éclaircissement.
- L’aperçu d’un traitement non appliqué : il peut être limité à la loupe, calculé sur l’image entière, ou effectué au rendu à une résolution réduite.
- Le résultat appliqué : il devient l’image courante du projet et sert de source au traitement suivant.

Ces trois états ne sont pas présentés de manière aussi explicite sur toutes les étapes. Voir [app/src/main.ts](/Users/apple/Documents/Claude/HelloPhotons/app/src/main.ts), fonctions `renderPreviewBadge`, `fetchLayer`, `showStep` ; [app/src-tauri/src/lib.rs](/Users/apple/Documents/Claude/HelloPhotons/app/src-tauri/src/lib.rs), `render_view`.

## 2. Aperçu initial, alternatives et changement d’aperçu

| Étape | Aperçu initial réel | Traitements alternatifs | Passage d’une alternative à l’autre |
| --- | --- | --- | --- |
| 1. Charger et identifier | Image chargée, éclaircie à l’écran si linéaire, avec analyse et identification proposée. Pas de traitement des pixels à confirmer en aperçu. | Identification manuelle/proposée et astrométrie ASTAP ; pas deux moteurs de rendu concurrents. | Les changements portent sur l’identification. La résolution du champ ne traite pas l’image. |
| 2. Recadrer | Cadre de découpe proposé et bords signalés. L’image n’est pas encore réellement découpée, tournée ou retournée. | Un seul traitement ; formats, rotation et miroir sont des paramètres. | Le cadre change directement. Rotation/miroir prennent réellement effet à l’application ; ce n’est pas un aperçu complet du résultat transformé. |
| 2 bis. Corriger les aberrations | Aperçu BlurXTerminator « Correct Only » lancé automatiquement à l’entrée si l’étape est disponible. Lancement externe potentiellement long. | Un seul moteur, facultatif. | Aucun choix entre moteurs. Le résultat calculé est réutilisable à l’application aux mêmes conditions. |
| 3. Retirer le gradient | HelloPhotons analyse automatiquement le ciel. La vue Image n’affiche pas automatiquement la correction en mode automatique ; le modèle de fond peut être consulté séparément. La correction est prévisualisée sur l’image en mode manuel lorsque le modèle est valide. | HelloPhotons / GraXpert. Dans HelloPhotons : mesures automatiques/manuelles et modèles de surface. Dans GraXpert : soustraction/division et lissage. | GraXpert se prévisualise sur demande. Changer de moteur ou de réglage masque l’aperçu externe. Le cache GraXpert peut éviter un nouveau calcul si on relance explicitement le même aperçu ; il n’est pas restauré automatiquement dans l’affichage comme à l’étape 6. |
| 4. Couleurs | Gaia est proposé par défaut lorsque ses conditions sont réunies : image OSC couleur linéaire et champ résolu. Son aperçu exige un clic. Sinon HelloPhotons analyse le fond et les gains ; il n’affiche pas d’aperçu des pixels corrigés avant application. | Équilibrage HelloPhotons / étalonnage Gaia, si disponible. Profils et filtres sont des paramètres, pas d’autres moteurs. | Changer de méthode désactive l’aperçu Gaia. Revenir à Gaia nécessite de le redemander. Le cache backend peut être réutilisé si ses paramètres correspondent, mais la comparaison des alternatives n’est pas conservée automatiquement à l’écran. |
| 5. Netteté | HelloPhotons par défaut : PSF mesurée et aperçu automatique dans la loupe si la mesure est exploitable. Pas d’aperçu natif de l’image entière avant application. | HelloPhotons / BlurXTerminator complet. | HelloPhotons actualise la loupe ; BlurXTerminator nécessite « Prévisualiser ». Changer les réglages ou le moteur désactive son aperçu. Revenir aux mêmes réglages et redemander l’aperçu peut réutiliser le cache, mais il n’y a pas de restauration automatique symétrique des deux moteurs. |
| 6. Réduire le bruit | HelloPhotons par défaut : loupe automatique. L’image entière peut être prévisualisée par le bouton commun ou via le comparateur. | HelloPhotons / NoiseXTerminator / GraXpert, selon installations et licences. | Un dernier aperçu par moteur est gardé en session. Le moteur sélectionné retrouve automatiquement son aperçu pour la même source et les mêmes réglages. Un moteur externe non calculé attend un clic. Modifier les réglages exige un aperçu correspondant. Les pourcentages identiques ne garantissent pas des effets scientifiquement équivalents entre moteurs. |
| 7. Étirer | À l’arrivée automatique après validation/Passer : histogramme préparé, image précédente conservée. À l’entrée par clic sur une étape ou « Étape suivante » : le GHS proposé peut être affiché automatiquement. | Un moteur GHS ; réglage automatique/personnalisé, courbes liées ou séparées, réduction facultative du vert. | Les paramètres actualisent l’aperçu. Le comparateur distingue aussi GHS automatique et personnalisé. La différence de comportement selon le chemin d’entrée mérite une décision UX explicite. |
| 8. Séparer les étoiles | Aucun aperçu avant séparation : le bouton principal exécute et applique la séparation. | StarXTerminator / StarNet, si disponibles et autorisés. | Le choix du moteur existe uniquement avant la première application. Après séparation, les boutons Image étirée / Sans étoiles / Étoiles seules comparent des calques du même résultat, pas les résultats de deux moteurs. Pas de comparaison conservée des moteurs. |
| 9. Sublimer l’objet | Les réglages proposés et leur préparation sont chargés. Leur effet apparaît en ouvrant le comparateur ou dès modification d’un paramètre. L’arrivée seule ne déclenche pas systématiquement l’aperçu plein écran. | Un moteur natif. Contraste, courbes, saturation et palettes compatibles sont des variantes de paramètres. | Actualisation au rendu. Pas de collection de variantes mémorisées. L’aperçu utilise une base réduite ; l’application travaille à pleine résolution : même intention de traitement, pas une preuve d’identité pixel par pixel à tout zoom. |
| 10. Finaliser et exporter | Dans la dernière version installée : aperçu de finition demandé à l’entrée, avec réintégration des étoiles, annotations et signature. | Pas plusieurs moteurs. Quantité/taille des étoiles, décorations et formats d’export sont des options. | Quantité et taille déclenchent désormais le même aperçu que les décorations. Les demandes sont temporisées ; une réponse devenue périmée ne réactive pas un ancien affichage. La correction reste à voir dans l’application après redémarrage. |

## 3. Réglages après aperçu et après application

Les réglages d’un aperçu ne sont généralement pas verrouillés : il est possible de les changer avant application. Pour les moteurs externes, changer les réglages implique de calculer ou retrouver un aperçu correspondant ; le calcul précédent ne valide pas les nouveaux réglages.

| Étape | Ajustable après aperçu | Ajustable après application | Limite importante |
| --- | --- | --- | --- |
| 1 | Oui, identification. | Oui, identification à confirmer de nouveau. | Cela ne recalcule pas automatiquement tous les traitements antérieurs dépendant du type d’objet. |
| 2 | Oui, cadre et options. | Oui si le recadrage est encore le dernier traitement d’image. | Repart de l’image d’avant recadrage ; sinon retour par historique. |
| 2 bis | Pas de réglage exposé : Correct Only fixe. | Pas d’interface d’ajustement dédiée. | L’aperçu et l’application sont distincts, mais il n’y a pas un paramétrage à affiner. |
| 3 | Oui. | Oui si dernier traitement d’image. | Un ajustement ancien ne rejoue pas toute la chaîne suivante. |
| 4 | Oui ; l’équilibrage natif n’a pas de véritable aperçu corrigé. | Oui si dernier traitement d’image. | Le nouvel équilibrage doit être appliqué ; un diagnostic de gains n’est pas l’image corrigée. |
| 5 | Oui, force/protection ou étoiles/détails selon le moteur. | Oui si dernier traitement d’image. | L’aperçu BXT doit être redemandé aux nouveaux réglages. |
| 6 | Oui. | Oui si dernier traitement, ou avec recalcul des étapes ultérieures compatibles. | Le recalcul tardif accepte GHS, réduction du vert, finition native, identification, export et étapes passées. Une séparation des étoiles effectivement appliquée invalide cette possibilité. |
| 7 | Oui, réglages GHS et vert. | Oui si dernier traitement d’image. | Sinon « Repartir avant l’étirement » supprime les traitements suivants plutôt que de les rejouer. |
| 8 | Pas d’aperçu avant application. | Pas de changement de moteur ni de réapplication directement exposés après séparation. | Même si le modèle sait que l’étape est la dernière, l’interface ne propose pas cet ajustement. Retour par historique nécessaire. |
| 9 | Oui. | Oui si dernier traitement d’image, y compris après export. | Les variantes ne sont pas conservées comme plusieurs aperçus indépendants. |
| 10 | Oui, étoiles et décorations. | Oui, nouvel export possible. | L’export compose une copie ; il ne remplace pas l’image de travail par l’image annotée ou recomposée. |

Sources : `Project::can_adjust`, `Project::noise_checkpoint`, `Project::source`, `Project::default_params` dans [app/src-tauri/src/project.rs](/Users/apple/Documents/Claude/HelloPhotons/app/src-tauri/src/project.rs) ; `StepPanel.adjusting`, contrôles et branchements dans [app/src/ui/step-panel.ts](/Users/apple/Documents/Claude/HelloPhotons/app/src/ui/step-panel.ts).

## 4. Passage à l’étape suivante

Règle actuellement implémentée :

- Étape 1 validée : annonce de passage pendant deux secondes, puis navigation automatique.
- Après « Passer » ou « Continuer sans corriger » : même annonce et passage automatique. Les pixels restent inchangés ; l’étape devient ignorée.
- Après application d’un traitement des étapes 2 à 9, y compris 2 bis et les moteurs externes : résultat conservé, état vert, bouton « Étape suivante ». Pas de navigation automatique.
- Étape 10 : fin du parcours ; les fichiers sont présentés après export.
- La prochaine étape est la première étape ultérieure à faire et disponible ; les étapes faites, ignorées ou indisponibles sont sautées.

**Incohérence importante :** le lien « Ensuite » existe aussi avant application, et « Étape suivante » reste proposé lorsque des réglages ont été modifiés après application. Il effectue une simple navigation. Il n’applique pas le brouillon, ne marque pas automatiquement l’étape comme ignorée et ne demande pas de confirmation d’abandon. Le clic direct dans la colonne des étapes présente la même absence de protection. L’utilisateur peut donc avoir vu un aperçu qui ne sera jamais transmis.

Sources : [app/src/ui/step-navigation.ts](/Users/apple/Documents/Claude/HelloPhotons/app/src/ui/step-navigation.ts), `StepPanel.render` et branchement `[data-a="next"]`, `completeStep` et gestion de l’événement `select` dans [app/src/main.ts](/Users/apple/Documents/Claude/HelloPhotons/app/src/main.ts).

## 5. Quelle image passe réellement à la suite ?

Le principe interne est cohérent : `Project.current` désigne le dernier résultat **appliqué**. Les aperçus ne le remplacent pas. `Project::apply` installe le résultat et conserve l’image précédente ; `Project::source` repart de cette précédente lorsqu’on réajuste le dernier traitement. Une prévisualisation ne suffit donc jamais à valider un traitement.

| Liaison | Image utilisée | Appréciation |
| --- | --- | --- |
| 1 → 2 | Pixels chargés ; l’identification enrichit le contexte. | Conforme par construction. |
| 2 → 2 bis/3 | Pixels réellement recadrés, tournés et/ou retournés après application. | Source et ajustement du recadrage couverts par tests ; transformation WCS également prévue. |
| 2 bis → 3 | Résultat Correct Only appliqué. | Contrôles de source/recette/version avant validation ; aperçu seul non transmis. |
| 3 → 4 | Gradient effectivement corrigé, avec le moteur appliqué. | Conforme par construction ; cache externe vérifié contre ses paramètres. |
| 4 → 5 | Pixels réellement équilibrés/étalonnés. | L’éclaircissement commun des canaux est conservé ensuite ; pas les seuls gains annoncés. |
| 5 → 6 | Résultat de netteté appliqué. | La loupe native possède des tests de concordance avec une découpe du résultat complet. BXT utilise le résultat du cache correspondant lorsqu’il est disponible. |
| 6 → 7 | Pixels débruités appliqués. | Réutilisation des aperçus testée ; le rejeu tardif repart de la source linéaire et valide la nouvelle recette et l’image ensemble. |
| 7 → 8/9 | GHS effectivement appliqué. | La courbe d’aperçu seule n’est pas une application. |
| 8 → 9 | Image sans étoiles si séparation appliquée ; image complète si l’étape est passée. | Les calques d’étoiles sont conservés à part. Choisir « Étoiles seules » à l’écran ne change pas la source de l’étape 9. |
| 9 → 10 | Finition appliquée à l’image courante, sans étoiles lorsque séparées. | L’étape 10 doit recomposer avec le calque conservé. Un brouillon de finition quitté sans application est perdu. |
| 10 → fichiers | Copie de l’image courante, étoiles recomposées selon quantité/taille, puis décorations selon l’option d’export. | Aperçu et export passent par `annotation::Source::render`/`rasterize`. Les formats de sortie et leur quantification peuvent naturellement différer de l’affichage. |

**Point à vérifier en priorité :** en revenant à l’étape 6 après un étirement/une finition, la restauration automatique d’un aperçu présent dans le cache peut activer l’aperçu de la source linéaire dans la grande image. Cela entre en conflit avec le texte indiquant que la grande image garde le résultat final et que seule la loupe montre le débruitage. Le code rend ce scénario possible ; sa manifestation visuelle n’a pas été reproduite pendant l’audit.

**Écart concret à l’étape 10 :** sélectionner « Image propre » ne demande pas de nouvel aperçu (`ExportForm.bind`, sélecteur `#annotation-output`). De plus, `prepare_finish_preview` transmet les décorations à `Source::render` sans traiter `clean_only`, alors que l’export remplace ces options par les options sans décorations dans ce cas. Si une signature ou des annotations sont actives, l’aperçu peut donc rester décoré alors que le fichier exporté sera propre. La recomposition des étoiles utilise néanmoins les mêmes paramètres dans les deux cas.

**Autre limite de protection :** des traitements natifs vérifient le projet, la recette et la génération au commit, mais tous les chemins frontend d’aperçu ne contrôlent pas le changement d’étape avec la même rigueur. Par exemple l’aperçu GraXpert du gradient réactive son drapeau après le calcul sans vérifier `stepSelection`. Ce point mérite un essai d’interruption/navigation pendant le calcul, sans conclure ici à une corruption des pixels.

## 6. Priorités proposées

1. Protéger la navigation avec un aperçu ou des réglages non appliqués : distinguer « Appliquer puis continuer », « Continuer avec le dernier résultat appliqué » et abandon explicite. Ne pas enregistrer un aperçu silencieusement.
2. Donner un vrai aperçu corrigé à l’équilibrage natif des couleurs ; clarifier le gradient automatique et l’absence d’aperçu de rotation/miroir.
3. Généraliser la conservation/restauration des aperçus alternatifs des étapes 3 et 5, puis envisager l’étape 8 avec un calcul non destructif avant validation. Adapter le cas Gaia aux conditions et réglages réellement comparables.
4. Clarifier le retour tardif à l’étape 6 : grande image finale ou comparaison linéaire explicite, et limite après séparation des étoiles.
5. Uniformiser le comportement d’entrée sur les étapes 7 et 9 : indiquer systématiquement si l’on voit la source, une proposition ou un résultat appliqué.
6. Faire respecter « Image propre / Avec annotations / Les deux » dans l’aperçu et le rafraîchir lors de ce choix.
7. Valider visuellement les correctifs installés de l’étape 6, du sélecteur de l’étape 8 et de la recomposition de l’étape 10, après un redémarrage choisi par l’utilisateur.

Les priorités ci-dessus sont un état des lieux et des recommandations ; elles n’ont pas été implémentées pendant cet audit.

## 7. Vérifications exécutées pendant l’audit

- Interface : 10 tests réussis, portant sur les règles de navigation, la progression et les curseurs de réintégration des étoiles.
- Application Rust : 41 tests réussis ; 12 essais nécessitant des logiciels, des données ou des services réels non exécutés.
- Traitements Rust : 63 tests réussis ; 1 essai non exécuté.
- Total : 114 tests réussis, 0 échec ; 13 essais ignorés selon leurs conditions d’exécution.

Ces contrôles confortent la gestion des sources, les caches et certaines concordances aperçu/application. Ils ne constituent pas une validation complète des six axes sur chaque étape avec tous les moteurs réels. Les incohérences listées proviennent de chemins identifiables dans le code ; le cas de retour tardif au bruit et les courses de navigation demandent une reproduction visuelle ciblée. La session utilisateur a été préservée.
