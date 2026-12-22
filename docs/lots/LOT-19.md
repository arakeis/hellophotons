# Lot 19 · Finitions

> Finitions livrées, vérifications manuelles à poursuivre.

## État de la livraison

Aide et crédits, raccourcis de base, taille du texte et 88 constellations dans le mini-wiki. Quand la vue ou le séparateur avant/après a le focus, les flèches permettent son déplacement. Les raccourcis d’annulation et de rétablissement utilisent les instantanés du projet. La hauteur au méridien dépend de la latitude saisie. L’aide affiche la version et permet de choisir le dossier d’export par défaut.

Chaque action qui contient des paramètres dans la recette propose **Réglages** dans l’historique, y compris les actions annulées qui sont encore rétablissables. Depuis la vue, **Espace** maintenu pendant un glissement déplace l’image même si le pointeur est sur le séparateur avant/après ou si un outil de marquage du ciel est sélectionné.

L’aide permet aussi de définir la signature des prochaines images chargées. La section « Licences des bibliothèques » présente les versions et les licences déclarées par les dépendances d’exécution Rust et JavaScript des quatre cibles de bureau. Le catalogue est généré à partir du graphe résolu de Cargo et du fichier de verrouillage npm. Le contrôle `cargo deny check licenses` passe.

Dans Chromium, un scénario avec réponses Tauri simulées vérifie la navigation au clavier entre les dix étapes et les repères visuels de leur état sous quatre filtres de vision des couleurs (protanopie, deutéranopie, tritanopie et achromatopsie). Le contraste du texte des étapes passées a été relevé. Le scénario couvre l’ouverture au clavier des licences et des réglages de l’historique, la signature par défaut et le déplacement avec Espace sur le séparateur. L’audit axe-core WCAG A et AA ne relève aucune violation sur l’accueil, l’aide, l’historique détaillé, l’aperçu annoté et la fiche de M8. Le contrôle visuel des réglages dans chaque écran et le test VoiceOver attendent une session macOS déverrouillée.

Le réglage de mémoire des instantanés est accessible dans l’aide, de 128 Mio à 4 Gio. La limite concerne les images de l’historique qui ne servent plus directement au travail courant.

Dans « Sublimer l’objet », la courbe de luminosité peut être utilisée au clavier dès qu’elle est droite. « Ajouter un point » place le focus sur le nouveau point et les flèches modifient ses coordonnées. Après suppression, le focus suit un point voisin ou revient au bouton d’ajout.

Le cadre de recadrage et ses poignées sont accessibles avec Tab, puis modifiables avec les flèches. Les coins conservent le format choisi. Le sélecteur de format conserve le focus après un changement. Le parcours au clavier a été vérifié dans Chromium en format libre et en carré jusqu’à la transmission du cadre au traitement.

Dans « Retirer le gradient », les outils de mesure et de protection placent le focus sur l’image quand ils sont activés au clavier. Un repère visible indique la position courante et un libellé annonce ses coordonnées. Le placement des points, des boîtes et des zones protégées a été vérifié dans Chromium jusqu’à leur transmission au traitement.

Si WebGL2 ne s’initialise pas, la visionneuse démarre en Canvas 2D et annonce le mode de secours. La vue utilise une couche plus légère pendant le zoom et le déplacement, puis récupère le détail de la zone visible. Dans Chromium, WebGL2 désactivé et un échec de compilation du shader ont tous deux déclenché ce repli. Les essais ont vérifié le recadrage, les pixels de chaque côté du comparateur et le retour du détail après un déplacement.

## But

Tout ce qui rend l'appli agréable et accessible à tous, avant la diffusion publique.

## Ce que tu verras à la démo

1. **Panneau élargi** (mockup 11) : colonne de gauche à 560 px, taille mémorisée ; historique détaillé avec les réglages de chaque action.
2. **Plein écran** de l'image par la touche F (déjà en partie fait), Échap pour sortir.
3. **Raccourcis** : une liste dans « Aide → Raccourcis » (C avant/après, F plein écran, espace pour déplacer, 0 pour ajuster, 1 pour 100 %, Cmd+Z pour revenir…).
4. **Accessibilité** :
   - tout se fait au clavier, avec un ordre logique et un contour visible ;
   - lecteur d'écran (VoiceOver) : chaque tuile, bouton et état est annoncé ;
   - daltonisme : vérification des couleurs d'état (icône + couleur, déjà validé) avec un simulateur ;
   - taille du texte réglable.
5. **Constellations** dans le mini-wiki : les 88 constellations, hémisphères nord et sud, avec la visibilité selon **ton lieu** (réglé une fois, sans géolocalisation automatique).
6. **Réglages** : lieu, nom pour la signature, dossier d'export par défaut, taille du cache.
7. Page **À propos et crédits** : licences des bibliothèques, des données (Gaia, OpenNGC) et des images d'accueil.

## Ce qui est construit
- Finition des composants (focus clavier, rôles et libellés pour le lecteur d'écran).
- Audit automatique d'accessibilité sur les écrans principaux.
- Fiches des constellations (limites, étoiles principales, objets remarquables) et calcul de visibilité (hauteur maximale selon la latitude, saisons).
- Liste des crédits générée automatiquement à partir des dépendances.

## Données des constellations

Chaque fiche présente trois étoiles classées par magnitude visuelle dans HYG 4.1, en retenant la composante la plus brillante de chaque système identifié. Elle présente aussi jusqu’à deux objets OpenNGC hors Messier classés par magnitude visuelle publiée. Ces sélections sont des adaptations distribuées sous CC BY-SA 4.0. [HYG 4.1, David Nash et contributeurs](../../crates/hp-analyze/data/HYG.md) · [OpenNGC, Mattia Verga](../../crates/hp-analyze/data/OPENNGC.md)

Les fiches recensent les 110 entrées Messier. Les codes `Se1` et `Se2` d’OpenNGC sont rattachés au Serpent. Trois entrées complètent le catalogue source. [M 40, Grande Ourse](https://www.phys.ttu.edu/~ozprof/m40.htm) · [M 45, Taureau](https://science.nasa.gov/mission/hubble/science/explore-the-night-sky/hubble-messier-catalog/messier-45/) · [M 102, Dragon](https://science.nasa.gov/mission/hubble/science/explore-the-night-sky/hubble-messier-catalog/messier-102/)

Depuis la racine du dépôt, `python3 scripts/enrich-constellations.py hygdata_v41.csv NGC.csv` régénère les sélections et conserve les limites de déclinaison et les ascensions droites du fichier existant. Les fichiers d’entrée sont ceux des révisions épinglées dans les notices ci-dessus.

## Comment on vérifie
- Parcours complet au clavier seul, puis avec VoiceOver.
- Simulateur de daltonisme sur chaque écran.
- Démo sur ton Mac.
- Le test du mini-wiki vérifie la couverture des 88 constellations, les 110 numéros Messier sans doublon et la recherche d’une constellation par une de ses étoiles.

## Fiche pédagogique du lot
[Les constellations](../../app/wiki/dictionnaire/constellation.md) explique la hauteur au méridien et propose un exercice comparant Paris et Sydney.

## Ce qu'il me faut
Ton lieu d'observation (ville ou latitude), pour la démo.

## Taille
M.
