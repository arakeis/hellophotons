# Préciser le filtre — maquette 42

Maquette du 28 décembre 2026 validée par Arnaud pour le [ticket #6](https://github.com/arakeis/hellophotons/issues/6). Voir le [bilan de l’implémentation](IMPLEMENTATION-6.md).

La maquette autonome est conservée localement dans `mockups/42-preciser-le-filtre.html`. Tout est inclus dans le fichier, sans réseau ni serveur. Aucun calcul, aucune écriture de projet ou d’en-tête. Les interactions ne modifient que la mémoire de la page.

## Parcours proposé

1. Choisir Empilement ou Identification dans les commandes de démonstration, hors de la fenêtre illustrée.
2. Essayer les cinq cas : nom inconnu, nom ambigu, non renseigné, nom reconnu et sans filtre confirmé.
3. Cliquer sur « Préciser le filtre » : le formulaire s’ouvre au même endroit, avec le nom source toujours visible.
4. Nommer le filtre pour ce projet, puis indiquer ce que l’on sait : inconnu, large bande, bi-bande Hα/OIII, autre multibande ou sans filtre.
5. « Utiliser pour ce projet » conserve le choix dans la maquette. « Annuler » ou Échap ferme sans conserver le brouillon. Une modification ultérieure reste possible.
6. Continuer sans préciser reste possible. L’identification conserve sa confirmation d’étape ; aucune ouverture d’image ne se trouve bloquée.

Le libellé de la portée change selon le contexte : pose sélectionnée ou image chargée. La future version devra aussi donner la portée réelle de la sélection multiple. Le catalogue et les alias personnels relèvent du ticket #7 : aucun faux sélecteur de modèles n’est ajouté ici.

## Sens des états

- Un nom inconnu n’équivaut ni à « sans filtre » ni à une large bande confirmée.
- « Antlia Tri-Band » est un nom de démonstration, pas une métadonnée lue chez Luc. L’ambiguïté illustrée concerne l’interprétation du nom ; il n’y a pas encore de catalogue donnant plusieurs modèles candidats.
- La catégorie Hα/OIII nécessite un choix explicite. « Autre multibande » reste à préciser et n’y conduit jamais automatiquement.
- Le signe « ? » et le texte donnent le même sens. Aucun état de filtre n’emploie la coche verte réservée à un traitement appliqué.
- Préciser un filtre ne lance pas un traitement. La disponibilité des méthodes doit être annoncée auprès de celles-ci dans la future application ; les conditions actuelles de Gaia restent inchangées.
- Les choix non résolus ne bloquent pas le chargement ou la préparation. Ils ne constituent pas une preuve d’incompatibilité des flats : conserver la règle de PLAN-STACKING, sans exclure automatiquement des flats pour cette seule raison.

## Images et limites

Vraies images de l’Iris d’Arnaud de Villèle : `app/public/stack/iris-pose.jpg` (180 s, L, ASI294MC Pro) et `iris-empilement.jpg` (148 poses, 7 h 24). Crédit : Arnaud de Villèle — NGC 7023 — CC BY 4.0. Les JPEG sont intégrés sans modification des pixels. L’image illustre le contexte ; le filtre de cette acquisition réelle est L, pas Antlia Tri-Band. Aucun fichier de Luc n’a été utilisé. Métadonnées de scénario identifiées comme fictives.

Le prototype conserve les choix entre ses deux contextes pour faciliter la comparaison d’une même décision. Il ne teste pas le passage réel d’un projet d’empilement à un projet de traitement. Aucune persistance après rechargement, aucun profil spectral, aucune écriture dans une bibliothèque.

## Vérification

- Rendu inspecté à 390, 728 et 1 280 px, puis formulaire d’identification ouvert avec le cas ambigu à 728 px ; aucune erreur console remontée par le rendu.
- Parcours vérifiés dans Chrome headless aux largeurs effectives 500, 728 et 1 280 px : dix combinaisons contexte/cas, poursuite disponible, focus du nom, annulation par Échap, conservation du nom source, multibande restant à préciser, choix explicite Hα/OIII, changement de contexte, réinitialisation et absence de débordement horizontal.
- Chrome impose 500 px minimum dans ce mode : le rendu à 390 px a été inspecté séparément, sans y prétendre un essai d’interaction.
- Rapport local : `target/diagnostics/filter-mock/checks.json`.

Ces contrôles portent sur le prototype autonome. Le cas précis de Luc reste à reproduire avec son fichier ou ses métadonnées.
