# HelloPhotons · Charte graphique des aides au traitement

Édition 1 · 24 décembre 2026 · Référence de conception

**Montre où regarder. Laisse le photographe décider.** Une aide réussie permet de retrouver le même indice sur la photo suivante, sans aide.

Cette charte s’applique aux maquettes et aux aides intégrées dans les traitements. La [norme des étapes](../PLAN-NORME-ETAPES.md) reste la référence pour les commandes, les états et le passage d’une étape à la suivante. La [feuille de styles](aides.css) donne les valeurs réutilisables. La planche interactive et les photos de travail restent dans les maquettes locales.

## Concevoir une nouvelle aide

1. **Choisir une décision.** Que doit pouvoir juger la personne avant d’appliquer le réglage ?
2. **Isoler un indice.** Chercher sur sa photo une zone où le gain est visible et une autre où un détail pourrait souffrir.
3. **Montrer le geste.** Une courte animation explique le phénomène si elle apporte davantage qu’une image fixe. La loupe reste accessible directement.
4. **Rendre la main.** Proposer un essai réversible et laisser le réglage accessible. Fermer l’aide rend le cadrage, le zoom et la position du séparateur. Seule l’action explicite du traitement peut valider une modification.

Dans le mini-wiki, réserver les blocs de code au code et au pseudo-code. Écarter les dessins en caractères, y compris dans les traductions. Pour expliquer une mesure spatiale, aligner la courbe sur la photo et prolonger le même repère sur les deux vues. Vérifier sur téléphone que le détail reste visible sous le doigt.

### Exemple de rédaction

| Emplacement | Texte à l’écran |
| --- | --- |
| Titre de l’étape | Réduire le bruit |
| Accès facultatif | Où regarder ? |
| Titre du détail | Le même coin de ciel |
| Geste | Déplace le séparateur blanc. Le grain te gêne encore ? |
| Vérification suivante | Jusqu’où arrives-tu à suivre le filament ? |
| Explication à la demande | [Réduire le bruit tout en préservant les détails](../fiches/10-reduire-le-bruit.md) |

Un titre nomme l’action ou le détail. Une phrase propose un geste ou pose une question. Viser douze mots environ, deux lignes sur téléphone. Garder les termes des astrophotographes et relier les définitions au mini-wiki. Tutoyer dans l’application, vouvoyer sur le site. Les textes proposés ici sont des exemples de rédaction. Lors de l’intégration, placer les explications dans les fiches du mini-wiki et les commandes dans les ressources FR/EN.

## Anatomie

| Zone | Règle |
| --- | --- |
| En-tête | Étape et cible en retrait. Titre bien visible. L’accès à la loupe reste à portée immédiate. |
| Photo | Le champ occupe la plus grande surface. Une seule zone d’attention à la fois. Les libellés restent contre les bords. |
| Lecture | Lecture volontaire, pause, reprise et accès direct aux chapitres. La barre représente la lecture de l’explication. |
| Détail | Titre court, une phrase si utile. Pour un effet discret, deux extraits du même endroit, de même taille et de même orientation. |
| Commandes | Une action principale. Les choix sont nommés. Le détail technique se déplie sur demande. |

Dans l’application, réutiliser la loupe, le comparateur et les états existants. L’aide s’ouvre près du réglage, à la demande. Si une alerte est déjà présente, **Voir la zone** suffit. Afficher d’abord le réglage actuel. Essayer une autre valeur reste un geste distinct. Ne lancer aucun moteur externe à l’ouverture de l’aide.

## Couleurs et signes

| Rôle | Valeur | Usage |
| --- | --- | --- |
| Fond | `#0B0E14` | L’espace de travail laisse la priorité à l’image. |
| Panneau | `#121722` | La loupe et ses commandes forment un ensemble. |
| Surface | `#181E2B` | Un niveau supplémentaire pour les outils secondaires. |
| Filet | `#262E3F` | Séparation décorative entre groupes. |
| Texte | `#E8ECF4` | Titres et consignes. |
| Texte secondaire | `#9AA4B8` | Contexte, unité et origine de la mesure. |
| Action | `#8FC9FF` | Bouton actif ou lecture, avec texte sombre. |
| Séparateur | `#FFFFFF` | Un trait blanc et une poignée à deux chevrons. |
| Repère | `#FFD084` | Un cadre doré désigne la zone reproduite dans la loupe. |

Les états de l’application gardent leurs propres signes. Disponible, cercle vide. Recommandé, étoile bleue. En cours, anneau ambre. Appliqué, coche verte. Passé, flèche en pointillés. Indisponible, cadenas et motif. Une erreur associe un symbole, une phrase et le rouge. Le cadre doré désigne une position, jamais une appréciation de qualité.

### Typographie et espace

| Élément | Grand écran | Téléphone |
| --- | --- | --- |
| Titre de la maquette | 40 px, 650, interligne 1,1 | 26 px, 650, deux lignes possibles |
| Titre du détail | 26 px, 650 | 21 px, 650 |
| Consigne | 17 px, 400, interligne 1,45 | 16 px, 400 |
| Commande | 15 px, 600 | 14 px, cible tactile de 44 px |
| Légende | 13 px, 550 | 12 px minimum |

Outfit pour les titres, Inter pour la lecture, police système en repli. Dans le panneau natif, conserver le titre d’étape de l’application. Donner au titre de l’aide une taille subordonnée. Employer des chiffres tabulaires pour les mesures. Espacements de 4, 8, 12, 16, 24 ou 32 px. Rayon de 14 px pour la photo, 9 px pour les commandes. Garder une marge autour des contrôles au clavier.

Sous 620 px, le champ passe au-dessus des détails. Garder les deux extraits côte à côte s’ils restent lisibles. Un titre peut passer sur deux lignes. Réduire les mots avant la taille des caractères. Vérifier les libellés français et anglais. Viser un contraste de 4,5 pour 1 pour le texte courant, de 3 pour 1 pour les repères utiles. Sur une photo, ajouter un fond sombre sous les légendes et une ombre au trait blanc.

## Photo, mesure et illustration

- **Photo.** Utiliser les pixels fournis par le moteur. Rendre les deux côtés avec le même cadrage, le même zoom et la même courbe d’affichage. Conserver la balance commune, sauf si l’on compare précisément une correction de couleur. Aucun habillage bleu sur le ciel. Aucune accentuation réservée à un seul côté.
- **Mesure.** Indiquer la zone et la référence. Une mesure locale décrit cette zone. Si elle est incertaine, le dire. Si la zone est introuvable, proposer « Choisis un détail que tu tiens à garder. »
- **Illustration.** Une carte, un relief ou une couche peut être teinté pour expliquer le calcul. Nommer la transformation et la séparer visuellement de la photo. Une carte d’écarts indique où le traitement agit. Elle ne permet pas à elle seule de conclure à une perte de signal.
- **Effet subtil.** Ajouter une loupe avant de renforcer le contraste. Si nécessaire, proposer un affichage réversible et signalé, par exemple « Contraste ×3 », sur les deux extraits. Dans l’exemple du bruit, les extraits passent alors en luminance. Pour juger la couleur, conserver les canaux RVB.
- **Intégrité.** L’aide lit les aperçus disponibles. Un changement de source, de moteur ou de paramètres invalide les observations périmées. En cas d’échec, masquer la vue indisponible et laisser le traitement utilisable. Ne jamais modifier les pixels exportés depuis une vue pédagogique.

## Le mouvement donne à voir le calcul

La référence est [l’animation des phases de l’empilement](../PLAN-STACKING.md#maquette-28--ton-image-se-forme). Les poses se déplacent lors de l’alignement et se réunissent lors de l’intégration. Pour chaque aide, choisir le mouvement qui explique sa propre opération.

| Temps | Question | Exemple du bruit |
| --- | --- | --- |
| Observer | Où le problème est-il visible ? | Repérer une petite plage de ciel entre les étoiles. |
| Comprendre | Que change le réglage ? | Déployer les cinq échelles de détail puis comparer le relief du grain sur cette même zone. |
| Vérifier | Qu’est-ce que je souhaite garder ? | Revenir à la photo et suivre un filament ténu en déplaçant le séparateur. |

Viser 10 à 15 secondes pour une démonstration complète, avec des chapitres accessibles séparément. Prévoir une transition courte de 180 à 450 ms pour changer de cadrage. L’utilisateur peut ignorer la séquence ou la rejouer. En mouvement réduit, offrir des vues fixes et la sélection directe de chaque état.

Une démonstration rejoue des résultats connus. Pendant un calcul réel, les événements reçus du moteur pilotent seuls l’avancement. Sans événement, conserver la dernière vue disponible et signaler l’attente. Les repères graphiques restent indépendants des pixels traités.

## Déclinaisons proposées

Ces pistes guident les prochaines maquettes. Les zones sont à choisir sur la photo utilisée. Les intitulés suivent l’ordre visible dans HelloPhotons.

| Étape | Traitement | Mouvement ou geste | Question dans l’aide |
| --- | --- | --- | --- |
| 1 | Charger et identifier | Superposer les repères du champ résolu aux étoiles correspondantes. En cas de doute, garder le nom à confirmer. | Les repères tombent-ils sur les bonnes étoiles ? |
| 2 | Recadrer | Faire apparaître les bords exclus et conserver un repère sur la nébulosité la plus proche. | Le filament entre-t-il encore dans le cadre ? |
| 2 bis | Retirer les poussières | Délimiter un anneau retenu, puis masquer son contour pour vérifier le raccord. | Distingues-tu encore le bord de l’anneau ? |
| 2 ter | Corriger les aberrations | Montrer à la même échelle une étoile du centre et une du coin avant et après correction. | Dans le coin, les étoiles sont-elles plus rondes ? |
| 3 | Retirer le gradient | Détacher la surface calculée, puis révéler les zones de mesure utilisées sur la photo. | Reconnais-tu un morceau de la nébuleuse dans le gradient retiré ? |
| 4 | Régler les couleurs | Comparer les mêmes étoiles et la même zone de ciel en RVB, à éclaircissement constant. | Distingues-tu toujours les étoiles chaudes des étoiles froides ? |
| 5 | Améliorer la netteté | Agrandir une étoile isolée. Garder son centre fixe pendant la comparaison. | Un anneau sombre apparaît-il autour de l’étoile ? |
| 6 | Réduire le bruit | Déployer les cinq échelles de détail. Suivre le grain du ciel puis revenir au filament. | Jusqu’où arrives-tu à suivre ce filament ? |
| 7 | Étirer | Relier la courbe au cœur et aux extensions d’une galaxie. Alterner les deux zones. | Quand les bras ressortent, vois-tu encore les nuances du cœur ? |
| 8 | Séparer les étoiles | Écarter les deux couches calculées puis réunir les mêmes pixels. Conserver leur orientation. | Un morceau du filament est-il parti avec les étoiles ? |
| 9 | Sublimer l’objet | Comparer une zone colorée et un dégradé faible avec le même réglage de finition. | Vois-tu encore des nuances dans la partie la plus colorée ? |
| 10 | Finaliser et exporter | Montrer le cadrage complet puis un détail à la taille de sortie, si elle est connue. | À la taille de partage, les étoiles prennent-elles trop de place ? |

## Vérifier avant intégration

- [ ] En lisant seulement les titres, on comprend le traitement et l’indice à examiner.
- [ ] La personne sait distinguer la photo, la mesure et le schéma. Les légendes correspondent au sens réel des commandes.
- [ ] Le séparateur passe exactement sur le même pixel. Les extraits ont le même cadrage et la même échelle.
- [ ] La différence reste visible sur téléphone ou l’aide explique honnêtement qu’elle est ténue.
- [ ] Clavier, tactile, mouvement réduit, textes longs, absence de référence fiable et fermeture en cours de lecture sont vérifiés.
- [ ] Un habitué peut finir l’étape sans ouvrir l’aide. Une personne qui débute peut retrouver l’indice sur une seconde image.
- [ ] La maquette sur images réelles est validée avant intégration. Dans la vraie fenêtre, comparer les sorties avec et sans aide pour une recette identique.

## Première intégration dans le mini-wiki

L’onglet **En images** ouvre l’aide de l’étape 6 depuis « En savoir plus » et depuis les deux fiches du bruit, dans Traitements et Parcours. Les onglets de lecture restent accessibles. Le [lecteur](../../app/src/wiki/ui.ts) charge le [module](../../app/src/wiki/noise/lesson.ts) à la demande. Changer de fiche ou d’onglet interrompt la lecture et détache les abonnements.

- **Ta loupe** reprend les deux canevas de la loupe courante, déjà calculés pour le même cadre. Une nouvelle demande invalide la paire jusqu’au rendu suivant. Seule la copie locale reçoit le cadre, le séparateur et l’amplification du contraste.
- **Zone uniforme** cherche dans la vue avant un rectangle de 48 × 32 pixels où le grain se distingue des étoiles. La vue après n’intervient ni dans le choix du rectangle ni dans le calcul du contraste. Si aucune zone ne convient, les loupes restent en couleur et la sélection manuelle reste disponible.
- **Contraste** applique la même amplification aux deux agrandissements en luminance. Le facteur affiché dépend de la plage de luminosité de départ. Le désactiver rend les couleurs. Déplacer le cadre rend aussi les couleurs et masque la mesure automatique.
- **Écart entre pixels voisins** compare la médiane des écarts absolus de luminosité horizontaux et verticaux dans le rectangle, avant amplification. Le pourcentage concerne cet extrait de l’aperçu au zoom courant. Il est masqué quand la précision du rendu ne permet pas de comparaison fiable.
- **Exemple · NGC 6960** reste utilisable hors ligne, même avant le chargement d’une image. L’animation porte exclusivement sur cet exemple du moteur intégré. Elle commence sur demande. En mouvement réduit, les chapitres deviennent trois vues fixes.
- **Filament et étoile**. Chaque loupe de l’exemple inclut du ciel à côté du détail protégé. Le contraste ×10 s’applique aux deux agrandissements en niveaux de gris autour de la médiane de l’original. Une courbe en sinus hyperbolique inverse comprime les extrêmes. Désactiver le contraste restitue les pixels couleur et ce choix persiste en changeant de zone. La grande image garde son rendu initial.
- **Mesure de l’exemple**. À chaque changement de zone ou d’intensité, recalculer l’écart entre voisins sur les deux aperçus avant amplification. Cette mesure inclut les contours. Dans l’animation, la réduction du grain porte sur le seul fond de ciel linéaire et utilise les différences secondes du moteur. Les deux valeurs peuvent donc différer.
- **Autres traitements.** Partir de la [comparaison](../../app/src/wiki/noise/compare.ts) et du [séparateur commun](../../app/src/ui/comparison.ts). Adapter le geste et la mesure à la nouvelle opération. Choisir la référence avant traitement pour le contraste des deux loupes, même quand les deux côtés affichent des variantes traitées.

### Origine de l’exemple

Les trois PNG montrent le même rectangle de 864 × 576 pixels à partir de (1555, 1360) dans NGC 6960. Le moteur intégré a retiré le gradient à 90 % et équilibré les couleurs avant le calcul des vues à 0, 35 et 75 % avec une protection de 80 %. Les trois images utilisent la même courbe d’affichage.

Le fichier `scales.json` conserve cinq cartes de coefficients de luminance ramenées à 288 × 192 pixels et trois reliefs de 80 × 52 pixels. Le relief montre la différence avec une version lissée. La baisse de grain affichée vient de la mesure de HelloPhotons sur les données linéaires de cette plage de ciel, à partir de (53, 54) dans l’extrait. Les valeurs de 34 % et 73 % décrivent uniquement cette mesure.

## Les cinq autres fiches illustrées

L’onglet **En images** s’ouvre depuis le mini-wiki ou depuis **En savoir plus**. Les exemples ci-dessous sont embarqués et consultables hors ligne. Ils restent identifiés par le nom de l’objet, même quand un autre projet est ouvert. L’animation se lance à la demande. Si le système demande de réduire les mouvements, le bouton passe directement d’une vue à l’autre.

| Fiche | Geste | Ce qu’on peut vérifier |
| --- | --- | --- |
| Identifier | Garder le vert à gauche, alterner rouge, bleu et couleur à droite. | Le filament se dédouble dans le rouge. Les canaux vert et bleu suivent presque le même tracé. |
| Recadrer | Superposer trois poses, puis déplacer le bord droit. | Le bruit monte près du bord. Une coupe trop large finit par enlever l’étoile cerclée. |
| Gradient | Balayer le bord droit, puis afficher le voile estimé. | Le voile change lentement sur le champ. Vérifier que le modèle laisse de côté les filaments. |
| Étirer | Passer d’une force GHS à l’autre. | La nébuleuse apparaît à mesure que le pic des tons sombres s’élargit. |
| Sublimer | Alterner le résultat et la carte des structures. | Comparer les nervures de la nébuleuse au grain du fond et surveiller les halos. |

### Origine des vues

- **Recadrage**. Les poses 19, 32 et 53 de NGC 6960 ont été recalées avec les transformations de l’empilement. Les vues en gris montrent leurs emprises sur le même extrait de 320 × 148 pixels. La vue couleur vient des 53 poses empilées. L’autre exercice utilise les 163 poses de NGC 7000. Les profils mesurent les 320 dernières colonnes sur la hauteur conservée par le détecteur, du bord droit vers le centre. La courbe les remet dans l’ordre de la photo. La valeur de chaque colonne est le plus grand rapport de bruit des canaux par rapport à leur référence centrale. La coupe proposée inclut deux pixels de sécurité.
- **Canaux et gradient**. L’empilement de NGC 6960 mesure 4 275 × 2 907 pixels. La comparaison du gradient utilise un champ de 4 000 × 2 000 à partir de (90, 460). Les deux aperçus partagent la courbe d’affichage de l’original, cible 0,32. Le modèle est un plan par canal à 100 % et possède sa propre échelle. Les canaux montrent un détail de 2 000 × 1 000 à partir de (1 150, 1 000) dans l’empilement. Les corrélations viennent de l’analyse de l’empilement entier.
- **GHS et finition**. Après correction du gradient et équilibrage des couleurs, le moteur a calculé l’étirement automatique puis une variante à 5,2. Les histogrammes de 128 classes portent sur la moyenne des composantes RVB des aperçus de 840 × 420 avant compression. La finition utilise un extrait de 840 × 420 à partir de (1 430, 890) dans le champ étiré, contraste à 95 %, saturation à 62 %, réglages adaptatifs par défaut. La carte montre la confiance dans les structures, une composante de la pondération finale.

Les [aides visuelles](../../app/src/wiki/visual/) utilisent le séparateur commun pour les comparaisons. Le recadrage utilise un curseur exprimé en pixels. Les [tests des fiches](../../app/tests/wiki-visual.test.mjs) contrôlent notamment la coupe, les histogrammes et l’absence de dessins en caractères dans les deux langues.

## Sources de conception

[États et réglages](../PLAN-NORME-ETAPES.md) · [Aperçus et variantes](../PARCOURS-UNIFIE-2026-12-18.md) · [Composant de loupe](../../app/src/ui/detail-loupe.ts) · [Icônes](../../app/src/ui/icons.ts) · [Fiches des étapes](../../app/src/wiki/content.ts) · [Styles natifs](../../app/src/style.css)

Pour une nouvelle maquette, reprendre les classes de `aides.css` sous `.hp-aide`. Choisir une ligne du tableau, vérifier le comportement du moteur, puis remplacer le détail d’exemple par une observation de la nouvelle photo. Les durées et les tailles sont des valeurs de départ pour les maquettes. Aucune modification du moteur n’est nécessaire pour consulter cette charte.
