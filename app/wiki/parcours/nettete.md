---
rubrique: Parcours
titre: Affiner la netteté
resume: La déconvolution cherche à atténuer le flou de la prise de vue. Les étoiles servent à mesurer le flou et à doser la correction.
mots: [déconvolution, PSF, étoiles, FWHM]
---

Une étoile devrait être ponctuelle à l’échelle de l’image, mais l’optique, l’atmosphère et le suivi l’étalent. On peut comparer des étoiles isolées pour estimer cet étalement, notamment avec la [[FWHM|fwhm]].

La déconvolution utilise ce modèle pour tenter de retrouver les détails. Une correction trop forte peut faire apparaître du bruit et des anneaux autour des étoiles. C’est une étape facultative sur l’image linéaire.

## Dans HelloPhotons

À l’étape **Netteté**, HelloPhotons mesure la largeur des étoiles isolées et s’en sert pour estimer le flou. La méthode de Richardson–Lucy corrige ce flou par petites passes sur la luminance. Le réglage **Force** dose la correction. La protection des étoiles brillantes limite les anneaux autour de leur cœur. Dans la loupe, compare à 100 % un détail de l’objet et les bords d’une étoile brillante.

Avec BlurXTerminator activé, **Corriger les aberrations** apparaît après le recadrage. Le mode **Correct Only** corrige la forme des étoiles selon leur position dans l’image. L’aperçu se calcule à l’entrée dans l’étape, puis le comparateur s’ouvre. Zoome pour regarder les étoiles dans les coins et au centre. **Appliquer la correction optique** réutilise le résultat de l’aperçu. Tu peux ensuite utiliser **Netteté** si les détails de l’objet demandent encore une correction.

## Deux passes avec BlurXTerminator

À l’étape 5, choisis **HelloPhotons** ou **BlurXTerminator**. La correction optique de l’étape 2 ter reste facultative. Avec BlurXTerminator en mode complet, **Netteté des étoiles** affine les étoiles et **Détails de l’objet** renforce les structures comme les filaments d’une nébuleuse. Le moteur estime automatiquement le flou. Commence à 50 % sur chaque curseur et change un seul réglage à la fois.

Clique sur **Prévisualiser BlurXTerminator** pour calculer l’image entière et ouvrir le comparateur. La loupe utilise ce même résultat. Si des anneaux apparaissent autour des étoiles, baisse le premier curseur. Si les filaments deviennent granuleux, baisse le second. Relance l’aperçu après chaque modification. **Appliquer avec BlurXTerminator** conserve le résultat si les réglages sont inchangés.

Tant que la netteté est le dernier traitement, tu peux changer de moteur et remplacer le résultat en repartant de l’image d’avant la netteté. La correction optique déjà validée reste acquise.

[Manuel technique de BlurXTerminator](https://www.rc-astro.com/blurxterminator-technical-manual/)
