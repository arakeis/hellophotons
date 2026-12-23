# ByeByeDonut dans HelloPhotons

## Examiner un empilement

1. Ouvre une image linéaire déjà empilée ou choisis **Poursuivre le traitement** à la fin de l’empilement. Identifie le champ, puis recadre l’image ou passe le recadrage.
2. À **2 bis · ByeByeDonut**, choisis **Examiner les poussières** ou **Passer**. Le bilan de l’empilement peut signaler que tout ou partie des poses retenues est sans flat. La recherche couvre toujours les ombres et les halos clairs dans la même image.
3. Vérifie les zones dans la fenêtre ByeByeDonut. Utilise **Fond de ciel** (B), **Avant / après** (C) et **Repères** (H). Décoche les zones à préserver. Les taches diffuses restent facultatives. Sélectionne une zone. Glisse le point blanc pour régler son rayon extérieur ou clique dans la zone pour replacer le centre. Entrée recalcule la correction. Échap annule le déplacement. ⌘Z rétablit la mesure précédente.
   Pour pointer plusieurs anneaux manqués, active **＋ Marquer un donut**. Clique sur chaque centre, puis appuie sur **Échap**. Sélectionne un point marqué **À vérifier** dans la liste **Points**, ajuste la croix et le rayon, dose **Intensité** et clique sur **Garder la correction**. Une mesure incertaine autorise une proposition manuelle si la géométrie est compatible. Les croix en attente restent dans la fenêtre et disparaissent à sa fermeture.
4. **Appliquer à HelloPhotons** inscrit les seules zones cochées dans le projet. Si la sélection est vide, ferme la fenêtre et passe l’étape. **Annuler** ou fermer la fenêtre laisse le projet intact.
5. Pour modifier la sélection, choisis **Revoir les poussières** tant que cette correction est le dernier traitement appliqué. La mesure repart des pixels précédents. Ensuite, poursuis avec **2 ter · Corriger les aberrations** ou **3 · Retirer le gradient**. Si les étapes suivantes ont déjà été appliquées, utilise l’historique ou crée une variante depuis l’étape enregistrée.

L’original, les brutes, les masters et le résultat de l’empilement restent intacts. Le contrôle porte sur l’image linéaire du projet après recadrage. Pour une mosaïque Bayer avant dématriçage, [l’application autonome](README.md#images-avec-matrice-de-bayer) conserve les photosites d’origine.

La sélection passe à la version 3 quand une paire ombre/halo est cochée. Son champ `halo_offset` contient le décalage [dx, dy] en pixels depuis le centre de l’ombre. Le moteur Rust soustrait le profil translaté avant d’appliquer le gain commun aux canaux. Les autres sélections restent aux versions 1 ou 2. Le champ `pairedFlats` mémorise la recherche à refaire, même quand la paire a été décochée. Les anciennes recettes conservent leur détection individuelle. Reconstruire ensemble l’éditeur et l’hôte pour les nouvelles recettes.

## Construire l’éditeur

Le paquet embarque le programme Qt, les deux modèles et la bibliothèque dynamique `hp-dust` compilée par `ByeByeDonut.spec`. Rust stable est nécessaire à la construction. Les installeurs exécutent cette préparation sur chaque plateforme. Pour un développement local, depuis la racine du dépôt avec Python 3.12 et les dépendances npm déjà installées, exécuter les commandes suivantes sur macOS ou Linux.

```sh
python3.12 -m venv target/hp-dust/env
target/hp-dust/env/bin/python -m pip install -r tools/dust-lab/requirements-build.txt
cd app
HP_DUST_PYTHON="$PWD/../target/hp-dust/env/bin/python" npm run tauri build -- --bundles app
```

La cible `app` correspond à macOS. Pour Linux, choisir `--bundles deb`. Sous Windows, utiliser le chemin complet de `target/hp-dust/env/Scripts/python.exe` dans `HP_DUST_PYTHON` et la cible `nsis`. Pour le développement, remplacer la commande de construction par `npm run tauri dev`. Une fois le programme préparé dans `target/hp-dust/dist`, la variable est facultative. La redéfinir après un changement du code Python ou de `hp-dust` pour reconstruire les deux côtés ensemble. Sans éditeur, l’étape est indisponible et le parcours reste utilisable. La construction autonome utilise le même fichier `ByeByeDonut.spec` sans l’option `-- --editor`.

## Échange et rejeu

Quand un [serveur de contributions](CONTRIBUTIONS.md) est configuré, le partage facultatif intervient après l’application de l’étape. L’hôte annonce `notifyApplied` dans sa requête. L’éditeur inscrit les rectangles des extraits dans `wait-for-apply` (tableau JSON de groupes x, y, largeur, hauteur) avant de publier `selection.json` par renommage. HelloPhotons peut ainsi lire la sélection pendant que l’éditeur reste ouvert. Il retire le FITS temporaire, vérifie la recette et l’état du projet, puis crée `applied` seulement après avoir inscrit le résultat dans le projet. Le fichier privé `applied` contient les pixels réellement appliqués par Rust, dans l’ordre des rectangles et des canaux, en flottants 32 bits petit-boutistes. Son écriture se termine par un renommage atomique. L’éditeur utilise ces pixels comme référence pour le partage. Un reçu absent ou incomplet empêche le partage. Un refus de partage ou une panne de réseau ne change rien au traitement. Les anciennes versions conservent le protocole de fermeture habituel.

- Le numéro interne 12 identifie ByeByeDonut. L’optique reste au numéro 11 dans les projets existants. L’interface ordonne les deux options entre les étapes 2 et 3.
- À la demande, `app/src-tauri/src/dust.rs` écrit un FITS flottant 32 bits sans métadonnées de prise de vue dans un répertoire temporaire privé. L’éditeur utilise les plans entiers de l’image, sans le rendu écran. Le choix de fichier et le dépôt d’une autre image sont désactivés dans cette fenêtre. L’éditeur renvoie une sélection JSON. Le répertoire est supprimé au retour du processus, y compris après annulation ou erreur.
- La recette `dust.v1` conserve dimensions, canaux, option diffuse, croix et profils des zones cochées. Les centres des pixels commencent à (0, 0). Le moteur vérifie dimensions, rayon, signe, bornes et absence de recouvrement. Le projet refuse une réponse si l’image a changé entre-temps.
- Le processus conserve son identifiant `dust.v1`. Le format de paramètres 1 reste lisible et ses zones sont rouvertes avec le détecteur V3. Le format 2 conserve aussi le détecteur d’origine, les gestes sur le rayon et, pour les zones ajustées, le demi-grand axe `radius`, le rapport des axes `axis_ratio`, l’angle en radians dans le plan des pixels et le rayon intérieur s’il est mesurable. Le profil intègre déjà la forme du bord intérieur. Le moteur tourne les coordonnées et divise l’ordonnée locale par le rapport des axes avant de calculer la distance et l’azimut. La taille du masque reste bornée par le disque circonscrit.
- Le traitement `crates/hp-process/src/dust.rs` valide la sélection et utilise le même calcul de `crates/hp-dust/src/lib.rs` que l’éditeur, sans relancer les réseaux. Depuis Python, `dust_native.py` accède à ce calcul par la fonction versionnée `hp_dust_apply_v1`. Une bibliothèque absente ou incompatible bloque la correction avec un message explicite. Le profil de base contient 15 échantillons de 0,05 à 1,45 rayon par pas de 0,10. Le profil directionnel facultatif remplace le profil de base et utilise cinq lignes de vingt coefficients jusqu’à 1,95 rayon. Elles décrivent la moyenne et les termes en cos θ, sin θ, cos 2θ et sin 2θ. Les termes angulaires s’annulent au centre. Le niveau directionnel est borné entre 0 et 0,12 avant application du signe. Le gain commun aux canaux finis vaut `exp(-profil)`. Les pixels hors masque restent intacts.

## Contrôles du 23 décembre 2026

Sur Mac Apple Silicon, comparer les pixels linéaires de NGC 6960 à ceux de la version NumPy précédente donne les mêmes octets en 32 bits pour les quatre zones, puis avec la deuxième décochée. Les copies FITS et XISF de cette seconde sélection sont identiques à l’aperçu linéaire après relecture. Les tests de la liaison native couvrent les images 64 bits, les tableaux non contigus, les valeurs non finies, les profils directionnels et les paires ombre/halo. Le détecteur reste en V4.

## Contrôles du 22 décembre 2026

Sur Mac Apple Silicon, le calcul Rust donne les mêmes valeurs 32 bits que le calcul Python sur les mêmes pixels et les mêmes profils pour NGC 6960 (une ombre et un halo sélectionnés), IC 443 (quatre ombres) et IC 5070 (halo recentré avec profil directionnel). Cette comparaison vérifie le calcul, sans garantir que chaque proposition corresponde à une poussière.

Le scénario natif `HP_AUTOTEST`, `HP_FILE` et `HP_UI_DUST=1` ouvre la fenêtre sur le fichier indiqué. Après validation de la sélection, il vérifie l’étape suivante, la sauvegarde, la réouverture et l’annulation suivie du rétablissement. Les tests de `test_editor.py` utilisent une image synthétique sans données privées.

## Exploiter les brutes quand elles sont encore accessibles

Une future analyse pendant l’empilement pourrait mesurer les défauts fixes sur le capteur, avant alignement, séparément par configuration optique, filtre et nuit. Utiliser uniquement des poses dont l’identité est vérifiée. Masquer étoiles et pixels défectueux, normaliser le fond, comparer la stabilité d’un profil au même endroit du capteur et en suivant le ciel. Écarter les secteurs peu couverts. Si les déplacements sont insuffisants ou les résultats ambigus, garder le contrôle visuel. Ne jamais fabriquer un master flat à partir de cette seule mesure.

Pour retrouver une zone du résultat dans une brute, annuler le recadrage et les éventuels retournements, puis tenir compte de l’origine et de l’échelle de `preparation.bounds` selon le même calcul de centres de pixels que l’intégrateur. Inverser ensuite chaque `registration.transform` de `hp-stack`. Pour projeter une poussière du capteur vers le résultat, faire le chemin inverse et tenir compte des poids et de la couverture locale. Un décalage entre poses peut élargir ou dédoubler sa trace. Réestimer la correction sur le résultat final. Les mesures sur les poses apportent un indice facultatif, jamais une dépendance pour rouvrir le projet.

### Essai sur IC 443

Sur douze brutes vérifiées par empreinte, l’empilement sans flat donne quatre propositions automatiques et deux supplémentaires après pointage. La version de contrôle avec flats n’en donne aucune. Les six zones ont été choisies sur l’empilement, ce qui en fait un essai ciblé.

Pour chaque zone, on retrouve la position capteur médiane par inversion des alignements. On mesure sur les pixels verts la baisse de médiane dans la couronne de 0,40 à 0,95 rayon par rapport au voisinage de 1,20 à 1,65 rayon. Les six ombres sont présentes dans les douze brutes, avec une baisse médiane de 0,56 à 1,63 %. Les déplacements du ciel ne dépassent guère 21 pixels pour des rayons de 36 à 42 pixels. En suivant le ciel, on retrouve aussi presque toujours une baisse. La seule stabilité sur le capteur ne suffit donc pas à confirmer ces poussières.
