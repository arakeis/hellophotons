# Planétaire V2 — P3 · Finition de l’empilement

31 décembre 2026 · [Plan V2](PLAN-PLANETAIRE-V2.md) · [Séances P2](PLAN-PLANETAIRE-V2-P2.md)

**Premier parcours complet sur Mac.** Arnaud a validé la maquette. La [fenêtre de finition](../app/src/ui/planetary/finish.ts) utilise les calculs natifs. Les fichiers de démonstration et rapports restent locaux, sous `target/diagnostics/planetary-p3`.

## Dans l’application

1. Dans **Traitement planétaire**, ouvrir un SER, choisir le taux et empiler. Cliquer sur **Passer à la finition**. On peut aussi reprendre le fichier `session.json` de P2. Le projet ciel profond éventuellement ouvert reste en place.
2. Sur une nouvelle pile issue de P2, la fenêtre propose le renfort moyen. En RVB, elle active les corrections estimées lorsqu’elles sont disponibles. **Réinitialiser** revient au brut et **Comparer au brut** change seulement la vue de gauche. Un projet rouvert retrouve directement sa recette.
3. Déplier **Régler les 4 échelles** pour doser les ondelettes indépendamment, du plus fin au plus large. Un profil de netteté conserve ces quatre gains, le contraste et la réduction du bruit dans les préférences locales. Il faut le choisir et cliquer sur **Appliquer**. Les décalages et teintes restent propres à la prise. La [fiche du mini-wiki](../app/wiki/parcours/finition-planetaire.md) et sa [version anglaise](../app/wiki-en/parcours/finition-planetaire.md) détaillent le principe.
4. Sous **Réglages RVB**, les décalages sont exprimés en pixels observés par rapport au vert. Les gains sont estimés sur les zones lumineuses non saturées. La correction est atténuée lorsque le vert ne domine pas. Il s’agit d’une aide visuelle. Elle ne mesure pas les couleurs physiques de la planète.
5. **Vérifier un détail** réutilise la vidéo ouverte ou demande de la retrouver. Le calcul vérifie la source et peut être annulé.
6. **Voir la synthèse** montre la photo traitée. **Modifier la finition** rétablit les réglages et la comparaison. Les six essais restent consultables si le tri est ouvert. L’enregistrement du projet et l’export de la photo ont chacun leur confirmation et leur destination.
7. Le FITS 32 bits et le TIFF 16 bits conservent le champ entier. Le [PNG pour les réseaux sociaux](../app/src-tauri/src/planetary/tasks/session/finish/social.rs) utilise le cadrage de la synthèse ou le champ entier pour une pile externe. Il conserve les dimensions initiales si possible et vérifie que le fichier décodé après écriture fait moins de 2 000 000 octets sur disque. Le zoom et la séparation restent des outils de consultation.

### Intensité des détails

Depuis le 1er janvier 2027, **Douce** reprend exactement l’ancienne finition **Forte**. **Moyenne** et **Forte** renforcent davantage les détails intermédiaires et réduisent moins le bruit. Sur une pile bruitée, surveiller le grain et le bord de la planète. Le réglage **Aucune** conserve les corrections de couleur choisies.

La finition, les séries et le générateur de maquette partagent les [mêmes réglages](../app/src/ui/planetary/finish-presets.json). Les projets et les profils enregistrés conservent leurs valeurs. Une ancienne finition douce ou moyenne apparaît comme **Sur mesure**.

### Reprendre un empilement externe

Ouvrir un TIFF ou un FITS dans **Traitement planétaire**. Indiquer l’origine de la pile et son état de traitement. En cas de doute, garder **État inconnu**. Le rendu commence sans correction. Les commandes de comparaison entre deux groupes sont réservées aux séances dont on peut retrouver les images individuelles.

L’[import](../app/src-tauri/src/planetary/tasks/session/finish/import.rs) accepte les piles mono et RVB jusqu’à 2 121 856 pixels et 50 Mio. Les entiers 8 et 16 bits sont rapportés au maximum du format. Les flottants doivent déjà être entre 0 et 1. Les pixels manquants doivent coïncider dans les trois plans.

- FITS primaire 8, 16, −32 ou −64, converti en Float32. Le lecteur accepte le décalage usuel des entiers 16 bits non signés. Les mosaïques Bayer signalées et les changements d’échelle non pris en charge sont refusés.
- TIFF mono ou RVB 8, 16 ou Float32, une seule page sans transparence, orientation normale. Le lecteur planétaire conserve les valeurs manquantes flottantes et refuse les données hors plage. La lecture ciel profond conserve son comportement antérieur.
- Le projet garde l’image normalisée, le nom, l’empreinte du fichier, la provenance et l’état déclaré. L’export de l’entrée est un FITS Float32 reconstruit. Les champs OBJECT, DATE-OBS, INSTRUME, TELESCOP et FILTER sont repris si leur texte est compatible. Le TIFF de partage arrondit sur 16 bits, remplace les absences par du noir et ne reprend pas les métadonnées.

### Déconvolution facultative

Sur une pile P2 ou déclarée linéaire sans accentuation, importer une étoile mesurée au format FITS ou TIFF mono. La personne qui réalise la mesure renseigne les conditions et confirme la compatibilité du montage et du filtre. Le logiciel contrôle les deux échelles déclarées avec une tolérance de 2 %. Il ne peut pas vérifier la turbulence ou la mise au point.

Le [moteur de déconvolution](../crates/hp-planetary/src/finish/psf.rs) attend un carré impair de 5 à 31 pixels de côté, fond retiré, avec un pic central unique sous le maximum du format. Il contrôle la largeur, le barycentre à 0,25 pixel près et le bord à 5 % du pic au plus. Il normalise les poids puis applique Richardson–Lucy amorti à la luminance avant les quatre échelles. Les pixels sans couverture restent absents.

L’import active deux itérations. On peut en choisir de zéro à huit. Arrêter le calcul de l’aperçu ramène à zéro et conserve les autres réglages. Le projet enregistre la PSF active, ses pixels, ses conditions, ses échelles, sa version, son empreinte et le nombre d’itérations. Le FITS traité indique HPPSF et HPRLITER. Un profil de netteté ne transfère jamais cette correction à une autre prise.

## Ce que montre la maquette

Ouvrir `review.html` dans le dossier des résultats. Déplacer la séparation ou passer de « Avant » à « Après ». Les deux vues partagent le même zoom. La gauche garde le recalage et les gains choisis pour isoler l’effet du renfort des détails. « Comparer au brut » permet de voir aussi le changement de couleur. Les gains sont des choix visuels pour les trois captures. Aucun étalonnage colorimétrique n’a été effectué.

« Vérifier un détail » alterne les rangs de la sélection effective entre deux groupes disjoints. Chaque groupe est réempilé avec sa propre référence et les options P2 de la séance. La finition choisie s’applique aux deux résultats. Le cadrage est recentré au pixel entier sur chaque référence. Un léger mouvement reste donc possible. La répétition d’un détail est un indice. L’optique, le capteur et certains artefacts de traitement sont communs aux deux groupes.

Le [générateur natif](../app/src-tauri/src/planetary/tasks/session/finish/review.rs) calcule 16 variantes par pile et par groupe, avec quatre intensités, deux choix de recalage et deux choix de couleur. La [maquette](../tools/planetary-p3/review.html) embarque les recadrages PNG 8 bits précalculés après traitement du plein champ. Le zoom agrandit ces pixels à l’écran. Les niveaux de renfort et les gains servent d’exemples. À l’ouverture d’une nouvelle pile, la recette du moteur est neutre.

## Moteur et fichiers

- Le [moteur](../crates/hp-planetary/src/finish.rs) repart de la pile flottante mono ou RVB. La recette enregistre la version du calcul. Les projets et les profils v1 gardent leur rendu d’origine. Les préréglages **Moyenne**, **Forte** et la modification manuelle d’une échelle utilisent la v2. Les anciennes versions de l’application ne savent pas ouvrir ces nouvelles recettes. Le décalage observé du rouge et du bleu est estimé par corrélation des gradients avec le vert. Les valeurs sont modifiables en pixels dans la recette. L’interpolation bilinéaire marque les pixels hors support comme absents. Elle ne corrige pas la perte de résolution due à la dispersion.
- Les gains précèdent le calcul de luminance. Quatre bandes issues d’un filtre binomial à trous couvrent les pas de 1, 2, 4 et 8 pixels. La réduction du bruit atténue les petites fluctuations. En v2, les gains des quatre échelles vont respectivement jusqu’à 8, 32, 16 et 8. La correction des contours augmente progressivement vers une limite, sans décroître lorsque le gain augmente. Le fond et les hautes lumières restent protégés. Le contraste et la saturation utilisent la marge disponible. Les curseurs de vue ne font pas partie de la recette.
- Les [commandes natives](../app/src-tauri/src/planetary/tasks/session/finish.rs) ouvrent une pile P2 en mémoire, une séance vérifiée, une pile externe ou un projet P3. La commande de comparaison relit le SER après contrôle de ses métadonnées et de son SHA-256. Le rendu, l’export et la réouverture d’une finition ne demandent aucune vidéo.
- Le conteneur expérimental `.hellophotons` porte la signature HPROJ v3. Quatre blocs de longueur u32 petit-boutiste conservent les métadonnées et la recette, la provenance P2 ou externe, la couverture et le XISF Float32 par plans. Un SHA-256 final couvre le contenu précédent. La relecture contrôle aussi l’identité du FITS brut reconstruit et la cohérence des NaN avec la couverture. Le lecteur ciel profond v1/v2 reste distinct. La commande générale d’ouverture détecte cette signature avant de proposer le remplacement du projet ciel profond. La réception depuis le Finder emprunte cette même commande.
- Pour une séance vidéo, l’export brut conserve le FITS P2. La finition en FITS Float32 ajoute HPFINISH, HPFREV (version du calcul), HPRAW et HPRECIPE et conserve NCOMBINE, HPKEEP, HPREF et HPSHA256. Le projet contient les paramètres complets. Les écritures passent par un fichier temporaire vérifié et refusent de remplacer un fichier existant.
- Sur macOS, si le partage réseau refuse la synchronisation complète, HelloPhotons utilise `fsync`. Si le partage ne prend pas en charge le renommage exclusif et les liens physiques, l’application crée le fichier de destination sans écrasement, y copie les octets validés et les relit avant d’annoncer la réussite. Dans ce cas, le fichier peut être visible pendant la copie. Une coupure brutale peut laisser une copie incomplète.

## Vérifications sur Mac

| Capture | Pile | Groupes A et B | Dimensions du FITS |
|---|---:|---:|---:|
| Jupiter, Robin Glover | 299 | 150 et 149 | 640 × 480 |
| Saturne, Borodog | 300 | 150 et 150 | 640 × 640 |
| Mars, Borodog | 300 | 150 et 150 | 352 × 352 |

Pour les trois séances, identité bit à bit des pixels bruts puis des pixels recalculés après réouverture, avec le réglage moyen de démonstration. La relecture des FITS de finition retrouve les pixels calculés, BITPIX −32 et les empreintes de la source et du brut. Les fichiers locaux portent le nom de la planète. Le test synthétique de transfert direct supprime le SER avant la sauvegarde et la reprise. Il vérifie aussi la séparation des groupes, le refus d’une source altérée et la conservation des pixels sans couverture. Les décalages synthétiques sont retrouvés à moins de 0,08 pixel sur le motif testé.

Les tests du lecteur d’images et des projets ciel profond passent, dont la réouverture d’anciennes archives. Les scénarios optionnels nécessitant des fichiers externes ne sont pas inclus dans ce bilan. La maquette a été essayée à 360, 728 et 1 140 px avec les trois planètes, les vues avant/après, le clavier et le glissement de la séparation, le zoom et le retour depuis les deux groupes.

### Reproduire

Les tests ordinaires utilisent des données synthétiques. Le dernier scénario exige les trois SER du corpus P0 et les rapports P2 `session-{jup,sat,mars}.json` qui pointent vers des séances locales valides. Il régénère les fichiers de démonstration dans le dossier de diagnostic.

```sh
cargo test -p hp-planetary
cargo test -p hp-io --lib
cargo test -p hellophotons --lib planetary::
cargo test -p hellophotons --lib project::file::
cargo test -p hellophotons --lib planetary_p3_review -- --ignored --nocapture
python3 tools/planetary-p3/review.py
```

### Parcours de la fenêtre Tauri

Le [scénario P3](../app/src/ui/planetary/finish-autotest.ts) ouvre le SER de 1 200 images, retient 25 % des images sans exclusion manuelle et vérifie le passage direct en finition. Les trois parcours utilisent donc 300 images, contre 299 pour la séance Jupiter de la maquette. Le test pilote les commandes de la fenêtre et fournit les chemins à la place des sélecteurs système.

```sh
(cd app && npm test && npm run build)
cargo build -p hellophotons
p0="$PWD/target/diagnostics/planetary-p0"
p3="$PWD/target/diagnostics/planetary-p3"
mkdir -p "$p3"
HP_UI_CONTRACT=planetary-p3 HP_AUTOTEST="$p3/native-jup.json" \
  HP_FILE="$p0/jupiter-robin-1200.ser" "${CARGO_TARGET_DIR:-target}/debug/hellophotons"
```

Pour Saturne et Mars, remplacer le rapport par `native-sat.json` ou `native-mars.json`, et la vidéo par `$p0/corpus/saturn-borodog-1200.ser` ou `$p0/corpus/mars-borodog-1200.ser`.

**Résultats sur Mac.** Les trois parcours ont réussi dans la fenêtre Tauri. Chaque essai a modifié le décalage rouge, réinitialisé la pile, réappliqué les suggestions, activé le zoom et comparé au brut. Les quatre gains personnalisés 0,65 / 0,98 / 1,32 / 1,65 ont été retrouvés après application d’un profil puis après réouverture du projet. Les pixels de l’aperçu au retour sont identiques. L’annulation, la comparaison de deux groupes de 150 images, le retour aux réglages, l’export et la reprise depuis la séance ont aussi réussi.

Les trois FITS bruts exportés sont identiques octet par octet aux fichiers P2. Les FITS traités sont différents et conservent les dimensions complètes, BITPIX −32, NCOMBINE 300 et l’empreinte du brut. Les trois archives ont une somme de contrôle valide. Les 295 tests de l’interface et 67 tests Rust ciblés passent. La compilation, le formatage Rust et Clippy sur les modules concernés passent également.

### Vérifier les échanges et la PSF

Après le scénario SER, reprendre le FITS brut comme s’il venait d’un autre logiciel. Le test suivant emploie une étoile synthétique de 9 × 9 pixels, réservée aux essais.

```sh
cargo test -p hellophotons --lib write_psf_fixture -- --ignored
HP_UI_CONTRACT=planetary-p3 HP_AUTOTEST="$p3/psf-jup.json" \
  HP_FILE="$(node -p "require('$p3/native-jup.json').writes.raw")" \
  "${CARGO_TARGET_DIR:-target}/debug/hellophotons"
```

**Résultats sur Mac.** Les trois parcours externes ont réussi sur les piles de Jupiter, Saturne et Mars. Pour chaque projet, la somme de contrôle et les empreintes du fichier source et de la PSF ont été vérifiées. Le scénario vérifie le rendu neutre à l’import, le refus de deux échelles incompatibles, l’activation puis l’arrêt de la déconvolution et un nouveau calcul avec trois itérations. Il exporte la finition en FITS et TIFF, rouvre le TIFF déclaré traité avec la déconvolution indisponible, puis vérifie que le projet reproduit exactement l’aperçu. Le test natif supprime les fichiers de pile et d’étoile avant réouverture et compare les pixels recalculés à pleine résolution.

### Observations et limites

Sur les recadrages des trois séances, le réglage moyen renforce les bandes de Jupiter, le dessin des anneaux de Saturne et les contrastes internes de Mars. Le réglage fort accentue aussi les contours. L’aperçu est calculé à pleine résolution puis affiché en PNG 8 bits avec un cadrage et un zoom indépendants de l’export.

Un motif synthétique associe disque, anneau, ombre et satellite. Après deux itérations, les quatre contrastes locaux augmentent, le fond reste stable loin des contours et les valeurs restent entre 0,01789 et 0,66797. Ce contrôle ne garantit pas l’absence de liserés sur une autre capture.

Les trois SER sont des captures couleur réelles. Le corpus ne contient pas d’étoile mesurée avec le même montage. La PSF synthétique permet de vérifier les calculs et les fichiers. Le gain optique sur ces captures reste à évaluer avec une mesure associée. La génération automatique d’une PSF est écartée pour ce jalon, car un flou supposé pourrait encourager une accentuation injustifiée. Les sélecteurs système et l’ouverture depuis le Finder restent à essayer manuellement.
