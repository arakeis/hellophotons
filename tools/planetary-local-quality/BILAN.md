# Bilan du prototype — 1 janvier 2027

Worktree `HelloPhotons-local-quality`, branche `experiment/local-quality-stacking`, base `4456909`.

## Actualisation : placement automatique et accès volontaire

Le placement adaptatif choisit désormais tailles, positions et nombre en 1 à 3 ms
sur ces trois captures (référence déjà calculée). Il ne franchit pas le seuil :
détail central Jupiter −2,07 %, Saturne +1,06 %, Mars −0,83 %. Sur tout l’objet
éclairé : −2,06 %, +4,28 % et +0,86 %. Voir [l’essai auto](AUTOMATIQUE.md).

Décision du 01/01 : [plus de 5 % sur cinq captures indépendantes](ACTIVATION.md),
sans hausse du résidu. Le global reste le défaut. Un réglage de l’application
décoché donne accès à une comparaison expérimentale réelle, avec exclusions
respectées et tous les contours. La recette multizone n’est pas encore proposée
comme résultat enregistrable. Installation inchangée.

## Bilan initial des grilles fixes

Le mécanisme fonctionne, mais ces trois extraits ne montrent pas de gain de détail fin systématique. Des gains localisés apparaissent sur les témoins P0 de Saturne et Mars. Ils ne constituent pas une preuve de nouvelle résolution astrophysique. Le mélange de tailles ne domine pas les autres configurations. Ne pas activer ce prototype par défaut dans l’application.

Les valeurs suivantes concernent sélection **et** alignement locaux, par rapport au global, à 25 % d’images retenues. Le détail est un signal commun à deux demi-piles ; le résidu contient bruit et instabilité.

| Configuration | Vidéo | Zones actives | Détail central | Détail témoin P0 | Résidu central |
|---|---|---:|---:|---:|---:|
| 40 px / pas 32 | JUP | 87 | -2.01 % | -1.16 % | -9.80 % |
| 40 px / pas 32 | SAT | 51 | +0.70 % | +5.54 % | -11.22 % |
| 40 px / pas 32 | MARS | 20 | -0.64 % | +5.02 % | -16.91 % |
| 40 px / pas 48 | JUP | 40 | -3.46 % | -0.57 % | -12.08 % |
| 40 px / pas 48 | SAT | 21 | -1.92 % | +3.57 % | -12.31 % |
| 40 px / pas 48 | MARS | 8 | -1.77 % | +2.64 % | -18.51 % |
| 64 px / pas 48 | JUP | 40 | -1.90 % | +0.38 % | -7.17 % |
| 64 px / pas 48 | SAT | 21 | -0.10 % | +5.16 % | -8.47 % |
| 64 px / pas 48 | MARS | 13 | -1.48 % | +4.14 % | -14.55 % |
| 40 + 80 px | JUP | 109 | -1.70 % | +1.11 % | -13.82 % |
| 40 + 80 px | SAT | 64 | +0.18 % | +4.51 % | -14.95 % |
| 40 + 80 px | MARS | 28 | -1.78 % | +4.22 % | -22.27 % |

## Ce que les essais établissent

- À taille constante, espacer davantage les zones dégrade le détail central dans ces trois essais.
- À espacement constant de 48 px, des fenêtres de 64 px font mieux que 40 px ; sur Mars, le nombre de zones admissibles change aussi.
- Le mélange 40/80 px réduit davantage le résidu, sans gain central systématique. Le lissage dû au mélange de sélections et l’augmentation du nombre d’images distinctes par pixel peuvent contribuer à cette baisse.
- Le suivi se replie encore vers le global sur environ 59 à 63 % des zones-images du mélange pour Saturne et Jupiter. Les grandes fenêtres diminuent ce repli, mais ne résolvent pas le classement de qualité.
- Sur la scène synthétique à vérité connue, la sélection + alignement locaux baisse l’erreur RMS de 41,5 % (0,01572 → 0,00919). Ce cas contrôlé favorise volontairement la sélection locale ; il ne valide pas toute la physique atmosphérique.

## Vérifications

- 12 scénarios réels : trois vidéos × quatre géométries, chacun décliné en quatre méthodes et deux demi-piles disjointes, plus les piles complètes.
- Global expérimental identique pixel par pixel au global du moteur actuel dans les 12 scénarios.
- Même nombre d’images par zone, sélection bornée aux indices de la moitié concernée, références locales sans pixels partagés.
- Les sources sont ouvertes en lecture seule ; les répétitions sparse/wide/mixed ont des empreintes SHA-256 identiques avant/après.
- 33 tests hp-planetary réussis avec la fonctionnalité expérimentale, trois essais de corpus ignorés par défaut. Les vidéos réelles ont été exécutées explicitement dans le banc.
- Clippy strict avec Rust 1.101 réussi ; rendu du comparatif contrôlé.
- L’accès expérimental ajouté ensuite est décrit ci-dessus.

## Suite raisonnable

Avant toute intégration : améliorer et comparer le score local (le gradient normalisé reste expérimental), qualifier la confiance du suivi, tester un choix adaptatif de fenêtres et d’autres seeing. Une validation visuelle par Arnaud reste nécessaire. Le score de détail commun ne doit pas être présenté comme une fréquence de coupure ou une résolution angulaire.

Voir [la méthode](README.md) et [les références scientifiques et pratiques](RECHERCHE.md).
