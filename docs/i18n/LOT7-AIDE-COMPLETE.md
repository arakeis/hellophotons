# Lot 7 · Aide et accueil bilingues

24 décembre 2026. Le mini-wiki et l’accueil utilisent la langue de session avant de construire leur index. Les contrôles ci-dessous portent sur les ressources et le code d’interface. La relecture A2 et la recette de l’application intégrée relèvent des étapes suivantes du plan.

## Couverture

| Contenu | Français | Anglais |
| --- | ---: | ---: |
| Dictionnaire | 45 | 45 |
| Objets | 11 | 11 |
| Parcours | 11 | 11 |
| Traitements | 10 | 10 |
| Constellations générées | 88 | 88 |
| **Identifiants distincts** | **165** | **165** |

Les 21 nouveaux textes anglais suivent les fiches françaises actuelles, y compris les étapes facultatives 2 bis et 2 ter. Le corpus comprend les exemples numériques, figures en texte, formules, pseudo-code, extraits Rust et PHP, exercices et réponses. Les 77 articles Markdown anglais comportent 112 sections après découpage, 84 renvois wiki explicites, 18 réponses dépliables et 5 blocs mathématiques. Les tests comparent les destinations et le balisage pédagogique fiche par fiche avec le français.

Les 45 définitions et 11 objets déjà traduits ont été relus. Les ajustements concernent notamment la terminologie d’image linéaire et des boutons de l’historique et de sélection des poses. Les dix photos gardent leur fichier, désignation, instrument, agence, crédit original et adresses de licence et de source. Les conjonctions dans les listes d’instruments et le libellé de la licence NASA sont localisés.

## Lecture et recherche

- [Catalogue](../../app/src/wiki/catalogue.ts) et [construction de l’index](../../app/src/wiki/manifest.ts). Les deux langues sont livrées hors ligne. Une seule alimente les index de la session. Le tri suit la locale. La construction refuse les collisions d’identifiants et de désignations normalisées.
- [Lecteur](../../app/src/wiki/ui.ts) et [rendu Markdown](../../app/src/wiki/markdown.ts). Recherche, rubriques, compteurs, onglets, définitions au focus ou au survol, bouton vers la fiche complète et métadonnées des objets suivent la langue de session. Les formules en ligne et en bloc produisent du MathML. Les deux liens vers le code dans la fiche du gradient ouvrent le source Rust embarqué dans le lecteur et disposent du bouton Retour.
- [Accueil](../../app/src/ui/welcome.ts). Le tirage utilise les dix fiches illustrées de la session et évite la dernière image affichée. La description, le texte alternatif, la visibilité, les actions et les légendes suivent la langue.
- [Noms du ciel](../../app/src/wiki/sky-names.ts). Les 88 correspondances françaises utilisent les abréviations UAI pour afficher le nom latin en anglais. Les noms d’usage du catalogue d’objets utilisent les alias anglais de la source Rust. Un nom inconnu reste lisible tel quel. Les noms propres, chiffres, recettes, identifiants, valeurs internes et coordonnées des catalogues gardent leur fonction d’origine.
- [Corpus anglais](../../app/wiki-en). Le français conserve ses sources dans `app/wiki/` et `docs/fiches/`. Les clés YAML et les valeurs métier des rubriques, de `kind` et de `sky` restent communes. Les commentaires du code source consulté et les crédits photographiques sont présentés dans leur langue originale.

## Raccordements A3 et relecture A2

Le registre commun intègre [wikiSchema](../../app/src/i18n/wiki-schema.ts) et les 35 messages [français](../../app/src/i18n/fr/wiki.json) et [anglais](../../app/src/i18n/en/wiki.json). Le lecteur utilise le traducteur de session. A3 a reçu les fonctions de présentation `constellationLabel(raw, sessionLanguage)` et `catalogueObjectLabel(raw, sessionLanguage)`. La seconde s’applique aux noms issus du catalogue, y compris une désignation sans numéro. Les libellés saisis par l’utilisateur s’affichent directement. A3 possède l’entrée Mini-wiki, la fenêtre d’aide, les raccourcis HTML et l’activation commune.

Deux intitulés à harmoniser lors de la relecture des domaines. La version examinée de `native.json` affiche « Open and identify » et « Enhance the object ». Les fiches suivent « Load and identify » et « Enhance the target » du glossaire. La fiche du gradient emploie « Protect an area », conforme au contrôle actuel. Son texte français historique utilise « Zone à préserver ».

## Vérifications

- [Tests du corpus](../../app/tests/wiki-corpus.test.mjs), [des objets et définitions](../../app/tests/wiki-english-dictionary.test.mjs), [du mini-wiki](../../app/tests/wiki.test.mjs) et [des constellations](../../app/tests/constellations-i18n.test.mjs). Parité, absence de collisions, recherches, 12 destinations d’étape, désignations alternatives, sections, renvois, crédits, photos et compteurs. Les contrôles des constellations comparent aussi les hauteurs aux cinq latitudes de test.
- Contrôle d’intégration sous Node, avec assemblage Vite en mémoire et préférence de session FR puis EN. Les vrais imports Markdown et JSON alimentent l’index. Toutes les sections sont rendues dans chaque langue. Le test vérifie les dix images, leur crédit et source, le MathML, les réponses dépliables, l’ouverture d’une définition et de sa fiche, un renvoi au source Rust et le retour du focus après Échap. Les touches gauche, droite, début et fin sélectionnent l’onglet et actualisent le panneau associé.
- Les interactions du contrôle Node utilisent des éléments de test. L’affichage natif, VoiceOver, la tabulation réelle dans la fenêtre et le redémarrage avec la préférence enregistrée restent à vérifier à la recette intégrée. KaTeX émet un avertissement pour des accents dans deux expressions mathématiques du français historique. Leur rendu produit bien du MathML.

Dernière exécution sur l’arbre partagé : les 196 tests de `cd app && npm test` réussissent. `npm run build` termine le typage et la compilation de production Vite. Vite signale la taille du fichier JavaScript principal. Aucun paquet applicatif n’a été installé ou publié pour cette vérification.
