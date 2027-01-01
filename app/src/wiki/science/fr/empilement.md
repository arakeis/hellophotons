### Garder les étoiles au même endroit

Les étoiles dessinent un motif reconnaissable d’une photo à l’autre. On déplace et on tourne chaque photo pour que ces motifs coïncident. On appelle cette opération le **recalage**.

#### Laisser le hasard se compenser

À un endroit fixe du ciel, une mesure peut être un peu trop claire, la suivante un peu trop sombre. Leur moyenne se rapproche du signal commun. Une trace de satellite demande un autre traitement, car son éclat peut fausser cette moyenne.

---

### Le bruit de la moyenne

Avec N poses de même qualité, un bruit indépendant d’une pose à l’autre et un poids égal pour chaque pose, l’écart typique du bruit diminue selon cette relation.

```math
\sigma_m=\frac{\sigma}{\sqrt N}
```

Quatre poses divisent le bruit par deux, seize par quatre. Un motif fixe qui revient à la même place peut survivre à la moyenne. La comparaison de l’Iris illustre le résultat réel, sans supposer que les 148 poses sont idéales.

---

### Reconnaître le champ

HelloPhotons compare des paires d’étoiles et regroupe les déplacements, rotations et changements d’échelle concordants. Les trois photos du premier chapitre étaient déjà recalées. On les a écartées pour rendre le geste visible.

#### Écarter les valeurs aberrantes

Le rejet automatique tient compte du bruit des poses, de leur nombre et du voisinage des étoiles. La petite démonstration calcule une simple moyenne des aperçus disponibles à chaque endroit. Le comparateur de l’Iris montre le véritable empilement du moteur.

---

### Articles et documentation

#### Beroiz, Cabral & Sanchez · 2020

[Astroalign](https://arxiv.org/abs/1909.02946)

Une autre méthode de recalage par motifs d’étoiles, à comparer avec les paires de HelloPhotons.

#### Gruen, Seitz & Bernstein · 2014

[Robust image artifact removal in SWarp](https://arxiv.org/abs/1401.4169)

Le rejet avant la moyenne pour limiter les traces et les défauts passagers.

#### Zackay & Ofek · 2017

[How to coadd images? I](https://arxiv.org/abs/1512.06872)

Le choix des poids pour la détection et la photométrie. Les règles du moteur sont propres à HelloPhotons.
