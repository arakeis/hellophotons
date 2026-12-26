# Sur-correction des flats

Spec du 25 décembre 2026, demandée par Arnaud. Elle complète l’étape 2 bis · Retirer les poussières. Étude terminée le même jour. **A, B1 et C sont intégrés**, validés par Arnaud le 26 décembre 2026 et livrés dans la version 0.2.0. B2 n’est pas codé, faute de vraie série pour le vérifier. Voir le [bilan](#bilan-de-lintégration).

Une poussière assombrit l’image. Un flat qui corrige une poussière absente des poses, ou qui corrige trop, laisse la trace inverse : un anneau clair.

## Le calcul

La calibration divise la pose par le flat. Notons D la lumière qu’une poussière laisse passer, par exemple 0,95.

| Situation | Reste dans l’image | Aspect |
| --- | --- | --- |
| Poussière dans les poses, absente du flat | D | ombre |
| Poussière dans le flat, absente des poses | 1 / D | halo clair |
| Poussière déplacée entre les deux | D ici, 1 / D à côté | ombre et halo jumeaux |

En logarithme, 1 / D devient −log D. Le halo est donc l’ombre changée de signe, et la correction est la même multiplication, avec un gain inférieur à 1. ByeByeDonut fonctionne déjà ainsi, avec le signe de chaque zone.

### Quand l’inverse n’est plus exact

Une sur-correction peut aussi venir d’un niveau noir mal retiré. Tout le champ est alors touché, coins compris.

- **Flat dont on a trop retiré le niveau noir** : le défaut reste une multiplication, la même partout. L’inverse convient.
- **Poses qui gardent un niveau noir** : ce niveau est divisé par le flat alors qu’il ne le devrait pas. Le halo dépend de la luminosité de l’objet.

Exemple calculé, avec D = 0,95 et un niveau noir restant égal à 20 % du ciel : le halo vaut 0,87 % sur le ciel, mais 0,33 % sur une nébuleuse trois fois plus lumineuse que lui. Le gain mesuré sur le ciel assombrirait trop la nébuleuse. Le bon remède est de refaire la calibration.

## Ce qui a été mesuré

Trois empilements des mêmes 53 poses de NGC 6960 : sans flat, avec flat aligné (la référence), et avec un flat décalé exprès de (+144, +72) px. L’image des captures d’Arnaud est ce troisième empilement. Les mesures utilisent le détecteur Python, auquel le détecteur Rust a été comparé.

**L’inverse se vérifie.** Ce que le flat décalé ajoute à l’image ressemble aux ombres changées de signe et déplacées : corrélation de 0,86, décalage retrouvé de (+132, +72) px, amplitude de 91 %.

**La recherche traite presque aussi bien les deux signes.** Douze anneaux ajoutés aux mêmes endroits de la référence, en ombre puis en halo :

| Contraste maximal | Ombres trouvées | Halos trouvés |
| --- | ---: | ---: |
| 0,5 % | 5 sur 12 | 3 sur 12 |
| 1 % | 7 sur 12 | 6 sur 12 |
| 2 % | 9 sur 12 | 10 sur 12 |
| 4 % | 11 sur 12 | 12 sur 12 |
| 8 % | 11 sur 12 | 12 sur 12 |

Aucun signe inversé. La référence, sans anneau ajouté, ne donne aucune zone. Un seul champ et douze positions : ces chiffres ne prédisent pas un taux de réussite ailleurs.

**Au bord de l’image, les halos forts sont mal corrigés.** Seules les ombres marquées à la main y ont droit à une correction renforcée, jusqu’à 0,18. Les halos restent à 0,04 par défaut et 0,05 au maximum.

Trois disques coupés par le bord, de 150 à 190 px de rayon :

| Contraste | Reste, ombres | Reste, halos |
| --- | --- | --- |
| 8 % | −0,2 % et −0,8 %, un refus | +4,0 % deux fois, un refus |
| 14 % | −0,8 % et −1,4 %, un refus | +10,0 % trois fois |

Les refus sont des mesures jugées trop peu contrastées. Ils touchent les deux signes, à des endroits différents.

**Un halo jumeau est manqué.** L’ombre en (1782, 935) doit avoir son halo vers (1926, 1007). Il y est, environ 0,8 % plus clair que sur la référence. La recherche ne le propose pas, et une croix posée à cet endroit n’est pas confirmée.

### Les traces visibles sur les captures

| Trace | Constat |
| --- | --- |
| Petit anneau près de l’étoile, vers (1823, 2082) | Même contraste sans flat, avec flat et avec flat décalé, environ +2 %. Il ne vient pas du flat, il ne faut pas le corriger. |
| Disque clair vers (743, 606) | Partie d’un grand couple ombre et halo de 229 px de rayon, voir plus bas. Une croix l’accepte à tort comme petit halo de 66 px. |
| Taches sombres vers (1580, 263) et (1720, 406) | Parties de plusieurs grands couples qui se chevauchent, voir plus bas. |

Les positions sont relevées à l’œil sur les captures.

### Les grands couples entourés par Arnaud

Arnaud a entouré quatre grandes zones que la recherche ne propose pas. Il a raison sur les quatre. L’écart entre l’image et la référence y suit le défaut attendu du flat, avec une corrélation de 0,94 à 0,99. La correction actuelle n’y change rien.

Ce sont des couples ombre et halo, avec **le même décalage que le point 4** et à peu près le même rayon. Ils sont trois à sept fois moins contrastés, et ceux du haut et du bas à droite se chevauchent.

Deux méthodes essayées, sans modifier l’application :

- **Depuis le point 4** : chercher dans l’image le même couple, avec un contraste libre.
- **Depuis le flat** : le master flat contient ces anneaux, sans la nébuleuse. On cherche le décalage qui explique le mieux l’image, puis on corrige avec la forme lue dans le flat.

Écart restant à la référence, en écart-type :

| Zone | Avant | Depuis le point 4 | Depuis le flat |
| --- | ---: | ---: | ---: |
| Haut gauche | 0,27 % | **0,11 %** | 0,17 % |
| Haut | 0,32 % | non trouvée | **0,14 %** |
| Bas gauche | 0,17 % | 0,12 % | **0,10 %** |
| Bas droite | 0,30 % | non trouvée | **0,17 %** |
| Point 4 | 0,83 % | **0,19 %** | 0,37 % |

- Depuis le point 4, un seuil de ressemblance de 0,45 retient trois couples : le point 4, en haut à gauche et en bas à gauche. La référence ne dépasse pas 0,37. En haut et en bas à droite, la texture de la nébuleuse est presque aussi forte que les anneaux.
- Depuis le flat, le décalage est retrouvé sans aide, (+132, +72) px. Sur la référence, la corrélation tombe de 0,34 à 0,009 : rien à corriger.
- Aujourd’hui, la recherche des couples exige un contraste d’au moins 0,6 %. Celui du haut à gauche vaut environ 0,5 %, celui du bas à gauche 0,3 %.

Réserve importante : le défaut a été simulé en décalant le flat entier. La méthode « depuis le flat » y est donc favorisée. Sur une vraie série, certaines poussières bougent et d’autres non.

## Ce que je propose

### A · Même force pour les deux signes au bord

- Un halo marqué à la main et coupé par le bord suit la même mesure que l’ombre, en signe opposé, avec le même plafond de 0,18.
- Mêmes garde-fous : rayon d’au moins 60 px, contraste d’au moins 6 % dans chaque canal, canaux cohérents, canal le moins touché comme limite commune.
- Hors du bord, rien ne change.

### B1 · Chercher les autres couples depuis un couple sûr

- Dès qu’un couple est trouvé, chercher ailleurs le même décalage et le même rayon, avec un contraste plus faible.
- Quand deux petits couples donnent le même décalage, chercher aussi le jumeau de chaque autre ombre.
- Les nouveaux points arrivent dans la liste **décochés**, à vérifier.
- Sans couple sûr, ne rien chercher de plus. Un retournement au méridien ou une rotation de la caméra reste hors de ce lot.

### B2 · Lire les anneaux dans le flat

- Seulement si l’image vient d’un empilement de HelloPhotons et que son master flat est encore disponible.
- Le flat donne la position, la forme et le décalage. L’image confirme chaque anneau séparément, puisque toutes les poussières ne bougent pas forcément.
- Il faut conserver le lien vers le flat et sa position dans l’image empilée.
- À essayer sur une vraie série avant de coder.

### C · Sur-correction de tout le champ

- Ne pas la corriger anneau par anneau. Conseiller de vérifier les darks, bias et dark-flats, puis d’empiler de nouveau.
- L’empilement signale déjà les flats et les poses sans niveau noir retiré. Le mini-wiki explique le lien avec les halos clairs.
- Pas de détection automatique pour l’instant. J’ai essayé de comparer l’image au master flat : la mesure évolue dans le bon sens, mais la référence donne 0,20 au lieu de 0, et l’empilement sans flat 0,66 au lieu de 1. Les nébuleuses la faussent trop pour en tirer une alerte fiable.

### Ce qui ne change pas

- Le format reste `dust.v1` et les projets existants gardent leurs pixels.
- Une version antérieure de HelloPhotons refusera un projet qui contient un halo renforcé au-delà de 0,05. À signaler à la livraison.
- Les anneaux autour des étoiles restent à écarter. Un flat ne les crée pas.

## Critères de réussite

1. Mêmes pixels qu’avant pour les sélections enregistrées dans les projets du Mac.
2. Disques clairs du tableau « bord », quand la mesure est acceptée : reste inférieur à 1,5 %, comme pour les ombres.
3. NGC 6960 avec flat décalé : le jumeau de (1782, 935) et les grands couples en haut à gauche et en bas à gauche sont proposés, décochés. Leur correction rapproche l’image de la référence.
4. NGC 6960 avec flat aligné et sans flat : aucun jumeau ni couple proposé.
5. L’anneau près de l’étoile, vers (1823, 2082), n’est jamais proposé d’office.
6. PNG et FITS identiques avant et après réouverture.

## Bilan de l’intégration

| Critère | Résultat |
| --- | --- |
| 1 · Projets existants | Un projet NGC 6960 du lot 6 rouvert dans l’application : deux PNG et deux FITS identiques à l’octet près. |
| 2 · Halo au bord | Vérifié sur une image de synthèse : même mesure et même plafond que l’ombre. La correction garde volontairement 10 % de marge, pour les deux signes. |
| 3 · NGC 6960, flat décalé | Le jumeau de (1782, 935) et les deux grands couples de gauche sont proposés, décochés. |
| 4 · Flat aligné et sans flat | Aucune suggestion. |
| 5 · Anneau près de l’étoile | Jamais proposé. |
| 6 · Réouverture | PNG et FITS identiques, avec les trois suggestions cochées. |

Écart restant à la référence, une fois les suggestions cochées :

| Suggestion | Avant | Après |
| --- | ---: | ---: |
| Grand couple, haut gauche | 0,254 % | 0,116 % |
| Grand couple, bas gauche | 0,163 % | 0,126 % |
| Halo jumeau, (1926, 1010) | 0,293 % | 0,141 % |

**Autres images.** Seize autres images du Mac, dont M 8, M 31, M 33, M 51, NGC 7000, NGC 7023, IC 443, IC 1805 et IC 5070 : aucune suggestion ajoutée. L’une contient 58 anneaux détectés.

**À savoir**

- « Tout cocher » laisse les suggestions décochées. Elles se vérifient une par une.
- Une suggestion jamais cochée ne part pas dans le partage : personne ne l’a jugée.
- Avec les trois suggestions de NGC 6960 cochées, la sélection dépasse la taille acceptée par le partage. L’application l’indique et la correction reste appliquée.
- Les deux grands couples de droite restent à marquer ou à laisser : la nébuleuse y est presque aussi contrastée que les anneaux.
- La marge entre un vrai jumeau et une ressemblance fortuite reste étroite : 0,44 pour celui de NGC 6960, avec un seuil à 0,38. C’est pour cela que les suggestions arrivent décochées.

**Pourquoi B2 attend.** Aucune des seize autres images ne contient de couple ombre et halo. Le seul exemple est notre flat décalé exprès, qui favorise la méthode. Il faut une vraie série, avec son master flat, où une poussière a bougé entre les poses et les flats.

## Limites

Le décalage du flat est simulé. Il manque une vraie série où une poussière a bougé, et une vraie série dont le niveau noir est mal retiré.

Les scripts des mesures sont gardés sur le Mac dans `target/diagnostics/sur-correction`. Ils se lancent depuis `tools/dust-lab`.
