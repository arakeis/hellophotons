# Lot 6 · ByeByeDonut FR/EN

## Revue du coordinateur après livraison

Le sélecteur Qt annonçait une relance même lorsque le nouveau choix résolvait la langue déjà active. Correction locale : avis seulement en cas de changement effectif, retrait de l'avis en revenant au système ou à la langue courante, explication du système visible seulement en mode automatique. Le changement de préférence reste immédiat sur disque et différé pour la session.

`QT_QPA_PLATFORM=offscreen ../../target/diagnostics/dust-desktop/env/bin/python -m unittest -q test_language` depuis `tools/dust-lab` : 6 tests réussis, dont le nouveau scénario retour à la langue effective. Les paquets de la livraison A6 sont antérieurs à cette correction ; les reconstruire lors de l'assemblage final avant toute validation des paquets définitifs.

Le lot est implémenté dans l’éditeur Qt commun. ByeByeDonut autonome et la fenêtre intégrée affichent le français ou l’anglais britannique dès leur ouverture. Les deux constructions Mac embarquent les mêmes catalogues et fonctionnent depuis leurs ressources locales.

## Langue au démarrage

- **Autonome.** Le menu Réglages / Settings ouvre les trois choix visibles de la variante A. Le choix reste lisible dans sa propre langue, prend effet au prochain lancement et ne ferme pas la fenêtre. La préférence explicite `fr` ou `en` est écrite atomiquement dans `GenericConfigLocation/ByeByeDonut/language.json`, séparément de `feedback.json`. Le choix système retire ce fichier. En cas d’échec d’écriture, le dialogue revient au choix enregistré.
- **Système.** Qt lit le premier choix de langue du système. Les variantes françaises, dont `fr-CA` et `fr-CH`, donnent le français. Les autres langues ou l’absence de renseignement donnent l’anglais. Une préférence autonome invalide est ignorée.
- **Intégré.** `editor.py` lit `input.json` avant la construction de `Window`, puis transmet la demande déjà lue au travailleur qui charge le FITS. Les valeurs exactes `"fr"` et `"en"` du champ optionnel `uiLanguage` font foi. Un champ anciennement absent ou invalide déclenche le choix système. Le sélecteur et la préférence autonome sont propres à l’autre mode.

## Contrat avec Rust et l’interface hôte

A3 transmet la langue effective de HelloPhotons en tant que `uiLanguage` au niveau de la commande `run_step`, hors de `params`, pour l’étape 12. A5 a raccordé le champ à `input.json`, à côté de `name`, `previous` et `notifyApplied`. La fenêtre garde son seul argument, le dossier d’échange. Les formats de `selection.json`, `wait-for-apply`, du reçu `applied` et des contributions gardent leur contrat. Voir [le contrat Rust](LOT5-RUST-ET-COMPATIBILITE.md).

Les états de calcul, les signes et les profils, les identifiants et lettres des points, les noms et extensions des fichiers, les valeurs numériques en mémoire et les paramètres JSON restent stables. La traduction des motifs d’échec intervient au moment de l’affichage. Les unités GUI et le groupement des nombres utilisent le profil FR ou EN. Dans l’infobulle de coordonnées française, le point-virgule sépare les deux nombres à virgule.

## Inventaire des sites

| Site | Contenu et frontière |
| --- | --- |
| `desktop.py`, `language_dialog.py`, `qt_language.py` | Menus, sélecteur, en-tête, navigation clavier, aide contextuelle, accessibilité, résultats de détection, états de calcul, pointage, contrôle du profil, enregistrement et messages d’interruption. |
| `canvas.py`, `point_list.py` | Image vide, repères, légendes avant et après, zoom, intitulés et annonces accessibles, origine et statut des points. Les rôles et raccourcis Qt restent des données stables. |
| `session.py`, `geometry.py`, `tuning.py`, `dust.py` | Codes de progression, motifs de refus, nombres de secteurs exploitables et erreurs maîtrisées. Les seuils et algorithmes de mesure sont conservés. |
| `image_io.py`, `xisf_io.py`, `bayer.py`, `dust_native.py`, `editor.py` | Erreurs connues de lecture, de correction, de réouverture et de vérification. Pour les erreurs tierces, un résumé localisé précède le diagnostic original consultable dans le détail Qt. |
| `feedback_dialog.py`, `feedback.py` | Décisions affichées, volume, hôte réel, extraits, refus, accord, résultat et nouvel essai. Accord unique pour la sélection complète après une copie vérifiée ou un reçu valable de HelloPhotons. « Non merci » reste l’action par défaut. Un refus de recette requiert toujours un nouveau clic pour transmettre les extraits compressés. |
| `dust_messages.py`, `app/src/i18n/{fr,en}/dust.json` | 274 clés communes aux deux modes. Les deux langues réutilisent aussi les domaines partagés `common` et `settings`. Paramètres nommés, formes de pluriel et signalement des clés manquantes. |
| `ByeByeDonut.spec`, `LIRE-MOI.txt` | Les deux variantes incluent les catalogues et `qtbase_fr.qm`. Qt fournit l’anglais à la source. Les sélecteurs de fichiers utilisent les widgets Qt pour suivre la langue de l’application. Le guide autonome embarqué couvre FR et EN. |
| `desktop.py --help`, `dust.py --help` | Aides bilingues. La commande de traitement suit la locale du terminal. Les diagnostics d’argparse et des bibliothèques paraissent dans leur langue d’origine. La sortie JSON, les options, valeurs et chemins gardent leur format. |

Les noms de marque, sigles et formats sont affichés tels quels. L’association de fichiers et les services du système peuvent suivre la langue de l’OS. Les scripts de recherche et d’entraînement, le service de réception, le protocole de contribution et les interfaces MCP conservent leurs données et diagnostics techniques.

## Vérification

- **Automatique.** 80 tests Python réussis avec Qt hors écran. Les tests ajoutés contrôlent la parité des catalogues et des paramètres, les pluriels et mesures, les choix et leur persistance, l’échec d’écriture, l’éditeur avec langue opposée au système et avec champ absent ou invalide, et les boutons FR/EN du sélecteur de fichiers. Les tests existants couvrent notamment les anciennes recettes, l’arrêt d’un réglage, les copies FITS/XISF et le partage avec refus, reçu ou nouvel essai explicite. Les échanges HTTP de test ont utilisé le récepteur local.
- **Fenêtres macOS.** Avec le backend Cocoa et une copie de M51 de 3 002 × 2 994 pixels, l’autonome et l’éditeur intégré ont affiché chaque langue. Le repère A a donné une correction. Le repère B est resté visible après un refus motivé. Échap a terminé le pointage puis annulé un réglage. Les exports FITS et XISF, les sélections et les pixels rouverts concordent dans les deux langues. Les conteneurs incluent leurs horodatages habituels. Le contrôle visuel des captures a porté sur la fenêtre à 876 × 590 et le partage avec extraits réels et une destination locale. Le partage a été refusé.
- **Paquets.** Deux builds PyInstaller macOS signés localement et vérifiés par `codesign`. Les six JSON embarqués concordent avec les sources, la traduction des widgets et le LIRE-MOI sont présents dans les paquets concernés. L’autonome démarre depuis le paquet avec M51. L’éditeur charge le moteur embarqué pour les demandes FR, EN et ancienne sans langue. L’aide CLI a été lancée dans les deux langues.
- **Limites de la recette.** La fenêtre intégrée a été exercée depuis le point d’entrée éditeur et le contrat de dossier réel. Le scénario complet déclenché depuis le bouton de HelloPhotons dépend de l’assemblage A3 et relève de la recette finale. Le lecteur d’écran, la navigation native sur Windows et Linux et les installateurs de ces plateformes restent à contrôler. Les captures macOS et journaux d’essai sont disponibles dans `target/diagnostics/i18n-lot6/`.

Périmètre modifié dans ce lot : le code, les tests, le guide utilisateur et la recette PyInstaller de `tools/dust-lab/`, les deux catalogues `dust.json` et ce rapport.
