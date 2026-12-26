# ByeByeDonut dans HelloPhotons

## Examiner un empilement

1. Ouvre une image linéaire déjà empilée ou choisis **Poursuivre le traitement** à la fin de l’empilement. Identifie le champ, puis recadre l’image ou passe le recadrage.
2. À **2 bis · Retirer les poussières**, la recherche commence seule. Elle couvre les ombres et les halos clairs. Le fond de ciel renforcé s’affiche avec les anneaux trouvés, et l’aperçu montre déjà l’image corrigée. Le bilan de l’empilement peut signaler que tout ou partie des poses retenues est sans flat.
3. Parcours la liste **Points**. Un clic agrandit un point. Décoche ceux à préserver. Règle l’**Intensité**, ou le rayon et la douceur dans **Réglages fins**. Sur l’image, la croix déplace le centre et le point blanc change le rayon. Chaque réglage agit tout de suite. ⌘Z revient en arrière.
   Pour un anneau manqué, active **＋ Marquer un donut** et clique en son centre. Il est mesuré aussitôt. Sans mesure sûre, le point reste décoché, à régler.
   **Avant / après** (C), **N&B** (N), **Fond de ciel** (B) et **Repères** (H) aident à vérifier. Les taches diffuses restent dans les options avancées.
4. **Retirer les poussières** inscrit les seules zones cochées dans le projet, avec les pixels de l’aperçu. **Passer** laisse l’image intacte. Quitter l’étape garde les réglages en attente jusqu’à la fermeture de l’application.
5. Pour modifier la sélection, choisis **Modifier** tant que cette correction est le dernier traitement appliqué. La mesure repart des pixels précédents. Ensuite, poursuis avec **2 ter · Corriger les aberrations** ou **3 · Retirer le gradient**. Si les étapes suivantes ont déjà été appliquées, utilise l’historique ou crée une variante depuis l’étape enregistrée.

L’original, les brutes, les masters et le résultat de l’empilement restent intacts. Le contrôle porte sur l’image linéaire du projet après recadrage. Une mosaïque Bayer doit être dématricée avant cette étape.

La sélection passe à la version 3 quand une paire ombre/halo est cochée. Son champ `halo_offset` contient le décalage [dx, dy] en pixels depuis le centre de l’ombre. Le moteur Rust soustrait le profil translaté avant d’appliquer le gain commun aux canaux. Les autres sélections restent aux versions 1 ou 2. Le champ `pairedFlats` mémorise la recherche à refaire, même quand la paire a été décochée. Les anciennes recettes conservent leur détection individuelle.

## Un seul moteur, un seul écran

La recherche et les réglages viennent du crate `hp-dust-detect`, la correction de `hp-dust`. `app/src-tauri/src/dust.rs` garde l’établi ouvert pendant les réglages : séance, image corrigée et fond de ciel, mis à jour dans les seules zones qui changent. L’écran reprend le panneau, le comparateur, l’aperçu automatique et les tracés communs aux autres étapes. Rien d’autre à installer ni à construire : Python et Qt ne servent plus, voir le [plan de migration](../../docs/PLAN-MIGRATION-BYEBYEDONUT.md).

## Échange et rejeu

- Le numéro interne 12 identifie ByeByeDonut. L’optique reste au numéro 11 dans les projets existants. L’interface ordonne les deux options entre les étapes 2 et 3.
- Les commandes `dust_search`, `dust_edit` et `dust_close` pilotent l’établi. Rien n’est écrit sur le disque. Le projet refuse la correction si l’image a changé entre-temps.
- La recette `dust.v1` conserve dimensions, canaux, option diffuse, croix et profils des zones cochées. Les centres des pixels commencent à (0, 0). Le moteur vérifie dimensions, rayon, signe, bornes et absence de recouvrement.
- Le processus conserve son identifiant `dust.v1`. Le format de paramètres 1 reste lisible et ses zones sont rouvertes avec le détecteur V3. Le format 2 conserve aussi le détecteur d’origine, les gestes sur le rayon et, pour les zones ajustées, le demi-grand axe `radius`, le rapport des axes `axis_ratio`, l’angle en radians dans le plan des pixels et le rayon intérieur s’il est mesurable. Le profil intègre déjà la forme du bord intérieur. Le moteur tourne les coordonnées et divise l’ordonnée locale par le rapport des axes avant de calculer la distance et l’azimut. La taille du masque reste bornée par le disque circonscrit.
- Le traitement `crates/hp-process/src/dust.rs` valide la sélection et utilise le calcul de `crates/hp-dust/src/lib.rs`, sans relancer les réseaux. Les scripts d’étude y accèdent avec `dust_native.py`, par la fonction versionnée `hp_dust_apply_v1`. Une bibliothèque absente ou incompatible bloque la correction avec un message explicite. Le profil de base contient 15 échantillons de 0,05 à 1,45 rayon par pas de 0,10. Le profil directionnel facultatif remplace le profil de base et utilise cinq lignes de vingt coefficients jusqu’à 1,95 rayon. Elles décrivent la moyenne et les termes en cos θ, sin θ, cos 2θ et sin 2θ. Les termes angulaires s’annulent au centre. Le niveau directionnel est borné entre 0 et 0,12 avant application du signe. Le gain commun aux canaux finis vaut `exp(-profil)`. Les pixels hors masque restent intacts.

## Contrôles du 23 décembre 2026

Sur Mac Apple Silicon, comparer les pixels linéaires de NGC 6960 à ceux de la version NumPy précédente donne les mêmes octets en 32 bits pour les quatre zones, puis avec la deuxième décochée. Les copies FITS et XISF de cette seconde sélection sont identiques à l’aperçu linéaire après relecture. Les tests de la liaison native couvrent les images 64 bits, les tableaux non contigus, les valeurs non finies, les profils directionnels et les paires ombre/halo. Le détecteur reste en V4.

## Contrôles du 22 décembre 2026

Sur Mac Apple Silicon, le calcul Rust donne les mêmes valeurs 32 bits que le calcul Python sur les mêmes pixels et les mêmes profils pour NGC 6960 (une ombre et un halo sélectionnés), IC 443 (quatre ombres) et IC 5070 (halo recentré avec profil directionnel). Cette comparaison vérifie le calcul, sans garantir que chaque proposition corresponde à une poussière.

Le scénario natif `HP_AUTOTEST`, `HP_FILE` et `HP_UI_DUST=1` ouvre l’étape sur l’image ou le projet indiqué, règle un point, marque un anneau, revient en arrière, applique, enregistre et rouvre. Il exporte le PNG et le FITS avant et après réouverture. `HP_UI_DUST=reference` exporte la même suite sans passer par l’étape, pour comparer avec une image corrigée autrement.

## Exploiter les brutes quand elles sont encore accessibles

Une future analyse pendant l’empilement pourrait mesurer les défauts fixes sur le capteur, avant alignement, séparément par configuration optique, filtre et nuit. Utiliser uniquement des poses dont l’identité est vérifiée. Masquer étoiles et pixels défectueux, normaliser le fond, comparer la stabilité d’un profil au même endroit du capteur et en suivant le ciel. Écarter les secteurs peu couverts. Si les déplacements sont insuffisants ou les résultats ambigus, garder le contrôle visuel. Ne jamais fabriquer un master flat à partir de cette seule mesure.

Pour retrouver une zone du résultat dans une brute, annuler le recadrage et les éventuels retournements, puis tenir compte de l’origine et de l’échelle de `preparation.bounds` selon le même calcul de centres de pixels que l’intégrateur. Inverser ensuite chaque `registration.transform` de `hp-stack`. Pour projeter une poussière du capteur vers le résultat, faire le chemin inverse et tenir compte des poids et de la couverture locale. Un décalage entre poses peut élargir ou dédoubler sa trace. Réestimer la correction sur le résultat final. Les mesures sur les poses apportent un indice facultatif, jamais une dépendance pour rouvrir le projet.

### Essai sur IC 443

Sur douze brutes vérifiées par empreinte, l’empilement sans flat donne quatre propositions automatiques et deux supplémentaires après pointage. La version de contrôle avec flats n’en donne aucune. Les six zones ont été choisies sur l’empilement, ce qui en fait un essai ciblé.

Pour chaque zone, on retrouve la position capteur médiane par inversion des alignements. On mesure sur les pixels verts la baisse de médiane dans la couronne de 0,40 à 0,95 rayon par rapport au voisinage de 1,20 à 1,65 rayon. Les six ombres sont présentes dans les douze brutes, avec une baisse médiane de 0,56 à 1,63 %. Les déplacements du ciel ne dépassent guère 21 pixels pour des rayons de 36 à 42 pixels. En suivant le ciel, on retrouve aussi presque toujours une baisse. La seule stabilité sur le capteur ne suffit donc pas à confirmer ces poussières.
