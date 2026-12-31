# P0.3 · Séance, reprise et projet de finition

[Retour au dossier P0](../PLAN-PLANETAIRE-V2-P0.md) · [Schéma v1](session.schema.json) · [Exemple réel sur Jupiter](jupiter.session.json)

## Ce que l’on enregistre

La v1 décrit une capture et un résultat actif. Le fichier `session.json` et ses pièces jointes vivent dans un dossier de séance choisi par l’utilisateur. Les originaux restent à leur emplacement. Une nouvelle sélection peut produire un autre résultat sans remplacer une version déjà enregistrée. Les séries multicaptures de P4 référenceront des séances identifiées, avec leur chronologie et les filtres.

| Élément | À conserver | À recalculer si absent |
|---|---|---|
| Source | Nom seul, taille, empreinte complète, comptes, dimensions, format et interprétation, diagnostics et corrections motivées | Emplacement local dans les préférences, index de lecture, vignettes |
| Temps | Valeurs d’en-tête, état et origine de la table, limites des temps utilisés. Pièce de provenance pour les temps par image nécessaires à la reprise hors ligne | Conversion en date affichée, cadence moyenne et écarts |
| Décisions | Ordre des opérations, révisions et paramètres, images incluses et motifs d’exclusion, référence, poids, transformations utilisées et règles de repli | Suggestions de classement non retenues, aperçus et pyramides |
| Résultat | Empilement flottant intact, champ de sortie, couverture et empreintes des fichiers liés | Rendu d’écran et statistiques de visualisation |
| Finition | Copie autonome de la pile, provenance et recette image dans le projet de finition | Vues de comparaison et caches d’étapes |

Les pièces sont désignées par nom simple et SHA-256. Une pièce complexe peut être un manifeste indexant d’autres blocs avec leurs tailles et empreintes. L’exemple décrit le banc de référence OpenCV P0 sur 1 200 images. La table complète des temps reste dans le SER, requise pour un nouvel empilement. Les premiers et derniers instants suffisent à dater la pile témoin. Les fichiers d’exemple se trouvent dans `corpus/JUP-01-reference/offsets.csv` et `bench/JUP/{rank.csv,top-1200.tif}`. Le banc calcule une translation fixe depuis l’image 0 avant le tri. En P2, séparer suivi provisoire et référence finale si celle-ci dépend des images retenues.

### Règles à vérifier en plus du schéma JSON

- Un identifiant de source et des identifiants d’étape uniques. Les entrées pointent sur des prédécesseurs. Valider chaque couple identifiant/révision et le type de ses paramètres dans le registre. La v1 autorise une inspection sauvegardée sans pile avec `result: null`.
- Les intervalles d’indices sont semi-ouverts, origine zéro. Exemple, [0, 1200) contient exactement 1 200 images. En cas de trous, conserver la liste exacte des positions source et les poids dans une pièce jointe. Interdire doublons, indices illisibles, poids négatifs, non finis, ou somme nulle. Conserver les ajustements manuels et les refus.
- Dates et tailles sont des chaînes décimales converties en entiers vérifiés. Une date absente vaut `null`. Un décalage temporel est signé, ajouté aux temps bruts sans les écraser. Corriger l’ordre des octets exige de garder le drapeau brut et la correction motivée.
- La pile désigne son opération, un rectangle dans le repère de référence et le nombre effectivement utilisé. Contrôler dimensions, nombre de plans et couverture. La zone sans données garde son masque. Vérifier les empreintes avant réutilisation, sans ouvrir de chemin hors de la séance ni suivre de lien détourné.

## Dépendances

La clé d’un résultat dépend de l’identité de la source, de l’identifiant et de la révision de l’opération, de ses paramètres normalisés et des empreintes de ses entrées utiles. Une sélection manuelle est une entrée. Une traduction, le zoom et la position d’une poignée de comparaison restent hors de cette clé. Ne pas attendre la lecture intégrale d’un grand SER pour afficher l’image 0. Tant que l’empreinte complète manque, la séance est provisoire et les caches persistants ne sont pas réutilisés. Vérifier la stabilité du fichier pendant la lecture et avant publication du résultat.

| Changement | Réutilisation | Recalcul |
|---|---|---|
| Fichier déplacé, empreinte identique | Toute la séance | Chemin local uniquement |
| Pixels, ordre des octets ou calibration changés | Original et historique précédent | Décodage concerné et toutes les étapes dépendantes |
| Fraction ou exclusion manuelle | Analyse et suivi compatibles | Sélection, référence si dépendante, transformations affectées et pile |
| Grille locale | Sélection et translations | Champ local et pile |
| Pondération | Indices et transformations compatibles | Pile et finition dérivée |
| Heure ou filtre corrigé | Pile si le calcul n’utilise pas ce champ | Provenance, regroupements, dérotation et tout calcul dépendant |
| Netteté, PSF ou export | Pile brute et totalité de la séance | Finition concernée et étapes suivantes |

## Reprise et passage F25

Écrire les nouvelles pièces sous des noms distincts, vérifier leurs empreintes puis remplacer le manifeste de façon atomique sur le même volume. En cas d’annulation, de disque plein ou d’interruption, conserver la dernière version validée. Un cache jetable manquant se reconstruit. Une pièce de provenance manquante rend la reprise incomplète et doit être signalée. Ne jamais présenter une pile corrompue comme valide. Sans source, permettre la finition depuis une pile intacte et proposer de localiser le SER avant de réempiler. Refuser une autre vidéo de même nom si son empreinte diffère.

En P3, transférer un `hp_core::Image` f32 mono ou RVB par plans sans stretching, le repère, le masque éventuel et un instantané de provenance figé. Celui-ci conserve l’empreinte de source, les choix de décodage, les temps utiles, les réglages, les indices et poids effectifs, le bilan de couverture et l’identité de la pile. L’adaptateur natif crée un projet de type `planetary` depuis cette racine et sa propre recette. Réutiliser les blocs XISF flottants et le principe du [projet autonome](../../app/src-tauri/src/project_file.rs). Prévoir une version de conteneur que les anciens lecteurs refuseront explicitement pour le planétaire. Continuer à lire les projets DSO existants sans migration forcée.

Essais futurs dans l’application : débrancher le SER puis rouvrir le projet et comparer la pile pixel à pixel, relocaliser la capture, modifier la sélection, annuler, vérifier la pile précédente, puis recommencer avec une pièce altérée et une version inconnue. La validation du fichier d’exemple en P0 couvre le contrat et les données de référence. L’enregistrement et la réouverture dans l’application relèvent de P2 et P3.

Contrôle du contrat avec Python ≥ 3.11 et `jsonschema` 4.26.0, depuis la racine du projet. Les deux exemples valides et les dix variantes invalides ont donné le résultat attendu. Le second mode vérifie aussi les quatre empreintes locales, les trois valeurs UTC, les indices et le cadrage de la pile.

```sh
python3 tools/planetary-p0/check_session.py
python3 tools/planetary-p0/check_session.py --corpus-root target/diagnostics/planetary-p0
```
