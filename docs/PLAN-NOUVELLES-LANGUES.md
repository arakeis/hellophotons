# Ouvrir HelloPhotons à d’autres langues avec Weblate

Plan du 2 janvier 2027, **validé par Arnaud le même jour**. Lots 1 à 5 codés. Aucun compte créé, rien envoyé à Weblate.

## État au 2 janvier 2027

| Lot | État |
| --- | --- |
| 1 · Liste de langues | Fait. Textes français et anglais identiques, hors changements voulus. |
| 2 · Pluriels | Fait. 86 pluriels convertis par langue, contrôle en polonais et en japonais. |
| 3 · Mini-wiki | Fait. Une fiche, une constellation ou un texte Σ se traduit séparément. |
| 4 · Choix dans les Réglages | Fait. Une liste (maquette 64, version A), essayée au clavier dans la fenêtre Mac puis après redémarrage. |
| 5 · Contrôles et guide | Fait. 18 erreurs refusées par les tests, traduction incomplète acceptée. [Guide des traducteurs](TRANSLATING.md). Pas encore rejoué sur GitHub par une vraie pull request. |
| 6 · Essai de Weblate | **Préparé, à faire avec Arnaud.** [Réglages et texte de la demande](i18n/WEBLATE.md). Il faut un compte, les lots 1 à 5 sur `main` et une personne qui traduit. |
| 7 · Mini-wiki dans Weblate | À décider après le lot 6, comme prévu. |

**Contrôle dans l’application.** Parcours complet sur un extrait de NGC 6960, du chargement à l’export puis à la réouverture, en français, en anglais et avec un début d’espagnol. PNG et FITS identiques au bit près à ceux de la version d’avant. Avec l’espagnol, tout ce qui manque s’affiche en anglais.

**Décisions d’Arnaud.** Les commits des traducteurs sont conservés et le commit de fusion est signé. Une langue est publiée dès que les écrans principaux sont traduits, avec son pourcentage.

Suite du [plan français/anglais](PLAN-INTERNATIONALISATION.md), terminé le 24 décembre 2026.

## Le but

Une personne traduit HelloPhotons dans sa langue depuis une page web, à son rythme. Ce qu’elle n’a pas encore traduit s’affiche en anglais. Ajouter une langue ne demande plus de toucher aux écrans.

Le français et l’anglais ne changent pas : mêmes textes, mêmes pixels, mêmes projets.

## Pourquoi ce n’était pas possible

**Cause générale : le code connaît deux langues, pas une liste de langues.** Relevé dans le code :

| Constat avant les travaux | Effet pour une troisième langue | Où |
| --- | --- | --- |
| Une clé manquante prend le texte français | Du français au milieu de l’espagnol | `app/src/i18n/messages.ts:91` |
| La compilation et les tests exigent toutes les clés | Une traduction partielle est refusée | `app/src/i18n/index.ts`, `app/tests/i18n.test.mjs` |
| 12 tests « si anglais, sinon français » dans 9 fichiers | Mini-wiki, constellations et certains libellés en français | `catalogue.ts`, `sky-names.ts`, `history.ts`, `export-form.ts`… |
| Seul l’anglais demande au moteur des messages traduisibles | Erreurs reçues en français | `app/src/i18n/ipc.ts:20` |
| La virgule décimale est réservée au français | L’appli affiche « 0,5 » en espagnol mais refuse qu’on le saisisse | `app/src/i18n/format.ts:32` |
| Chaque pluriel doit avoir les formes « one » et « other » | Le japonais (une forme) et le polonais (pas de « other » chez Weblate) échouent | `checkCatalog` |
| Titres du mini-wiki reconnus par leur texte (« L’idée », « The idea ») | Une fiche traduite perd ses onglets | `app/src/wiki/content.ts:103` |
| Deux boutons de langue écrits en dur | Aucune autre langue à choisir | `app/index.html:180`, `language-setting.ts:35` |

## Ce qu’il y a à traduire

| Contenu | Textes | Mots (anglais) |
| --- | --- | --- |
| Interface, étapes, empilement, messages | 3 507 clés | environ 18 800 |
| Expériences Σ et ciel en relief, déjà en JSON | à part | environ 4 000 |
| Mini-wiki, 481 fiches | environ 5 300 paragraphes | environ 100 000, dont 82 000 pour les objets |

## Pourquoi Weblate

- Logiciel libre. L’offre hébergée est [gratuite pour les projets libres publics](https://weblate.org/en/hosting/), jusqu’à 160 000 textes, toutes langues additionnées. Interface et mini-wiki font environ 8 800 textes par langue, soit une dizaine de langues sans difficulté.
- Il ouvre des pull requests sur GitHub et n’a pas besoin d’écrire sur `main`.
- Il sait lire le [JSON d’i18next](https://docs.weblate.org/en/latest/formats/i18next.html), avec une case par forme de pluriel, et le [Markdown](https://docs.weblate.org/en/latest/formats/markdown.html).

### Essai du 2 janvier, hors du projet

Fait avec Translate Toolkit 3.21.4, la bibliothèque de fichiers de Weblate, sur des copies en mémoire. Ce n’est pas un essai de Weblate lui-même.

- **Interface :** après conversion des pluriels, les 9 fichiers anglais sont relus et réécrits avec un contenu identique. Seule la mise en forme change. Sur un échantillon par fichier, un nouveau fichier garde nos clés à plat en espagnol, allemand, polonais, japonais et portugais du Brésil.
- **Mini-wiki :** les 481 fiches sont lues sans erreur, toutes les formules et tous les liens `[[…]]` sont conservés. 477 ressortent identiques, 4 avec un écart à examiner.
- **Deux pièges :** les formules sont proposées à la traduction, et l’en-tête des fiches contient des valeurs à ne jamais traduire (`rubrique`, adresses, type d’objet).

## Les choix proposés

1. **L’anglais sert de modèle aux traducteurs.** Plus de bénévoles le lisent. Il devient aussi le texte de secours.
2. **Le français et l’anglais restent dans le dépôt**, hors de Weblate, et toujours complets. Le français garde son rôle de référence rédactionnelle. Un bénévole ne peut pas les modifier.
3. **Une langue apparaît dans l’appli quand Arnaud la publie**, par une ligne dans la liste des langues. Pas de seuil automatique. Tant qu’elle n’est pas publiée, elle n’est ni proposée ni choisie d’après le système.
4. **Les fichiers restent où ils sont** : `app/src/i18n/es/ui.json` à côté de `en/ui.json`. Weblate affiche un avancement par fichier.
5. **Aucune traduction automatique publiée sans relecture** par quelqu’un qui parle la langue et pratique l’astrophotographie.

Hors de ce plan : langues écrites de droite à gauche (la mise en page serait à revoir), site web, installeurs, notes des 33 filtres (elles s’afficheront en anglais).

## Les lots

### Avant de commencer

Terminer ou mettre de côté le travail en cours sur les points noirs : il modifie déjà `app/src/i18n/native.ts`.

### Lot 1 · Une liste de langues, l’anglais en secours

- Déclarer chaque langue une seule fois : code, nom affiché, format régional, publiée ou non. Les variantes comme `pt-BR` sont reconnues.
- Charger les fichiers présents, même si certains manquent. Texte absent ou vide : anglais, avec les règles de pluriel anglaises.
- Remplacer les 12 tests « si anglais » par la règle générale. Demander les messages traduisibles au moteur pour toute langue autre que le français.
- Tirer le séparateur décimal du format régional, pour l’affichage et la saisie.
- Déplacer dans les JSON les quelques textes encore dans le code : « V » ou « G » pour le canal vert, deux phrases du ciel en relief.

**Terminé quand :** les textes FR et EN sont identiques avant et après pour toutes les clés, et une langue fictive incomplète, réservée aux tests, n’affiche jamais de français.

### Lot 2 · Des pluriels que Weblate comprend

- Convertir les 86 pluriels de chaque langue : `wiki.count` devient `wiki.count_one` et `wiki.count_other`.
- Garder les formules spéciales pour 0 et 1 (« Aucune fiche trouvée ») comme textes à part : `wiki.count_exact0`.
- Vérifier les formes selon la langue, au lieu d’exiger « one » et « other » partout.

**Terminé quand :** 0, 1, 2, 5, 21 et 1 000 000 donnent les mêmes phrases qu’avant en FR et EN. Contrôle aussi en polonais et en japonais, avec des textes d’essai.

### Lot 3 · Le mini-wiki fiche par fiche

- Partir des fiches anglaises et remplacer celles qui sont traduites. Recherche, liens et infobulles fonctionnent sur ce mélange.
- Reconnaître les sections sans dépendre de leur texte.
- Même règle pour les constellations, les noms d’objets, Σ et le ciel en relief.

**Terminé quand :** avec trois fiches traduites, les 481 fiches et les 88 constellations s’ouvrent et aucun lien n’est cassé.

### Lot 4 · Le choix dans les Réglages

Maquette à valider par Arnaud avant le code. Elle doit répondre à deux questions : comment choisir parmi plus de deux langues, et comment dire qu’une traduction est incomplète (par exemple « Español · 62 % »).

**Terminé quand :** le choix est contrôlé dans la vraie fenêtre, au clavier, puis après un redémarrage.

### Lot 5 · Les contrôles et le guide

- À chaque pull request, **refuser** une clé inconnue, un `{paramètre}` perdu ou inventé, un lien `[[…|identifiant]]` modifié, un en-tête de fiche traduit à tort. **Accepter** un texte manquant.
- Exiger toujours 100 % pour le français et l’anglais.
- Afficher l’avancement par langue et par fichier.
- Écrire un guide court pour les traducteurs, en anglais, avec les termes du [glossaire](i18n/GLOSSAIRE-ET-ECHANTILLON.md), ce qu’on ne traduit pas et l’ordre conseillé : `ui`, `steps`, `native`, `stack`, puis le reste.
- Ajouter dans `CONTRIBUTING.md` que les traductions sont sous GPL-3.0-only, comme le code.

**Terminé quand :** une pull request d’essai par erreur ci-dessus est refusée, et une traduction incomplète mais correcte passe.

### Lot 6 · Essai de Weblate avec une seule langue

Arnaud crée le compte et valide le texte de la demande d’hébergement gratuit avant l’envoi. Aucun appel public avant la fin de l’essai.

| Réglage | Valeur prévue |
| --- | --- |
| Fichiers | `app/src/i18n/*/ui.json`, un composant par fichier |
| Modèle | `app/src/i18n/en/ui.json`, non modifiable dans Weblate |
| Format | i18next JSON v4 |
| Langues exclues | français : `^(?!fr$).+$` |
| Nouvelle langue | sur demande, acceptée par Arnaud |
| Envoi | pull request GitHub |
| Contrôles | paramètres `{…}` et liens `[[…]]` protégés |
| Textes vides | module « Remove blank strings » |

Commencer par `ui` et `steps`, puis ajouter les autres fichiers.

**Terminé quand :** une vraie personne a traduit une partie de ces deux fichiers, la pull request a passé les contrôles, et le parcours a été vu dans la fenêtre Mac, du chargement à l’export. Vérifier aussi les textes longs à 130 % et les noms et adresses e-mail des traducteurs visibles dans l’historique Git.

### Lot 7 · Le mini-wiki dans Weblate, plus tard

À décider après le lot 6. Chaque fiche serait un composant Weblate, donc 481 à gérer par son module de découverte automatique. Essayer d’abord avec les 13 fiches « Parcours ». Protéger les formules et les valeurs fixes des en-têtes. Les 383 fiches d’objets viennent en dernier.

## Risques

- **Hébergement gratuit refusé ou lent.** Les lots 1 à 5 servent quand même : on peut traduire les JSON par pull request directe.
- **Fusion des pull requests.** [Weblate déconseille de regrouper ses commits en un seul](https://docs.weblate.org/en/latest/admin/continuous.html), sous peine de conflits. Le [guide de contribution](../CONTRIBUTING.md#traductions) l’interdit donc.
- **Textes qui changent souvent.** Une phrase anglaise modifiée rend sa traduction à revoir. Prévoir un point avant chaque version.
- **Langue abandonnée.** Les nouveautés s’y affichent en anglais. Arnaud peut la dépublier sans supprimer le travail.

## Reste à choisir

**La langue de l’essai.** Elle dépend de la personne disponible. À défaut, l’espagnol, l’allemand ou l’italien demandent le moins d’adaptations.

## Ordre

Lots 1, 2 et 3 dans l’ordre, avec une démonstration après chacun. La maquette du lot 4 peut commencer dès le lot 1. Le lot 6 attend les lots 1 à 5. Rien n’est installé, publié ni envoyé sans accord.
