# HelloPhotons MCP · V2

Ce serveur local permet à un assistant de consulter des images et des projets **en lecture seule**. Il fonctionne aussi quand HelloPhotons est fermé. La V2 ajoute des aperçus et des comparaisons A/B. Les trois nouveaux outils transmettent des images PNG au client MCP. Selon ses réglages, le client peut les envoyer à son fournisseur d’IA.

## Connexion sur Mac Apple Silicon

1. Décompresse l’archive et garde le dossier `HelloPhotons-MCP` entier à un emplacement stable. Le détecteur ByeByeDonut et ses modèles sont déjà inclus. Cette version de test porte une signature locale et n’est pas notariée par Apple.
2. Choisis un dossier de travail dédié aux images que tu veux partager. Le serveur pourra également consulter ses sous-dossiers.
3. Dans un client MCP local, ajoute un serveur de type **stdio** nommé `hellophotons`. Utilise le chemin absolu de l’exécutable `hp-mcp` comme commande et deux arguments séparés, `--root` puis le chemin absolu du dossier de travail.

Si le client accepte le format JSON `mcpServers`, adapte les deux chemins de cet exemple dans sa configuration existante.

```json
{
  "mcpServers": {
    "hellophotons": {
      "command": "/Users/moi/Applications/HelloPhotons-MCP/hp-mcp",
      "args": ["--root", "/Users/moi/Images/Astro/NGC 6960"]
    }
  }
}
```

Le client lance automatiquement le serveur. Il communique par son entrée et sa sortie standard, sans port réseau. Ne lance pas le binaire par double-clic. La commande `hp-mcp --help` affiche la syntaxe sur la sortie d’erreur.

**Premier essai** — « Liste les images du dossier. Montre-moi l’empilement de NGC 6960 et compare le retrait du gradient à 65 % et à 100 % avec le même éclaircissement. »

## Les huit outils

| Outil | Arguments | Résultat |
| --- | --- | --- |
| `list_files` | `folder`, `offset`, `limit` facultatifs | Dossiers et fichiers reconnus, un niveau à la fois. Réutilise les chemins relatifs renvoyés. |
| `analyze_image` | `path` | FITS, XISF ou TIFF. Métadonnées utiles, mesures par canal, échantillon d’étoiles, bruit du ciel, gradient, vignettage possible et suggestion de recadrage. |
| `inspect_series` | `folder`, `offset`, `limit` facultatifs | Brutes et calibrations FITS. Temps de pose, étoiles, largeur à mi-hauteur (FWHM), rondeur, bruit, saturation et traînées. Les fichiers illisibles sont signalés séparément. |
| `detect_dust` | `path`, `diffuse` facultatif, désactivé par défaut | ByeByeDonut V4 sur FITS ou XISF linéaire, mono, RVB ou Bayer. Recherche simultanée des ombres et halos, au plus 100 propositions. |
| `read_recipe` | `path` | Historique actif d’un projet `.hellophotons` ou d’une recette `.recette.json`, principaux réglages, mesures enregistrées et géométrie des 50 premières zones par étape. |
| `get_preview` | `path`, `view` facultatif | Un PNG de l’image entière ou d’un détail. |
| `preview_processing` | `path`, `processing`, `view` facultatif | Un PNG calculé avec au moins un traitement actif. |
| `compare_previews` | `path`, `b`, `a` et `view` facultatifs | Deux PNG, dans l’ordre A puis B. A correspond à l’original si tu omets `a`. |

- Les pages contiennent 25 éléments par défaut, de 1 à 100. Tant que `nextOffset` est renseigné, reprends sa valeur dans `offset`. Les totaux d’exposition et médianes de `inspect_series` concernent **la page courante**. Compare des poses de même configuration. L’absence de flat sur une page ne permet pas de déduire la calibration de l’empilement.
- Les distances sont exprimées en pixels de l’image, avec l’origine en haut à gauche, à partir de zéro. `outerRadiusPx` donne un **rayon**. Le bord intérieur peut être indéterminé. Le score classe les zones à vérifier. Les taches diffuses peuvent se confondre avec des nébuleuses.
- Pour une mosaïque Bayer, le diagnostic général mesure les plans enregistrés. La détection des poussières tient compte du motif de la matrice. Une mesure indisponible peut valoir `null`.
- Les calculs s’exécutent un à la fois. Pour les gros fichiers, prévois un délai suffisant côté client et de petites pages de brutes. Le compagnon ByeByeDonut est limité à trois minutes par appel.

## Comparer des traitements

Chaque appel repart du fichier FITS, XISF ou TIFF. Les traitements intégrés à HelloPhotons s’appliquent en mémoire à l’image linéaire entière, avant l’extraction du détail. Le cadrage, l’échelle et la courbe d’affichage restent identiques pour les deux variantes. Aucun fichier intermédiaire ni identifiant de session à conserver.

**Comparer deux corrections de gradient** avec `compare_previews`

```json
{
  "path": "Exemples/NGC 6960.fits",
  "a": { "gradient": 65 },
  "b": { "gradient": 100 },
  "view": { "maxSide": 768 }
}
```

Si `haloOffsetPx` est présent, la zone regroupe une ombre et son halo décalé. Ajouter ce vecteur [dx, dy] à (x, y) pour obtenir le second centre. Un seul identifiant applique les deux empreintes. Cadrer les deux anneaux pour les comparer. Cette extension de ByeByeDonut 4.1 utilise les mêmes poids V4 et nécessite de reconstruire le serveur et son compagnon ensemble.

**Vérifier une poussière** avec `compare_previews`. Commence par `detect_dust` sur ce fichier et reprends les identifiants et l’option `diffuse` de la recherche. Le serveur recalcule les profils sur la même image pour les deux variantes. L’exemple examine un carré de 400 pixels centré sur la zone 1 de notre empilement de NGC 6960.

```json
{
  "path": "Exemples/NGC 6960.fits",
  "b": { "dust": { "ids": [1], "diffuse": false } },
  "view": {
    "region": { "x": 1582, "y": 735, "width": 400, "height": 400 },
    "monochrome": true
  }
}
```

**Essayer une séquence** avec `preview_processing`

```json
{
  "path": "Exemples/NGC 6960.fits",
  "processing": {
    "gradient": 90,
    "color": true,
    "sharpen": 30,
    "denoise": { "intensity": 50, "protection": 80 },
    "stretch": true
  }
}
```

Les objets `processing`, `a` et `b` acceptent les mêmes réglages. Les étapes absentes sont ignorées. L’ordre reste celui du parcours, indépendamment de l’ordre des clés JSON.

1. `dust` rejoue les zones V4 sélectionnées, sur FITS ou XISF.
2. `gradient` règle la soustraction du fond automatique de 0 à 100 %.
3. `color` équilibre les canaux RVB et neutralise le fond selon le filtre détecté.
4. `sharpen` règle la déconvolution de 0 à 100 %, avec protection des étoiles.
5. `denoise` règle l’intensité et la protection des détails de 0 à 100 %.
6. `stretch` lance l’étirement GHS automatique adapté à la cible et au filtre.

Une mosaïque Bayer s’affiche en un seul plan. Pour l’équilibrage RVB, utilise une image déjà dématricée. Les moteurs externes, dont GraXpert, ne sont pas lancés.

### Lire le résultat

- `view.region` utilise les pixels de l’original. Son coin supérieur gauche est `x, y`. La région doit rester dans l’image. `view.maxSide` limite le plus grand côté entre 64 et 1 024 pixels, avec 768 par défaut. Une zone plus petite reste à sa taille native. `view.monochrome` agit uniquement sur le rendu.
- `view.display` vaut `auto` par défaut. L’éclaircissement s’appuie sur l’original, avec une cible de fond à 25 %. Le mode `linked` utilise la courbe du vert pour les trois canaux, automatiquement si une variante équilibre les couleurs. Utilise `direct` sur une image déjà étirée. Si une variante applique le GHS, les deux images passent en affichage direct pour éviter un double étirement. L’original linéaire peut alors paraître très sombre.
- La réponse contient les réglages dans `structuredContent` et en texte, puis un ou deux blocs MCP `image/png` RVB 8 bits dans `content`. Le client doit prendre en charge les images MCP. `displayDifference` compte les pixels d’écran modifiés et l’écart absolu moyen des canaux entre 0 et 255. Un écart plus grand ne signifie pas une meilleure correction.

## Périmètre

Une instance lit un seul dossier désigné au démarrage. La racine du système, les chemins absolus fournis par le client, `..`, les liens symboliques dans le dossier, les noms commençant par un point et les extensions inconnues sont refusés ou ignorés. Limites de 50 000 entrées par dossier, 2 Gio par image, 16 Mio par recette ou manifeste et 512 Kio par résultat structuré.

Le serveur ne fournit aucune commande pour modifier, exporter ou empiler les images sur disque. Il ne pilote pas la fenêtre. Il consulte le manifeste enregistré du projet sans ouvrir les images référencées ni renvoyer le chemin source. Les cinq outils de diagnostic transmettent les noms de fichiers, certaines métadonnées et leurs mesures. Seuls les trois outils d’aperçu envoient des pixels, séparément des résultats structurés.

## Reconstruction et tests

Depuis la racine des sources, avec Rust édition 2024 et Python 3.12 sur macOS Apple Silicon, les commandes suivantes reconstruisent le serveur et son compagnon dans `target/hp-mcp-build/HelloPhotons-MCP`.

```sh
python3.12 -m venv target/env-hp-mcp
. target/env-hp-mcp/bin/activate
python -m pip install -r tools/dust-lab/requirements.txt pyinstaller==6.22.3
sh tools/hp-mcp/build-macos.sh
cargo test --locked -p hp-mcp -p hp-stack
cargo build --locked --release -p hp-dust
(cd tools/dust-lab && python -m unittest -q test_mcp_dust test_model test_session test_bayer test_xisf test_geometry)
```

Pour utiliser le serveur seul, `cargo build --locked --release -p hp-mcp` produit `target/release/hp-mcp`. Le compagnon est nécessaire pour `detect_dust` et les essais avec `dust`. Le serveur cherche `hp-dust-detect/hp-dust-detect` à côté de son exécutable. Pour le développement, `--dust-helper` accepte le chemin absolu d’un exécutable de confiance au démarrage. Le compagnon reçoit le fichier déjà ouvert en lecture sur son entrée standard.
