# Lot 18 · Projet

> Implémenté et testé sans fichier source.

## État de la livraison

Choix d’un projet autonome. Le fichier contient un manifeste JSON versionné et des instantanés XISF flottants compressés. La réouverture restaure les pixels, le WCS, la pré-analyse, les calques d’étoiles, les courbes d’affichage, la position de la vue, le comparateur et les réglages d’export. Le projet se rouvre sans le fichier source ni recalcul des moteurs. Il conserve jusqu’à 14 instantanés dans la limite de mémoire choisie. Les actions rétablissables apparaissent en gris. Une sauvegarde de secours est enregistrée localement.

## But

- **Enregistrer** un travail en cours et le **rouvrir** plus tard, exactement là où on l'avait laissé.
- **« Revenir ici »** dans l'historique : revenir à n'importe quelle étape passée.

## Piste initiale

- Un projet = le **fichier d'origine** (jamais modifié) + la **recette** (la liste des traitements et leurs réglages) + un **cache** d'images intermédiaires.
- Rouvrir = relire l'original et rejouer la recette. Le cache évite de tout recalculer.
- C'est comme une suite de migrations de base de données en PHP : on rejoue les étapes dans l'ordre pour retrouver le même état.

## Ce que tu verras à la démo

1. Menu « Projet » : Nouveau, Ouvrir…, Enregistrer, Enregistrer sous…, Projets récents.
2. À la fermeture avec des changements : « Enregistrer le projet ? ».
3. Rouvrir un projet : l'image, les étapes faites, l'historique et les réglages réapparaissent.
4. Historique : au survol d'une ligne, **« Revenir ici »** (panneau élargi, mockup 11). Les lignes suivantes passent en grisé ; tant qu'on n'a rien refait, « Rétablir » les remet.
5. Si le fichier d’origine a été déplacé, le projet autonome se rouvre depuis ses images intégrées.
6. Enregistrement automatique de secours toutes les quelques minutes.

## Ce qui est construit

- Le fichier `.hellophotons` regroupe recette, état de la vue et images flottantes compressées. L’écriture remplace le fichier après enregistrement complet.
- Le cache limite la mémoire estimée des pyramides d’affichage des instantanés. Il ne compte qu’une fois les images partagées et conserve les références de l’image courante.
- « Revenir ici » restaure un instantané disponible. Une nouvelle action repart de cet état et abandonne les actions rétablissables.
- L’ouverture reste compatible avec les premiers projets qui ne contenaient pas d’état de la vue ou de courbes d’affichage enregistrées.
- L’ouverture seule, la consultation d’une autre étape, le zoom, le déplacement, le comparateur et le mode brut ne marquent plus le projet comme modifié. Chaque enregistrement conserve la vue du moment. Les brouillons, les réglages d’export et d’étoiles, l’identité et le lien d’empilement restent suivis avec l’historique.

## Sauvegarde de secours

Toutes les 150 secondes, HelloPhotons vérifie si le travail a changé depuis le dernier enregistrement ou la dernière copie. Si un calcul est en cours, il réessaie cinq secondes plus tard. En cas d’échec, un message signale le problème et indique la date de la dernière copie réussie lorsqu’elle est connue.

Au démarrage, « Reprendre » rouvre le travail interrompu. « Plus tard » laisse la copie disponible dans **Fichier → Projet → Reprendre la sauvegarde de secours**. Une ouverture demandée depuis le système reste prioritaire. La reprise demande de choisir un fichier au premier enregistrement. L’enregistrement réussi du même état ou l’abandon confirmé du travail retire uniquement le secours du document concerné.

Chaque document dispose de son propre dossier dans `recuperations`, verrouillé pendant son utilisation. Le premier lancement déplace l’ancien `recuperation.hellophotons` dans un dossier distinct en conservant sa date. Les copies suivantes utilisent un index et des images XISF nommées d’après l’empreinte des pixels. L’application écrit les nouveaux blocs avant de remplacer l’index, puis retire les blocs devenus inutiles. Les copies mises de côté restent disponibles jusqu’à leur reprise. Les fichiers de projet ordinaires restent autonomes.

## Hors du lot
- Plusieurs images dans un projet (combiner LRVB, SHO) : après la V1.

## Comment on vérifie
- Test avec M8. Après enregistrement à un point d’annulation, la réouverture retrouve les pixels et les courbes. Le rétablissement retrouve ensuite l’image étirée et sa référence avant traitement.
- Test d’ouverture d’une archive produite au format initial. Le parcours de sauvegarde et de réouverture de la vue est vérifié dans Chromium avec une simulation des commandes Tauri.
- En Ubuntu 22.04 amd64, le paquet DEB installé et l’application extraite de l’AppImage ont rouvert le projet M8 de 2 180 × 3 683 pixels avec le fichier source absent. Le scénario WebKitGTK a retrouvé l’historique puis rétabli et affiché l’étirement GHS. La reprise a ensuite été vérifiée depuis l’AppImage montée avec FUSE sous un noyau x86-64 émulé.
- Le test automatique du bundle macOS accepte un fichier `.hellophotons` via `HP_FILE` et écrit un rapport dans le chemin `HP_AUTOTEST`. Il ouvre le fichier via la WebView, charge les pixels et rétablit un instantané disponible. Un scénario Chromium a reproduit une attente de la restauration lorsque les images à l’écran sont suspendues. La restauration se termine désormais dès que les pixels sont prêts, tandis que la mesure de performance attend le prochain rendu. La candidate Apple Silicon reconstruite a rouvert le projet synthétique et rétabli l’étirement dans WebKit avec la session verrouillée. Le contrôle de la fenêtre reste à faire.
- Les tests de récupération vérifient les changements de vue sans écriture, les réglages non appliqués, l’isolation des sessions, l’échec en cours d’écriture et la restauration des images avec leur historique et leur vue.
- Les six tests Rust du format projet passent, dont l’écriture, la relecture et le rétablissement avec le FITS réel de M8. Après reconstruction sur Apple Silicon, WebKit a retrouvé la vue enregistrée dans le projet synthétique et dans le projet M8 autonome.

## Fiche pédagogique du lot
[La recette](../../app/wiki/dictionnaire/recette.md) explique les réglages conservés et l’usage des instantanés pour reprendre le traitement.

## Ce qu'il me faut
Rien.

## Taille
M.
