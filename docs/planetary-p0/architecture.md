# P0.2 · Architecture et points d’entrée

[Retour au dossier P0](../PLAN-PLANETAIRE-V2-P0.md) · Contrats de conception, 31 décembre 2026

## Décisions

Le lecteur vit dans `crates/hp-planetary/src/video/`. Le moteur dépend de `hp-core` pour [Image](../../crates/hp-core/src/image.rs), [Job](../../crates/hp-core/src/job.rs) et les messages. Les codecs d’images fixes restent dans `hp-io`. Le moteur ne connaît ni Tauri, ni TypeScript, ni le projet DSO. La couche native possède les fichiers, la durée de vie des séances et les conversions vers les types de l’interface. Les opérations s’exécutent aussi depuis les tests Rust.

Les traitements d’une image restent compatibles avec [Process](../../crates/hp-core/src/process.rs) et le principe du [registre DSO](../../crates/hp-process/src/registry.rs). Pour une séquence, chaque opération porte un identifiant stable, une révision et des paramètres typés. Un registre propre au planétaire expose leur description, leur disponibilité et leurs prérequis. Le moteur appelle des fonctions typées. Le numéro affiché, le nom traduit et le format du cache n’identifient jamais un algorithme.

| Point | Où et quand le créer | Frontière |
|---|---|---|
| F22 | P1, membre du workspace `hp-planetary`, modules `video/{mod,ser}`, `inspect`, `session` | Décrire une source, lire un indice, rendre un aperçu. En P2 ajouter `quality`, `selection`, `global`, `local`, `stack` |
| F23 | P1, `app/src-tauri/src/planetary.rs`, état et commandes dans [lib.rs](../../app/src-tauri/src/lib.rs#L1962) | Autoriser les accès, isoler les tâches, transmettre images, diagnostics, progression, arrêt et erreurs. Suivre le [modèle de tâche](../../app/src-tauri/src/stacking.rs#L290) |
| F24 | P1, `app/src/ui/planetary/` avec `controller.ts`, `model.ts` et vues. Raccord dans [main.ts](../../app/src/main.ts#L1213), [Fichier](../../app/src/ui/app-menu.ts#L66) et [accueil](../../app/src/ui/step-panel.ts#L1082) | Même action depuis les deux accès. Le contrôleur porte la sélection d’écran, les requêtes en cours et les réponses acceptées. Réutiliser comparaison, progression, traductions et mini-wiki |
| F25 | P3, fabrique de projet planétaire depuis le résultat de F22, à côté de [open_with](../../app/src-tauri/src/lib.rs#L263) | Passer l’image et la provenance en mémoire côté Rust. Créer une racine de finition autonome. Aucun appel implicite à Gaia, à l’astrométrie ni aux corrections DSO |

## Contrats de calcul

Un `FrameId` est le couple (source, position d’origine depuis zéro). Les horodatages SER en pas de 100 ns traversent JSON en chaînes décimales. L’entier natif reste exact. La correction utilisateur s’ajoute à la valeur brute avec motif et origine.

| Opération | Entrées | Sorties et invariants |
|---|---|---|
| `video.open` | Accès local en lecture seule, options de format | Lecteur indexé et description. Conteneur, dimensions, couleur, profondeur, ordre, positions déclarées et lisibles, état des temps, diagnostics |
| `video.frame` | Lecteur, position | Un tampon brut u8 ou u16, disposition mono, Bayer ou entrelacée, pas de ligne, instant facultatif. Lecture bornée et validée avant allocation |
| `preview` | Image brute, taille maximale, paramètres d’affichage | Rendu sRGB d’affichage, dimensions et transformation. Aucun changement de la source, du classement ou de l’empilement |
| `quality` | Lecteur, région suivie, mode de mesure, calibration éventuelle | Mesures par FrameId, motif d’exclusion distinct de la note. Les déplacements de suivi provisoires sont indépendants de la référence finale |
| `selection` | Mesures, fraction ou effectif, exclusions et ajouts manuels | Liste déterministe d’indices. Triage décroissant puis indice croissant. Aucune réintégration de pixels illisibles. Sélection vide refusée |
| `global` | Images retenues, référence explicite ou construite, paramètres | Translation source vers référence, confiance, emprise et échecs par image. Sérialiser la convention de signe |
| `local` | Même sélection, résultat global, grille, seuils | Champ résiduel et confiance par zone. Sans mesure fiable, revenir au déplacement global et compter ce repli. Sans alignement global fiable, exclure l’image et indiquer le motif |
| `stack` | Lecteur, indices, transformations, poids, champ utile | Composer les transformations avant un seul rééchantillonnage. Accumuler par blocs avec poids et couverture. Valeur inconnue si poids nul. Sortie mono ou RVB f32 par plans, sans accentuation, avec bilan et provenance |

Chaque étape longue reçoit un `Job` et contrôle l’arrêt entre blocs. Les lecteurs réservent les tampons sous le budget. La taille des calculs de positions et des produits dimensionnels est vérifiée en u64 puis lors de la conversion en taille machine. En P2, conserver le CFA avant le dématriçage explicite. Comparer les ordres d’opérations sur les témoins avant de choisir celui de production.

## Périmètre du premier lecteur

- SER, identifiants 0 mono 8 et 16, 8 RGGB 8, 9 GRBG 8 et 101 BGR 8 par canal. Drapeau 0 lu petit-boutiste et 1 grand-boutiste en 16 bits, avec avertissement sur l’ambiguïté, correction explicite et trace des deux choix. Un contrôle synthétique grand-boutiste reste distinct d’une qualification sur caméra. Ni décalage automatique des bits ni déduction du filtre depuis le nom.
- Refuser explicitement les autres variantes avant qualification, notamment RGB, autres mosaïques ou profondeurs déclarées intermédiaires. Si la taille ne suffit pas pour l’en-tête, arrêter. Pour des images complètes suivies d’une troncature, annoncer le compte confirmé et demander l’ouverture partielle. Si les temps sont incomplets, les ignorer pour le calcul et conserver le diagnostic. Ne jamais confondre octets résiduels et image entière. En cas d’ambiguïté structurelle non résolue, refuser la récupération.

## Lecteur AVI reporté (F04, hors P1)

AVI RIFF non compressé I420 de l’exemple Slooh, plans Y, U, V en 4:2:0, dimensions paires. Lecture native ciblée des blocs et vérification de l’index. Conserver les plans bruts, la cadence et la provenance de la conversion des couleurs. Valider le rendu auprès du témoin FFmpeg avant activation. Aucune dépendance FFmpeg à distribuer. Signaler les variantes inconnues, codecs compressés et extensions de conteneur non pris en charge.

Un trou AVI garde sa position. Le navigateur va à l’image décodable précédente ou suivante et garde son numéro d’origine. Vérifier les 202 positions vides du fichier Slooh. Contrôler la compatibilité de la licence et de la distribution du décodeur retenu.

## Échanges Tauri

Types sur le fil en camelCase. Les chemins proviennent du sélecteur local. Après ouverture le client ne transmet que des identifiants opaques limités à la séance. Exécuter lecture et calcul hors du fil de l’interface. Les tampons vidéo bruts restent dans le moteur. Chaque réponse porte la paire de corrélation `sessionId`, `requestId` et la révision de séance. Pour l’ouverture, le natif attribue la séance et le client compare d’abord la requête active.

| Commande | Requête utile | Réponse utile |
|---|---|---|
| `planetary_inspect` P1 | requestId, chemin choisi, limite de taille d’aperçu, options de lecture | sessionId, revision, sourceId, description, diagnostics, première position et aperçu si lecture sûre. Une récupération attend la confirmation |
| `planetary_frame` P1 | sessionId, revision, requestId, sourceId, index, taille, options d’affichage, confirmation de récupération si nécessaire | index, temps et origine, dimensions, identifiant d’aperçu éphémère |
| `planetary_preview` P1 | sessionId, revision, requestId, identifiant d’aperçu | Réponse binaire PNG à usage unique, sans chemin de fichier. Vérifier la requête encore active avant affichage |
| `planetary_close` P1 | sessionId | Arrêt des tâches, libération des lecteurs et rendus. Répétable |
| `planetary_task` P2 | sessionId, revision, requestId, opération, paramètres et canal de progression | Événements (opération, fait, total éventuellement inconnu), puis résultat identifié ou erreur. Les grandes séries sortent par pages |
| `planetary_cancel` P2 | sessionId, requestId de la tâche | Demande idempotente. Seule la fin de la tâche confirme l’arrêt |
| `planetary_finish` P3 | sessionId, revision, identifiant d’empilement | Projet planétaire et vue initiale. Vérification du transfert avant remplacement du projet courant |

Conserver au plus le rendu affiché et la demande la plus récente pour chaque vue. Abandonner les anciennes demandes, évincer les rendus périmés et ignorer les réponses tardives, y compris les erreurs. Un changement de fichier ferme la séance précédente une fois la nouvelle ouverture confirmée. Un calcul annulé ne remplace jamais le dernier résultat valide.

Les diagnostics utilisent un code stable, une gravité, la source, une position facultative, des paramètres et une action possible. Traduction à l’affichage. `unsupportedFormat`, `invalidHeader`, `sizeOverflow`, `unreadableFrame`, `outOfRange`, `missingSource`, `sourceChanged`, `insufficientSpace` et `noUsableFrames` arrêtent la requête concernée. `partialFrames`, `unusableTimes`, `emptySlots` et `localFallback` décrivent les limites. `cancelled` clôt une tâche sans alarme.

## Premier essai de bout en bout

Sur JUP-01, ouvrir, lire 0, 600 et 1 199, refuser 1 200. Préserver les deux heures de départ. Faire arriver la demande 600 après 1 199 et vérifier que 1 199 reste affichée. Changer de source pendant la lecture, puis fermer deux fois. Vérifier ensuite les sept fichiers du manifeste, les deux rampes et les cinq troncatures ou variantes. Contrôler que l’ouverture DSO reste identique et que les identifiants d’autres séances sont refusés.
