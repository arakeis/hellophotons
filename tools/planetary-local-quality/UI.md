# Maquette — rendre visible la sélection des zones

## Intention

Comprendre quelles zones ont été utilisées, pourquoi plusieurs tailles
coexistent et quelles images ont été retenues pour un détail précis. Garder la
photo dominante. Le repère doré désigne une position, pas une appréciation de
qualité. Une grande grille ne doit pas masquer la planète.

## Proposition à valider

Dans la maquette de résultats précalculés, le mode Automatique est proposé à l’ouverture, avec positions et tailles
calculées sur la référence. Les nombres et le temps de placement affichés viennent
du rapport réel. Les grilles fixes restent accessibles hors de la fenêtre pour
comparer les essais. L'affichage indique que la référence est déjà calculée.

- Les petites croix indiquent les centres du premier maillage ; les cercles
  pointillés désignent les centres du second. Les dimensions et les nombres
  viennent du rapport moteur. Tous les contours restent visibles : petites
  zones en bleu continu, grandes zones en violet pointillé. Les légendes
  indiquent les deux dimensions, 40 × 40 et 80 × 80 px. Le contour complet de
  la zone sélectionnée passe en doré et reste au premier plan. Le rapport 2:1
  entre les côtés a été vérifié dans le SVG et dans le rendu à l’écran.
- Un clic choisit une seule zone. Son cadre doré est relié au même extrait dans
  le comparateur. Les flèches permettent d'examiner les autres zones au clavier.
- Le ruban représente les 1 200 images dans leur ordre d'acquisition, avec la
  sélection réelle de cette zone. Le nombre d'images remplacées par rapport au
  tri global est calculé à partir des ensembles d'indices.
- Deux images d'origine, une retenue et une écartée, sont disponibles à la
  demande. Ce sont deux exemples, pas les extrêmes d'un classement local. Les
  aperçus sont recentrés par le suivi global ; ils ne changent pas la pile.
- « Voir le résultat » retire les repères et montre le bilan. « Revoir les
  zones » restitue la sélection. La croix ferme la fenêtre.
- Le choix de capture, d'essai précalculé et de langue reste hors de la fenêtre.
  Aucun bouton ne prétend lancer un calcul qui n'aurait pas été effectué.

## Réemploi effectif de HelloPhotons

La maquette TypeScript importe **les composants originaux**, sans les modifier :

- `app/src/ui/planetary/dialog.ts` : `closeButton()` et ses libellés accessibles.
- `app/src/ui/planetary/curves.ts` : `zoomView()`, zoom, déplacement et clavier.
- `app/src/ui/planetary/finish-view.ts` : `photoPair()` et `viewer()`, séparateur
  avant/après, zoom de détail, touche C et flèches sur la poignée.
- `app/src/i18n/session.ts` : langue et traductions des composants réemployés.

Inter et Outfit sont embarquées depuis les ressources de l'application. Les
jetons, boutons `tb`/`btn`, états et formes de la fenêtre reprennent ses styles.
Les nouveaux libellés sont proposés en français et anglais pour validation.

## Accès dans l’application expérimentale

Le réglage `Réglages → Empilement → Autoriser les essais multizones` reste décoché
par défaut. Il ajoute une action dans les options avancées du parcours existant,
pour comparer deux piles réellement calculées à la fraction choisie. Les zones
retournées par le moteur sont toutes tracées, tailles en couleurs et sélection
dorée. La pile à enregistrer reste intacte ; la recette multizone n’est pas encore
représentable dans la séance v1. Voir [condition et limites](ACTIVATION.md).
La maquette détaillée ci-dessus reste une proposition distincte de cet accès
minimal ; elle n’est pas installée dans l’app.

## Construction et vérification

```sh
python tools/planetary-local-quality/ui/data.py experiments/local-quality \
  '/Volumes/SD Tiny/HelloPhotons/target/diagnostics/planetary-p0'
# esbuild est fourni par les dépendances existantes de l’interface.
app/node_modules/.bin/esbuild tools/planetary-local-quality/ui/mockup.ts --bundle --format=iife \
  --minify --outfile=experiments/local-quality/ui-bundle.js
python tools/planetary-local-quality/ui/build.py experiments/local-quality
```

`multizone.html` est autonome. Il contient les images, sélections et polices,
et ne nécessite ni serveur de calcul ni connexion au Mac pour être lu une fois
téléchargé. `?lang=en` active l'anglais.

La vérification programmée `ui/check.js`, insérée après le script de la
maquette, contrôle les 15 jeux de résultats, la correspondance des exemples aux
sélections, les filtres de tailles, les flèches, le zoom, le séparateur, la
synthèse, le retour, la fermeture et la réouverture. Elle garde les commandes
de contrôle hors de la fenêtre. Rendus français à 1 100 px et anglais à 390 px
inspectés, absence de débordement horizontal vérifiée. Le mouvement de mise en
évidence est bref et désactivé avec `prefers-reduced-motion`.

Il s'agit d'une **maquette reliée aux calculs**, pas d'un écran intégré. Aucun
composant partagé ni moteur installé n'a été changé. Le contrôle dans la vraie
fenêtre Tauri, le tactile natif et la validation d'Arnaud restent à faire après
accord sur cette direction. La règle du projet demeure : « Arnaud valide avant
le code » pour l'intégration d'un nouvel écran.
