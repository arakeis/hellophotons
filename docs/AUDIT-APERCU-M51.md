# M51 : vérifier l’aperçu sur les étoiles réellement affichées

Le 21 décembre 2026, trois nouvelles captures montrent que BXT agit beaucoup plus que HelloPhotons sur une autre zone de M51. Ce constat est confirmé. Les chiffres précédents de la V3 provenaient de deux étoiles différentes, au centre du FITS ; ils ne décrivent pas cette nouvelle zone et ne doivent pas servir à suggérer une proximité globale avec BXT.

## Reproduction ciblée

La sauvegarde de secours a été lue sans modification de la session utilisateur. Elle fournit le recadrage exact : origine (339, 72), taille 2 663 × 2 721, sans rotation ni miroir. Les tables d’éclaircissement enregistrées ont été réutilisées. Le moteur courant retrouve exactement les compteurs affichés : échelle 3, 182 références, 20 profils affinés.

Les étoiles des captures sont autour des positions source (2 589, 683), (2 714, 803) et (2 927, 798). Ces centres sont approximatifs ; ils servent à identifier les mêmes objets dans les rendus. La position et le zoom de la sauvegarde, légèrement postérieurs aux captures, ont été rapprochés du cadrage par les positions stellaires. Le diagnostic utilise les mêmes fonctions de calcul, pyramides et rendu que l’application.

## Mesure sur les captures fournies

Les deux premières captures gardent la même vue. Dans la première, les deux étoiles à gauche du séparateur montrent la source ; dans la deuxième, elles montrent HP. La troisième montre BXT. Sur une région stable déjà du côté HP dans les deux premières captures, les pixels sont identiques, ce qui vérifie l’alignement.

Mesure dans chaque capture : carré de 65 × 65 pixels autour de l’étoile, luminance moyenne RVB, ciel médian dans une couronne de rayon 25 à 32 pixels, seuil à mi-hauteur entre le ciel et le pic dans les 10 pixels centraux, aire dans un rayon de 25 pixels, puis diamètre du disque équivalent. Les unités sont celles des captures, pas celles du FITS. Les seuils à 25 % et 75 % confirment la même différence qualitative.

| Étoile de la capture | Source | HP V3 | BXT Correct Only |
|---|---:|---:|---:|
| Haute, vers (514, 420) | 31,70 px | 31,55 px | 21,50 px |
| Basse à gauche, vers (910, 800) | 26,15 px | 25,90 px | 16,70 px |

HP réduit ainsi ce diamètre d’environ 0,4 % et 0,9 %, BXT d’environ 32 % et 36 %. Ce sont des estimations d’apparence sur les captures au même zoom, pas une mesure photométrique de la PSF linéaire.

## Calcul ou affichage ?

La différence est déjà présente dans les pixels rendus depuis le calcul natif. La reconstruction avec le recadrage et la courbe enregistrés montre le même effet natif minime et le même effet BXT beaucoup plus marqué. Après rapprochement du cadrage et interpolation de la texture de détail, les variations source→HP calculées et capturées sont corrélées à environ 0,90 dans la région de contrôle. Leur amplitude moyenne absolue est d’environ 0,06 niveau sur 255 dans les deux cas. Cette reconstruction ne constitue pas un contrôle pixel à pixel de tout le framebuffer, mais ne montre pas de résultat natif fort masqué par l’aperçu.

L’instrumentation du moteur confirme que ces trois étoiles ne reçoivent pas la seconde passe de profils. Aux échelles 2 et 3, le contrôle des pics secondaires les écarte dans un canal couleur. La condition actuelle accepte comme candidat voisin un simple maximum local dépassant 10 % du pic principal, sans minimum de contraste exprimé en bruit local. Les 20 profils affinés affichés correspondent à d’autres étoiles du champ. Le nombre de références ne mesure pas l’amélioration visible de toutes les étoiles.

## Essai séparé, non installé

Une copie de diagnostic ajoute un minimum de cinq fois le bruit local au critère de pic secondaire. Elle corrige davantage de profils mais reste nettement moins efficace que BXT sur cette zone ; une autre étoile reste limitée par le signal d’un canal. Cet essai ne justifie donc pas d’annoncer un résultat comparable ni une résolution complète. Aucun changement de moteur ni nouvelle installation n’a été effectué pendant cet audit.

Les scripts, captures de contrôle, tables d’éclaircissement et journaux se trouvent dans `target/diagnostics/optics-preview-audit/`. Les projets, la sauvegarde de secours et la session utilisateur sont conservés.
