# Banc d'essai des poussières

Données et validation humaine du [modèle de lumière perdue](../../docs/SPEC-MODELE-LUMIERE-PERDUE.md). Seuls les poids écrits par `export.py` sont distribués avec HelloPhotons.

## Valider, un morceau à la fois

1. `flats.py` prépare les jeux de `catalogue.json` : un master et des taches proposées. Les archives publiques sont lues fichier par fichier. Une reprise ne refait que ce qui manque.
2. `crops.py` découpe des morceaux qui montrent une poussière au plus, et ajoute des endroits vides. Une poussière vue à plusieurs dates n'est montrée qu'une fois. Les jeux de l'ESO passent par `duel.py`.
3. `valider.command` découpe puis ouvre la page. Une seule question : une poussière au centre ? Les réponses vont dans `validation/crops.json`.

Pour revoir des réponses douteuses, lister leurs identifiants dans `validation/review.json` : `{"since": date, "crops": [...]}`. La page ne montre alors qu'eux, jusqu'à leur nouvelle réponse.

La page charge toutes les images au départ. Si le serveur s'arrête, les réponses restent dans le navigateur et partent à sa reprise.

La recherche qui propose les taches (`maps.py`) ne lit que les flats. Elle est indépendante du détecteur à noter. Les coordonnées sont en pixels du flat, première ligne du FITS en haut. Le rayon est celui du bord extérieur de l'ombre, à mi-profondeur.

Plusieurs poussières sur une image entière viendront ensuite.

## Valider sur de vrais ciels

1. `skycrops.py` découpe 104 morceaux en couleur dans les empilements de mise au point : poussières confirmées par le flat, creux de nébuleuse, endroits vides et huit répétitions. Il n'ouvre pas l'examen et ne consulte aucun réseau.
2. `valider-ciels.command` ouvre la même page. Les réponses vont dans `validation/sky.json`. La nature de chaque endroit est dans `validation/sky-places.json`, que la page ne montre jamais.

Une fois des réponses données, ne pas effacer `sky-places.json` : elles perdraient leur sens.

Le dossier `validation/` contient le travail d'Arnaud. Il reste sur son poste et n'est pas dans le dépôt.

## Fabriquer des images d'apprentissage

1. `skies.py [champ ...]` prépare les vrais ciels en trois couleurs listés dans `skies.json`. Une reprise ne refait que ce qui manque.
2. `paste.py` y colle des poussières simulées (`simulate.py`) et donne le corrigé. `prepare` s'applique aux vraies images comme aux images fabriquées.

3. `bank.py` fabrique la réserve d'images entières, poussières posées avant la préparation. `train.py` en lit des morceaux, `suivi.command` montre l'avancement en direct.
4. `sky.py RÉSEAU --sure 0.95` note un réseau sur les vrais empilements de mise au point.

5. `whole.py IMAGE.fits RÉSEAU` essaie un réseau sur une image entière, à côté du détecteur livré. `--lift` compense un fond de ciel déjà retiré (diagnostic, règle non validée). Vérifier d'abord `HISTORY` dans l'en-tête : une image déjà étirée ne convient pas.
6. `pairs.py NOM SANS.fits AVEC.fits` prépare le corrigé de deux empilements des mêmes poses, sans puis avec flat. `sky.py RÉSEAU --on NOM` le note ensuite. Contrôler d'abord l'image avec flat : sur Sh2-129, le flat sur-corrige et le corrigé est faux.
7. `trial.py RÉSEAU --detail` passe l'épreuve : les vraies poussières d'Arnaud posées sur les ciels de `skies.TRIAL`, que `bank.py` refuse. Images fabriquées une fois, identiques pour tous les réseaux. Ne jamais entraîner dessus.
8. `duo.py RÉSEAU` compare, ombre par ombre, la correction du réseau et celle du moteur par anneaux.
9. `export.py RÉSEAU` écrit les poids lus par l'application. `export.py RÉSEAU --check NOM` compare Rust à Python. `app.py` note la recherche de l'application de bout en bout, V4 et V5.

Ne jamais ajouter à `skies.json` un champ réservé à la mise au point ou à l'examen.

## Données

- **Deneb**, Luis Conti, [CC0](https://deneb.science/).
- **Université de Bath**, Peter Sloan, 2023, [CC BY 4.0](https://doi.org/10.15125/BATH-01225).
- **Moana Project**, Erellaz, [CC BY 4.0](https://erellaz.com/moana/open-datasets/). Ciels en couleur et flats propres.
- **ESO**, TRAPPIST et SPECULOOS, [CC BY 4.0](https://archive.eso.org/cms/eso-data-access-policy.html).
- **Arnaud de Villèle**, séries personnelles. Dossier à indiquer dans `DUST_DISK`.

## Ébauches

`prepare.py` et `bench.py` ont servi au premier essai de notation. Ils seront repris à l'étape suivante.

## Tests

```sh
python -m unittest test_dust_bench
```
