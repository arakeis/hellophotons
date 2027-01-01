# Placement automatique — expérience du 1 janvier 2027

## Résultat

Le placement choisit positions, tailles et nombre de zones à partir de la
référence calculée. Sur le Mac de l'essai, il prend environ **1 à 3 ms** pour
les trois captures. La préparation des poids de fusion prend ensuite 1 à 3 ms.
La construction de la référence et la lecture/analyse de la vidéo sont des
opérations séparées : ces millisecondes ne représentent pas tout l'empilement.

| Capture, 1 200 images | Zones retenues | Tailles choisies | Placement | Poids de fusion | Construction de la référence |
|---|---:|---|---:|---:|---:|
| Jupiter 640 × 480 | 95 | 70 de 24 px, 16 de 40 px, 9 de 64 px | 2,96 ms | 3,04 ms | 491 ms |
| Saturne 640 × 640 | 46 | 40 de 24 px, 6 de 40 px | 2,96 ms | 3,22 ms | 515 ms |
| Mars 352 × 352 | 44 | 38 de 24 px, 6 de 40 px | 0,97 ms | 1,13 ms | 156 ms |

Le plafond de 192 zones n'a été atteint dans aucun de ces essais. Les plans
des demi-piles sont calculés séparément ; leurs nombres peuvent donc différer.
Sur un champ synthétique de 1 936 × 1 096 pixels, dix placements ont pris de
13,84 à 20,77 ms, médiane 14,12 ms. La génération de ce champ n'est pas comptée.
Ce dernier relevé mesure le coût, pas la qualité astronomique d'un capteur réel.

## Méthode et provenance

Le code est dans `experimental_local_quality/automatic.rs`. Les commentaires
énumèrent les sources consultées, les éléments retenus et les méthodes écartées.

1. Construire les sommes cumulées de la lumière et de la matrice des gradients.
   Une fenêtre se mesure ensuite en quelques lectures, sans reparcourir ses pixels.
2. Examiner des centres espacés de 8 px, sur la partie lumineuse de l'objet.
3. Tester des fenêtres de 24, 40, 64 et 96 px. Retenir la plus petite offrant un
   signal exploitable dans les deux directions et un indicateur de fiabilité suffisant.
4. Classer les candidats par structure, puis supprimer les voisins redondants
   selon un espacement proportionnel à leur taille. Le nombre découle de l'image.
5. Préparer au plus quatre influences locales par pixel. Les zones non couvertes
   et les bords rejoignent progressivement le suivi global.

**Shi–Tomasi (1994)** fournit le critère de structure dans deux directions.
**Bretzner–Lindeberg (1998)** motive l'adaptation des fenêtres aux structures.
Notre approximation utilise des sommes de gradients sur supports carrés et la
plus petite fenêtre répondant aux critères ; elle ne reproduit pas leurs extrema
d'échelle gaussiens ni leur suivi temporel. **Löfdahl (2010)** justifie de vérifier
les interactions taille/bruit/flou, dans un autre contexte, celui des capteurs
solaires de front d'onde. Le corrélateur du prototype est conservé.

Les coefficients numériques sont des choix d'ingénierie HelloPhotons : seuil
d'anisotropie, objectif de précision-proxy de 0,15 px, espacement 0,65 fois la
taille minimale des deux voisins, plafond de 192 zones et limites de luminosité.
L'indicateur de précision n'est **pas une erreur de suivi mesurée ni une garantie**.
Le bruit est estimé dans le ciel sombre ; sans ciel, une MAD sur le champ entier
donne un repli conservateur. L'image seule ne permet pas de mesurer toute la
turbulence ni de garantir une taille isoplanétique optimale.

Les méthodes de classement étudiées par Popowicz, la déconvolution de Hirsch
et Bian, la sélection de Fourier de Mackay et les modules appris/GAN de l'article
adaptatif 2024/25 restent distincts ou écartés. Les raisons sont écrites dans le
code. Aucun modèle génératif n'intervient dans cette expérience.

## Qualité : vitesse réussie, amélioration non systématique

Écarts à l'empilement global, pour sélection et alignement locaux automatiques :

| Capture | Détail fin commun, surface centrale | Détail fin, témoin P0 | Résidu central |
|---|---:|---:|---:|
| Jupiter | −2,07 % | −0,64 % | −11,32 % |
| Saturne | +1,06 % | +5,03 % | −10,61 % |
| Mars | −0,83 % | +3,07 % | −17,83 % |

Le global témoin reste identique pixel par pixel au moteur actuel dans les trois
cas. Les résultats restent proches des essais fixes ; ils ne démontrent pas un
gain systématique de résolution. La comparaison change à la fois la disposition
des zones et leur fusion spatiale : on ne peut attribuer tous les écarts à la
seule taille des fenêtres. La fusion automatique comporte un poids de repli global.
Le résidu entre demi-piles inclut bruit, sélection et instabilité, pas seulement
le bruit de lecture. Les masques et les mesures sont ceux du protocole initial.

## Reproduire et vérifier

```sh
cargo build -p hp-planetary --features experimental-local-quality --example local_quality_ser
python tools/planetary-local-quality/run.py \
  /private/tmp/hp-local-quality-target/debug/examples/local_quality_ser \
  '/Volumes/SD Tiny/HelloPhotons/target/diagnostics/planetary-p0' \
  experiments/local-quality/auto --auto
python tools/planetary-local-quality/compare.py experiments/local-quality/auto \
  '/Volumes/SD Tiny/HelloPhotons/target/diagnostics/planetary-p0'
cargo test -p hp-planetary --features experimental-local-quality
cargo test -p hp-planetary --features experimental-local-quality --lib placement_bench -- --ignored --nocapture
```

Tests utiles : sommes intégrales comparées à des sommes directes, texture riche
contre surface lisse, refus d'un bord isolé et d'un champ uniforme bruité, répétabilité,
annulation, partition continue des poids, équivalence du global et conservation
de l'exposition à 100 %. Les empreintes des SER ont été vérifiées avant/après.

La maquette montre les zones et sélections du calcul automatique réel. Aucune
géométrie de démonstration ni progression simulée. L'application installée reste
inchangée. Le [seuil d’activation](ACTIVATION.md) reste à qualifier sur d’autres captures.
Un réglage désactivé par défaut donne accès à la comparaison expérimentale
dans l’application. L’essai préserve le résultat à enregistrer.
