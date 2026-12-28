# Mes filtres · maquette 44

[Ticket #7](https://github.com/arakeis/hellophotons/issues/7) · Volet latéral validé le 28 décembre 2026. Voir le [bilan de l’intégration](IMPLEMENTATION-7.md). Le prototype autonome reste dans `mockups/44-mes-filtres.html` sur le Mac.

## Choix d’emplacement

Le volet latéral conserve la photo et la sélection à l’écran. C’est le choix proposé pour reconnaître ou préciser un filtre. L’autre disposition ouvre une fenêtre dédiée avec une vignette et davantage de largeur pour éditer les noms longs. Les deux s’ouvrent depuis le champ du filtre dans l’identification ou l’inventaire d’empilement. Aucun nouvel onglet dans les préférences.

Le prototype présente directement le sélecteur ouvert. Les menus de démonstration au-dessus de la fenêtre changent le contexte, la disposition et la valeur simulée du filtre. Les images de l’Iris sont celles d’Arnaud de Villèle (CC BY 4.0), une pose de 180 s et le résultat de 148 poses. Le filtre de cette série est L. Les libellés de démonstration ne décrivent pas la prise de vue.

## Parcours à essayer

1. Ouvrir « Antlia Tri-Band ». Les deux générations du catalogue apparaissent sans présélection. Consulter une fiche puis choisir « Utiliser pour ce projet ». « Mes filtres » reste vide.
2. Choisir « Roue 3 » puis « Ajouter un filtre ». Donner un nom et ajouter explicitement « Roue 3 » aux alias. Enregistrer avec un type inconnu. Retrouver la fiche dans l’autre parcours sans devoir la créer une seconde fois.
3. Choisir « SV220 » puis une variante et créer une copie personnelle. Ajouter « SV220 » aux alias. Les trois variantes intégrées restent visibles dans l’avertissement. Conserver l’alias partagé nécessite une confirmation. La recherche suivante laisse le choix entre les quatre fiches.
4. Modifier puis supprimer la copie. Confirmer la suppression ne touche ni au catalogue intégré ni au choix conservé dans la maquette. Réinitialiser efface tous les essais.

Le [catalogue](CATALOGUE.md) embarqué dans la maquette contient les 32 fiches du #6. Aucun appel réseau, aucune modification des fichiers, aucun stockage au redémarrage. Les deux parcours partagent une bibliothèque en mémoire et gardent leurs propres choix. La maquette en français simule un seul fichier à la fois et ne calcule aucun traitement.

## Contrat proposé pour le moteur

- Une fiche a un identifiant stable, une révision, une origine intégrée ou personnelle, un fabricant facultatif, un modèle ou nom personnel, des alias explicites, un type physique éventuellement inconnu et la provenance des propriétés documentées. Le numéro de version du format est indépendant de la révision de la fiche. Une copie reçoit un nouvel identifiant. Les alias et propriétés spectrales du modèle source ne lui sont pas attribués implicitement.
- Distinguer identité, type physique, type d’image et méthodes de traitement disponibles. Un nom partagé n’implique aucune catégorie physique. Dans le #6, `classify` et `classifyFilter` renvoient tous deux `multiband` dès que plusieurs fiches correspondent. Cela ne convient plus pour une collision entre filtres personnels quelconques.
- Centraliser la résolution dans `crates/hp-analyze/src/filter.rs`, exposée par Tauri aux deux écrans. Préserver la valeur brute. Distinguer absent, inconnu, catégorie générique, composition, modèle unique et choix entre plusieurs modèles. Rechercher un texte partiel ne vaut jamais confirmation. Une correspondance exacte se fait après normalisation prudente, avec dédoublonnage par identifiant. Ne pas préfixer à nouveau un alias déjà qualifié par le fabricant. Réserver les mentions sans filtre et les compositions SHO et HOO.
- Garder le catalogue intégré en lecture seule. Stocker séparément les fiches personnelles dans les données locales de l’application. Vérifier format, identifiants uniques, révisions et champs avant toute écriture. Détecter les modifications concurrentes. Écrire dans un fichier temporaire voisin, le synchroniser puis le substituer atomiquement. Protéger la dernière copie valide. Si la lecture échoue, conserver le fichier fautif et signaler la récupération ou le passage en lecture seule. Une erreur de lecture ne doit jamais provoquer une réinitialisation silencieuse.
- Conserver les choix ponctuels du #6. L’enregistrement d’un alias est une action explicite. Le [#8](https://github.com/arakeis/hellophotons/issues/8) couvrira les copies versionnées dans les projets, le transfert entre parcours, les anciens profils et les associations de flats. Aucune courbe inventée, aucune nouvelle compatibilité Gaia.

## Vérifications

Dans la maquette, 80 contrôles à chacune des largeurs 360, 728 et 1 280 px. Ils couvrent les deux dispositions et les deux parcours, cinq noms de départ dont l’absence de valeur, la recherche, la création, les collisions, les doublons, la copie, la modification, l’annulation par Échap, la suppression et l’indépendance des choix. Inspection visuelle complémentaire du formulaire de conflit à 390 px.

Le plan de vérification prévoit les tests Rust sur les variantes et collisions, les identifiants dupliqués, le stockage endommagé et les échecs d’écriture. Vérifier ensuite dans la fenêtre native en français et anglais la création, la modification, la suppression, le redémarrage hors ligne et la sélection au clavier dans les deux parcours.
