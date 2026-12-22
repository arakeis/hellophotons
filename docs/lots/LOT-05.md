# Lot 5 · Étape 2 · Recadrer

> Jalon B · mini-plan **validé** le 17/12/2026 · codé · corrigé après la 1re démo · **validé** en démo le 17/12/2026.

## But

Couper les bords abîmés laissés par l'empilement, en un clic.
L'appli trouve elle-même le cadre propre ; l'utilisateur peut le corriger à la main.

## Pourquoi il y a des bords abîmés

Entre deux poses, le télescope bouge un peu (suivi, dithering, rotation du champ).
Pour empiler, le logiciel aligne les poses : leurs bords ne se recouvrent plus exactement.
Sur les bords, il y a donc **moins de poses** empilées, voire aucune :

- des bandes **noires** (zéro) ou vides ;
- des bandes plus **bruitées** (moins de poses = plus de bruit) ;
- parfois une **marche** de luminosité ou de couleur.

Ces bords gênent les étapes suivantes : le gradient et l’équilibrage des couleurs les prendraient pour du ciel.

## Ce que tu verras à la démo

1. À l'étape 2, l'appli a déjà analysé les bords : « Bords abîmés détectés · surtout en haut et à gauche · 3 % de l'image ».
2. Sur l'image, le **cadre proposé** est dessiné ; ce qui sera coupé est assombri.
3. Le bouton principal « Recadrer » applique le cadre. L'image recadrée s'affiche seule (avant/après avec la touche C).
4. Si aucun bord n'est abîmé, l'étape est seulement « disponible » et le bouton « Passer » apparaît (règle validée le 16/12/2026).
5. Options avancées (comme le mockup 2) :
   - **Recadrage manuel** : tirer les poignées sur l’image ou sélectionner le cadre et ses poignées avec Tab. Les flèches déplacent la sélection d’un pixel et Maj fait passer à dix pixels. Le cadre reste dans l’image.
   - **Format** : Libre, 3:2, 4:3, 16:9, 1:1. Le cadre prend le plus grand rectangle de ce format dans la zone propre, centré ;
   - **Rotation** : ↺ 90°, ↻ 90°, et « Retourner » (miroir). Pas de rotation fine en degrés dans ce lot ;
   - « Revenir au cadre automatique ».
6. Tant que le recadrage est la dernière action, on peut le refaire avec un autre cadre (règle « ajuster une étape faite »).
7. L'historique note « Image recadrée : 6 052 × 4 010 px (3 % coupés) ».

## Ce qui est construit

### Détection des bords (`hp-analyze`, nouveau module `edges.rs`)
Méthode maison, à partir de statistiques simples (salle blanche : pas de code d'autres logiciels).
1. **Référence** : la médiane et la dispersion (MAD) du fond, mesurées dans le quart central de l'image.
2. Pour chaque **ligne** et chaque **colonne**, on calcule :
   - la part de pixels « morts » (nuls, non numériques ou très en dessous du fond) ;
   - la médiane et la dispersion de la ligne.
3. En partant de chaque bord vers le centre, une ligne est **abîmée** si elle a trop de pixels morts, ou si son fond ou sa dispersion s'écartent nettement de la référence.
4. Le cadre s'arrête à la première ligne saine (avec une petite marge de sécurité de quelques pixels).
5. Tous les canaux sont examinés : un bord abîmé sur un seul canal (ex. le bleu) compte.
6. Calcul en parallèle, sur une version réduite de l'image pour aller vite, puis affiné à pleine résolution près du bord trouvé.

### Le traitement `crop` (`hp-process`)
- Réglages : cadre (x, y, largeur, hauteur), format, rotation (0, 90, 180, 270), miroir.
- Conseil : « recommandé » si plus de 0,5 % de l'image est abîmée, « disponible » sinon.
- Réglages par défaut = cadre détecté, format libre, sans rotation.
- Le recadrage et la rotation sont exacts (on recopie des pixels, aucune interpolation).

### Application
- Visionneuse : un **calque de cadre** par-dessus l'image (zone coupée assombrie, quatre coins et quatre côtés à tirer, curseur adapté). Les coordonnées restent en pixels de l'image, quel que soit le zoom.
- Panneau de l'étape 2 : diagnostic, bouton, options avancées du mockup.
- L'image est recadrée dans le moteur ; la pyramide d'aperçu est reconstruite (déjà le cas pour toute étape).
- Les mots-clés FITS de taille (`NAXIS1`, `NAXIS2`) suivent le nouveau format à l'enregistrement.

## Hors du lot
- Rotation fine (quelques degrés, avec interpolation) : backlog.
- Recadrage par astrométrie (centrer l'objet) : plus tard, avec l'astrométrie.

## Comment on vérifie
- Images de synthèse avec bords connus : bandes noires, bandes plus bruitées, marche de couleur sur un seul canal, bords irréguliers (image tournée). Le cadre trouvé doit tomber à quelques pixels près.
- Image sans bord abîmé : cadre = image entière, étape « disponible ».
- Rotation et miroir : 4 rotations de 90° redonnent l'image de départ ; deux miroirs aussi.
- Formats : le rapport largeur/hauteur est exact, le cadre reste dans la zone propre.
- Démo sur ton Mac, sur tes vrais FITS (NGC 7023, Iris).
- Intégration continue verte.

## Fiche pédagogique du lot
« Recadrer : trouver les bords abîmés » :
- intuition : pourquoi l'empilement abîme les bords (schéma de poses décalées qui se recouvrent) ;
- visuel : le profil du bruit ligne par ligne, qui grimpe près du bord ;
- maths pas à pas : médiane, écart absolu médian (MAD), pourquoi le bruit baisse comme 1/√(nombre de poses) ;
- pseudo-code, code commenté, parallèle PHP (parcourir un tableau 2D ligne par ligne) ;
- exercice : avec 100 poses au centre et 25 sur le bord, de combien le bruit du bord est-il plus fort ?

## Ce qu'il me faut
Rien de particulier. Si tu as un FITS avec des bords bien abîmés, il sera utile pour la démo.

## Taille
S à M (le calque de cadre à poignées ajoute un peu de travail à l'interface).

## Bilan du codage (17/12/2026)
- **Détection** (`hp-analyze/src/edges.rs`) : référence = fond médian de toute l'image et bruit mesuré au centre sur les écarts entre voisins (insensible à une galaxie). Au lieu de chercher chaque côté séparément, l'appli **épluche** : tant qu'un des quatre bords du cadre est abîmé (plus de 1 % de pixels vides, bruit plus de 1,5 fois celui du centre, ou fond nettement plus sombre), elle retire une ligne du côté le plus abîmé. C'est ce qui coupe proprement les coins noirs d'une image tournée. Marge de 2 pixels, au plus un quart de chaque côté. Environ 50 ms sur une image 6000 × 4000 sans bord, 260 ms avec 300 colonnes à couper ; le résultat est gardé en mémoire pour la même image.
- **Écart avec le mini-plan** : pas de version réduite de l'image, la mesure ligne par ligne (2 048 points par ligne au plus) est déjà assez rapide.
- **Traitement `crop`** (`hp-process/src/crop.rs`) : cadre, format, quart de tour, miroir ; copie exacte des pixels. Conseil : recommandé au-delà de 0,5 % abîmé (« Surtout à gauche et en haut · 4,9 % de l'image »), disponible sinon. Historique : « Image recadrée : 5 838 × 3 908 px (4,9 % coupés) ». Nouvelle méthode `history_label` dans le contrat des traitements, pour des lignes d'historique détaillées.
- **Cadre sur l'image** (`app/src/ui/crop-overlay.ts`) : voile sur la partie coupée, huit poignées, déplacement du cadre entier. Format imposé : seules les poignées des coins restent et gardent le rapport.
- **Avancer**. Le premier recadrage ouvre directement « Retirer le gradient ». Tu peux rouvrir « Recadrer » depuis la colonne des étapes pour modifier le cadre.
- **Ajuster un recadrage fait** : « Modifier le cadre » remet à l'écran l'image d'avant le recadrage (commande `show_source`), avec le cadre ; « Appliquer les nouveaux réglages » refait le recadrage depuis l'image d'avant.
- **Avant / après** : après un recadrage sans rotation, l'image d'avant est décalée pour tomber pile sous l'image recadrée. Après une rotation, le comparateur est grisé (les deux images ne se superposent plus).
- **Dictionnaire** : empilement, écart absolu médian (MAD). La phrase de l'étape souligne « empilement ».
- **Tests** : 6 tests de détection (image propre, bandes noires, bord plus bruité, un seul canal abîmé, coins d'une image tournée de 3°, galaxie au centre), 8 tests de recadrage (copie exacte, quart de tour, 4 quarts de tour et 2 miroirs = image de départ, cadre hors image refusé, conseil), 1 test de projet (ajustement, comparateur décalé, rotation).
- **Fiche** : [05-recadrer-bords-abimes.md](../fiches/05-recadrer-bords-abimes.md).

## Retour de démo (17/12/2026, IC 5070)
- Arnaud : « les 13 % annoncés paraissent exagérés ». La bande coupée à gauche était propre : la règle « fond plus sombre que celui de toute l'image » coupait le ciel naturellement sombre loin de la nébuleuse.
- **Règle corrigée** : une ligne n'est « sombre » que si elle fait une **marche brusque** par rapport à la ligne 48 lignes plus à l'intérieur (plus de 6 fois le bruit et plus de 25 % du niveau). Le fond global n'est plus utilisé. Test ajouté : un ciel qui s'assombrit doucement n'est pas coupé.
- **Analyse rendue visible** : chaque côté coupé garde sa raison (bords vides, bruit X fois celui du centre, marche sombre). Sur l'image, la zone coupée de chaque côté est colorée selon la raison (rouge = vide, ambre = bruit, violet = marche sombre), avec une infobulle. Sous le diagnostic, une ligne par côté : « À gauche : 302 colonnes · pixels vides ».
