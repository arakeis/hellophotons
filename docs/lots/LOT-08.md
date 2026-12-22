# Lot 8 · Étape 9 · Sublimer l'objet

> Jalon B · mini-plan **validé** le 17/12/2026 · **codé** · démo **validée** le 17/12/2026.

## But

Faire ressortir l'objet après l'étirement : plus de **contraste local** dans les détails, des **couleurs plus vives**, sans toucher au fond du ciel ni faire gonfler les étoiles.
Un clic donne un bon résultat. Les options avancées laissent tout régler.

## L'idée

- Après l'étirement, l'image est juste mais souvent « plate » : les bras d'une galaxie ou les filaments d'une nébuleuse manquent de relief.
- Pousser le contraste global brûle le cœur et noircit le fond. Le **contraste local** renforce seulement les différences entre une zone et ses voisines.
- Pousser la saturation partout rend le fond coloré et bruité. On sature surtout **là où il y a du signal**, et on protège les étoiles.

## Ce que tu verras à la démo

1. « On travaille sur » : **l'image entière** (étoiles protégées), car l'étape 8 n'existe pas encore. Quand elle arrivera (lot 14), le choix « l'objet sans étoiles » apparaîtra.
2. Le bouton « Sublimer l’objet » applique les réglages proposés. Le contraste local privilégie des détails plus fins sur une galaxie et des structures plus larges sur une nébuleuse.
3. Options avancées (mockup 9) :
   - **Contraste local** (0 à 100 %) ;
   - **Saturation** (0 à 100 %) ;
   - **Courbe de luminosité** : ajouter un point dans le graphe ou avec « Ajouter un point ». Les flèches déplacent le point au clavier, Maj accélère le déplacement et Suppr le retire.
   - **Saturation par couleur** : rouges (nébuleuses), jaunes (cœur), bleus (bras), et les autres teintes ;
   - **Palette** : naturelle, SHO, HOO. Le HOO est disponible pour le bi-bande, le HOO et le SHO. Le SHO demande une couche distincte de soufre (S II). Les deux palettes sont grisées en couleur classique (OSC).
4. Aperçu en direct quand on modifie les réglages, avec une cible de 150 ms sur l’image réduite. L’aperçu indique que les pixels sont encore provisoires.
5. L'historique note « Objet sublimé (contraste local 50 %, saturation 40 %) ».

## Ce qui est construit

### Masque « signal » et masque « étoiles »
- **Masque de signal** : à partir de la luminosité lissée. Il vaut 0 sur le fond et monte doucement vers 1 sur l'objet. Il évite de saturer ou de contraster le bruit du fond.
- **Masque d'étoiles** : à partir de la détection d'étoiles du lot 7, chaque étoile est un petit disque flou. Un second masque à partir des pics compacts protège aussi les cœurs saturés et des étoiles trop serrées pour la photométrie.

### Contraste local (`hp-process`, module `local_contrast.rs`)
- Décomposition **multi-échelle** de la luminance (transformée en ondelettes « à trous », publiée par Starck et Murtagh) : l'image est séparée en couches de détails, des plus fins aux plus larges, plus un fond lisse.
- On **renforce** les couches moyennes (les structures de l'objet) avec un gain doux, qui sature pour ne pas créer de halos.
- Le résultat est dosé par le masque de signal et protégé par le masque d'étoiles.

### Saturation et couleurs (`hp-process`, module `color_boost.rs`)
- Travail dans un espace de couleur **perceptuel** (Oklab, publié par Björn Ottosson en 2020) : on change la saturation sans changer la luminosité ni la teinte.
- Saturation globale, puis **saturation par teinte** (rouges, jaunes, verts, bleus…) avec des transitions douces entre teintes.
- **Courbe de luminosité** : interpolation monotone entre les points (méthode de Fritsch et Carlson), pour une courbe sans ondulation.
- **Palettes** pour la bande étroite : SHO (S II → rouge, Hα → vert, O III → bleu, puis vert atténué pour la teinte « Hubble » dorée), HOO (Hα → rouge, O III → vert et bleu).

### Application
- Éditeur de courbe SVG : les points s’ajoutent au clic, se déplacent à la souris ou avec les flèches et se retirent au double-clic ou avec Suppr.
- Les curseurs mettent à jour l’aperçu en direct. « Sublimer l’objet » calcule à pleine résolution, puis ouvre l’export. Dès l’ouverture du comparateur, le côté gauche montre l’image étirée avant finition. À droite, la finition proposée s’affiche en aperçu, puis suit les réglages.

## Hors du lot
- Le choix « l'objet sans étoiles » : lot 14.
- Masques dessinés à la main : backlog.

## Comment on vérifie
- Image de synthèse : le fond ne change pas (à moins d'un pour cent), la galaxie gagne en contraste, les étoiles ne grossissent pas.
- Saturation à 0 : image identique. Courbe droite : image identique.
- Palettes : un canal pur de test arrive dans la bonne couleur.
- Démo sur tes vrais FITS, déjà étirés.
- Intégration continue verte.

### Vérifications du 17/12/2026

- Image de synthèse avec une galaxie et des étoiles. Le contraste entre un bras et sa zone voisine augmente, la variation dans le coin de ciel reste sous 1 % et la largeur des étoiles est conservée.
- Traitement à pleine résolution sur le FITS public de la Lagune (M8) et sur le XISF bi-bande de NGC 6960 en palette HOO.
- Sur ce Mac, le rendu Rust de l’aperçu à 896 pixels de grand côté prend respectivement 1,2 et 5,6 ms en médiane avec le masque préparé. La préparation initiale prend 31 et 12 ms. Ces mesures concernent le moteur.
- Parcours automatisé dans la WebView macOS. Le changement de curseur sur M8 envoie la première trame d’aperçu en 19 ms dans cet essai. La modification et la suppression de points, le comparateur, la réapplication, le passage à l’export et l’application du HOO sur NGC 6960 ont été vérifiés.

### Retour de démo

Sur M8, le seuil de bruit des couches fines atténuait aussi les structures plus larges dans l’aperçu. Le seuil diminue désormais avec l’échelle. Le profil de la nébuleuse inclut une couche plus large et la saturation est renforcée. Les essais à 100 % isolent les deux curseurs et mesurent leur effet dans la nébuleuse et dans un coin de ciel. Sur le FITS de la Lagune, le rendu du côté « Avant » a aussi été comparé pixel par pixel à l’image étirée, dès l’ouverture du comparateur. La fermeture rend de nouveau l’image étirée seule tant que les réglages n’ont pas été modifiés.

### Courbes et curseurs synchronisés

- Le contraste local et la saturation utilisent des courbes d’intensité selon la clarté, avec cinq points des ombres aux hautes lumières. Le curseur indique leur moyenne. Déplacer le curseur redimensionne le profil et déplacer un point actualise la moyenne.
- « Saturation par couleur » est accessible directement avec une icône multicolore. Le graphe permet de sélectionner la courbe générale ou une des six familles de teintes. Le profil de chaque teinte dose un renfort qui s’ajoute à la saturation générale.
- La courbe de luminosité reste disponible pour régler le rendu des tons. Les anciennes recettes conservent leur interprétation grâce aux profils plats correspondant aux valeurs sauvegardées.
- Sur NGC 7000, la transition du masque de signal tient compte de l’amplitude présente dans le champ et le contraste des nébuleuses travaille à une échelle plus large. Les deux côtés du comparateur utilisent la même résolution d’aperçu pour distinguer l’effet du traitement de la netteté d’affichage. Un essai avec le FITS recadré et étiré confirme un effet mesurable de chacun des deux curseurs testé seul à 90 % sur la nébulosité.

### Réinitialisation et histogrammes

- « Rétablir les réglages proposés », placé en haut des options avancées, remet les curseurs, les courbes et la palette à leurs valeurs proposées pour l’objet. Le résultat s’affiche en aperçu avant validation. « Redresser la courbe » reste disponible pour la luminosité seule.
- Le graphe affiche la distribution par clarté des pixels concernés par l’effet, mesurée sur l’image étirée avant finition et pondérée par le masque. En saturation, l’histogramme montre la distribution générale ou celle de la teinte active. Chaque histogramme est mis à l’échelle de son propre maximum pour montrer où agir sur l’axe des tons.

### Protection des étoiles brillantes

Le masque repère les cœurs proches de l’écrêtage à pleine résolution, même lorsque la réduction les rend moins visibles dans l’aperçu. Il protège leur voisinage avec une transition douce. Le traitement freine aussi progressivement le gain de clarté et de saturation à l’approche du blanc pour préserver du relief dans les hautes lumières.

## Fiche pédagogique du lot
[Sublimer l’objet · fiche pédagogique](../fiches/08-sublimer-objet.md)
- intuition : séparer une image en couches de détails, comme un égaliseur audio (graves, médiums, aigus) ;
- maths : flou, différence de deux flous = une couche de détails, gain par couche ; teinte, saturation, luminosité dans Oklab ;
- pseudo-code, code commenté, parallèle PHP ;
- exercice : à partir de trois couches données, recomposer l'image avec la couche du milieu doublée.

## Ce qu'il me faut
Rien de particulier.

## Taille
M.
