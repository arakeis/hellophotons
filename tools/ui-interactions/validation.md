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

## Filtre facultatif aux couleurs

Le 1er janvier 2027, vérification de la neutralisation sans filtre sur une copie de
`~/Downloads/M8_460x10s_77min.fits`, avec des profils isolés. L’application installée
et la session utilisateur n’ont pas été modifiées.

- Compilation TypeScript/Vite et native réussie ; quatre tests `color::tests` et
  352 tests UI réussis.
- `HP_UI_FILTERS=sky-only` avec `HP_AUTOTEST`, `HP_FILE` et `HP_P5_LANGUAGE=fr` puis
  `en` : huit assertions par langue dans la vraie WebView Tauri.
- Filtre inconnu conservé, Gaia indisponible, action « Neutraliser le fond du
  ciel » disponible ; aucune injonction de renseigner le filtre dans le panneau.
- Désactivation de la neutralisation : action indisponible, aucun gain inventé.
  Réactivation : action disponible et accessible au focus clavier.
- Application par le bouton, historique nommé selon le traitement, projet écrit
  dans le dossier de contrôle puis rouvert avec filtre inconnu et gains à 1.
- Empreinte SHA-256 du FITS source inchangée. Les tests moteur contrôlent aussi
  chaque pixel corrigé par le seul décalage du fond, l’absence de ciel mesurable
  et la conservation des traitements pour les filtres connus.

Rapports locaux : `target/diagnostics/filter-optional-20270101/fr.json`, `en.json`
et `source.json`. Pas de gestes souris/clavier physiques ni de contrôle visuel
manuel sur cette passe. Aucune nouvelle fenêtre intégrée. Le choix direct du
modèle de filtre à cette étape reste une proposition.

## Modifier le filtre depuis Couleurs

Intégré le 1er janvier 2027, sur demande d’Arnaud : le bouton « Renseigner ou
modifier le filtre » ouvre directement le sélecteur commun. Le catalogue et la
saisie pour ce seul projet sont disponibles. La valeur lue dans le fichier reste
visible et inchangée.

Le choix ajoute une identification du filtre dans la chronologie existante. Il
ne reconstruit pas le projet et ne remplace ni les pixels courants ni la source
conservée des couleurs. Les réglages sont actualisés, le profil spectral du
montage précédent n’est pas repris et le choix de neutralisation est conservé.
Après un équilibrage, le nouveau choix attend son application ; « Annuler les
modifications » retrouve le filtre et le résultat appliqués. Une étape suivie de
traitements ultérieurs conserve le parcours habituel de reprise en variante.

Vérifications :

- Deux tests Rust `color_filter` : identité des références d’image courante et
  source, préfixe de recette intact, cadre/en-tête conservés, nouveau type et
  catégorie, paramètres proposés, refus des noms invalides et d’une modification
  après les traitements suivants. Enregistrement, réouverture, annulation et
  rétablissement du filtre sans changement de pixels.
- Compilation TypeScript/Vite, compilation native et 352 tests UI réussis.
- `HP_UI_FILTERS=edit-color`, `HP_UI_CONTRACT=color-filter`, avec `HP_AUTOTEST`,
  `HP_FILE` et `HP_P5_LANGUAGE=fr` puis `en` : 15 contrôles par langue sur une
  copie du FITS M8. Vrais recadrage, correction optique native et retrait du
  gradient avant le choix du filtre ; aucun moteur externe lancé.
- Annulation de saisie par Échap, sélection de ZWO Duo-Band dans le catalogue,
  mesures actualisées sans retour à l’étape 1, image et historique précédents
  inchangés. Projet rouvert avant application, annulation/rétablissement du choix,
  équilibrage réel, changement pour un UV/IR cut puis annulation des modifications.
- Contrôle visuel dans un bundle macOS de test distinct, avec profil isolé : M8
  visible, étapes précédentes conservées, sélecteur direct, fermeture par Échap
  et retour à l’étape Couleurs avec le filtre et le résultat appliqués.
- Empreinte SHA-256 du FITS source inchangée. Application installée inchangée.

Rapports et journaux : `target/diagnostics/filter-edit-20270101/final/`.
Les projets de la dernière passe sont dans le dossier local
`/private/tmp/hp-filter-edit-visual/native-a0e09291/` indiqué par les rapports.
