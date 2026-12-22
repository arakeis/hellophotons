# Correction optique sans IA · 21 décembre 2026

Ce document décrit la V1. La [V2 installée](CORRECTION-OPTIQUE-NATIVE-V2.md) ajoute une correction des profils isolés.

À l’étape 2 bis, après avoir validé ou passé le recadrage, choisir **HelloPhotons**, puis **Prévisualiser**. À 100 %, déplacer le séparateur sur les mêmes étoiles au centre et vers les coins. Appliquer garde le calcul de l’aperçu. Chaque moteur retrouve son propre résultat pour la même source en mémoire. Le projet enregistre les pixels appliqués et la recette `optics.integrated.v1`.

Si BlurXTerminator est disponible, il reste sélectionné par défaut à la première visite. Sans lui, la correction native est accessible. La netteté de l’étape 5 reste un traitement distinct.

## Ce que le moteur peut corriger

Les étoiles ponctuelles renseignent sur la façon dont l’optique étale la lumière. Une déformation régulière peut changer d’orientation dans le champ. Le moteur estime cet allongement local et le décalage des canaux couleur. Il tente de ramener les canaux vers leur centre moyen. Il conserve la largeur moyenne autant que possible.

Cette première version ne modélise pas les queues de coma complexes, les aigrettes ou les grands halos. Elle ne reconstitue pas les cœurs saturés. Des zones contenant trop peu d’étoiles, un décalage important ou des changements brusques aux raccords d’une mosaïque peuvent garder des défauts. La correction s’applique aussi aux structures contrastées de la nébuleuse. Les indicateurs stellaires ne suffisent donc pas à juger toute l’image.

## Calcul et coût

1. Dans chaque case de 48 × 48 pixels, conserver au plus quatre pics sur le vert ou sur l’unique canal. Mesurer un ciel local, vérifier le contraste, la saturation, le voisinage et la largeur. Garder les références suffisamment fiables par canal.
2. Mesurer le centre et la covariance sur 11 × 11 pixels en deux passes pondérées. Pour un profil gaussien, la fenêtre de variance 4 ajoute une précision de 1/4 sur chaque axe. On la retire par inversion analytique de la matrice 2 × 2. C’est une approximation pour une étoile réelle.
3. Aux nœuds espacés de 256 pixels, agréger les coefficients par médiane dans un voisinage de ±256 pixels. Il faut au moins huit références. Atténuer les écarts peu significatifs à partir de la dispersion médiane, puis plafonner l’amplitude. Un nœud sans mesure fiable contribue une correction nulle.
4. Si les moments centrés sont A, B, C pour x², y² et xy, le terme de forme idéal vaut (B − A) × (Ixx − Iyy) / 4 − C × Ixy. La trace de cette correction est nulle. Un facteur empirique de 1,07 compense une partie de l’atténuation. Ajouter les termes de translation jusqu’au deuxième ordre en partageant les mêmes dérivées. Le calcul utilise un voisinage de 3 × 3 pixels.
5. Le gain s’annule sous quatre fois le bruit estimé et atteint sa valeur complète à douze fois ce bruit. Le résultat reste entre les extrêmes locaux du centre et de ses quatre voisins directs. Protection des bords, des zéros de mosaïque et des pixels saturés. Ces bornes réduisent le risque d’anneaux et peuvent modifier légèrement le flux.

Les poids gaussiens sont séparables. Un index spatial évite de relire toutes les étoiles à chaque nœud. Les coefficients verticaux sont interpolés une seule fois par extrémité de segment et par ligne. Les lignes sont calculées en parallèle, sans image de luminance intermédiaire, sans transformation de Fourier et sans processus externe.

## Protocole comparatif

Apple M1 Pro. Quatre FITS linéaires complets en couleur. Même fichier avant les deux corrections, sans gradient, étirement ou netteté supplémentaire. BlurXTerminator lancé via RC Astro 2.7.0, Correct Only, recouvrement 50 %, marge réfléchie 64 px retirée, protection du fond HelloPhotons activée. La mesure inclut le lancement, les transferts XISF et ces protections pour BXT. Elle exclut la lecture initiale du FITS, la sélection des étoiles de contrôle, le rendu et la sauvegarde. Un passage BXT par champ. Pour le moteur natif, médiane de cinq passages après échauffement, hors cache d’aperçu.

Le banc de mesure sélectionne sur la source 256 étoiles brillantes, isolées, non saturées, puis mesure les mêmes positions dans chaque résultat. Il utilise un disque fixe de rayon 5 pixels et le fond médian local à partir de 7 pixels dans un carré de 17 × 17. Ce détecteur est distinct de celui du traitement, mais certaines étoiles peuvent aussi contribuer au modèle. Ce corpus n’est pas un échantillon de validation à l’aveugle.

L’ellipticité est la différence des deux variances principales divisée par leur somme. Zéro correspond à une étoile ronde. Le décalage rouge-bleu est la distance entre leurs centres de lumière. Le rayon est la racine de la moyenne des deux variances, distinct de la FWHM. La variation de flux est mesurée en valeur absolue dans l’ouverture fixe. Elle peut traduire une redistribution de lumière et ne démontre pas à elle seule une perte photométrique.

## Résultats

Sur 1 024 étoiles de contrôle, le moteur natif obtient une ellipticité médiane plus faible sur trois champs sur quatre. BXT conserve un léger avantage sur NGC 6960. Le décalage rouge-bleu médian est plus faible avec HelloPhotons sur chacun des quatre champs.

| Champ | Ellipticité initiale | HelloPhotons | BXT | Temps HP | Temps BXT |
|---|---:|---:|---:|---:|---:|
| NGC 6960 | 0,0663 | 0,0333 | 0,0322 | 191,4 ms | 68,42 s |
| M8 | 0,0607 | 0,0317 | 0,0396 | 37,7 ms | 19,77 s |
| NGC 7000 | 0,0402 | 0,0169 | 0,0228 | 42,2 ms | 18,96 s |
| Sh2-108 | 0,0428 | 0,0185 | 0,0261 | 48,7 ms | 18,93 s |

| Champ | Rouge-bleu initial (px) | HP (px) | BXT (px) | Variation de flux HP | Variation de flux BXT |
|---|---:|---:|---:|---:|---:|
| NGC 6960 | 0,316 | 0,078 | 0,128 | 0,033 % | 4,482 % |
| M8 | 0,291 | 0,077 | 0,166 | 0,032 % | 1,591 % |
| NGC 7000 | 0,326 | 0,066 | 0,139 | 0,027 % | 2,379 % |
| Sh2-108 | 0,332 | 0,049 | 0,123 | 0,043 % | 1,930 % |

Sur NGC 6960 le rayon médian relatif reste à 0,9995 avec HelloPhotons et descend à 0,8531 avec BXT. Les étoiles peuvent donc sembler plus fines avec BXT. Le 90ᵉ centile d’ellipticité est de 0,1232 au départ, 0,0711 avec HelloPhotons et 0,0629 avec BXT. Déplacement médian du centre de lumière de 0,0272 px pour HP et de 0,1541 px pour BXT. Ces mesures décrivent les sorties des deux chaînes, sans référence optique absolue.

Une seconde série alterne prototype et moteur final, cinq passages chronométrés de chaque version. Sur NGC 6960 les médianes passent de 253 à 237 ms, sur M8 de 56 à 48 ms, sur NGC 7000 de 51 à 54 ms et sur Sh2-108 de 82 à 62 ms. La vitesse dépend de la charge du Mac. Le gain interne varie selon le champ. Les écarts avec le CLI ne mesurent pas la seule vitesse des formules.

Le test natif sur la mosaïque complète a mesuré 459 ms entre la demande d’aperçu et le retour de la commande d’interface, rendu inclus. 34 308 étoiles de référence, 529 nœuds actifs. Sur une zone centrale de 512 × 512 pixels à 100 %, les deux rendus correspondent octet par octet après application puis réouverture du projet. Les tests synthétiques contrôlent cinq orientations, une inversion d’orientation dans le champ, des décalages de couleur, les masques et les bords, le refus sur ciel vide ou déjà rond et l’annulation.

## Reproduction

Depuis la racine du dépôt, sur un fichier local, lancer ces deux commandes. Seule la seconde nécessite une installation active de BlurXTerminator.

```sh
cargo run --locked --release -p hellophotons --example optics_benchmark -- "$FITS"
cargo run --locked --release -p hellophotons --example optics_benchmark -- "$FITS" --bxt
```

Les paires de valeurs affichées représentent la médiane et le 90ᵉ centile. La différence médiane entre pixels adjacents du premier canal est un indicateur grossier du grain, sensible aussi au signal.

## Publications consultées

- [Hughes, DeForest et Seaton, Coma Off It](https://arxiv.org/abs/2212.02594) pour la variation spatiale du profil et le principe de correction locale.
- [Bernstein et Jarvis, Shapes and Shears, Stars and Smears](https://iopscience.iop.org/article/10.1086/338085) pour les moments de forme et la correction des anisotropies.
- [Hirata et Seljak, Shear calibration biases in weak-lensing surveys](https://academic.oup.com/mnras/article/343/2/459/1040261) pour les limites de la circularisation et les profils non gaussiens.

Implémentation indépendante. Aucun code externe consulté. Le logiciel tiers a uniquement fourni ses résultats via son interface en ligne de commande.
