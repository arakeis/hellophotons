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

## Bibliothèque de calibration et temps restant

L’import lit les prises du projet en premier. Pour chaque FITS de la
bibliothèque, il vérifie l’en-tête du HDU primaire et la longueur attendue du
fichier. Un FITS tronqué reste signalé. Le moteur compare les caractéristiques
du capteur et les durées à toutes les séries du projet avant de demander les
pixels. Une caméra non renseignée, une dérogation possible sur le gain des
darks ou un flat découvert plus tard peuvent laisser un candidat utilisable.
Un dark peut corriger ce flat même si sa durée diffère de celle des brutes.
Sans brute de référence, la bibliothèque reste consultable en entier.
Les fichiers explicitement importés et le décodage des XISF restent distincts
de ce filtrage des FITS de la bibliothèque.

Le fichier local `calibration-library.json` du cache de l’application conserve
les métadonnées et, pour les calibrations mesurées, les mesures, les empreintes
et la vignette. Les choix du projet restent dans le projet. Chaque inventaire
repart des fichiers présents. La taille et la date de modification identifient
les entrées à revérifier, complétées sous Unix par l’inode et la date de
changement des attributs. La réutilisation des mesures exige en plus la
vérification de trois extraits de 1 %. La lecture des pixels pour le calcul
conserve la vérification intégrale. Un cache absent ou illisible se reconstruit.
La publication de l’index est atomique après un parcours complet.

Le chronomètre du moteur évite que la réception groupée des messages fausse
les mesures. L’estimation utilise les douze derniers intervalles du dossier
courant. Elle attend au moins deux fichiers après un changement de dossier ou
le passage à la bibliothèque. Dès trois mesures, elle écarte les deux extrêmes
pour limiter l’effet d’une pause isolée. Elle se suspend si la lecture se bloque.

Le scénario natif `HP_UI_FILTERS=scan-library` attend un dossier `HP_FILE`
contenant `project` et `library`. Deux lancements avec des rapports
`HP_AUTOTEST` distincts dans le même répertoire partagent l’index isolé
`test-stack/calibration-library.json`. Les rapports permettent de comparer
les fichiers reconnus, les empreintes, les erreurs, les durées et les estimations.

### Vérification du 1er janvier 2027

Sur le Mac, le dossier M101 de SD Tiny contient 439 fichiers reconnus par le
parcours. Sa bibliothèque sur SMB compte 200 darks. Sur deux essais sans
index préalable, le temps entre le premier dark et la fin de l’inventaire
était de 7,06 s et de 4,44 s. Après redémarrage avec l’index, il était de
0,31 s et de 0,34 s. Le système peut aussi conserver des données en cache.
Les quatre inventaires concordent. Les 191 darks complets ont été écartés
sans lecture de leurs pixels et les neuf FITS tronqués sont restés signalés.

Sur un échantillon local de M81, les trois poses de 30 s retrouvent leurs trois
darks de 30 s. Les deux darks de 120 s sont écartés. Les huit copies gardent
leurs empreintes. Les contrôles dans la fenêtre en français et en anglais
couvrent la progression, la vignette, le focus et la visibilité de l’interruption.
372 tests d’interface, 40 tests de lecture et 65 tests d’empilement réussis.
Un test de corpus externe ignoré. Clippy strict et formatage vérifiés.

## Contrôles de la maquette 63 avant l’ajout de l’index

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
