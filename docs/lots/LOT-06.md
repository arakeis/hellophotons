# Lot 6 · Étape 3 · Retirer le gradient

> Jalon B · mini-plan **validé** le 17/12/2026 · **codé** · démo **validée** le 17/12/2026.

## But

Rendre le fond du ciel uniforme, en un clic.
L'appli trouve elle-même le ciel vide, en déduit le gradient et le retire.
L'utilisateur peut corriger le choix du ciel à la main.

Au clavier, active l’outil voulu pour placer le focus sur l’image. Les flèches déplacent le repère et Maj accélère le déplacement. Entrée pose un point, fixe chacun des deux coins d’un rectangle ou ajoute un sommet. Maj + Entrée ferme un contour. Échap annule un tracé en cours.

## Pourquoi il y a un gradient

- La **pollution lumineuse** (ville, Lune, horizon) éclaire un côté du ciel plus que l'autre.
- Le **vignettage** atténue le signal vers les coins. La calibration par flats le corrige avant l’empilement.
- Résultat : un fond qui passe doucement du clair au sombre, souvent coloré (orangé côté ville).
- Ce voile cache les parties faibles de l'objet. Il fausse aussi l’équilibrage des couleurs et l'étirement.

Un gradient varie lentement sur l’image. Une nébulosité ou un halo étendu peut aussi varier lentement. Le modèle repose donc sur des mesures réparties dans des zones de ciel fiables. Quand elles sont trop rares ou que la prédiction est incertaine, l’application conserve l’image.

## Ce que tu verras à la démo

1. À l'étape 3, le diagnostic est déjà là : « Gradient fort détecté · plus clair en bas à gauche · écart de 18 % ».
2. Un modèle fiable est recommandé au-delà de 3 % d’écart. En dessous, l’étape est disponible et on peut la passer. En automatique, « Retirer le gradient » applique le modèle calculé. Si la courbure évoque un vignettage et qu’une pente se distingue, « Corriger la pente » applique cette seule composante. En l’absence de modèle fiable, « Continuer sans corriger » passe à l’étape suivante en conservant l’image. « Choisir où mesurer » ouvre les références manuelles.
3. **Trois vues par onglet** au-dessus de l'image (mockup 3) :
   - **Image** : le résultat ;
   - **Gradient retiré** : le modèle de fond, éclairci pour bien le voir ;
   - **Ciel détecté** : les zones utilisées pour mesurer le ciel, sur l'image.
4. L’interface affiche « Moteur intégré de HelloPhotons ». Le connecteur externe GraXpert est prévu au lot 13.
5. Options avancées :
   - **Intensité** (0 à 100 %) : quelle part du gradient on retire ;
   - **Finesse du modèle** : simple (plan incliné), normale, fine (pour les gradients tordus) ;
   - **Mesure du ciel** permet de choisir **Automatique** ou **Manuel**. En manuel, seuls les points et les boîtes de l’utilisateur servent de référence. L’onglet **Image** montre l’aperçu corrigé avant application, comme à l’étirement. Les modifications restent provisoires jusqu’au clic sur « Retirer le gradient » ou « Appliquer les nouveaux réglages ».
   - **Indiquer où mesurer** regroupe le mode automatique ou manuel et les actions **Placer des points** et **Tracer des boîtes**. Ces marques fournissent les références en manuel.
   - **Protéger une zone** propose **Tracer un rectangle** ou **Tracer un contour**. Le contour se dessine en posant des sommets. Il se ferme au clic sur le premier sommet, avec le bouton « Fermer le contour » ou avec Entrée. Les zones protégées sont exclues des mesures dans les deux modes.
   - « Effacer les marques et repasser en automatique » réinitialise à la fois les références et les zones à préserver. Le sélecteur de mode permet de repasser en automatique en conservant les zones protégées.
6. Après le traitement, l'image corrigée s'affiche seule. Touche C pour l'avant/après.
7. L'historique note « Gradient retiré (intégré, réglage normal, 100 %) · plan incliné ».
8. Comme toute étape, on peut ajuster les réglages tant qu'elle est la dernière action.

## Ce qui est construit

### Mesure du ciel (`hp-analyze`, nouveau module `sky.rs`)
Méthode classique des fonds de ciel en astronomie, décrite dans les publications (par exemple Bertin et Arnouts 1996, SExtractor). On code à partir de l'article, jamais à partir d'un code.
1. On répartit une grille de cases sur l’image et on limite chaque mesure à 17 × 17 pixels échantillonnés dans sa case.
2. Dans chaque case, on mesure le fond par une **médiane avec rejet** à 2,5 fois la dispersion robuste, sur trois tours. Les bandes couleur se réfèrent aux mêmes emplacements.
3. On écarte les cases pauvres en pixels utilisables, les zones très texturées et les cases incompatibles avec la surface. Une case qui recoupe une zone à préserver est exclue dans les deux modes. En manuel, les références viennent exclusivement des marques de l’utilisateur.
4. Les cases de bord sont aussi vérifiées : le recadrage de l'étape 2 doit déjà avoir retiré les bords abîmés.
5. Le diagnostic donne l'écart entre le ciel le plus clair et le plus sombre, en % du fond, et la direction.

### Le modèle de gradient (`hp-process`, nouveau module `gradient.rs`)
- Pour chaque canal, on ajuste une **surface lisse** qui passe au mieux par les échantillons de ciel :
  - le **plan incliné** est le premier modèle testé. Les réglages normale et fine autorisent respectivement le degré 2 et le degré 3 si la courbure améliore les prédictions sur des cases mises de côté ;
  - ajustement robuste par **moindres carrés**. En automatique, une couverture insuffisante ou une mauvaise prédiction du ciel suspend la correction. En manuel, un plan est possible à partir de trois mesures valides non alignées. Si les mesures ne suffisent pas, l’application explique comment compléter la sélection.
- On soustrait par canal la différence entre la surface estimée et son niveau médian sur les cases retenues. On conserve ainsi un niveau de référence pour le fond et on retire sa variation spatiale.
- La soustraction traite la lumière additive. Lorsque le modèle assombrit les quatre coins, l’application signale un vignettage possible. Si un modèle quadratique validé contient une pente supérieure à 3 % du niveau de ciel, seule la pente est proposée à l’application. La calibration par flats corrige le vignettage.
- Réglages : intensité, finesse, points et boîtes ajoutés, zones à préserver.
- Conseil : « recommandé » au-delà de 3 % d'écart sur un canal, « disponible » sinon.

### Application
- Onglets de vue au-dessus de l'image (Image, Gradient retiré, Ciel détecté) : un même composant d'onglets, réutilisé aux étapes 4 et 8.
- Vue « Ciel détecté ». Les repères verts indiquent les mesures automatiques retenues. Les repères gris indiquent les zones examinées quand le fond est incertain. Les références manuelles sont bleues et les zones à préserver sont hachurées.
- Outils de marquage à la souris, avec annulation du dernier ajout.
- Le modèle de fond est gardé en mémoire pour l'onglet « Gradient retiré », en basse résolution (il est lisse).

## Hors du lot
- Moteur GraXpert : lot 13.
- Correction du vignettage par division : backlog.
- Modèle par fonctions radiales (plus souple qu'un polynôme) : seulement si les polynômes ne suffisent pas sur tes vraies images.

## Comment on vérifie
- Images de synthèse avec un gradient connu (plan, courbe, coin plus clair, gradient coloré) et une galaxie au centre : le gradient retrouvé doit coller au vrai à moins de 1 % du fond.
- On mesure séparément le gradient résiduel, le contraste local du filament et le signal du halo. Un champ couvert de nébulosité structurée ou une couverture du ciel insuffisante doit suspendre la correction.
- Une image sans gradient : étape « disponible », résultat presque identique à l'image d'origine.
- Les zones à préserver ne fournissent jamais d'échantillon.
- Démo avec les FITS publics de la Lagune, de Sadr et du champ Amérique du Nord–Pélican, et avec la Rosette en TIFF pour le cas incertain. [FITS Nocturne](https://nocturneastro.com/sample-data.html) · [Données AstroBackyard](https://astrobackyard.com/your-astrophoto-skills/)
- Intégration continue verte.

## Vérifications locales

- Les trois FITS publics ont donné un gradient faible après recadrage. Sur la Rosette, le moteur a signalé un fond incertain et a conservé l’image.
- Sur la Lagune, un gradient coloré ajouté aux données a été estimé à 16,82 %. Après correction, le résidu maximal échantillonné était de 0,026 % du niveau de ciel, en retirant le décalage uniforme entre les deux résultats.
- Sur macOS, le parcours natif automatisé a vérifié le diagnostic, le modèle, le tracé et l’annulation d’une zone, l’application, le comparateur et la réapplication.
- Sur la Rosette, le test natif a vérifié le blocage en automatique, le passage en manuel, trois références utilisateur, l’aperçu corrigé avant toute modification du projet, le retour en automatique et l’inscription du mode manuel dans la recette après application.
- Les tests de synthèse couvrent la récupération d’un gradient coloré, le contraste du filament faible, le flux du halo, le choix du modèle, la protection des zones marquées, l’abstention et le signalement du vignettage.

### Retour de démo sur NGC 7000 · sélection du ciel

Sur le FITS recadré à 2 100 × 3 789 px, l’ancien réglage retenait 507 zones sur 576, dont des zones de nébulosité. L’appli compare désormais les zones peu lumineuses dans chaque canal après estimation d’une tendance provisoire. Le premier réglage gardait 123 zones candidates. La sélection plus souple en garde 187 sur ce même FITS. Les candidats sont marqués par des cercles gris clair à contour sombre et leur nombre figure dans la légende. Il manque toujours des références fiables en haut à droite. Le diagnostic reste « Fond du ciel incertain ». On peut passer l’étape ou indiquer manuellement où mesurer.

Le test de synthèse vérifie aussi le rejet d’une nébulosité colorée lisse sans masque manuel. Les tests de pente, de courbure et de vignettage suivent le même contrôle.

## Fiche pédagogique du lot
« Retirer le gradient : séparer le lisse du détaillé » :
- intuition : un voile lisse posé sur l'image (schéma en coupe : ciel en pente, étoiles en pics) ;
- maths pas à pas : médiane avec rejet, ajuster un plan par moindres carrés (une droite d'abord, puis un plan), pourquoi soustraire et pas diviser ;
- pseudo-code, code commenté, parallèle PHP (un tableau de cases, `array_filter` pour rejeter) ;
- exercice : trouver à la main la droite qui passe au mieux par 4 points de ciel.

## Démo

Les onglets, le badge de prévisualisation et la légende du ciel s’empilent dans la visionneuse.

Les fichiers publics suffisent. Un FITS personnel reste facultatif.

## Taille
L (mesure du ciel, modèle, trois vues, outils de marquage).
