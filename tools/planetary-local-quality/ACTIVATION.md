# Condition d’activation — décision du 1 janvier 2027

À la demande d’Arnaud : conserver l’empilement global par défaut et laisser
l’essai multizone volontairement accessible dans les réglages de l’application.

## Seuil retenu

Le multizone pourra devenir le défaut après un gain **strictement supérieur à
5 % de détail fin reproductible**, sans hausse du résidu entre demi-piles.
C’est un seuil produit HelloPhotons, pas une constante issue des articles.

La qualification doit réussir sur **cinq captures indépendantes**, provenant
d’au moins deux séances et comprenant des conditions de turbulence différentes.
Plusieurs extraits d’un même SER, les deux demi-piles et le cas synthétique ne
comptent pas comme captures indépendantes. Les cinq captures sont désignées
avant les essais ; on ne retire pas après coup une capture défavorable. Conserver
les empreintes, paramètres, résultats par capture et les cas qui échouent.
Les trois captures ayant servi à régler le prototype restent des cas de
calibration ; elles ne suffisent pas à cette qualification indépendante.

Sur chacune des cinq captures :

- Même ensemble admissible, mêmes exclusions, fraction de 25 %, dématriçage,
  échelle et cadrage pour le global et le multizone. Pas d’accentuation,
  déconvolution ni correction de contraste dans les mesures.
- Deux groupes d’indices source disjoints, chacun calculant sa propre référence.
  Le classement et le repère global communs sont une limite explicite du
  protocole : ce n’est pas une preuve d’indépendance statistique complète.
- Masques fixés à partir du global, avant de consulter le local : la surface
  centrale éclairée (`surface`) et l’ensemble éclairé érodé (`objet`, anneaux
  compris). Seuil de lumière à 12 % du maximum global, érosion 13 × 13 px,
  surface centrale dans 0,8 rayon. Ce masque est le protocole actuel de
  `compare.py`, à requalifier pour la Lune ou une autre échelle d’échantillonnage.
- Sur **les deux masques**, gain `100 × (D_multizone / D_global − 1) > 5`.
  `D` est la racine de la puissance croisée positive des deux demi-piles après
  différence de gaussiennes σ = 0,6 et 1,4 px, normalisée par la lumière moyenne.
  Une référence nulle, non finie ou un masque insuffisant invalide la mesure.
- Sur les deux masques, ni le résidu fin (`fine.instability`) ni le résidu
  haute fréquence (`grain`) ne doit augmenter. Tolérance numérique relative
  1e-12 seulement. Le résidu comprend bruit ET instabilité du traitement.
- Contrôle visuel des images linéaires et avec une finition identique : pas de
  raccords, faux détails ou déformation nouvelle. Un défaut bloque la bascule,
  même si le chiffre passe. Vérifier aussi les sélections et la couverture.

Le contrôle local P0 ou la meilleure zone isolée ne peut pas valider le seuil.
Un gain de cet indicateur n’est pas un gain de résolution optique de 5 %.

## Comportement de l’application

`Réglages → Empilement → Autoriser les essais multizones (expérimental)` est
**décoché par défaut**, sans migration d’une ancienne option d’alignement.
La préférence locale `hp.planetary.experimentalMultizone` vaut `on` uniquement
sur action volontaire ; absente, invalide ou illisible, elle vaut désactivé.

Ce réglage rend accessible « Essayer le multizone automatique » dans les options
avancées de la comparaison planétaire. Le moteur calcule réellement deux piles
à la fraction choisie, respecte les exclusions et retourne les zones réelles.
Toutes les fenêtres sont visibles, tailles en couleurs, sélection dorée.
L’essai ne modifie ni la sélection courante ni le résultat épinglé à enregistrer.
L’ancien essai d’alignement local reste distinct de la sélection multizone.

**Limite de cette étape : comparaison seulement.** La recette native v1 ne peut
pas enregistrer honnêtement les contributeurs variables par zone. L’essai local
n’est donc pas proposé à l’export ni à la reprise de projet. Le format devra être
étendu et vérifié avant de permettre son emploi comme résultat final. Pas de
remplacement automatique d’une pile ou d’un projet existant au changement du
réglage, ni de bascule parce qu’une seule vidéo dépasse le seuil.

Le changement futur du défaut requiert le bilan de qualification ci-dessus,
la recette enregistrable et une décision explicite de livraison.

## État actuel

Le seuil n’est pas atteint : sur la surface centrale, le placement automatique
mesure −2,07 % sur Jupiter, +1,06 % sur Saturne et −0,83 % sur Mars. Le gain de
+5,03 % dans le témoin local de Saturne ne valide pas la surface utile.
Voir [mesures et méthode](AUTOMATIQUE.md), [sources](RECHERCHE.md) et
[audit documentaire](AUDIT-REFERENCES.md).
