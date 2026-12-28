# Reconnaissance des filtres dans HelloPhotons

Le [ticket #6](https://github.com/arakeis/hellophotons/issues/6) reprend la [maquette 42 validée](MAQUETTE-42.md). La correction concerne le projet en cours.

## Utilisation

Dans l’inventaire d’empilement, sélectionner les fichiers concernés. Dans « Charger et identifier », utiliser le bloc du filtre sous les informations de l’image. « Préciser le filtre » ou « Modifier » ouvre le même formulaire dans les deux écrans.

1. Vérifier le nom lu dans le fichier. Si plusieurs fichiers portent des noms ou des choix différents, le formulaire le signale et ne préremplit pas le premier choix.
2. Saisir un nom ou choisir un modèle proposé. Les caractéristiques et les liens vers les fiches des fabricants sont accessibles dans le détail du modèle.
3. Vérifier la catégorie, puis choisir « Utiliser pour ce projet ». Dans l’identification, confirmer ensuite l’étape. « Annuler » et Échap abandonnent la saisie.

Le champ de regroupement de l’inventaire garde son rôle distinct. Préciser le filtre ne change ni les groupes, ni les associations de flats, ni les en-têtes. Chaque fichier conserve son nom source. Le passage au traitement propose le choix uniquement si toutes les poses retenues portent le même choix confirmé, nom source compris.

## Décisions de traitement

- L’identification lit le mot-clé FITS `FILTER` puis, en son absence, la propriété XISF `Instrument:Filter:Name`. Un champ absent, un nom inconnu et « Sans filtre » restent distincts.
- La reconnaissance utilise des noms et des alias complets après normalisation. « Antlia Tri-Band », « ALP-T » et « SV220 » peuvent désigner plusieurs modèles. Un nom incomplet ne suffit pas à déclencher le parcours Hα/OIII.
- Une estimation d’après les pixels reste indiquée comme telle. Un modèle SII/OIII ou SII/Hβ peut être identifié sans disposer d’une méthode automatique adaptée. Les compositions SHO et HOO conservent leurs modes couleur.
- Si la catégorie reste indéterminée ou multibande sans méthode adaptée, on peut continuer, préciser la catégorie dans les options avancées ou passer les couleurs. L’équilibrage automatique et Gaia restent indisponibles pour ces catégories. Le parcours automatique par lot passe l’étape et conserve l’image.
- Le choix enregistré contient le nom source, le nom du projet, la catégorie et la confirmation. Les anciennes identifications sans ce champ restent lisibles. Un réglage de couleur déjà enregistré explicitement reste prioritaire.

## Vérification locale

### Simulation du signalement Antlia

Sur macOS, deux copies de M51 reprennent les mêmes échantillons RVB avec des métadonnées fictives. L’ancienne fonction `is_dual_band` du commit `f36cc15` renvoyait vrai pour les deux libellés ci-dessous et pour les deux noms commerciaux complets.

| Fichier simulé | Nom lu | Vérification native |
|---|---|---|
| FITS | `FILTER = 'Antlia Tri-Band'` | 23 contrôles réussis, identification et inventaire d’empilement |
| XISF | `Instrument:Filter:Name = ANTLIA_tri band`, sans mot-clé FITS | 22 contrôles réussis, identification uniquement |

Dans les deux cas, les deux générations sont proposées. Après annulation, l’identification peut être validée sans choisir de modèle. L’équilibrage automatique reste indisponible. Le choix explicite « Antlia Triband RGB Ultra II » donne la catégorie antipollution à la réouverture du projet de traitement. Un projet d’empilement distinct garde le nom d’origine et accepte « Antlia Triband RGB Ultra » sans reprendre le choix précédent. Ce contrôle porte sur l’inventaire et la sauvegarde, sans calcul d’empilement.

Les empreintes des fichiers avant et après le test sont identiques. La comparaison native avant identification et après réouverture porte sur un rendu brut de 128 × 96 pixels. Un test Rust compare aussi tous les pixels d’une petite image avant et après confirmation. Les vérifications couvrent également SVBONY et ZWO.

Le scénario se rejoue depuis la racine du dépôt dans une session graphique macOS. Il nécessite Python 3.11 ou plus récent et un FITS RVB linéaire en trois plans float32 sans mise à l’échelle.

```sh
(cd app && npm run build)
cargo build --locked -p hellophotons --bin hellophotons
python3 scripts/test-antlia.py chemin/vers/image.fits
```

Le [script](../../scripts/test-antlia.py) crée un dossier neuf sous `target/diagnostics/filters/`, lance l’application avec `HP_UI_FILTERS=1` pour chaque copie et conserve les projets et les rapports `fits.json` et `xisf.json`.

Un ancien projet de [test](../../scripts/fixtures/project-smoke.hellophotons) a été rouvert avec rétablissement de son étirement. Les rapports locaux se trouvent sous `target/diagnostics/filters/`.

## Limites

Le fichier de Luc et son écran exact restent à identifier. Le scénario M51 vérifie le comportement attendu sur un nom ambigu. Il ne reproduit pas encore son acquisition.

Le [catalogue embarqué](CATALOGUE.md) comprend 32 modèles et variantes de huit fabricants. Les caractéristiques non documentées restent inconnues. Aucune courbe de transmission n’est déduite des largeurs de bande. La bibliothèque personnelle relève du [#7](https://github.com/arakeis/hellophotons/issues/7), la copie versionnée de la définition dans chaque projet du [#8](https://github.com/arakeis/hellophotons/issues/8).
