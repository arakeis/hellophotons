# Brancher HelloPhotons sur Weblate

Préparé le 2 janvier 2027 à partir de la documentation publique de Weblate. **Aucun compte créé, aucune demande envoyée.** Ces réglages n’ont pas encore été essayés dans Weblate : seule sa bibliothèque de fichiers l’a été, sur des copies.

Suite du [plan des nouvelles langues](../PLAN-NOUVELLES-LANGUES.md), lot 6. Le [guide des traducteurs](../TRANSLATING.md) est à donner aux bénévoles.

## Avant de commencer

Les lots 1 à 5 doivent être sur `main`. Weblate lit les fichiers du dépôt public, et la version actuelle y a encore les anciens pluriels.

## Les étapes

1. **Arnaud crée le compte** sur [hosted.weblate.org](https://hosted.weblate.org/), puis le projet « HelloPhotons », site `https://www.hellophotons.org/`.
2. **Créer le premier composant**, `ui`, avec les réglages ci-dessous. Il porte le dépôt.
3. **Ajouter `steps`** depuis ce composant, pour partager le même dépôt.
4. **Demander l’offre gratuite** avec le texte plus bas, validé par Arnaud. [La page de demande](https://hosted.weblate.org/hosting/) refuse les lecteurs automatiques, ses conditions n’ont donc pas été lues. Vérifier sur place si un âge minimal du projet est demandé : le dépôt date du 16 décembre 2026.
5. **Faire l’essai** avec une seule langue, puis ajouter `native`, `stack`, `settings`, `common`, `dust`, `recipe` et `wiki`.

## Réglages d’un composant

Exemple pour `ui`. Seuls le nom et les fichiers changent pour les autres.

| Réglage dans Weblate | Valeur |
| --- | --- |
| Source code repository | `https://github.com/arakeis/hellophotons.git` |
| Version control system | GitHub pull request |
| Repository branch | `main` |
| File format | i18next JSON file v4 |
| File mask | `app/src/i18n/*/ui.json` |
| Monolingual base language file | `app/src/i18n/en/ui.json` |
| Edit base file | non |
| Manage strings | non |
| Source language | English |
| Language filter | `^(?!fr$).+$` |
| Language code style | BCP style using hyphen as a separator (`pt-BR`) |
| Adding new translation | Contact maintainers |
| Translation license | GPL-3.0-only |
| Translation flags | `placeholders:r"\{[a-zA-Z]+\}"` |
| Enforced checks | Placeholders |
| Merge style | Merge |
| Add-on | Remove blank strings |

- **Accolades.** Le contrôle « i18next interpolation » de Weblate vise les accolades doubles `{{…}}`. Les nôtres sont simples, d’où la règle `placeholders`.
- **Liens `[[…|identifiant]]`.** Weblate ne les contrôle pas avec cette règle. `npm test` refuse un identifiant modifié.
- **Regrouper les commits.** Ne pas installer le module « Squash Git commits » et ne pas utiliser « Squash and merge » sur GitHub. Weblate ne reconnaîtrait plus son travail.

## À vérifier pendant l’essai

- Un nouveau fichier `es/ui.json` contient nos clés à plat et seulement les textes traduits.
- Les pluriels du polonais ou du japonais proposent le bon nombre de cases, si la langue d’essai n’est pas l’une d’elles.
- Retirer volontairement `{count}` : Weblate alerte, puis la CI refuse.
- La pull request lance bien la CI. GitHub peut demander à Arnaud de l’autoriser pour un nouveau contributeur.
- Les noms et adresses e-mail visibles dans l’historique Git conviennent au traducteur.
- Le parcours complet est lisible dans la fenêtre, du chargement à l’export, y compris avec le texte « Très grande ».

## Texte de la demande, à valider

> Hello,
>
> HelloPhotons is a free desktop application for processing astrophotography images on macOS, Windows and Linux. It guides beginners step by step and explains what each step does, so being able to read it in your own language really matters.
>
> The project is public and licensed under GPL-3.0-only: https://github.com/arakeis/hellophotons
> Website: https://www.hellophotons.org/
>
> The interface is complete in English and French. We would like volunteers to add other languages through Weblate. There are about 3,600 English strings to translate, in i18next JSON files. Translations would stay under the same licence and reach the repository through pull requests.
>
> Could HelloPhotons join your hosting plan for libre projects?
>
> Thank you for Weblate, and clear skies!
>
> Arnaud de Villèle

## Après l’essai

Publier la langue en ajoutant une ligne dans [`language.ts`](../../app/src/i18n/language.ts). Décider ensuite du lot 7, le mini-wiki.
