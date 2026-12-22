# Analyse expérimentale de PSF locale

Outil indépendant du moteur de correction de HelloPhotons. Il estime des profils
stellaires RVB à partir de plusieurs étoiles et mesure leur capacité à prédire
d'autres étoiles. Il ne modifie aucun pixel source et ne produit pas une image
déconvoluée. Aucune équivalence avec BlurXTerminator n'est revendiquée.

## Reproduction

Python 3, NumPy et SciPy sont nécessaires (versions du contrôle dans
`requirements.txt`). Le dossier de sortie doit être nouveau : les résultats
existants ne sont jamais écrasés.

```sh
python3 -m venv .venv-psf
.venv-psf/bin/pip install -r tools/psf-local/requirements.txt
.venv-psf/bin/python tools/psf-local/analyze.py /chemin/M_51.fits /nouveau/dossier \
  --target 2589,683 --target 2714,803 --target 2927,798
```

Les coordonnées sont celles des pixels du FITS original, depuis zéro. Les cibles
acceptées sont toujours réservées au contrôle. Vérifier `targetsHeldout` : une
cible rejetée ne fait pas partie des mesures. L'outil accepte seulement un HDU
primaire FITS flottant BITPIX -32/-64, mono ou RVB planaire, dont les intensités
sont normalisées autour de [0,1]. Le seuil .995 sert à exclure les pixels proches
de la saturation ; il n'est pas adapté à des comptes ADU bruts.

## Protocole fixé avant la comparaison finale

- Détection dans le canal vert, au plus 300 candidats, distance minimale 38 px.
- Fond incliné robuste dans une couronne de rayon 16–20 px ; exclusion des
  pixels invalides/saturés et des profils trop faibles ou mal décrits.
- Découpes de 41 × 41 px alignées sur le centroïde vert. Les décalages entre
  canaux sont conservés. Normalisation par le flux signé dans un rayon de 12 px.
- Une étoile sur quatre, plus les cibles explicites, est réservée. Les centres
  d'apprentissage et de contrôle sont enregistrés pour vérifier leur séparation.
- Comparaison de quatre modèles : gaussienne circulaire globale, gaussienne
  elliptique globale, profil empirique global et profil empirique local utilisant
  les 16 références les plus proches. Tous sont estimés sur l'apprentissage seul.
- Pondération locale par distance et bruit, poids plafonnés pour limiter la
  domination d'une étoile, rejet des pixels contaminés, faible lissage .45 px.
- Sur le contrôle, seuls translation commune RVB, amplitude et fond sont ajustés.
  La forme du noyau prédit n'est pas ajustée à l'étoile de contrôle.
- Erreur RMS divisée par le bruit mesuré, évaluée jusqu'au rayon 14 px, avec
  scores distincts cœur ≤8 px et ailes 8–14 px. Plus petit est meilleur. Ce score
  n'est pas un chi-deux réduit : interpolation et lissage corrèlent les pixels.
- Intervalle bootstrap apparié : 2 000 tirages d'étoiles entières (RVB ensemble),
  graine 20261221. Il décrit l'échantillon retenu, pas l'incertitude systématique
  du modèle ni celle de tous les champs astronomiques.

Le modèle est une PSF empirique échantillonnée, pas une reconstruction ePSF
suréchantillonnée avec réponse du pixel séparée. Le concept public de combinaison
multi-étoiles est documenté notamment dans [Photutils](https://docs.astropy.org/en/stable/)
et [EPSFBuilder](https://photutils.readthedocs.io/en/stable/api/photutils.psf.EPSFBuilder.html).
Implémentation indépendante ; aucun code tiers de ces projets n'a été repris.

## Contrôle synthétique et limites

```sh
.venv-psf/bin/python tools/psf-local/synthetic.py /nouveau/synthetic.fits
.venv-psf/bin/python tools/psf-local/analyze.py /nouveau/synthetic.fits /nouveau/resultat
```

Le générateur utilise des étoiles à forme, décalages chromatiques et aile
asymétrique connus, variant dans le champ. Il écrit aussi la vérité en NPZ.
Le contrôle du 21/12/2026 améliore la médiane mais présente encore de grosses
erreurs dans certains secteurs ; il ne valide pas une reconstruction universelle.

Limites explicites : sélection favorisant les profils assez propres ; étoiles
très allongées rejetées ; contamination diffuse possible ; centroïdes et fond
estimés sur les étoiles de contrôle ; ailes au-delà de 16 px forcées à zéro ;
voisinage parfois large et unilatéral en bord de champ. Les découpes extérieures
peuvent se chevaucher légèrement, mais les disques évalués de rayon 14 px sont
séparés pour les candidats détectés. Une cible forcée peut contourner la distance
minimale ; l'utilisateur doit vérifier les centres dans le rapport. L'apprentissage
et le contrôle partagent le même ciel et ne remplacent pas un corpus indépendant.

Résultats M51 et réserves : [rapport](../../docs/ANALYSE-PSF-LOCALE-M51.md).
