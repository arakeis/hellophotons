# Contrôle du 1er janvier 2027

Base : `db42e5a`. Branche : `t3/corriger-les-interactions-gradient-et`.
Intention : ajuster gradient et BXT sans perdre la saisie, le focus ni les options.

## Reproduction avant correction

Le scénario natif sur une copie de M51 échoue sur les cinq contrôles suivants :
curseur du gradient remplacé au changement ; remplacement au retour de mesure ;
options fermées par une case BXT aux étapes 5 et 11 ; champ FWHM remplacé pendant
la saisie. [Rapport initial](../../target/diagnostics/interactions/baseline-fr.json).

Causes confirmées : reconstruction du panneau par `innerHTML`, FWHM normalisé et
reconstruit à chaque frappe, état ouvert des options BXT non conservé.

## Correction

- L’intensité du gradient est enregistrée sur `input`. Son diagnostic, son aide et
  ses actions sont actualisés sur place, y compris au retour de mesure.
- La finesse du gradient conserve aussi ses commandes. Lors du changement de
  mode, le sélecteur retrouve le focus à partir de l’élément actif du document,
  après mise en page du détail dans WebKit.
- Les commandes BXT restent dans le DOM : cases, PSF et indication du fond sont
  mises à jour directement. Une saisie décimale transitoirement vide garde la
  dernière PSF valide ; la validation normalise le champ.
- Les reconstructions nécessaires conservent les options BXT ouvertes. La
  compensation de défilement existante couvre aussi leurs champs et cases.

Aucun calcul de traitement ni paramètre numérique du moteur n’a été modifié.

## Vérification automatique du code final

- `npm --prefix app test` : **351 tests réussis**, aucun échec.
- `npm --prefix app run build` et compilation native Cargo : réussies.
- `cargo fmt --all --check`, `git diff --check` : réussis.
- Scénario complet dans la WebView Tauri : [FR](../../target/diagnostics/interactions/native-im_8cras/fr.json)
  et [EN](../../target/diagnostics/interactions/native-im_8cras/en.json) réussis.
  Identité DOM, focus, ouverture, valeurs et retours asynchrones contrôlés,
  y compris les modes automatique et manuel du gradient.
  Déplacement maximal : gradient 0 px, détails BXT 0 px, recouvrement BXT 0 px en
  FR et 0,5 px en EN (tolérance 1 px). Le contrôle du bruit existant passe aussi.
- [Empreinte du binaire testé](../../target/diagnostics/interactions/native-im_8cras/binary.json).
  [FITS original inchangé](../../target/diagnostics/interactions/native-im_8cras/source.json).

## Gestes dans la fenêtre native isolée

Sur le vrai panneau, sans navigateur ni maquette :

- Gradient : souris, quatre flèches successives (50 → 54 %), glissement (92 %),
  reprise clavier après mesure (91 %), défilement et modification de finesse.
  Focus et détail conservés. [Capture clavier](../../target/diagnostics/interactions/gradient-clavier.png),
  [état accessible](../../target/diagnostics/interactions/gradient-clavier.txt),
  [options](../../target/diagnostics/interactions/gradient-options.png).
- BXT complet, FR : saisie réelle `2` puis `,8`, puis `3,1` après tabulation ;
  activation/désactivation de PSF automatique ; case de préservation du fond et
  actualisation du texte ; glissement du recouvrement puis flèche (29 → 30 %).
  Options ouvertes et focus conservés. [FWHM](../../target/diagnostics/interactions/bxt5-fwhm.png),
  [options](../../target/diagnostics/interactions/bxt5-options.png),
  [état accessible](../../target/diagnostics/interactions/bxt5-options.txt).

- BXT optique, EN : flèches répétées (45 → 42 %), cases au clic et à l’espace,
  texte du fond actualisé, rétablissement des réglages automatiques (50 %, cases
  cochées) sans replier les options ni perdre le focus du bouton, puis glissement
  et reprise au clavier. [Capture](../../target/diagnostics/interactions/bxt11-en.png),
  [état accessible](../../target/diagnostics/interactions/bxt11-en.txt).

Les profils, copies, rapports et bundle sont dans `target/diagnostics/interactions`.
L’application installée et les profils utilisateur sont préservés. Aucun moteur
BXT externe n’a été lancé : ces contrôles portent sur ses formulaires, pas sur
ses pixels ni sa licence. Aucune fusion, installation, publication ou poussée.
