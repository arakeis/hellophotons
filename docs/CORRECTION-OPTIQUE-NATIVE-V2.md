# Correction optique V2 sans IA · 21 décembre 2026

À l’étape 2 bis, choisir **HelloPhotons** puis **Prévisualiser**. Le panneau indique combien d’étoiles ont servi de références et combien de profils isolés ont été affinés. Les deux populations peuvent se recouper. La recette `optics.integrated.v2` conserve ces nombres. Les anciens projets gardent les pixels déjà appliqués. La présélection de BlurXTerminator lorsqu’il est disponible et la netteté de l’étape 5 restent inchangées.

## Étoiles du zoom de NGC 6960

Les 18 positions des captures ont été retrouvées dans le FITS de 5 577 × 5 549 par correspondance des pics, puis gardées fixes. Chaque rendu utilise l’étirement d’écran de l’original. La mesure compte les pixels dépassant la mi-hauteur entre le ciel local et le pic dans un disque de rayon 4 px. Le ciel est la médiane de la couronne entre 4 et 5 px. Le diamètre du disque de même aire vaut 2 √(aire / π). Les valeurs sont discrètes et exprimées en pixels à 100 %. Cette mesure d’apparence dépend de l’étirement et de l’échantillonnage.

| Médiane | Original | HP V1 | HP V2 | BXT Correct Only |
|---|---:|---:|---:|---:|
| Diamètre apparent, px | 4,51 | 4,51 | 4,22 | 4,22 |

Face à la V1, 14 étoiles sont plus fines et 4 ont le même diamètre. Face à BXT, 8 sont plus fines, 7 ont le même diamètre et 3 sont plus larges. L’égalité des médianes sur cette zone ne garantit aucune équivalence globale.

## Vérification sur les FITS complets

Même [protocole de photométrie que la V1](CORRECTION-OPTIQUE-NATIVE.md), 256 positions fixes par champ, sans étirement. Sur le M1 Pro, les deux versions natives ont été alternées, avec un échauffement puis cinq mesures chacune. Pour BXT, un passage de la chaîne RC Astro 2.7.0 par champ, transferts et protections compris. Les temps ne couvrent ni la lecture du FITS ni l’affichage.

| Champ | Ellipticité V1 / V2 / BXT | Écart rouge-bleu V1 / V2 / BXT en px | Asymétrie V1 / V2 / BXT | V1 / V2 en ms | BXT en s |
|---|---|---|---|---:|---:|
| NGC 6960 | 0,0333 / 0,0309 / 0,0322 | 0,078 / 0,069 / 0,128 | 0,1192 / 0,0929 / 0,0827 | 170 / 228 | 69,57 |
| M8 | 0,0317 / 0,0306 / 0,0396 | 0,077 / 0,069 / 0,166 | 0,0551 / 0,0444 / 0,0851 | 37 / 47 | 20,53 |
| NGC 7000 | 0,0169 / 0,0166 / 0,0228 | 0,066 / 0,062 / 0,139 | 0,0382 / 0,0320 / 0,0636 | 44 / 54 | 19,24 |
| Sh2-108 | 0,0185 / 0,0176 / 0,0261 | 0,049 / 0,043 / 0,123 | 0,0526 / 0,0376 / 0,0721 | 40 / 48 | 21,25 |

L’asymétrie mesure la norme du moment radial centré d’ordre trois, divisée par le moment radial d’ordre deux élevé à la puissance 3/2. Les trois indicateurs diminuent lorsque le défaut mesuré diminue. Le bruit, le ciel et les voisins influencent aussi l’asymétrie. Sur des étoiles artificielles avec une traînée dans deux directions opposées, une mesure indépendante de l’asymétrie projetée sur l’axe passe de 0,4215 à 0,2989.

Sur NGC 6960, le rayon quadratique relatif médian vaut 0,9995 avec la V1, 0,9346 avec la V2 et 0,8531 avec BXT. Le pic médian relatif atteint respectivement 1,00, 1,29 et 1,81. BXT concentre davantage le profil global. La variation absolue médiane du flux dans le disque de rayon 5 px atteint respectivement 0,033 %, 0,033 % et 4,482 %. Une variation en ouverture fixe ne suffit pas à démontrer une perte de lumière.

Dans la couronne de 2 à 5 pixels autour des 1 024 étoiles, aucun échantillon de canal abaissé par rapport à la V1 ne descend sous le ciel médian de la source estimé à partir de 7 pixels. Ce test ne couvre ni les liserés restant au-dessus du ciel ni les traitements ultérieurs.

## Principes de calcul

- Conserver le modèle spatial de la V1 sur les quatre pics les plus brillants par case et examiner jusqu’à huit candidats pour la correction des profils. Calculer le moment radial pondéré dans la même boucle que la covariance. Agréger sa direction par médiane robuste aux nœuds de la grille.
- Après recalage, limiter la nouvelle passe aux profils isolés bien mesurés dans les zones présentant une déformation cohérente. Écarter les fenêtres qui se chevauchent, les pics secondaires détectés, les cœurs trop brillants et les zones masquées. Une simple translation chromatique ne déclenche pas la concentration.
- Sur 9 × 9 pixels, combiner une pondération radiale décroissante et un terme directionnel qui change de signe entre le cœur et les ailes. Avec un signal faible, donner davantage de poids à la direction du champ. Seul l’excès au-dessus du ciel augmenté de deux fois le bruit estimé participe au transfert.
- Soustraire la moyenne des poids pondérée par cet excès, par canal. La somme des variations de la seconde passe est ainsi nulle aux arrondis près. Un gain commun limite la diminution à 68 % et l’augmentation à 45 % de l’excès admissible. L’effet décroît en bordure de fenêtre.
- Calculer en parallèle par lots de 2 048 fenêtres puis écrire les variations sur des zones disjointes. Aucune copie supplémentaire de l’image entière. Les profils saturés, les grands halos et les aberrations complexes restent des limites.

## Reproduire le zoom

Sur le fichier de NGC 6960 sans recadrage, depuis la racine du dépôt, avec la variable FITS définie et les positions comptées depuis zéro. Pour BXT, ajouter `--bxt` avant `--points`.

```sh
cargo run --locked --release -p hellophotons --example optics_benchmark -- "$FITS" --points \
  3321,2059 3358,2080 3306,2070 3286,2072 3296,2073 3299,2087 \
  3316,2102 3377,2102 3273,2104 3283,2105 3240,2117 3281,2126 \
  3349,2130 3320,2140 3333,2145 3313,2157 3377,2168 3237,2096
```

Le test natif sur NGC 6960 compte 34 308 références et 24 053 profils affinés. L’aperçu prend 447 ms hors compilation et 950 ms sous charge. La comparaison avant/après sur 512 × 512 pixels est identique octet par octet après application et réouverture. Rapports locaux dans `target/diagnostics/optics-v2/`.
