# Partager les points de ByeByeDonut

Quand un serveur est configuré, la fenêtre de partage s’ouvre une seule fois après **Appliquer à HelloPhotons** ou après vérification de la copie dans l’application autonome. Elle présente la version du modèle, la liste finale, la destination et le volume estimé. **Voir les extraits** montre le fond de ciel avant et après sur la ligne choisie. Le même réglage de contraste sert aux deux vues.

**Partager** transmet tous les points en une seule demande. **Non merci**, Échap ou la fermeture de la fenêtre laissent tout sur l’ordinateur. Aucune note de satisfaction n’est demandée. La validation du traitement est déjà acquise. Un échec du partage n’annule rien et ne déclenche aucun nouvel envoi automatique.

## Interpréter la liste

Les repères au statut « À vérifier » restent locaux. La lettre affichée dans la liste et la fenêtre de partage ne quitte pas l’ordinateur. Après une mesure réussie, une zone créée avec le bouton « Marquer un donut » suit les mêmes règles de partage que les autres ajouts manuels. Pour cette mesure à rayon imposé, le score indique la fraction des secteurs exploitables qui confirment le contraste. Le détecteur automatique n’a attribué aucune probabilité à cette nouvelle zone.

| Statut | État à la validation | Valeur transmise |
| --- | --- | --- |
| Validé | Détection automatique cochée, y compris si le centre ou le rayon a été ajusté | `validated` |
| Créé | Point ajouté à la main et gardé coché | `created` |
| Invalidé | Point décoché | `invalidated` |

L’origine `automatic` ou `manual` reste disponible pour chaque point. Une création décochée est invalidée, mais ne constitue pas un faux positif du détecteur. Les ajouts annulés et les croix refusées qui ne figurent pas dans la liste sont exclus. Un point décoché puis recoché reprend son statut d’après son origine. Quand tout est décoché, l’éditeur ne propose aucune correction à appliquer. Passer l’étape ou annuler ne déclenche aucun partage.

Les statuts décrivent les choix finaux. Une proposition cochée par défaut peut n’avoir jamais été examinée. Pour entraîner le modèle, vérifier les exemples, tenir compte des ajustements et éviter de traiter tous les choix comme des annotations certaines.

## Ce qui quitte l’ordinateur

- Les données nécessaires pour restituer deux extraits linéaires par point, pris au même endroit dans l’original et dans le résultat de la sélection. Un point invalidé garde son ciel d’origine autour du centre. Le voisinage peut contenir une autre correction cochée.
- Le statut, l’origine, le type d’empreinte, la géométrie locale, le score, le profil de correction et les réglages de détection. Les mesures initiales sont conservées en cas d’ajustement. Les coordonnées sont relatives à l’extrait.
- Le nom de l’application cliente, la version de ByeByeDonut, la version du détecteur, l’empreinte des poids, les canaux et le motif Bayer éventuel.

Le client exclut le fichier complet, son nom, son chemin, les en-têtes de prise de vue, les cartes annexes et les coordonnées absolues. Les étoiles restent visibles et peuvent permettre de reconnaître le champ. La destination réseau peut observer l’adresse IP de l’expéditeur.

Le client limite chaque extrait à 1 024 pixels par côté et au quart de la surface de l’image. Leur surface cumulée est limitée à la moitié du champ. Le lot accepte jusqu’à 200 points et 64 Mio, métadonnées comprises. Si une limite est dépassée, la correction est conservée et aucun lot partiel ne part.

## Réduire le volume partagé

La fenêtre estime le volume sur un échantillon de lignes. Les extraits sont à pleine résolution, en flottants 32 bits par canal. La compression est sans perte à cette précision. Une source autonome en 64 bits est convertie en 32 bits pour le partage uniquement.

Pour chaque point, le client applique la recette à l’extrait d’origine et compare les octets au résultat validé. Dans HelloPhotons, les pixels appliqués par Rust servent de référence. Si le résultat est identique, le client envoie l’avant compressé, les paramètres et l’empreinte SHA-256 de l’après. Un point décoché peut ainsi partager une seule copie si l’extrait n’a pas changé. Pour un profil directionnel actif, un voisin qui modifie l’extrait ou le moindre écart de calcul, les deux extraits sont transmis ensemble. Le format brut reste disponible si la compression augmente le volume.

Le serveur vérifie l’empreinte de l’après reconstruit avant d’accepter le lot. S’il ne connaît pas la recette ou si l’empreinte diffère, **Réessayer** permet de transmettre les deux versions de tous les points. Aucun renvoi automatique. Le récepteur PHP conserve les blocs compressés et vérifie à nouveau les deux empreintes lors de l’export. Le récepteur local SQLite décompresse le lot à la réception.

Sur les quatre points de NGC 6960 (point 2 décoché), le lot de 24 472 917 octets passe à 11 016 118 octets avec compression des paires et à 7 581 965 octets avec la recette. Les huit extraits exportés ont été vérifiés à l’octet près. Le gain varie selon l’image et les corrections.

## Essayer sur un seul ordinateur

Le récepteur nécessite Python 3.12 et les deux fichiers `feedback_server.py` et `feedback_format.py`. Il utilise uniquement la bibliothèque standard. L’application graphique nécessite aussi les dépendances décrites dans le [guide de construction](README.md#application-autonome).

Dans un terminal macOS ou Linux, depuis `tools/dust-lab`, lancer le récepteur limité à la machine locale. Il crée un jeton aléatoire au premier lancement. Conserver le répertoire et son contenu hors Git.

```sh
umask 077
dir="$HOME/.byebyedonut-test"
mkdir -p "$dir"
python3.12 feedback_server.py --db "$dir/retours.sqlite3" local --config "$dir/feedback.json"
```

Dans un autre terminal, depuis le même dossier, lancer la version en développement.

```sh
export BBD_FEEDBACK_CONFIG="$HOME/.byebyedonut-test/feedback.json"
.venv/bin/python desktop.py
```

Ouvrir une image, vérifier la liste et enregistrer une nouvelle copie. Choisir **Non merci** pour un premier essai, puis enregistrer une autre copie et choisir **Partager**. Seule la deuxième opération doit créer des lignes. Arrêter le serveur avec Ctrl+C.

Pour une utilisation par les deux applications, le fichier client peut aussi se trouver à l’emplacement habituel de la plateforme. Une variable `BBD_FEEDBACK_CONFIG` définie au lancement désigne un autre fichier. En l’absence de fichier, le partage est désactivé et aucune connexion n’est tentée.

| Plateforme | Fichier de configuration |
| --- | --- |
| macOS | `~/Library/Application Support/ByeByeDonut/feedback.json` |
| Windows | `%APPDATA%\ByeByeDonut\feedback.json` |
| Linux | `$XDG_CONFIG_HOME/ByeByeDonut/feedback.json` ou `~/.config/ByeByeDonut/feedback.json` |

## Vérifier et exporter les exemples

Dans le terminal du récepteur, utiliser le même répertoire. Remplacer `ID` par l’identifiant affiché par `list`. Chaque export crée un nouveau dossier.

```sh
python3.12 feedback_server.py --db "$dir/retours.sqlite3" list
python3.12 feedback_server.py --db "$dir/retours.sqlite3" export "$dir/examen" --inspect ID
python3.12 feedback_server.py --db "$dir/retours.sqlite3" review ID approved
python3.12 feedback_server.py --db "$dir/retours.sqlite3" export "$dir/corpus"
```

Le serveur enregistre chaque lot dans une transaction SQLite et ignore les doublons identiques. La limite cumulée de données utiles est de 2 Gio. Chaque ligne commence en attente (`pending`). La décision de l’administrateur (`approved` ou `rejected`) est indépendante du statut du point. L’export du corpus inclut uniquement les exemples approuvés. L’entraînement reste séparé.

Chaque exemple contient `metadata.json`, `before.f32` et `after.f32`. Les fichiers binaires sont des flottants de 32 bits en petit-boutiste, rangés par plan, ligne puis colonne. Les dimensions sont `channels`, `height`, `width`. Regrouper les exemples de même lot (`batch`) et les extraits avant identiques (`scene`) lors de la séparation entraînement/évaluation. Des recadrages différents d’un même champ nécessitent un contrôle complémentaire.

## Hébergement sur www.hellophotons.org

Le [récepteur PHP et MySQL](../feedback-php/README.md) utilise le même contrat que le serveur d’essai local. Il reçoit les lots sur `https://www.hellophotons.org/v1/feedback`. Chaque installation autorisée reçoit son propre fichier de configuration. L’application continue à fonctionner sans serveur ni jeton.

Le récepteur Python et SQLite reste disponible pour les essais locaux. La gestion des accès, les quotas et l’export de la bibliothèque MySQL sont détaillés dans le guide du récepteur PHP.
