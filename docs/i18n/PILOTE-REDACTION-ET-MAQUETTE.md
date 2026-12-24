# Langue de l’application et aperçus SD · proposition FR/EN

Vague 2 · A2 · 23 décembre 2026 · **À valider par Arnaud**

[Ouvrir la maquette autonome](../../mockups/i18n-vague2/index.html) · [Avis de relance en petite fenêtre](../../mockups/i18n-vague2/index.html#langue-fr-change-petit) · [Lecteur anglais sur la mosaïque](../../mockups/i18n-vague2/index.html#lecteur-en-result) · [Lecteur français sur l’extrait](../../mockups/i18n-vague2/index.html#lecteur-fr-sample-petit)

**Recommandation.** Placer « Langue de l’application » en tête des réglages, avant le nom des nouveaux projets. Afficher les trois choix directement, variante A. Même si la langue d’ouverture surprend, « Français » et « English » sont immédiatement repérables. La [variante B](../../mockups/i18n-vague2/index.html#langue-en-list) utilise une liste déroulante plus compacte. Elle demande d’ouvrir la liste pour découvrir les autres langues.

Le [plan](../PLAN-INTERNATIONALISATION.md) fixe le français de référence, la priorité de la préférence et la sélection automatique. Les formulations du sélecteur, l’emplacement, le choix régional **en-GB** et l’application au prochain lancement restent des propositions réversibles. La maquette ne change aucun réglage réel. Le pilote de lecture SD appartient à A1. Le sélecteur attend la validation visuelle avant son intégration.

## Examiner la maquette

La barre au-dessus de la fenêtre sert à la revue. « FR » et « EN » changent la langue du **scénario**. Choisir une langue **dans les réglages** conserve la fenêtre dans sa langue actuelle et montre l’effet du choix au prochain démarrage. Aucun redémarrage, enregistrement ni traitement n’est lancé. Recharger la page revient à l’état initial du lien.

| Scénario | Ce qu’il faut examiner |
|---|---|
| [Choix visibles en français](../../mockups/i18n-vague2/index.html#langue-fr-auto) | Le focus bleu entoure le choix actif. Les flèches changent le bouton radio. La règle du système est expliquée quand ce mode est actif. |
| [English → Français](../../mockups/i18n-vague2/index.html#langue-en-change-petit) | Fenêtre de 760 × 540 px au maximum, texte à 130 %. Avis dans la langue de la session. Retour à English pour le faire disparaître. |
| [Retour au système](../../mockups/i18n-vague2/index.html#langue-fr-system) | Session française sur un système anglophone. Le retour au système implique un changement effectif. |
| [Échec d’écriture](../../mockups/i18n-vague2/index.html#langue-fr-failure) | Exemple d’échec. Restaurer le choix précédent, expliquer la difficulté au même endroit et ne pas annoncer de relance. |
| [Liste déroulante](../../mockups/i18n-vague2/index.html#langue-fr-list-petit) | Comparer l’encombrement et la facilité de retrouver une langue en petite fenêtre. |
| [Aperçus SD](../../mockups/i18n-vague2/index.html#lecteur-fr-mosaic) | Parcourir les vraies vues avec ← et →, les boutons ou la liste. Observer le passage de 7 / 10 à 8 / 10 et les limites de navigation. Changer la langue du scénario garde la vue. |
| [JPEG illisible](../../mockups/i18n-vague2/index.html#lecteur-en-previewError-petit) | Exemple sans JPEG affiché. La liste et la légende restent en place, le passage à la vue suivante reste possible. |
| [Sans projet](../../mockups/i18n-vague2/index.html#lecteur-fr-prompt) · [lecture](../../mockups/i18n-vague2/index.html#lecteur-en-loading) · [sans JPEG](../../mockups/i18n-vague2/index.html#lecteur-fr-empty) · [recette illisible](../../mockups/i18n-vague2/index.html#lecteur-en-readError) | États rédactionnels fixes, identifiés en dehors du dialogue. Aucun délai, pourcentage ou chargement fictif. |

« Ouvrir une recette… » propose ici les deux exemples incorporés. Fermer ou Échap dans la fenêtre permet de la quitter. Le bouton de réouverture appartient à la maquette. La taille réduite et le choix de langue peuvent être combinés avec chaque scénario.

Les réglages voisins sont un extrait inactif du dialogue actuel. Le nom de projet est l’exemple pédagogique de [project-name.ts](../../app/src/ui/project-name.ts) (4–6, 94–109), sans prétendre décrire les conditions de prise de vue de la mosaïque. Les jetons `{objet}`, `{date}`, `{filtre}`, `{duree}` et les cinq autres gardent leur orthographe dans les deux langues. Le fond présente un agrandissement recadré à l’écran de la finition réelle de NGC 6960. Il fournit le contexte visuel du dialogue. La galerie montre les JPEG entiers.

## Sélecteur · textes proposés

Ces textes n’ajoutent aucune clé à l’application. Les identifiants sont proposés pour le futur catalogue. Sources de conception dans le [glossaire, section 7](GLOSSAIRE-ET-ECHANTILLON.md), le [contrat, section 6](INVENTAIRE-ET-CONTRAT.md) et les [réglages actuels](../../app/index.html) (91–113).

| Intention | Français | English |
|---|---|---|
| Titre existant | Réglages | Settings |
| `settings.language.label` | Langue de l’application | App language |
| `settings.language.system` | Suivre la langue du système | Use system language |
| Choix explicites, dans leur langue | Français / English | Français / English |
| `settings.language.systemHint` | Français si ton système est en français, anglais sinon. | French if your system language is French, English otherwise. |
| `settings.language.nextLaunch` | La langue changera au prochain démarrage de {app}. | The language will change the next time you open {app}. |
| `settings.language.saveError` | Impossible d’enregistrer la langue. Le choix précédent est conservé. | Could not save your language preference. Your previous choice has been kept. |

- **Automatique.** Sans choix explicite valide, lire la première langue d’interface du système. Le français couvre notamment fr-CA et fr-CH. Toute autre langue et une valeur absente conduisent à l’anglais. Revenir au système retire la préférence explicite. Le résultat automatique pourra changer au prochain lancement.
- **Choix et avis.** Une sélection explicite est prioritaire même si la langue correspond déjà au système. Afficher l’avis uniquement après une écriture réussie si la langue effective du prochain lancement diffère de la session. Conserver les réglages et projets ouverts. Le paramètre texte `{app}` vaut ici `HelloPhotons`. L’avis n’a pas lieu d’être si la langue peut changer immédiatement.
- **Accessibilité proposée.** A utilise une légende de groupe et trois boutons radio natifs. B associe un libellé à une liste native. Conserver les noms de langue avec leur attribut `lang`, l’état coché, le focus visible et un statut annoncé pour l’avis ou l’erreur. Le haut du dialogue conserve « Fermer ». Le focus présenté sur le choix sert à étudier le parcours clavier. Le bouton de fermeture a actuellement l’autofocus dans les réglages.
- **Périmètre.** Les contrôles voisins en anglais donnent le contexte d’une future interface anglaise. Le pilote ne bascule pas l’application entière. L’éditeur intégré suivra la langue de HelloPhotons. La présentation de ByeByeDonut autonome reste hors de cet écran.

## Lecteur SD · inventaire du pilote

Relevé dans l’arbre de travail après le lot 7 de la norme des étapes et à la suite du câblage A1. Sources dans [index.html](../../app/index.html) (57–89), [recipe-viewer.ts](../../app/src/ui/recipe-viewer.ts) (12–119), [schéma](../../app/src/i18n/index.ts), [catalogue FR](../../app/src/i18n/fr/recipe.json), [catalogue EN](../../app/src/i18n/en/recipe.json) et libellé partagé [FR](../../app/src/i18n/fr/common.json) / [EN](../../app/src/i18n/en/common.json). Les quatorze clés du domaine et le bouton partagé sont repris à l’identique dans la maquette. L’anglais est la proposition du pilote. Le français de référence est inchangé.

| Clé et fonction | Français de référence | Anglais du pilote |
|---|---|---|
| `recipe.title` · nom du dialogue | Aperçus SD de la recette | SD previews of the recipe |
| `recipe.open` · choix d’un fichier | Ouvrir une recette… | Open a recipe… |
| `common.close` · fermeture | Fermer | Close |
| `recipe.previous` · nom accessible de ← | Aperçu précédent | Previous preview |
| `recipe.stepResult` · nom accessible de la liste | Résultat de l’étape | Step result |
| `recipe.next` · nom accessible de → | Aperçu suivant | Next preview |
| `recipe.currentProject` · source initiale | Projet en cours | Current project |
| `recipe.prompt` · sans projet ouvert | Ouvre une recette pour voir les résultats de ses étapes. | Open a recipe to see the result of each step. |
| `recipe.loading` · lecture | Lecture des aperçus… | Loading previews… |
| `recipe.empty` · aucune vue compatible | Cette recette ne contient aucun aperçu SD. | This recipe contains no SD previews. |
| `recipe.readError` · lecture ou structure invalide | Impossible de lire la recette. Choisis un fichier .recette.json. | Could not read the recipe. Choose a .recette.json file. |
| `recipe.previewError` · échec de décodage | Cet aperçu est illisible. | Could not display this preview. |
| `recipe.option` · résultat sélectionnable | {step} · {label} | {step} · {label} |
| `recipe.displayCaption` · affichage uniquement | {index} / {total} · Affichage éclairci · Touches ← et → | {index} / {total} · Display stretch · ← and → keys |
| `recipe.resultCaption` · rendu | {index} / {total} · Rendu du traitement · Touches ← et → | {index} / {total} · Processing result · ← and → keys |

**Entrée hors du dialogue.** « Console technique » / *Technical console* et « Aperçus SD » / *SD previews* sont des propositions pour la navigation générale. Le déclencheur `#recipe-sd` reste en français dans la console actuelle. Le [pilote](../../app/src/ui/recipe-viewer.ts) est isolé en français par défaut. En développement, le diagnostic explicite peut choisir l’anglais ou la résolution automatique. La [résolution de langue](../../app/src/i18n/language.ts) centralise le choix et les profils proposés `fr-FR` et `en-GB`.

### Paramètres, limites et états accessibles

| Donnée | Règle de lecture |
|---|---|
| `{step}` · texte | Numéro présenté par [stepNumber](../../app/src/ui/step-navigation.ts) (4–5). 12 devient « 2 bis », 11 devient « 2 ter ». Même notation proposée dans les deux langues pour cette vague. |
| `{label}` · texte | Libellé historique exact du fichier. Alimenter l’option en texte simple et l’attribut `alt` avec le libellé seul. Conserver ponctuation, espaces, valeurs et langue d’origine. Ne jamais analyser une phrase pour déduire le traitement. |
| `{index}`, `{total}` · entiers | Position à partir de 1 et nombre de vues compatibles, après filtrage. Ce rapport ne mesure aucun avancement. Pas de « 0 / 0 ». Aucun nom à accorder dans ces deux légendes. |
| Source affichée | « Projet en cours » ou nom du fichier sélectionné, puis valeur littérale de `recipe.source` si c’est une chaîne. Le nom ne fournit aucune instruction d’ouverture. |
| `screenStretch` | Vrai donne « Affichage éclairci ». Faux donne « Rendu du traitement ». Le lecteur n’applique aucune courbe et ne relance aucun calcul. Le JPEG n’atteste pas la précision du projet en pleine résolution. |

1. Le titre donne son nom au dialogue via `aria-labelledby`. La langue du dialogue suit le pilote. Sans projet, afficher l’invitation, masquer l’image et désactiver la liste et les deux flèches. Lors d’une lecture, retirer la vue précédente. Le champ de fichier masqué accepte les fichiers JSON. Annuler la sélection laisse l’état courant intact.
2. Le lecteur accepte la recette directe et une recette sous `recipe` dans les mesures du laboratoire. Il exige un tableau `entries`. Seules les entrées avec étape numérique, libellé texte et URL de données JPEG en Base64 rejoignent la liste. Une recette valide sans vue, une recette illisible et un JPEG illisible ont trois messages distincts. Voir la [fiche Recette](../../app/wiki/dictionnaire/recette.md) (13–17) et [les règles SD](../NON-REGRESSION.md) (5–11).
3. Les messages d’attente, d’absence et d’échec passent par `#sd-empty` avec `role="status"`. Une vue disponible a pour alternative son libellé historique. La légende `aria-live="polite"` donne sa position, son rendu et les touches. Dans les deux exemples, les options en français du lecteur anglais sont donc attendues. La maquette sait que ces données sont françaises. Ne pas présumer la langue des fichiers inconnus.
4. Première vue, flèche précédente désactivée. Dernière vue, flèche suivante désactivée. Une vue unique laisse la liste active et les deux flèches désactivées. Un JPEG illisible laisse accessibles la sélection, la légende et les autres vues. Les touches ← et → parcourent la liste sans boucler. La fermeture invalide toute lecture en attente et efface les données de présentation du lecteur réel.
5. Le lecteur ne traduit pas automatiquement les noms enregistrés après les changements de la norme des étapes. Sur la mosaïque, la troisième vue porte « 2 ter · Correction optique (HelloPhotons · 9171 étoiles de référence) ». L’étape 2 bis passée n’a pas de JPEG. Le lecteur conserve l’ordre et la numérotation du projet. Les sujets du mini-wiki « Retirer les poussières » et « Corriger les aberrations » n’ont pas à remplacer ces libellés historiques.

## Provenance des vues

Le fichier [index.html](../../mockups/i18n-vague2/index.html) est autonome, avec styles, logique de démonstration et images incorporés. Les deux recettes existent localement dans les diagnostics du lot 7. Leurs chemins sont relatifs à la racine du projet. Ces artefacts de travail et les maquettes sont hors Git.

| Exemple | Recette et trace du parcours | Vues utilisées |
|---|---|---|
| Mosaïque de NGC 6960 | `target/diagnostics/norme-lot7/hp-verification-94Ayma/image.recette.json` · `target/diagnostics/norme-lot7/mosaic-final.json` | 10 JPEG. Première vue de 960 × 653 px, neuf autres de 960 × 655 px. La neuvième vue, étape 9, sert aussi au fond du dialogue. |
| Extrait de NGC 6960, installation du lot 7 | `target/diagnostics/norme-lot7/installation/hp-verification-RoTTYa/image.recette.json` · `target/diagnostics/norme-lot7/installation/parcours.json` | 10 JPEG de 960 × 960 px. |
| Icône de revue | [about-icon.png](../../app/public/about-icon.png) | Copie PNG incorporée dans la barre de maquette. |

Chaque série comporte 13 entrées dont 10 avec JPEG, aux étapes 1, 2, 2 ter, 3, 4, 5, 6, 7, 9 et 10. Les sept premières vues ont un stretching d’affichage. Les trois suivantes montrent le rendu du traitement. Les JPEG existants de `previewSd.dataUrl` sont repris directement avec le libellé, l’étape et l’indicateur de rendu. Aucun FITS, projet complet, chemin personnel, réglage de traitement ou fichier de recette intégral n’est embarqué. Les pixels des images source et des éventuelles signatures visibles restent inchangés. Cette maquette contient les vraies vues d’Arnaud et reste locale.

## Vérifications et suite

- Vérification hors navigateur sous Node des 20 JPEG, octet pour octet avec les recettes, de leur ordre, des libellés et des indicateurs de rendu. Concordance des 15 messages dans les deux langues et des paramètres nommés.
- Contrôle des 13 scénarios en deux langues et deux tailles avec un substitut de DOM sous Node, soit 52 combinaisons. Vérification des statuts, des bornes du lecteur, du passage au rendu de traitement et des avis du sélecteur. Ces contrôles exercent la logique de la maquette, sans mesurer la géométrie des fenêtres.
- Contrôle de l’imbrication HTML, des identifiants et renvois accessibles, analyse syntaxique de la feuille de style, absence de chargement externe et de stockage de préférence dans la maquette.
- La présentation reprend les [styles actuels](../../app/src/style.css) (4–42, 520–534, 582–587, 609–623). La maquette propose un en-tête qui peut revenir à la ligne et une image qui cède de la place aux actions. Elle agrandit le texte sans agrandir la fenêtre. Le rendu natif utilise le zoom du dialogue. Mesurer séparément la lisibilité, les éventuelles coupures de libellés longs, le focus, les annonces vocales et la sélection au clavier dans la vraie fenêtre.
- **Reste à valider** lors du rendu partagé par le coordinateur, variantes A/B, emplacement, langue automatique, avis de relance et lisibilité à 130 %. Aucune validation visuelle d’Arnaud ni recette native n’est revendiquée. Le sélecteur n’a pas été codé dans l’application.
