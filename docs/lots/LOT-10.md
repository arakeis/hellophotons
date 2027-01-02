# Lot 10 · Étape 6 · Réduire le bruit

## Progression visible · 18/12/2026

Le panneau de l’étape 6 présente un indicateur commun à HelloPhotons, NoiseXTerminator et GraXpert, avec le nom du moteur et la phase (prévisualisation ou réduction du bruit). Les calculs fournissant une mesure affichent une barre et un pourcentage réels ; les aperçus locaux sans mesure restent indéterminés. L’annulation des traitements et des aperçus externes reste accessible. Les retours tardifs d’un ancien calcul ne peuvent pas modifier la progression du suivant. Trois tests de ce suivi et les cinq tests de navigation passent ; la compilation TypeScript et le bundle macOS réussissent.

> Jalon B · mini-plan **validé** le 17/12/2026. NoiseXTerminator ajouté au lot à la demande d’Arnaud. **Codé et vérifié sur macOS**. Validation de la démo par Arnaud en attente.

## But

Lisser le grain de l'image, surtout dans les zones sombres, **sans effacer les détails** de l'objet.
L'étape est **facultative** : la mention « Étape facultative » et les deux boutons côte à côte (« Réduire le bruit » et « Passer »).

## L'idée

- Le grain se remarque surtout quand le signal est faible. Le bruit de photons dépend du signal reçu et l’empilement peut introduire des corrélations entre pixels voisins. [Calcul du bruit dans les images de Hubble](https://hst-docs.stsci.edu/acsihb/chapter-9-exposure-time-calculations/9-3-computing-exposure-times)
- On examine les détails à plusieurs tailles, avec la même famille de filtres qu’au lot 8. On atténue progressivement les petites fluctuations dont l’amplitude ressemble à celle du bruit mesuré.
- Une nébulosité faible peut avoir la même amplitude que le bruit. La cohérence entre pixels voisins et entre échelles aide à la préserver. Le réglage proposé reste prudent si le ciel de référence est incertain. [Estimation du bruit par Starck et Murtagh](https://iopscience.iop.org/article/10.1086/316124)

## Ce que tu verras à la démo

1. Le diagnostic indique si le grain du fond mérite une correction. Le rapport signal/bruit (SNR) est affiché comme estimation locale seulement quand une zone de signal et un fond de référence sont fiables.
2. La **loupe s’ouvre à 100 %** sur une zone de ciel sombre. On peut la déplacer sur un filament ou une étoile et zoomer de 50 % à 400 % avec « − », « + » ou la molette. Le pourcentage ramène la loupe à 100 %. Le curseur compare la même zone avant et après, avec le même éclaircissement d’écran des deux côtés. L’image de travail reste linéaire.
   - Au clavier, « Choisir une zone » place le focus sur le cadre. Les flèches déplacent la loupe, Maj accélère le déplacement, Entrée valide et Échap retrouve la zone précédente. L’image se recentre si le repère est hors champ.
3. HelloPhotons est le moteur par défaut. NoiseXTerminator est disponible en option si le CLI RC Astro est installé et activé. L’appli le détecte ou permet de le localiser. Elle utilise des XISF flottants temporaires et n’installe ni le CLI ni les licences. [Instructions officielles](https://www.rc-astro.com/stand-alone-rc-astro-tools-installation-instructions/)
4. Options avancées : **Intensité** (60 % par défaut) et **Protection des détails** (70 %).
5. En mode intégré, les curseurs mettent à jour la loupe sur la zone visible et sa marge. « Prévisualiser NoiseXTerminator » lance le traitement de l’image entière et affiche son résultat dans la grande image et dans la loupe. Le bouton principal indique « Réduire le bruit ». Avec NoiseXTerminator, l’application réutilise le résultat de l’aperçu si l’intensité et l’image de départ sont identiques.
6. L’étape est recommandée lorsque le bruit de fond est marqué et mesurable. Sinon, elle reste facultative avec un aperçu prudent. Les deux valeurs de départ sont ajustables.
7. Passer = tuile « ignorée » + ligne dans l'historique, comme l'étape 5 du mockup.

## Ce qui est construit

### Mesure du bruit (`hp-analyze`)
- Estimer le bruit sur plusieurs zones de fond fiables à partir des écarts entre voisins, dans le prolongement du lot 5. Écarter étoiles, halos, bords et structures visibles. Vérifier le niveau par échelle sur ces mêmes références. Pour un SNR local, rapporter le signal au-dessus du fond au bruit mesuré dans le fond. Si la référence est incertaine, signaler cette incertitude et réduire la force proposée.

### Le traitement `denoise` (`hp-process`, module `denoise.rs`)
Le principe des ondelettes à trous et l’estimation multirésolution sont documentés par [Starck et Murtagh (1998)](https://doi.org/10.1086/316124) et [Starck et Bobin (2009)](https://arxiv.org/abs/0903.3383). Le traitement ci-dessous est une variante HelloPhotons, pas une reproduction de l’estimateur itératif complet de 1998.
1. En RVB linéaire, l’image est séparée en **luminance pondérée** et deux écarts de **chrominance** : rouge−luminance et bleu−luminance. En mono, une seule composante est traitée.
2. Chaque composante fournit cinq couches de détails par différences de lissages B3 successifs, sans décimation, avec pas 1, 2, 4, 8 et 16. Les bords sont prolongés par répétition.
3. Pour chaque composante et chaque couche, le moteur mesure `1,4826 × médiane(|détail|)` dans chaque zone de ciel retenue, puis prend la médiane des mesures avec un plancher numérique. Les seuils ne sont donc pas déduits d’un seul bruit global.
4. Les seuils de base valent 2,8 fois cette mesure en luminance et 3,6 en chroma. La correction de seuillage doux est pondérée selon l’échelle et s’efface pour les coefficients significatifs. Des protections interéchelles limitent la correction sur les structures cohérentes. Ces coefficients et protections sont empiriques.
5. Les corrections sont recomposées et dosées par l’intensité. Les pixels non finis ou atteignant 0,985 dans un canal sont conservés. Le traitement ne garantit pas de distinguer toute nébulosité faible du bruit.

**Version 2, depuis le 2 janvier 2027** (`noise.integre.v2`). Les seuils et protections ci-dessus restent. Trois changements, sans nouveau réglage à l’écran :

- Le bruit est mesuré par zone de 64 pixels sur la couche la plus fine, puis étendu aux autres couches selon les rapports mesurés sur le ciel.
- Avant chaque lissage, un pixel à plus de 5 bruits de la médiane de ses 25 voisins prend cette médiane. Une étoile ne s’étale plus dans les grandes couches.
- Un creux à plus de 2 bruits sous la médiane d’un carré de 9 pixels est remonté à cette limite, de la même quantité dans chaque canal. Un creux aligné avec ses voisins est mieux conservé.

À 0 %, rien ne change. La loupe donne les mêmes pixels que l’image entière. La version 1 (`noise.integre`) est gardée dans `denoise/legacy.rs` pour rejouer les anciennes recettes et préparer l’image témoin de l’[étirement](LOT-03.md). Une version antérieure de HelloPhotons refuse un projet débruité avec la version 2. Mesures et limites dans le [plan des points noirs](../PLAN-POINTS-NOIRS.md).

Les [sources et adaptations](../REFERENCES-SCIENTIFIQUES.md#ondelettes-et-débruitage) distinguent cette variante des méthodes publiées.

### Application
- Composant **loupe** réutilisable (étapes 5 et 6) : cadre déplaçable, zoom 100 %, comparateur à curseur intégré.
- Calcul sur la zone de la loupe et une marge couvrant le filtre. L’aperçu et le traitement complet partagent la mesure du bruit et les réglages pour que le résultat reste cohérent quand la loupe bouge ou touche le bord.

## Hors du lot
- GraXpert (lot 13), BlurXTerminator et StarXTerminator (lot 13.5).

## Comment on vérifie
- Sur une image de synthèse, viser une baisse d’au moins 50 % de l’écart-type d’un fond uniforme avec les réglages proposés. Mesurer aussi la conservation de la largeur et du flux des étoiles, ainsi que du contraste d’un filament faible. Si les objectifs entrent en conflit, privilégier la conservation des détails et consigner les mesures.
- Vérifier les modes mono et couleur, l’identité à 0 % et la correspondance entre l’aperçu et le résultat appliqué, y compris au bord de l’image.
- Reprendre au moins un vrai FITS déjà utilisé pour les essais. Comparer à 100 % une zone de fond et une structure faible. NGC 7000 est une bonne candidate si le fichier est toujours disponible.
- Exécuter les tests ciblés du moteur et vérifier le parcours dans l’app macOS.

### Mesures de synthèse

Avec 60 % d’intensité et 70 % de protection sur le banc de test, l’écart-type du fond baisse de 57,3 %. Le contraste du filament reste identique à l’arrondi. Le flux et la largeur quadratique de l’étoile varient de moins de 1 %. L’aperçu intégré reproduit exactement les pixels du calcul complet aux raccords de tuiles et au bord de l’image.

Sur le FITS de NGC 7000, essai dans l’application macOS avec le CLI RC Astro 2.7.0 activé. Les pixels de la loupe correspondent au résultat appliqué pour les deux moteurs. Le test macOS vérifie aussi le zoom de 50 % à 400 %, le retour à 100 %, et la correspondance entre l’aperçu NoiseXTerminator dans la grande image et son résultat après validation. Le test couvre aussi la réapplication en changeant de moteur, l’historique et le cas d’un exécutable introuvable.

### Retour de démo sur NGC 7000

À 74 % d’intensité et 80 % de protection des détails, le fond paraît très lissé tandis que le grain ressort autour de certaines étoiles. Le contrôle compare le grain avant et après dans plusieurs plages de ciel fiables et autour d’étoiles isolées, hors de leur cœur. Il signale un fond très lissé ou un écart de grain accentué près des étoiles.

L’alerte propose d’essayer une intensité plus douce et déplace la loupe sur une zone mesurée. La correction proposée reste en aperçu jusqu’à validation. Si un résultat appliqué déclenche l’alerte, l’étape reste ouverte pour permettre de comparer et d’ajuster. Avec le moteur intégré, l’appli teste les intensités plus basses avec le même contrôle. Sur le FITS NGC 7000 préparé comme en démo, l’alerte à 74 % conduit à un aperçu à 44 % sans alerte. Avec NoiseXTerminator, la proposition plus douce déclenche un nouvel aperçu à la demande.

### Reprendre le bruit après l’étirement ou la finition

Dans la session ouverte, revenir à **Réduire le bruit → Modifier**. La loupe repart de l’image linéaire conservée avant le débruitage. La grande image montre le résultat final pendant le réglage. **Appliquer les nouveaux réglages et recalculer la suite** relance l’étirement, la réduction du vert si elle a été appliquée, et la finition à partir du nouveau débruitage, avec leurs réglages enregistrés. La nouvelle image et la recette sont validées ensemble après réussite du calcul.

Vérifié dans l’app macOS sur NGC 7000 après recadrage, gradient, couleurs, étirement et finition. Le passage de 49 % à 34 % a conservé la préparation et les réglages de l’étirement et de la finition. Le test Rust a également vérifié le recalcul avec une réduction du vert et obtenu les mêmes pixels qu’en exécutant directement la recette avec les nouveaux réglages. La reprise après fermeture dépend de l’enregistrement des projets, prévu au [lot 18](LOT-18.md).

### Retour de démo sur NGC 7000 · changement de moteur

Le grand comparateur de l’étape 6 affichait encore l’avant et l’après de l’équilibrage lorsque HelloPhotons était sélectionné après NoiseXTerminator. Il montre désormais l’image déjà équilibrée des deux côtés, avec le débruitage du moteur sélectionné à droite. La loupe et la grande image réutilisent l’éclaircissement commun aux trois canaux établi à l’étape Couleurs.

Test macOS sur le FITS recadré et équilibré en bi-bande, avec le CLI NoiseXTerminator. Après NoiseXTerminator puis HelloPhotons à 60 %, le FITS enregistré est identique à celui obtenu en appliquant directement HelloPhotons à 60 %. À 0 %, l’image équilibrée est retrouvée à l’identique. À 60 %, les rapports médians R/V et B/V varient respectivement de −0,0037 % et +0,0044 %.

## Fiche pédagogique du lot
[Réduire le bruit tout en préservant les détails](../fiches/10-reduire-le-bruit.md) :
- intuition : trier ce qui est plus petit que le bruit dans chaque couche ;
- maths : écart-type du bruit, seuillage doux (une fonction en forme de rampe), pourquoi le bruit baisse quand on regroupe des pixels ;
- pseudo-code, code commenté, parallèle PHP ;
- exercice : appliquer un seuillage doux à une liste de 8 valeurs.

## Ce qu'il me faut
Rien de particulier.

## Taille
M.
