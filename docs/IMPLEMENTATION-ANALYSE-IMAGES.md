# Identification et analyse des images

Le 1er janvier 2027, Arnaud valide la maquette 63 et demande son intégration,
avec le texte « Fichier en cours d’analyse » sans anneau ouvert. L’intention est
de comprendre la préparation des fichiers et ce qu’il reste à parcourir avant
d’examiner les brutes.

Le même écran s’affiche au premier import, à l’actualisation et à la lecture de
la bibliothèque. Il reprend les piles du récapitulatif et affiche un aperçu
réel d’un fichier reconnu. Le moteur transmet une vignette déjà disponible dans
son cache : aucune nouvelle lecture des pixels, aucun changement des mesures ou
des règles de sélection. Si l’aperçu manque, les cartes restent neutres.
La première image disponible peut être remplacée une fois par une brute.

Les compteurs et le nom du fichier suivent les événements réels. La recherche
dans les dossiers n’affiche pas de faux pourcentage. Le fichier en cours est
inclus dans le reste à parcourir. Les fichiers illisibles et hors sélection sont
comptés comme parcourus, et non comme images utilisables. Une attente de vingt
secondes sans événement est signalée ; l’horloge ne fait pas avancer les piles.
Le journal conserve les cent derniers événements et reste à la demande.

Contrôles :

- 370 tests d’interface réussis, dont cinq tests sur la progression, les états
  sans total, le dossier vide, les noms protégés et les aperçus.
- 62 tests du moteur d’empilement réussis, un test de corpus ignoré. Le nouveau
  test compare les inventaires avec et sans aperçu, à froid et à chaud, vérifie
  la vignette et les empreintes des sources, ainsi que l’absence d’aperçu en cas
  de fichier illisible.
- Compilation TypeScript/Vite, compilation native et Clippy strict Rust 1.101
  réussis ; formatage et contrôle des espaces du diff réussis.
- Dans la vraie WebView Tauri, dix FITS de M81 sur SMB : premier import,
  actualisation, dossier vide et lecture seule de la bibliothèque en français et
  en anglais. Compteurs de zéro à dix, aperçu réel, focus et détail conservés,
  absence de débordement horizontal et interruption visible contrôlés. Les dix
  FITS restent identiques par SHA-256. Le test utilise un profil isolé par langue.

Preuves locales : [français](../target/diagnostics/scan-20270101/fr.json),
[anglais](../target/diagnostics/scan-20270101/en.json),
[sources](../target/diagnostics/scan-20270101/sources.json),
[binaire](../target/diagnostics/scan-20270101/binary.json).

Le scénario se relance sur le binaire compilé avec `HP_UI_FILTERS=scan-progress`,
`HP_FILE` pointant sur une série de FITS ou XISF, `HP_AUTOTEST` sur le rapport à
écrire et `HP_P5_LANGUAGE=fr` ou `en`. Utiliser un profil isolé comme décrit dans
le [contrôle des interactions](../tools/ui-interactions/README.md).

Le contrôle s’arrête après l’analyse des fichiers. La confirmation native
d’interruption reste à vérifier manuellement.
