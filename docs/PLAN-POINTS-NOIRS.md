# Supprimer les points noirs des images finales

Plan du 2 janvier 2027. Recherche menée hors de l’application (lots 1, 2, 2 bis, 3 et étude du contraste), puis **intégrée le même jour à la demande d’Arnaud, pour le moteur HelloPhotons seulement**. Installée le même jour sur le Mac d’Arnaud, sans nouveau numéro de version ni diffusion. La première correction (marge du point noir, cas de M8, creux d’un pixel) a été retirée : elle réglait des cas particuliers.

## Le but

Plus de points noirs ni d’amas noirs dans le ciel, sur toutes les images, sans perdre de contraste ni de vrais détails sombres.

## Ce qui est dans l’application

- **Étape 6** (`noise.integre.v2`) : bruit mesuré par zone, étoiles mises à part avant chaque lissage, creux trop profonds remontés. Aucun réglage nouveau à l’écran.
- **Étape 7** : la courbe proposée se mesure sur l’image témoin. Une recette déjà enregistrée ne change pas.
- **Inchangés** : NoiseXTerminator, GraXpert, une image importée déjà débruitée, et une étape 6 passée.
- **Anciens projets** : sept projets, 45 états, pixels et recettes identiques. Le débruitage d’avant est gardé tel quel, au bit près sur huit images. Un projet débruité avec cette version ne s’ouvre pas dans la 0.4.0.

**Une différence avec l’essai présenté.** L’image témoin était toujours préparée au réglage proposé (60 %). À faible intensité, cela donnait plus de points qu’aujourd’hui : de +49 à +104 % à 10 %. Le témoin suit maintenant le curseur, sans dépasser le réglage proposé. Rien ne change à 60 % et au-dessus.

| Intensité | Points par rapport à la 0.4.0, même réglage | Contraste |
| --- | --- | --- |
| 30 % | moins de points sur les 17 images, −37 à −86 % sur les plus touchées | ±1 % |
| 60 % | tableau de l’étude du contraste, plus bas | −1,3 à +1,8 % |

À 90 %, le contraste reste entre −0,4 et +3,4 % de celui de la 0.4.0 à 60 %.

**Images finales.** Parcours complet dans la vraie fenêtre, réglages proposés, export et réouverture. Fichiers identiques après réouverture.

| Image | Points, 0.4.0 | Points, corrigé | Écart | Contraste | Îlots de grain |
| --- | --- | --- | --- | --- | --- |
| Dentelles (mosaïque) | 584 019 | 3 455 | −99,4 % | +2,6 % | 584 → 22 |
| SH2-108 | 142 248 | 6 387 | −95,5 % | +2,9 % | 125 → 4 |
| M8 | 139 840 | 17 300 | −87,6 % | +0,3 % | 254 → 3 |

Un îlot est un carré de 24 px dont le grain dépasse 1,7 fois celui de ses voisins. Sur SH2-108, un petit amas sombre allongé ressort davantage, car le ciel autour est devenu propre. Il existait déjà : 305 pixels sombres avant, 106 maintenant.

**Alerte de lissage.** Sur M51, elle apparaît à 67 % au lieu de 54 % : le grain autour des étoiles, qui la déclenchait, a disparu. Le seuil ne bouge pas sur SH2-108 et passe de 45 à 44 % sur M8.

**Temps.** La version intégrée est plus rapide que l’essai. Sur la mosaïque, 3,1 s contre 2,7 s pour l’étape 6, plus 0,8 s pour préparer l’étirement. Sur les sept autres images mesurées, de 9 % plus rapide à 16 % plus lent, plus 0,2 à 0,9 s. Le critère de +30 % est tenu pour l’étape 6 seule. Avec l’image témoin, l’attente totale augmente de 18 à 48 %.

**Ce qui reste.** M8 et IC 1805 sont juste sous les −90 %. Sur les images finales, le contraste dépasse un peu les 2 % sur SH2-108 et la mosaïque. Un trait fin de la mosaïque garde 69 % de sa force, sous les 80 % visés. Le grain coloré diminue, mais ne disparaît pas.

## Résultat des lots 1 et 2

**Le premier plan se trompait sur un point.** Il gardait l’étirement inchangé. Or l’étirement automatique place le noir juste sous le ciel, à une distance qui dépend du grain. Moins il reste de grain, plus le noir remonte, et plus l’image durcit. L’étape 7 reprend donc une partie du gain de l’étape 6. Sur M8, mieux réduire le bruit augmente même les points.

Causes établies :

1. **Un seul niveau de bruit pour toute l’image** à l’étape 6. Sur M8, 69 % des points restants sont dans le cinquième des zones le plus bruité, 45 % sur SH2-108.
2. **Des creux isolés du grain** que l’étape 6 laisse passer.
3. **Un point noir calé sur le grain** à l’étape 7. NoiseXTerminator et GraXpert laissent aussi des points.
4. **Un grain protégé trop loin autour des étoiles** à l’étape 6. Cause établie et traitée au lot 3.

Images entières, étirement recalculé comme dans l’application, seconde mesure (fenêtre 9). « Étape 6 » : bruit par zone et creux limités à 2 bruits, traits alignés conservés. « Étapes 6 et 7 » : en plus, noir placé à 4 bruits sous le ciel des zones les plus sombres.

| Image | Points aujourd’hui | Étape 6 | Étapes 6 et 7 | Contraste (6 et 7) | Trait fin gardé (étape 6) |
| --- | --- | --- | --- | --- | --- |
| Dentelles (mosaïque) | 470 585 | −39 % | −89 % | +2 % | 81 % |
| NGC 7000 | 20 422 | −92 % | −99,7 % | −14 % | 91 % |
| SH2-108 | 103 366 | −53 % | −88 % | −8 % | 91 % |
| M8 | 139 385 | +172 % | −46 % | +11 % | 90 % |
| M81 | 2 421 | −99 % | −99,8 % | −7 % | 91 % |
| Iris | 54 | −17 % | −65 % | −12 % | sans perte |

Le trait fin est comparé à ce que l’étape 6 actuelle en garde. Flux et largeur des étoiles : écart d’au plus 0,1 %.

Autres moteurs, points par rapport à l’étape 6 actuelle : NoiseXTerminator +45 % (mosaïque), −49 % (SH2-108), +191 % (M8). GraXpert −35 % (SH2-108) ; sa sortie sur M8 n’a pas la même échelle et n’est pas comparable. Sans étape 6 : +43 % sur la mosaïque, +277 % sur NGC 7000, +80 % sur SH2-108, +222 % sur M8.

**Critères non tenus à ce stade** : −90 % sur M8, et de peu sur la mosaïque et SH2-108 ; contraste à ±2 % sur cinq images sur six ; teinte de M8 (+2,7°). Sur M81, le fond est trop neutre pour que l’écart de teinte soit fiable. Le grain coloré n’est pas traité : la limite par canal ne faisait pas mieux.

**Piste écartée, grain autour des étoiles.** Protéger chaque couche séparément réduit ce grain de 20 à 44 %, mais creuse des anneaux sombres autour des étoiles de la mosaïque (4,7 % des secteurs mesurés, contre 1,0 % aujourd’hui). L’étape 6 prend le pied faible des étoiles pour du grain. Un plancher calé sur l’image d’origine ne répare cela qu’en partie. Piste arrêtée. Le lot 3 a montré ensuite que ce contrôle des anneaux manquait d’un témoin en ciel vide.

Le lot 2 bis ci-dessous remplace la marge de 4 bruits de ce tableau.

Banc d’essai : `tools/grain-bench`. Sa copie de l’étape 6 (`unique`) redonne les mesures de l’application à 0,03 % près.

## Résultat du lot 2 bis

Recherche acceptée par Arnaud, hors application. Règle figée sur les six images de réglage, puis mesurée sur les images de contrôle sans rien changer.

**La règle de l’étape 7**, en plus de l’étape 6 corrigée :

1. Le noir reste à 2,8 bruits sous le ciel, comme aujourd’hui. Son plafond vient aussi du niveau des zones les plus sombres, plus seulement des pixels les plus sombres.
2. Sous le niveau des zones les plus sombres de l’image, la courbe ralentit et s’arrête à 60 % de ce niveau. Il n’y reste presque que du grain. Au-dessus, rien ne change. Les bords vides restent noirs.

| Image | Points aujourd’hui | Avec la règle | Contraste |
| --- | --- | --- | --- |
| Dentelles (mosaïque) | 470 585 | −84 % | +11 % |
| NGC 7000 | 20 422 | −99 % | −1 % |
| SH2-108 | 103 366 | −92 % | 0 % |
| **M8** | 139 385 | **−49 %** | **+25 %** |
| M81 | 2 421 | −99 % | −1 % |
| Iris | 54 | −20 % | 0 % |
| *Contrôle* · Sh2-129 | 38 795 | −96 % | −4 % |
| *Contrôle* · IC 1805 | 204 520 | −95 % | −1 % |
| *Contrôle* · M31 | 139 762 | −91 % | +15 % |
| *Contrôle* · IC 443, NGC 2264, IC 5070 | 1, 37 et 80 | 0, 0 et 17 | −1 à 0 % |

Cinq autres empilements des mêmes objets, ajoutés ensuite : −94 % sur l’autre Sh2-129 (105 826 points), moins de points aussi sur les quatre qui n’en ont presque pas.

**Ce qui ne tient pas les critères**

- **M8 reste mal corrigée.** Les points baissent de moitié, mais le contraste monte et le grain se voit davantage à l’œil.
- Mosaïque : −84 %, sous les −90 % visés.
- Contraste hors de ±2 % sur la mosaïque, M8, M31 et Sh2-129.
- Teinte : 3° sur Sh2-129 et IC 1805. En niveaux réels, l’écart de couleur médian par zone reste sous 1,3 sur 255 pour les neuf images mesurées.
- Un grain sombre reste visible autour des étoiles. Traité au lot 3, ci-dessous.
- Temps de calcul pas encore comparé à celui de l’application.

**Piste retirée, marge adaptée à l’image.** Éloigner le noir jusqu’à ce que les creux ne se voient plus donnait −92 % sur M8, avec +1 % de contraste. Mais sur 17 images, cette règle ne changeait que M8. C’était une règle pour un seul cas.

## Résultat du lot 3

Demandé par Arnaud, hors application. Le principe et son seuil ont été fixés d’avance, sans réglage image par image.

**La cause.** L’étape 6 sépare l’image en couches de plus en plus floues. Le flou étale chaque étoile jusqu’à une trentaine de pixels. L’étape 6 prend cette lumière étalée pour un détail et garde le grain qui se trouve dessous.

La preuve, sur les six images de réglage : entre 3 et 10 pixels d’une étoile brillante, le ciel nu est protégé à 70 % ou plus, contre 0 à 6 % loin des étoiles. Si l’on retire les étoiles avant le flou, cette protection tombe à 3 à 20 % entre 10 et 16 pixels.

**Le remède.** Avant chaque flou, un pixel qui s’écarte de plus de 5 bruits de la médiane de ses voisins est remplacé par cette médiane. L’étoile ne s’étale plus. Elle est conservée à part et rendue intacte. Le principe est publié (transformée médiane-ondelettes, Starck, Murtagh et Bertero).

Étapes 6 et 7 ensemble, avec la règle du lot 2 bis inchangée :

| Image | Points aujourd’hui | Avec les lots 2, 2 bis et 3 | Contraste | Grain autour des étoiles | Trait fin gardé |
| --- | --- | --- | --- | --- | --- |
| Dentelles (mosaïque) | 470 585 | −99 % | +14 % | −45 % | **69 %** |
| NGC 7000 | 20 422 | −99,8 % | +1 % | −44 % | 86 % |
| SH2-108 | 103 366 | −98 % | +7 % | −46 % | 93 % |
| **M8** | 139 385 | **−71 %** | **+28 %** | −41 % | 91 % |
| M81 | 2 421 | −99,6 % | 0 % | −33 % | 92 % |
| Iris | 54 | −28 % | 0 % | −30 % | sans perte |
| *Contrôle* · Sh2-129 | 38 795 | −99,6 % | −3 % | −38 % | 89 % |
| *Contrôle* · IC 1805 | 204 520 | −98 % | 0 % | −42 % | 85 % |
| *Contrôle* · M31 | 139 762 | −98 % | +17 % | −42 % | 84 % |
| *Contrôle* · autre Sh2-129 | 105 826 | −99 % | −1 % | −41 % | non mesuré |
| *Contrôle* · IC 443 | 1 | 0 point | 0 % | −45 % | 82 % |
| *Contrôle* · NGC 2264 | 37 | 0 point | 0 % | −41 % | 81 % |
| *Contrôle* · IC 5070 | 80 | 16 points | 0 % | −22 % | 86 % |

Le trait fin est comparé à ce que l’étape 6 actuelle en garde. Quatre autres empilements presque sans point : moins de points aussi, contraste à moins de 1 %. Flux et largeur des étoiles : au plus 0,4 % d’écart.

**Pas d’anneau sombre.** Autour des étoiles, le ciel n’est pas creusé au-delà de 5 pixels, par comparaison avec des endroits de ciel vide. Seul le pied des étoiles faibles, entre 3 et 5 pixels, baisse un peu : 0,5 bruit au plus, sur la mosaïque. Rien ne se voit sur les planches.

**Ce qui ne tient pas les critères**

- **M8** : −71 % au lieu de −90 %, et contraste à +28 %.
- **Contraste** hors de ±2 % sur la mosaïque, SH2-108, M8, M31 et un Sh2-129. Le lot 3 l’augmente encore : avec moins de grain, le noir de l’étape 7 remonte toujours. Mesurer ce noir avant le débruitage n’explique qu’une partie de l’écart (M8 reste à +14 %). Essai non retenu.
- **Trait fin sur la mosaïque** : 69 % au lieu de 80 %.
- **Petits nuages sombres** : 66 à 81 % de ce que garde l’étape 6 actuelle, hors Iris. Ce détail n’avait pas de critère. C’est le prix du lissage.
- **Teinte** : plus de 2° sur huit images, mais ces moyennes sont presque grises. En niveaux réels, la couleur moyenne bouge de 0,4 sur 255 au plus. Critère à remplacer par un écart en niveaux.
- **Temps de calcul** : voir l’étude du contraste. Le chiffre de 0,2 à 1 s donné d’abord ici ne comptait que la limite des creux.

## Résultat de l’étude du contraste

Demandée par Arnaud, hors application. **Elle remplace la règle de l’étape 7 du lot 2 bis**, qui n’est plus nécessaire.

**La cause.** L’étape 7 règle sa courbe sur le grain qui reste. Plus l’étape 6 nettoie, plus la courbe durcit.

La preuve : en gardant exactement la courbe d’aujourd’hui sur l’image mieux nettoyée, le contraste ne bouge que de 0 à +2 % sur les six images de réglage. Le contraste est mesuré sur des blocs entiers, le grain n’y entre pas. Autre preuve, en poussant l’intensité à 90 % : la courbe recalculée augmente le contraste de 31 à 87 %, la courbe gardée de 3 % au plus.

**Le remède.** La courbe se mesure sur une image témoin : l’image d’avant l’étape 6, passée dans le débruitage actuel à son réglage proposé. Elle est ensuite appliquée à l’image vraiment nettoyée. Aucune constante nouvelle. Le curseur de bruit ne change plus le contraste.

| Image | Points aujourd’hui | Étapes 6 et 7 | Contraste |
| --- | --- | --- | --- |
| Dentelles (mosaïque) | 470 585 | −99 % | +1,8 % |
| NGC 7000 | 20 422 | −99,6 % | +0,7 % |
| SH2-108 | 103 366 | −95 % | +1,3 % |
| **M8** | 139 385 | **−87 %** | +0,8 % |
| M81 | 2 421 | −99,6 % | +0,1 % |
| Iris | 54 | −19 % | +0,3 % |
| *Contrôle* · Sh2-129 | 38 795 | −98 % | 0 % |
| *Contrôle* · **IC 1805** | 204 520 | **−88 %** | −1,3 % |
| *Contrôle* · M31 | 139 762 | −97 % | +1,0 % |
| *Contrôle* · autre Sh2-129 | 105 826 | −94 % | +0,4 % |
| *Contrôle* · IC 443, NGC 2264, IC 5070 | 1, 37 et 80 | 0, 0 et 22 | 0 à +0,1 % |

Quatre autres empilements presque sans point : moins de points aussi, contraste à 0,3 % près.

**Ce qui a été essayé et écarté**

- Mesurer la courbe sur l’image d’avant l’étape 6, sans témoin : contraste de −12 à −21 % sur cinq images.
- Rendre une part du grain avant de mesurer : une constante à régler, et M8 reste entre +7 et +24 %.
- Garder en plus le pied de courbe du lot 2 bis : −93 % sur M8 et −99 % sur IC 1805, mais contraste de −3 à −6 % sur trois images de contrôle. Presque rien de visible à l’œil. Écarté après avoir vu les contrôles, pour garder une règle de moins.

**Ce qui reste**

- M8 et IC 1805 : −87 et −88 %, juste sous les −90 % visés.
- Trait fin de la mosaïque (69 %) et petits nuages (66 à 81 %) : inchangés depuis le lot 3.
- **Temps de l’étape 6, dans l’essai** : 6,4 s contre 2,8 s sur la mosaïque, 1,7 s contre 0,8 s sur SH2-108. Critère de +30 % non tenu. C’était 14,7 s avant une première accélération, à pixels identiques. Le témoin ajoute un passage du débruitage actuel si l’étape 7 le recalcule.
- **Intensité faible (30 %), dans l’essai** : pas de gain sur SH2-108 et M8 (+7 et +2 % de points par rapport à l’étape 6 actuelle à 30 %), −28 % sur la mosaïque.
- **NoiseXTerminator** : il change l’échelle de l’image dès qu’un pixel sort de 0 à 1 (M8 divisée par 1,33). La courbe témoin est alors fausse, il faut d’abord rétablir les niveaux. Une fois rétablis et les creux limités : SH2-108 −96 %, M8 −87 %, contraste à +2 % au plus. **Mais la mosaïque a 2,5 fois plus de points qu’aujourd’hui avec notre moteur** et aussi plus qu’avec NoiseXTerminator aujourd’hui. À ne pas activer pour ce moteur sans autre étude. GraXpert non essayé.
- Une image importée déjà débruitée n’a pas d’image d’avant l’étape 6 : elle garderait le calcul actuel.

## Ce que montraient les premières mesures

Parcours d’origine, réglages par défaut, moteurs intégrés.

- **Les points apparaissent à l’étirement.** La finition n’en ajoute presque pas (mosaïque des Dentelles, en bas à gauche : 85 108 puis 85 199).
- **Ils viennent surtout de creux ordinaires du grain**, le plus souvent entre 2 et 5 fois le bruit local. L’étirement les rend visibles.
- **Le bruit change dans une même image.** Il varie de 1,5 à 1,75 fois sur les zones mesurées de la mosaïque, contre 1,1 fois environ sur les autres images. L’étape 6 n’utilise qu’un seul niveau par couche.
- **Les points forment aussi des amas.** Sur la mosaïque, 35 à 37 % sont dans des groupes d’au moins 3 pixels.

## L’idée

Limiter les creux **avant** l’étirement, zone par zone, puis empêcher l’étirement de se caler sur le grain.

Pour chaque pixel : regarder ses voisins, mesurer le bruit autour de lui, puis remonter le pixel s’il descend plus bas que le grain normal. Un pixel clair n’est jamais modifié.

```text
fonction limiter_les_creux(luminance, fenêtres):
    pour chaque fenêtre:                       // 5 pixels, puis 9 pour les amas
        voisins ← médiane locale(luminance, fenêtre)
        bruit   ← bruit mesuré par zone de 64 pixels(luminance − voisins)
        luminance ← max(luminance, voisins − 2 × bruit)
```

Premier essai hors application, **avec un étirement figé, donc trop favorable**, sur des zones de 1 152 × 1 152 pixels. Les points sont comptés avec une seconde mesure, qui compare chaque pixel à un voisinage de 9 × 9 :

| Zone | Aujourd’hui | Prudent (5) | Fort (5 et 9) |
| --- | --- | --- | --- |
| Dentelles, bas à gauche | 57 473 | 4 903 | 511 |
| Dentelles, centre | 15 744 | 1 773 | 12 |
| SH2-108 | 9 231 | 2 262 | 702 |
| M8 | 6 823 | 638 | 8 |
| NGC 7000 | 5 107 | 988 | 2 |
| Contraste | | −0,1 à +0,6 % | 0 à +1,4 % |
| Trait sombre fin conservé | | 84 à 88 % | 47 à 57 % |
| Petit nuage sombre conservé | | 100 % | 100 % |

Le trait et le nuage sont de faux détails ajoutés à l’image, d’une profondeur de 4 fois le bruit. L’essai prudent utilise la même fenêtre que notre première mesure des points, d’où le choix de cette seconde mesure.

**Piste écartée.** La même limite appliquée aux couches d’ondelettes éclaircit un anneau autour des étoiles et change le contraste de +2,5 à +52 %.

**Ce que l’essai ne règle pas** (`planche-plan.png`) :

- un grain coloré reste visible, car seule la luminance est corrigée ;
- le grain reste plus fort autour des étoiles brillantes (SH2-108, M8), car l’étape 6 y réduit beaucoup moins le bruit.

## Les lots

### Lot 1 · Fixer la mesure

Aucun changement dans l’application.

- Une mesure commune : points noirs, amas, points sombres par couleur, grain autour des étoiles comparé au ciel, contraste, teinte, faux détails conservés.
- Images de réglage : Dentelles (mosaïque), NGC 7000, SH2-108, M8, M81, Iris.
- Images de contrôle, jamais utilisées pour régler : Sh2-129, IC 1805 et M31, touchées aujourd’hui (1 279, 1 518 et 254 points avec la première mesure) ; IC 443, NGC 2264 et IC 5070, sans point, pour vérifier que rien ne s’abîme.
- Mesurer aussi les sorties de NoiseXTerminator et de GraXpert, et le parcours sans réduction du bruit. Fait, GraXpert seulement sur SH2-108 et M8.

### Lot 2 · Limiter les creux à l’étape 6

- Mesurer le bruit par zone dans tout le débruitage, au lieu d’un seul niveau.
- Limite par zone, en fenêtre 9. Un creux qui s’aligne avec ses voisins est traité comme un vrai trait sombre et conservé. C’est la partie à prouver : viser le résultat de l’essai fort en gardant les traits comme l’essai prudent.
- Même principe pour les écarts de couleur, afin d’enlever le grain coloré.
- Le curseur d’intensité dose aussi cette limite. À 0 %, rien ne change. Aucun nouveau réglage à l’écran.
- La loupe et l’image appliquée donnent les mêmes pixels, y compris aux limites des tuiles.

### Lot 3 · Un grain régulier autour des étoiles

- Recherche faite, voir les résultats. Intégré.
- Revoir la protection de l’étape 6, qui s’étend trop loin autour des étoiles brillantes. Garder les étoiles et les filaments.
- Ne pas creuser le pied des étoiles : pas d’anneau sombre de plus qu’aujourd’hui.
- Ce lot est séparé : il touche davantage aux détails et peut être refusé sans perdre le lot 2.

### Lot 2 bis · Une courbe indépendante du débruitage (étape 7)

- Recherche faite. La courbe témoin de l’étude du contraste remplace la première règle. Intégrée.
- Les étirements déjà enregistrés ne changent pas.

### Lot 4 · Intégrer et vérifier

Fait pour le moteur HelloPhotons, voir « Ce qui est dans l’application ».

- Si le lot 1 montre le même défaut avec NoiseXTerminator ou GraXpert, appliquer la même limite à leur résultat, avec le même code.
- Nouvelle révision du traitement. Les anciens projets gardent leur ancien calcul et leurs pixels. Un projet fait avec la nouvelle version ne s’ouvrira pas dans la 0.4.0.
- Contrôle dans la vraie fenêtre, réouverture, textes et mini-wiki en français et en anglais.

Si l’étape 6 est passée, il reste nettement plus de points qu’aujourd’hui avec elle (voir les résultats).

## Critères de réussite

À tenir sur **chaque** image, réglage et contrôle, avec les mêmes paramètres partout. Aucune règle propre à un objet.

| Critère | Seuil proposé |
| --- | --- |
| Points noirs, seconde mesure | au moins −90 % sur les images touchées |
| Contraste | entre −2 et +2 % |
| Teinte moyenne | écart inférieur à 2° |
| Trait sombre fin | au moins 80 % conservé |
| Flux et largeur des étoiles | écart inférieur à 2 % |
| Images sans point | aucune dégradation visible |
| Temps de l’étape 6 | au plus 30 % de plus |

Si un critère échoue sur une image de contrôle, on revoit la règle. On n’ajoute pas d’exception pour cette image.

Chaque lot se termine par une planche avant/après à valider. Les lots 2 et 3 s’essaient hors de l’application avant d’y entrer.

## Mesures et scripts

Sur le Mac, hors Git : `target/diagnostics/points-noirs-20270102/`. `planche-lot2.png` montre le résultat des lots 1 et 2, `planche-etoiles-ecartee.png` la piste écartée, `lots-1-2/` les mesures. Pour le lot 2 bis : `planche-lot2bis-1.png` et `-2.png` (réglage), `planche-controle-1.png` et `-2.png` (contrôle), mesures et scripts dans `lot-2bis/`. Pour le lot 3 : `planche-lot3-etoiles.png` (réglage), `planche-lot3-controle.png` (contrôle), mesures et scripts dans `lot-3/`. Pour le contraste : `planche-contraste.png`, `planche-contraste-pied.png` (avec et sans pied de courbe), mesures et scripts dans `contraste/`. La planche du premier plan est `planche-plan.png`, les scripts sont dans `plan/`, la correction retirée dans `correction-retiree.patch`. `planche-validation.png` montre la correction retirée. Pour l’intégration : `integration/`, avec six planches `planche-finale-1.png` à `-6.png` tirées des images exportées.
