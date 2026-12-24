# Lot 4 · Empilement FR/EN

La langue effective est celle de la session au démarrage. Les neuf modules d’empilement utilisent les catalogues `fr/stack.json` et `en/stack.json`, vérifiés contre `stack-schema.ts`. Les valeurs issues du projet et du moteur sont échappées au rendu HTML. Les destinations du mini-wiki sont les identifiants historiques, indépendants du libellé affiché.

## Couverture

| Site | Éléments traités |
| --- | --- |
| `stack-home.ts` | Dépôt, import, comparaison de l’Iris, légendes, textes alternatifs, récents, élément introuvable, dossiers de travail et bibliothèque, compteurs de lecture. Les photos et leurs crédits sont conservés. |
| `stack-steps.ts` | Cibles, choix des nuits, filtres et confirmation de leur identité, classement des darks, température et en-têtes incomplets, noms accessibles des sélecteurs. |
| `stack-route.ts` | Conditions du parcours, confirmations et refus liés aux groupes, aux nuits, aux filtres et au classement. |
| `stack-model.ts` | Types d’images, mesures du tri, température, compatibilité, alertes et refus, choix de rejet. Les seuils, priorités et règles d’association restent les mêmes. |
| `stack-summary.ts` | Durées, nuits, propositions automatiques, poses faibles et moins nettes, alertes, questions et réglages incompatibles, provenance et absence de calibrations, fichiers manquants et conditions de lancement. |
| `stack-pile.ts` | Pile, questions, détails, témoins, images à l’écart, opérateurs accessibles et états de calibration. Le titre court provient des données d’association. |
| `stack-live.ts` | Phases, compteurs, estimation existante, journal, légendes, grain, canal, aperçus et état silencieux. Les images et annonces arrivent des événements réellement reçus. |
| `stack-report.ts` | Bilan des nuits, autres versions, temps, champ, rejet, bruit, liens, images et détails d’alignement. Les périodes se forment depuis la date civile et les motifs depuis leurs données. |
| `stacking.ts` | Navigation, import et inventaire détaillés, correction et consentement FITS, comparaison, provenance, tri, alignement, pondération, récapitulatif, espace, arrêt, reprise, enregistrement et transfert vers le post-traitement. |
| `stacking.css`, `stack-report.css` | Règles CSS examinées. Le seul texte dynamique généré par CSS reprend le libellé de dépôt déjà localisé. |

## Raccordements

- A3 a ajouté les catalogues et le schéma au registre. `stack-messages.ts` expose le traducteur de session et son rendu échappé. Les libellés statiques du dialogue et des réglages dans `index.html`, l’ouverture depuis `main.ts` et la garde d’activation globale appartiennent à A3 et au coordinateur. Le comparateur partagé expose déjà un nom accessible localisé.
- `stack_task` demande les rejets structurés via `nativeInvokeOptions` et reconnaît `stageCode` et `messageKind`. Les compteurs de l’inventaire suivent l’ordre brutes, darks, flats, dark-flats, bias, à identifier, résultats. Les empreintes identifient les poses pendant la projection. `n` et `total` conservent leurs rôles dans les calculs de progression. Le canal est un code et un pourcentage. Les annonces, échecs et détails d’origine restent accessibles.
- La compatibilité avec les anciens événements lit uniquement les phases historiques connues, le compte de sept entiers séparé par une tabulation, les canaux historiques exacts et les noms de poses quand l’empreinte manque. Aucun libellé de la langue courante ne gouverne le suivi.
- `issue.reasonMessage`, `aside.reasonMessage` et `failureMessage` sont consommés lorsqu’ils sont présents. Les motifs de bilan sont regroupés par code et arguments, ou par texte original pour un ancien bilan. Les textes historiques libres restent consultables. Le classement d’inventaire ne reconnaît que « Doublon identique » et la forme complète « Hors inventaire FITS · … ». Les codes locaux distinguent la saturation, la focale, le filtre et les autres incompatibilités.
- Les noms et les chemins réels, la valeur historique `Sans filtre`, les dates ISO, les cartes FITS, les choix et les clés du moteur gardent leur représentation. Les dates civiles affichées ne dépendent pas du fuseau local. Les heures de capture restent indiquées en UTC et le journal utilise l’heure locale. Le formatage distingue l’unité, le compteur et la durée. Les seuils décimaux acceptent le séparateur de la session à l’écran et les réglages persistés gardent le point.
- Les textes du système dans les panneaux de fichiers relèvent de l’OS. Les formats, noms de catalogue, valeurs utilisateur, journaux de diagnostic et libellés historiques conservés au titre de données ne sont pas traduits. Les dénominations proposées par le catalogue astronomique relèvent de l’intégration générale.

## Contrôles

- `npm test` réussit avec 196 tests d’interface, dont quatre tests FR/EN propres au lot. Ils vérifient le contrat des clés, les paramètres, les pluriels, la date civile, la saisie, l’import et les compteurs en anglais. Ils couvrent l’absence, la saturation et la focale d’un flat, le filtre absent, le type d’image à vérifier, les motifs historiques et l’alignement de poses ayant le même nom. Les tests existants couvrent notamment les poses retenues ou écartées, les réglages et l’association par groupe, les dates de nuit et les détails d’un ancien bilan.
- Le build TypeScript et Vite et le build local Tauri ont réussi. L’avertissement de taille de chunk Vite est présent. Les essais natifs ont utilisé le binaire local et des ressources figées par langue, sans écrire la préférence de la session installée.
- IC 5070, deux nuits, avec darks et deux lots de flats exclus. Parcours automatique réussi dans les deux langues, 12 poses, 1 440 s, un master. Sélections, exclusions, associations, plans hors chemin de sortie, références et poses alignées concordent. Les FITS français et anglais sont identiques octet pour octet et retrouvent l’empreinte historique. Parcours détaillé anglais réussi, 11 poses, 1 320 s, après retrait de la pose portant une traînée, avec comparaison de calibration, alignement, bilan, sauvegarde, réouverture et transfert. Le FITS retrouve également son empreinte historique.
- L’ancien bilan a été rouvert en anglais sur une copie avec les chemins source remplacés par des chemins absents. L’image du bilan, ses détails et le transfert vérifié vers le traitement ont fonctionné. Le FITS archivé est identique à la référence.
- Le scénario natif vérifie le refus d’un FITS incohérent et l’annulation du remplacement d’un traitement non enregistré. L’arrêt réel d’un calcul puis la réutilisation de ses temporaires, la modification d’en-têtes originaux à travers un panneau de consentement et la langue système des panneaux de fichiers n’ont pas été rejoués dans la fenêtre pour ce lot. Les cartes de calibration et capteurs non couverts par la série ont été contrôlés par les tests de logique et les cas Rust du lot 5.

**Verdict.** Le périmètre d’interface et la compatibilité des données du lot sont livrés. Les résultats et journaux locaux sont dans `target/diagnostics/i18n-lot4`. La recette finale commune pourra compléter les cas natifs signalés. Aucun changement de moteur, aucune installation et aucune publication pour A4.
