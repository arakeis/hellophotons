# Plan V2 — des vidéos de caméra à l’image planétaire

Date : 31 décembre 2026. **Milestone : `v2`.**

Les quatre lots de conception sont documentés sur la branche `planetary`. Arnaud a validé la maquette du [bilan P0](PLAN-PLANETAIRE-V2-P0.md). [P1 est validé sur Mac](PLAN-PLANETAIRE-V2-P1.md) pour les variantes SER retenues. [P2 est validé sur Mac](PLAN-PLANETAIRE-V2-P2.md) pour le tri, la comparaison des six taux, l’empilement, le FITS brut et la reprise sur Jupiter, Saturne et Mars. [P3 est terminé sur Mac](PLAN-PLANETAIRE-V2-P3.md) pour le premier parcours complet. La finition à quatre échelles, la comparaison de deux groupes, les piles TIFF/FITS, la déconvolution facultative et le projet autonome sont intégrés. Les essais de déconvolution utilisent une PSF synthétique.

[P4 est terminé sur Mac pour le périmètre validé](PLAN-PLANETAIRE-V2-P4.md). Le parcours couvre les lots, la chronologie, l’animation datée, la rotation du champ, l’assemblage RVB et la dérotation d’empilements courts de Jupiter. Les angles et les éphémérides sont renseignés par l’utilisateur. Le globe de Saturne, les transits et la dérotation à l’intérieur d’une vidéo restent exclus.

[P5 est terminé pour le périmètre automatisé](PLAN-PLANETAIRE-V2-P5.md). Les quatre cibles ont réussi les 48 scénarios en fenêtre et la vérification des cinq paquets. Les [notes de version provisoires](NOTES-PLANETAIRE-V2.md) et les limites sont documentées. La diffusion reste une opération distincte.

## Objectif

Traiter dans HelloPhotons les vidéos produites par les caméras planétaires : ouvrir les acquisitions, sélectionner les images, les aligner, les empiler, traiter le résultat et l’exporter. L’import d’une image déjà empilée reste une entrée complémentaire, notamment pour comparer les moteurs et reprendre un travail externe.

Premier jalon utilisable : **une vidéo SER couleur de Jupiter → une image empilée → une finition simple → un export et un projet réouvrable**. Il est atteint en fin de P3. La dérotation de plusieurs acquisitions vient ensuite et ne conditionne pas ce premier jalon.

Ce chantier rejoint le milestone produit `v2`. Il complète l’empilement ciel profond décrit dans [PLAN-STACKING.md](PLAN-STACKING.md), dont certains travaux portent historiquement le nom « Empilement V2 » ; il ne remplace ni ce plan ni ses décisions.

## Périmètre et priorités

- Priorité aux vidéos **SER**, couleur à matrice Bayer et monochromes, en respectant la profondeur stockée et les bits utiles déclarés ou confirmés. La lecture des **AVI non compressés** (F04) est reportée sans phase fixée. Elle ne conditionne ni la clôture de P1 ni le démarrage de P2.
- Jupiter en premier, Saturne dès la validation de l’empilement local, puis Mars pour vérifier la généralisation au disque et aux détails contrastés. Les cas pris en charge seront explicitement documentés avant diffusion.
- Caméras couleur et séries monochromes avec filtres R, V, B. Conserver les acquisitions et les résultats intermédiaires nécessaires à la reprise.
- Acquisitions réalisées avec FireCapture, SharpCap ou d’autres logiciels, selon les fichiers effectivement disponibles. Aucun couplage obligatoire avec un logiciel ou une marque de caméra.
- Traitement local sur macOS, Windows et Linux. Un moteur CPU fonctionnel constitue la référence ; l’accélération GPU dépend d’un bénéfice mesuré et d’un repli fiable.

Hors du périmètre initial de `v2` : pilotage de caméra ou de monture, acquisition en direct, aide à la collimation en direct, prévisions météo, traitement dédié Lune/Soleil et mosaïques, cartographie et projections polaires. Vénus, Uranus et Neptune nécessiteront un corpus et une décision de périmètre propres. Les vidéos compressées avec pertes pourront faire l’objet d’un import ultérieur clairement signalé ; elles ne sont pas la référence de qualité. Aucun moteur génératif de création de détails n’est prévu.

## Principes de conception et de calcul

1. **Image vraie, interface parlante.** Maquettes sur de vraies acquisitions, validation d’Arnaud avant intégration des écrans, puis contrôle dans la fenêtre Tauri. Dès la maquette, reprendre les composants, les styles et les libellés de l’application, y compris l’en-tête et le bouton « Fermer ». Placer les commandes propres à la démonstration hors de la fenêtre. Aperçus réellement calculés, progression issue du moteur, alertes près des images concernées. Les vues ne changent jamais les pixels calculés.
2. **Parcours planétaire adapté.** Réutiliser les composants communs et le cycle Aperçu → comparer/ajuster → Appliquer. Ne pas imposer Gaia, le retrait du gradient, GHS ou la séparation des étoiles au traitement d’une planète. Toute adaptation des étapes actuelles passe par la conception de P0 et les maquettes des phases concernées.
3. **Séparer mesure et décision.** La note de qualité reste une estimation. Montrer les images qui expliquent le classement ; distinguer un fichier illisible d’une image moins nette. Les exclusions restent traçables et les choix manuels sont conservés.
4. **Précision et traçabilité.** Respecter la matrice Bayer, l’ordre des canaux, le niveau noir s’il est connu, les pixels saturés, les horodatages et leur provenance. Ne jamais présenter une heure issue du nom ou de la date du fichier comme un horodatage de caméra certain.
5. **Mémoire et fichiers.** Lecture progressive, caches bornés et espace temporaire estimé. Sources immuables, résultats publiés après vérification, annulation et reprise sans valider un fichier partiel.
6. **Préserver les détails.** Examiner le limbe, les anneaux, les satellites et les détails faibles. Une baisse du bruit ou une hausse du contraste ne prouve pas une hausse de résolution. Distinguer une répétabilité observée d’une preuve physique.
7. **Salle blanche.** Concevoir les algorithmes à partir des publications et des documentations publiques. Ne pas lire ni copier le code des logiciels de comparaison. Leur exécution sur un même corpus sert à établir des références.

## P0 — constituer le corpus et concevoir le parcours

### Travaux

- Inventorier les acquisitions disponibles et leurs droits d’utilisation. Ne pas placer les vidéos personnelles volumineuses ou privées dans le dépôt public ; conserver un manifeste versionné sans chemin personnel sensible.
- Couvrir Jupiter, Saturne et Mars, couleur Bayer et monochrome, plusieurs profondeurs, régions d’intérêt, bons et mauvais seeing, dérive, saturation, disque coupé, métadonnées manquantes et fichiers interrompus. Identifier les cas absents sans les déclarer vérifiés.
- Définir les références d’empilement sur les mêmes vidéos : outil, version, images retenues, réglages, échelle, traitement éventuel et temps de calcul. Comparer les empilements bruts et les finitions séparément.
- Choisir les zones d’examen et mesurer durée, mémoire maximale et espace temporaire sur les machines de référence. Fixer ensuite des budgets à partir de ces mesures.
- Concevoir le parcours et les limites du premier jalon. Établir la table formats/variantes réellement attendus, les règles de temps et le modèle de recette.

### Sortie et validation

Manifeste du corpus, protocole de comparaison, décisions d’architecture et première maquette du parcours sur les vraies images. Les données manquantes sont un besoin de collecte identifié, pas une validation reportée silencieusement. La conception générale doit permettre d’engager P1 ; chaque écran détaillé reste à maqueter avant son intégration.

## P1 — ouvrir et inspecter les vidéos

### Travaux

- Développer un lecteur SER progressif et indexé : en-tête, dimensions, nombre d’images, profondeur, ordre des octets, mono/Bayer/RVB selon les variantes retenues et temps par image lorsqu’ils existent.
- Afficher une image réelle à un instant choisi, les informations de capture disponibles et les problèmes de structure. Contrôler le nombre réellement lisible d’images dans un fichier incomplet.
- Préparer le dématriçage et l’interprétation du signal. Étudier l’ordre classement/alignement/dématriçage sur les données, sans figer ce choix avant les essais.
- Définir la provenance des dates UTC, les corrections manuelles et les associations caméra/filtre. Une cadence nominale ne remplace pas automatiquement les temps réels.

### Sortie et validation

Import des variantes SER retenues, inspection et navigation fluides avec mémoire bornée. Comparaison des pixels décodés et des métadonnées avec un lecteur de référence et des petits fichiers à contenu connu. Les variantes non vérifiées sont explicitement signalées. Maquette d’import validée puis vérifiée dans Tauri.

## P2 — sélectionner, aligner et empiler

### Travaux

- Localiser la planète, corriger la dérive globale et proposer une référence. Signaler les images coupées, saturées, illisibles ou impossibles à aligner sans assimiler ces motifs à une simple mauvaise note.
- Évaluer la netteté en limitant l’influence du bruit et des bords. Montrer le classement et ses images témoins ; permettre de modifier la fraction retenue et les exclusions.
- Construire l’alignement local par zones, avec contrôles de confiance et traitement des régions peu texturées. Définir les comportements aux limites du globe, dans les anneaux et près des satellites.
- Éviter les interpolations successives inutiles, suivre la couverture et vérifier les raccords entre zones. Comparer pondération et moyenne sur les mêmes images sélectionnées.
- Étudier les calibrations utiles : darks, pixels chauds et flats seulement s’ils sont nécessaires et compatibles avec les acquisitions. Tester l’ordre des corrections et préserver les choix explicites. Leur prise en charge effective exige un cas réel documenté.
- Produire plusieurs empilements de sélection différente à la demande, à échelle et affichage comparables. Conserver l’empilement sans accentuation, les images retenues et leurs poids.
- Introduire le suivi réel du calcul, l’annulation, les caches et les points de reprise nécessaires.

### Sortie et validation

Empilements bruts reproductibles, d’abord sur Jupiter puis sur Saturne et Mars. Examiner la netteté, le bruit, les contours, les anneaux, les couleurs et les détails faibles par rapport aux références. Des séries synthétiques à géométrie connue complètent les acquisitions pour mesurer les erreurs d’alignement ; elles ne remplacent pas leur validation visuelle. Un calcul refusé faute de support doit être explicable et ne produire aucun résultat présenté comme valide.

## P3 — traiter l’empilement et livrer le premier parcours complet

### Travaux

- Ouvrir directement le résultat de P2 ; accepter aussi un TIFF/FITS déjà empilé avec provenance et état de traitement précisés. La lecture TIFF existe déjà, mais son adéquation aux échanges planétaires reste à vérifier.
- Aligner les couches RVB avec correction manuelle possible. Distinguer un décalage entre canaux d’un étalonnage colorimétrique ; ne pas promettre de récupérer une information perdue par la dispersion atmosphérique.
- Proposer une netteté multiéchelle et une déconvolution avec PSF importée ; étudier une PSF synthétique si utile. Vérifier centrage, normalisation, saturation, échantillonnage et compatibilité du montage. Une PSF mesurée reste une estimation dont les conditions doivent être connues.
- Traiter bruit, contraste et couleurs avec protections progressives. Examiner le limbe, les anneaux, les ombres et satellites ; éviter les liserés, halos et écrêtages introduits par le traitement.
- Conserver des réglages par traitement et des profils réutilisables explicitement choisis ; ne pas appliquer silencieusement une PSF à un montage différent.
- Enregistrer recette, versions des opérations, paramètres et empilement source. Rouvrir et recalculer la finition même si les vidéos sont absentes ; le réempilement exige les sources et leur contrôle d’identité.
- Exporter l’empilement brut et la finition dans les formats adaptés déjà disponibles, en vérifiant profondeur et métadonnées conservées. Ajouter les fiches du mini-wiki et les textes FR/EN du parcours.

### Sortie et validation

**Premier jalon utilisable** : SER couleur de Jupiter → sélection → empilement → finition → export → réouverture du projet. Les aperçus et les résultats appliqués restent cohérents à pleine résolution ; leurs éventuelles approximations sont documentées. Comparer deux sous-ensembles indépendants d’une acquisition pour rechercher les détails répétables sans transformer ce contrôle en certification. L’activation des vues ne change pas l’export. Les anciens projets ciel profond restent lisibles avec leur rendu de référence.

## P4 — traiter les séries et corriger les rotations

### Travaux

- Regrouper les captures par objet, filtre, montage et chronologie ; traiter les lots avec réglages partagés et corrections locales conservées. Traiter les erreurs d’une capture sans perdre les autres résultats.
- Distinguer **rotation du champ** et **rotation planétaire** dans le moteur, la recette et les explications. Vérifier l’orientation et la géométrie ; ne pas utiliser une déformation libre comme preuve d’une correction physique.
- Démarrer la dérotation planétaire à partir des empilements de vidéos courtes. L’éventuelle correction à l’intérieur d’une longue vidéo est une étude distincte : elle n’est pas déclarée acquise par la dérotation des empilements.
- Vérifier l’étendue temporelle utilisable selon l’objet, l’échantillonnage et les détails. Ne pas imposer une durée universelle. En cas d’heure incertaine, demander une correction ou rendre indisponible le mode qui en dépend.
- Prévoir des traitements ou exclusions explicites pour anneaux, satellites, ombres et phénomènes évolutifs. Documenter les situations où la dérotation reste déconseillée.
- Combiner les séries monochromes R, V, B en respectant les temps d’acquisition et les différences de résolution ; distinguer assemblage couleur et compensation de rotation.
- Produire une animation des observations réellement acquises, sans images temporelles inventées. Conserver les dates réelles, avec choix explicite de la cadence de lecture.
- Préparer une présentation annotée séparée de l’image scientifique : UTC, objet, filtres, équipement, auteur et éphémérides si leur calcul est vérifié. Documenter les exigences des bases visées avant d’annoncer un export compatible ; aucun envoi automatique prévu.

### Sortie et validation

Séries couleur et monochromes reproductibles, rotations distinguées et animations datées. Comparaisons avant/après au centre, au limbe et dans les anneaux, avec contrôle des phénomènes mobiles. Toute branche non validée reste indisponible et explicitement documentée. Vérifier les dates et les éphémérides avec une source indépendante avant leur emploi dans les exports.

## P5 — consolider et préparer la diffusion de V2

### Travaux

- Compléter la matrice caméras/formats/objets/systèmes réellement testée. Ajouter d’autres variantes ou codecs seulement si les acquisitions et le besoin le justifient.
- Mesurer et améliorer temps, mémoire et espace disque. Étudier l’accélération GPU sur les plateformes visées et vérifier les écarts numériques avec la référence CPU ; conserver le parcours CPU si le gain ou la portabilité ne sont pas établis.
- Tester vidéos volumineuses, fichiers tronqués, manque de place, disque externe absent, interruption, annulation et reprise. Revalider l’identité des sources avant de réutiliser un cache.
- Vérifier projet autonome de finition, relocalisation des sources vidéo, anciennes recettes et non-régression du ciel profond. La sauvegarde du projet ne doit pas recopier automatiquement des dizaines de gigaoctets de vidéos.
- Finaliser FR/EN, mini-wiki, clavier, petite fenêtre et réduction des animations. Exécuter les parcours dans les vraies fenêtres macOS, Windows et Linux ; nommer les configurations non testées.
- Préparer les paquets et notes de version avec les limites connues. La publication, l’installation et le déploiement restent des actions séparées soumises aux règles du projet.

### Sortie et validation

Candidate V2 accompagnée d’un rapport de qualité et de performances sur le corpus, d’une matrice de compatibilité et des limites restantes. Aucun seuil de performance ni supériorité sur un logiciel tiers n’est annoncé sans mesures comparables. Les fonctions annoncées disposent d’une preuve sur données réelles ; les branches expérimentales sont identifiées.

## Architecture retenue en P0

Le post-traitement ciel profond fournit le modèle. Chaque opération a ses réglages et un identifiant conservé dans la recette. Le [contrat `Process`](../crates/hp-core/src/process.rs#L117) reçoit une image et en renvoie une autre. Le [registre actuel](../crates/hp-process/src/registry.rs#L21) associe ces opérations à des numéros d’étape. Le planétaire reprend ce principe de modules autonomes avec des entrées adaptées à une séquence vidéo, une sélection ou un empilement.

### Points d’entrée à prévoir

- **Moteur Rust.** Introduire un module de lecture vidéo avec accès progressif et accès par index. Le moteur planétaire, prévu dans le paquet Rust `hp-planetary`, consomme ce lecteur et expose des opérations séparées pour analyser, sélectionner, aligner globalement, aligner localement et empiler. Chaque opération travaille via des entrées et sorties typées. Par exemple, l’analyse produit des mesures par image, la sélection désigne les indices retenus et l’alignement calcule les transformations. Chaque opération peut être exécutée et vérifiée sans Tauri. Le contrat du lecteur permet d’ajouter AVI après SER sans toucher à l’alignement. Le lecteur réside dans le module `video` de ce paquet. Voir les [contrats F22 à F25](planetary-p0/architecture.md). Partager les primitives utiles, comme le dématriçage, après vérification de leur comportement sur les acquisitions planétaires.
- **Commandes Tauri.** Ajouter un adaptateur planétaire à côté de [l’interface d’empilement FITS](../app/src-tauri/src/stacking.rs#L290), puis enregistrer ses commandes dans le [gestionnaire natif](../app/src-tauri/src/lib.rs#L1963). L’adaptateur transmet les requêtes typées et relaie les résultats, la progression, les erreurs et l’annulation. Le moteur pilote l’enchaînement. La première commande utile en P1 ouvre et inspecte une vidéo SER. Ajouter le lancement d’un empilement en P2.
- **Parcours TypeScript.** Prévoir une entrée planétaire depuis l’accueil ou Fichier. Le [contrôleur de l’empilement ciel profond](../app/src/main.ts#L1213) donne le point de raccordement actuel. Un contrôleur planétaire gère la séance et ses étapes, en réutilisant les composants communs de comparaison et d’affichage de progression. La [maquette](planetary-p0/parcours.md) propose « Empiler des vidéos planétaires… » depuis Fichier et l’accueil. Une étape peut présenter plusieurs opérations du moteur.
- **Passage vers la finition.** En P3, ouvrir l’empilement brut avec sa provenance dans un projet de traitement identifié comme planétaire. Le [point d’ouverture commun](../app/src-tauri/src/lib.rs#L263) prépare actuellement l’analyse et l’astrométrie du ciel profond. La création du projet doit sélectionner explicitement le parcours. Pour les traitements image → image, réutiliser `Process` lorsqu’il convient, avec des étapes propres au planétaire et des opérations validées sur ses images. La PSF importée nécessite sa propre gestion des réglages et de la provenance.

### Recette, reprise et premier raccordement

- Utiliser des identifiants d’opération et des versions de calcul indépendants des numéros affichés. Conserver l’identité des vidéos, leurs métadonnées et corrections, le décodage, la sélection, la référence, les transformations, les poids et les paramètres appliqués. Le [schéma de séance v1](planetary-p0/seance.md) distingue les résultats conservés et les caches recalculables.
- Définir les dépendances avant d’ajouter un cache par opération. Un changement de finition repart de l’empilement brut. Un changement de sélection conserve l’analyse compatible et recalcule ce qui dépend des images retenues, y compris les alignements si la référence change. Les aperçus utilisent des résultats du moteur et la validation du calcul complet reste explicite.
- L’empilement brut et sa provenance servent d’entrée au projet de finition autonome. Le projet de séance permet quant à lui de retrouver les acquisitions et de réempiler.
- Commencer par un raccordement réel en P1. Le moteur Rust ouvre une vidéo SER couleur de Jupiter. Tauri transmet ses métadonnées et une image décodée à l’interface, réalisée après validation de la maquette. P2 complète la sélection, l’alignement et l’empilement par modules. La même séance sert à vérifier la transition vers la finition en P3.

## Dépendances et règles de passage

P0 → P1 → P2 → P3 constitue le chemin du premier jalon. P4 s’appuie sur les empilements traçables de P2 et les projets de P3 ; P5 consolide l’ensemble. La compatibilité et les ressources sont contrôlées dès P1, même si la validation de diffusion appartient à P5.

Chaque phase produit son bilan, ses limites et ses preuves. Le passage au travail suivant repose sur le résultat du précédent. Pour un nouvel écran : maquette avec de vraies images → validation d’Arnaud → code → contrôle dans la vraie fenêtre. Une case de la matrice ci-dessous indique un travail prévu, **jamais un état d’avancement**. Le bilan de chaque phase distingue les références, les décisions et les fonctions intégrées.

## Matrice fonctionnalités × phases

La [version interactive du tableau](PLAN-PLANETAIRE-V2-MATRICE.html) permet de rechercher une fonctionnalité et de mettre une phase en évidence. Elle reprend la matrice ci-dessous.

Les quatre points d’entrée du code figurent en fin de tableau. **Créer** marque la phase de la première intégration utilisable. Leur conception commence en P0.

Les tirets signifient « pas de travail spécifique prévu dans cette phase ». Les contrôles de conservation des pixels, de traçabilité et de compatibilité restent transversaux. Les performances GPU sont une étude conditionnelle, pas un prérequis du premier jalon.

Origine des fonctionnalités, indiquée dans la première colonne : **Vidéo · nouveauté** désigne un apport présenté dans un logiciel récent ; **Vidéo · retour** désigne un enseignement d’usage ou de qualité ; **Choix HelloPhotons** désigne notre cadrage et les besoins techniques du parcours. Une nouveauté présentée n’est pas nécessairement une invention de la technique. L’attribution porte seulement sur la partie explicitement nommée, pas sur toute la ligne ni sur les algorithmes à développer. Les repères renvoient à la conférence analysée, sans affirmer l’état actuel des logiciels.

| Fonctionnalité | P0 · Références | P1 · Vidéos | P2 · Empilement | P3 · Traitement | P4 · Séries | P5 · Diffusion |
|---|---|---|---|---|---|---|
| F01 · Corpus et références<br>Choix HelloPhotons. | Constituer, comparer | Valider le décodage | Comparer les piles | Vérifier les détails | Vérifier les rotations | Bilan complet |
| F02 · Parcours et mini-wiki<br>**Vidéo · retour — Parcours simplifié.** Gain de temps souligné avec LuckyStackWorker (13:47). Mini-wiki et parcours guidé : choix HelloPhotons. Repère : [13:47](https://www.youtube.com/watch?v=rYGbPUud9RM&t=827s). | Concevoir le parcours | Import et inspection | Sélection et calcul | Finition guidée | Lots et chronologie | FR/EN et accessibilité |
| F03 · Lecture SER<br>Choix HelloPhotons. | Définir les variantes | Lire et indexer | Alimenter le moteur | — | Lire les lots | Couverture réelle |
| F04 · Lecture AVI non compressée<br>Choix HelloPhotons. Reportée sans phase fixée. | Référence I420 conservée | — | — | — | — | — |
| F05 · Signal, Bayer et profondeur<br>Choix HelloPhotons. | Fixer les règles | Décoder sans perte | Valider le dématriçage | Préserver le signal | Cohérence intercaptures | Matrice de compatibilité |
| F06 · Dates et métadonnées<br>Choix HelloPhotons. | Définir la provenance | Lire et corriger | Tracer la sélection | Conserver la provenance | Temps et filtres | Vérifier les exports |
| F07 · Tri et qualité estimée<br>**Vidéo · nouveauté — PLD · sélection entre captures.** PLD : tri et pondération des empilements par qualité (19:02). Classement des images vidéo : à concevoir. Repère : [19:02](https://www.youtube.com/watch?v=rYGbPUud9RM&t=1142s). | Choisir les témoins | Inspecter les images | Classer et sélectionner | Comparer les sélections | Sélection entre captures | Vérifier les cas limites |
| F08 · Alignement global<br>Choix HelloPhotons. | Définir les essais | — | Centrer et stabiliser | — | Harmoniser les captures | Valider le corpus |
| F09 · Alignement local<br>Choix HelloPhotons. | Définir les essais | — | Zones et confiance | Examiner les artefacts | Vérifier avant dérotation | Valider le corpus |
| F10 · Empilement et pondération<br>**Vidéo · nouveauté — Planet Engine · empilement.** Planet Engine : nouvel empileur présenté (21:02). Algorithme et pondération HelloPhotons : à concevoir. Repère : [21:02](https://www.youtube.com/watch?v=rYGbPUud9RM&t=1262s). | Établir les références | — | Piles et sélections | Ouvrir le résultat | Combiner les captures | Qualité et reproductibilité |
| F11 · Calibration facultative<br>Choix HelloPhotons. | Évaluer les besoins | Lire les métadonnées | Tester darks, flats, pixels | Tracer les corrections | Cohérence des lots | Documenter le support |
| F12 · Alignement et assemblage RVB<br>**Vidéo · nouveauté — Planet Engine · RVB en P4.** Planet Engine : assemblage couleur depuis les séries R/V/B (23:05). Apport en P4 ; alignement P3 classique. Repère : [23:05](https://www.youtube.com/watch?v=rYGbPUud9RM&t=1385s). | Prévoir couleur et mono | Identifier les canaux | Empiler chaque canal | Aligner les canaux | Assembler les séries RVB | Valider couleur et mono |
| F13 · Netteté et PSF<br>**Vidéo · nouveauté — LuckyStackWorker · PSF et profils.** LuckyStackWorker : PSF importée et réglages conservés (13:16). Multiéchelle : choix HelloPhotons. Repère : [13:16](https://www.youtube.com/watch?v=rYGbPUud9RM&t=796s). | Définir les références | — | Conserver la pile brute | Multiéchelle et PSF | Profils par montage | Vérifier les détails |
| F14 · Bruit, contraste et couleurs<br>**Vidéo · retour — Préservation des détails.** Comparaisons sur Saturne : détails effacés et contours artificiels (17:06). Protections HelloPhotons : à concevoir. Repère : [17:06](https://www.youtube.com/watch?v=rYGbPUud9RM&t=1026s). | Définir les témoins | — | Mesurer le résultat brut | Régler et protéger | Harmoniser les séries | Vérifier les artefacts |
| F15 · Images déjà empilées<br>Choix HelloPhotons. | Définir les échanges | — | Préparer les références | Import TIFF/FITS | Import de séries | Compatibilité des échanges |
| F16 · Projets et recettes<br>Choix HelloPhotons. | Concevoir le schéma | Identifier les sources | Tracer et reprendre | Projet réouvrable | Session multicaptures | Anciens projets et relocalisation |
| F17 · Dérotation du champ<br>**Vidéo · nouveauté — PLD · rotation du champ.** PLD : estimation et correction automatiques de rotation du champ (18:40). Repère : [18:40](https://www.youtube.com/watch?v=rYGbPUud9RM&t=1120s). | Définir les cas | Conserver les temps | — | — | Corriger et vérifier | Limites documentées |
| F18 · Dérotation planétaire<br>**Vidéo · nouveauté — LuckyStackWorker et PLD · dérotation.** LuckyStackWorker et PLD : dérotation simplifiée des images (12:43 ; 14:36). Repère : [12:43](https://www.youtube.com/watch?v=rYGbPUud9RM&t=763s) ; [14:36](https://www.youtube.com/watch?v=rYGbPUud9RM&t=876s). | Définir le protocole | Conserver les temps | Piles de vidéos courtes | — | Déroter les empilements | Validation par objet |
| F19 · Lots, animations et annotations<br>**Vidéo · nouveauté — PLD · animations et annotations.** PLD : animations (15:20) et légendes automatiques des observations (16:06). Gestion des lots : choix HelloPhotons. Repère : [15:20](https://www.youtube.com/watch?v=rYGbPUud9RM&t=920s) ; [16:06](https://www.youtube.com/watch?v=rYGbPUud9RM&t=966s). | Définir les sorties | — | — | Export fixe | Lots et exports de séries | Formats et métadonnées |
| F20 · Ressources et accélération<br>**Vidéo · nouveauté — Planet Engine · GPU en P5.** Planet Engine : accélération GPU (23:44). Mémoire, caches et reprise : choix HelloPhotons. Repère : [23:44](https://www.youtube.com/watch?v=rYGbPUud9RM&t=1424s). | Mesurer les références | Lecture bornée | CPU, caches, annulation | Réactivité des aperçus | Budget des lots | Optimiser ; GPU si validé |
| F21 · Multiplateforme et robustesse<br>Choix HelloPhotons. | Choisir les machines | Lecteurs et erreurs | Interruption et reprise | Parcours complet Jupiter | Parcours de séries | Qualification des paquets |
| F22 · Moteur Rust planétaire<br>Choix HelloPhotons. | Définir les contrats du lecteur et des opérations | **Créer** le lecteur et le module d’inspection. Premier SER de Jupiter | Ajouter les modules d’analyse, de sélection, d’alignement et d’empilement | Transmettre l’empilement et sa provenance | Ajouter les opérations sur les séries | Vérifier les performances du moteur |
| F23 · Commandes Tauri planétaires<br>Choix HelloPhotons. | Définir les requêtes, réponses et erreurs | **Créer** la commande d’inspection. Renvoyer les métadonnées et une image | Ajouter lancement, progression et annulation de l’empilement | Ajouter l’ouverture du projet de finition | Ajouter les commandes de traitement des séries | Vérifier sur les trois systèmes |
| F24 · Entrée et parcours planétaire<br>Choix HelloPhotons. | Maquetter l’accès et l’inspection | **Créer** l’entrée et le contrôleur. Afficher l’image décodée après validation de la maquette | Ajouter les étapes de sélection et d’empilement | Ouvrir le parcours de finition planétaire | Ajouter le parcours de séries | Vérifier clavier, FR/EN et petite fenêtre |
| F25 · Passage de l’empilement vers la finition<br>Choix HelloPhotons. | Définir le contrat de transfert et la provenance | — | Produire l’empilement brut et sa provenance | **Créer** le passage au projet planétaire réouvrable, même sans les vidéos | Ouvrir aussi les empilements de séries | Vérifier la réouverture et les anciens projets |

## Conditions de réussite de V2

- Une acquisition prise en charge mène à un empilement puis une finition sans conversion manuelle obligatoire dans un autre logiciel.
- Le résultat et la recette se rouvrent ; l’empilement brut reste disponible et les sources sont intactes.
- Les choix de sélection et les limites du traitement sont compréhensibles sur les images de l’utilisateur.
- Jupiter, Saturne et Mars disposent d’un bilan réel ; chaque cas couleur, mono ou dérotation annoncé dispose de ses propres preuves.
- Les ressources, formats, systèmes testés et limites restantes sont documentés. Les anciens traitements ciel profond conservent leur résultat de référence.

## Sources et contexte

- [Conférence de Jean-Luc Dauvergne — nouveautés en imagerie planétaire, RCE 2026](https://www.youtube.com/watch?v=rYGbPUud9RM). Repères issus des sous-titres : automatisation et PSF à 12:02 ; séries et annotations à 15:20 ; limites sur Saturne à 17:06 ; empilement à 21:02 ; acquisition d’une PSF à 41:47. Retours d’usage, pas protocole de validation de notre moteur.
- [Diapositives officielles de la conférence](https://media.afastronomie.fr/RCE/RCE2026/S02-J1_DAUVERGNE.pdf).
- [Principes du projet](../CLAUDE.md#image-vraie-interface-parlante-approche-validée-le-22122026), [roadmap](ROADMAP.md) et [empilement ciel profond](PLAN-STACKING.md).

Les logiciels cités dans la conférence constituent des références de comparaison possibles. Leurs fonctions, licences et versions devront être revérifiées au moment des essais. Ce plan ne suppose aucune intégration d’un moteur externe.
