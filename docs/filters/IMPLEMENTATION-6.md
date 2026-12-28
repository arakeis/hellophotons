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

Le scénario natif `HP_UI_FILTERS=1` utilise une copie du FITS de M51 avec un nom de démonstration « Antlia Tri-Band ». La charge utile des pixels est identique à celle du FITS de départ. Le contrôle vérifie la saisie, l’annulation, les variantes SVBONY, ZWO, les deux formats de projet et la conservation de l’en-tête. La comparaison native porte sur un rendu brut de 128 × 96 pixels. Un test Rust compare aussi tous les pixels d’une petite image avant et après confirmation.

Un ancien projet de [test](../../scripts/fixtures/project-smoke.hellophotons) a été rouvert avec rétablissement de son étirement. Les rapports locaux se trouvent sous `target/diagnostics/filters/`.

## Limites

Le fichier de Luc et son écran exact restent à identifier. Le scénario M51 vérifie le comportement attendu sur un nom ambigu. Il ne reproduit pas encore son acquisition.

Le [catalogue embarqué](CATALOGUE.md) comprend 32 modèles et variantes de huit fabricants. Les caractéristiques non documentées restent inconnues. Aucune courbe de transmission n’est déduite des largeurs de bande. La bibliothèque personnelle relève du [#7](https://github.com/arakeis/hellophotons/issues/7), la copie versionnée de la définition dans chaque projet du [#8](https://github.com/arakeis/hellophotons/issues/8).
