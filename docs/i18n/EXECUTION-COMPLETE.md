# Exécution complète autorisée — registre du coordinateur

23/12/2026. Arnaud demande de terminer toute l'intégration et tout le plan. Cette autorisation remplace les anciennes mentions historiques « vague suivante non autorisée ». Ne pas attendre une nouvelle demande après remise d'un lot. Installation, publication, commit/push et site public restent exclus.

Les notifications de fin réveillent le coordinateur : lire les résultats, intégrer/corriger, actualiser le suivi et lancer le prochain lot dépendant. Maximum trois agents actifs. Les modèles et DoD du [plan](../PLAN-INTERNATIONALISATION.md) restent applicables.

## Tâches actives au lancement de l'exécution complète

| Agent | taskId | Périmètre réservé |
|---|---|---|
| A1 | `node:delegated-task:command%3Amcp%3Aa415e883-48a6-491c-84e2-a04f577ef957%3Athread-send%3A31944552-7515-4c17-9112-d1ef8c52ad33` | Socle, registre, sélecteur, pilote, tests correspondants |
| A5 | `node:delegated-task:command%3Amcp%3Aa415e883-48a6-491c-84e2-a04f577ef957%3Adelegate-task%3A93317790-d681-49d2-a9f3-a7f95c34a422` | Rust, transport, native.ts/native-schema.ts et native.json FR/EN |
| A6 | `node:delegated-task:command%3Amcp%3Aa415e883-48a6-491c-84e2-a04f577ef957%3Adelegate-task%3A7c33b8d1-ec81-48a3-9ede-399c4d57ee55` | Python/Qt, ressources dust.json, packaging ByeByeDonut |

- [I18N A5 — Rust, messages et compatibilité](t3-thread://v2/8cacb507-c01d-4543-8e06-6eca9f3dcc45/thread:delegated-task:command%3Amcp%3Aa415e883-48a6-491c-84e2-a04f577ef957%3Adelegate-task%3A93317790-d681-49d2-a9f3-a7f95c34a422)
- [I18N A6 — ByeByeDonut Python et Qt](t3-thread://v2/8cacb507-c01d-4543-8e06-6eca9f3dcc45/thread:delegated-task:command%3Amcp%3Aa415e883-48a6-491c-84e2-a04f577ef957%3Adelegate-task%3A7c33b8d1-ec81-48a3-9ede-399c4d57ee55)

## Enchaînement prévu sans nouvelle demande de lancement

1. À la fin d'A1, relire la livraison et passer la propriété du registre/main/index.html à A3. Lancer A3 (`gpt-6.2-sol`, high) : interface générale/post-traitement, langue de session, raccordements natifs documentés A5, catalogues de domaine. Fichiers stack* et wiki réservés aux autres lots.
2. À libération d'un créneau, lancer A4 (`gpt-6.2-sol`, high) sur stack*, catalogues stack ; coordonner codes de motifs/progression A5. Ne pas modifier main/index/socle directement, transmettre les raccordements à A3/coordinateur.
3. Créneau suivant : A7 (`gpt-6.2-astra`, high) sur wiki/contenus/accueil, corpus anglais parallèle complet, nouveaux titres du lot 7, liens explicites et identifiants historiques préservés. Vérifier modèle disponible avant lancement.
4. Relancer A2 pour relecture indépendante de tous les domaines et du corpus anglais quand leur contenu est présent. Corriger les écarts, sans refonte rédactionnelle française.
5. Coordinateur : intégration des domaines, métadonnées/ressources de distribution bilingues utiles au produit, clarification du MCP (interface séparée, schémas/lecture seule inchangés), anciens fichiers et activation globale contrôlée. Pas de changement du site public ni d'envoi externe.
6. Après intégration, lancer A8 neuf (`gpt-6.3-astra`, high) pour revue indépendante avec brief complet et changements actuels, tests et recette FR/EN. Corriger jusqu'à absence de défaut bloquant. Contrôles natifs sur plateformes disponibles, limites réelles consignées, aucune validation inventée.
7. Clore chaque lot seulement avec preuves DoD. Livrer bilan final et liens aux rapports sans installation ni publication implicite. Ne pas redemander les validations de lancement déjà accordées.

Les tâches sont lancées dans le checkout partagé avec propriété des fichiers distincte. Préserver tous les changements utilisateur. A5/A6 produisent des schémas de domaine séparés ; A1 puis A3 raccordent le registre commun. Aucun remaniement des pixels ou des formats persistants pour traduire la présentation.

## Progression du coordinateur après lancement

- 24/12/2026 : **clôture d’intégration** après remise A8 completed. 14 parcours du paquet final FR/EN réussis, aucun bloquant ouvert. Le coordinateur exécute check-final.py, compare.py et proof.py : succès ; vérifie les 417 empreintes sources, le SHA-256 de l’exécutable et codesign strict : succès. Plan lots 0–8 actualisé Terminé sur macOS arm64 testé. Limites de diffusion, Windows/Linux/Intel, VoiceOver et sélecteurs OS explicitement conservées dans le rapport. Aucun agent actif restant, aucune installation/publication.

- 24/12/2026 : A8 ferme le P1 mini-wiki après quatre parcours natifs à 760 × 540, FR/EN et texte 100/130 %. Lecteur 732 × 512 px, 165 titres et 200 sections sans débordement horizontal ; photos, formules et solutions présentes. Retour/recherche, Tab, Échap/Fermer et restitution du focus réussis. Projet et image XISF intacts avant/après ; données des six copies FITS identiques et sauvegardes des en-têtes conformes. Rapport final de recette avec paquet/empreintes et limites encore attendu.

- 24/12/2026 : A8 confirme que le dernier correctif CSS est inclus dans la reconstruction finale en cours. Les refus et accords des dialogues natifs pour une puis deux copies FITS réussissent dans les deux langues. Le parcours détaillé 11 poses / 1 320 s retrouve le FITS de référence A4. Recontrôle mini-wiki à 100/130 %, navigation/clavier et instantanés encore en cours ; ne pas clore le P1 ni le lot 8 avant résultat.

- 24/12/2026 : A8 relève un P1 supplémentaire en petite fenêtre : fiche wiki comprimée dans la colonne image. Correctif CSS ciblé sous 1 100 px intégré ; fiche positionnée dans la fenêtre, marges/défilement existants préservés. Nouveau gel transmis à A8 pour recontrôle FR/EN 100/130 % et paquet final. Les 203 tests/typage précédents portent sur le même produit avant ce seul ajustement CSS ; recette native du correctif encore attendue.

- 24/12/2026 : A2 terminé, relecture complète reçue ; toutes remarques de ressources/interface traitées par coordinateur, Markdown par reprise A7 confirmée terminée. [Corrections finales](CORRECTIONS-INTEGRATION-FINALE.md) et [corrections d’aide](CORRECTIONS-AIDE-RELECTURE.md). 203 tests frontend et typage réussis. Sources produit gelées pour reconstruction/relink final par A8, qui possède toujours les builds. Deux corrections de prose de repli Rust et une erreur GHS incluses dans le gel. A8 a déjà prouvé arrêt/reprise, hôte→Qt, refus réels de variante et égalité pixels/réouverture ; son verdict final reste attendu. Aide hors écran à 130 % corrigée, recontrôle natif en cours. Aucun objectif clôturé prématurément.
  - Reprise A7 taskId : `node:delegated-task:command%3Amcp%3Aa415e883-48a6-491c-84e2-a04f577ef957%3Athread-send%3Abcf5ceb8-31a8-47b2-b880-d248a5b798ba` (completed).

- 24/12/2026 : A4 et A7 confirmés completed ; 77 articles +88 constellations par langue. A8 lancé pour audit et recette native indépendante, constructions Qt et Tauri à sa charge pour éviter concurrence. A2 poursuit relecture linguistique. Production activée dans session.ts après livraison de tous domaines ; 196 tests et typage passent. Les assertions historiques FR reçoivent une locale de test explicite via tests/locale-fixture.mjs ; les scénarios EN conservent leurs choix explicites, aucun forçage de locale dans le code produit.
  - A8 taskId : `node:delegated-task:command%3Amcp%3Aa415e883-48a6-491c-84e2-a04f577ef957%3Adelegate-task%3A6ee4ed48-fbb4-40a0-84c5-edb63995f812`
  - [I18N A8 — revue indépendante et recette finale](t3-thread://v2/8cacb507-c01d-4543-8e06-6eca9f3dcc45/thread:delegated-task:command%3Amcp%3Aa415e883-48a6-491c-84e2-a04f577ef957%3Adelegate-task%3A6ee4ed48-fbb4-40a0-84c5-edb63995f812)
- 24/12/2026 : premiers findings A2/A8 corrigés par coordinateur : variante EN sans faux recalcul, avis d'échec de première sauvegarde distinct, filtres et titre catalogue du bilan localisés, nouvel essai partage explicite pour chaque point, référence Gaia B/V/R et destinations d'aide corrigées. Deux tests directs de saveVariant/confirmation passent ; tests des variantes exécutent la fonction TypeScript réelle avec échec aux deux appels de sauvegarde. Changements de présentation seulement, paramètres source préservés. Autres findings A2 encore attendus ; aucun verdict final.

- 24/12/2026 : A3 confirmé completed. Relecture linguistique A2 lancée sur tous les catalogues et le corpus, gpt-6.3-astra high, rapport seul (pas de mutation concurrente). A7 signale 77+88 FR/EN et build réussi ; alignement terminologique appliqué par coordinateur aux trois clés natives EN : Load and identify, Enhance the target. A2 informé pour relecture cohérente.
  - A2 taskId : `node:delegated-task:command%3Amcp%3Aa415e883-48a6-491c-84e2-a04f577ef957%3Adelegate-task%3Af10d7d4f-5dd8-4272-b542-070cae036526`
  - [I18N A2 — relecture linguistique complète](t3-thread://v2/8cacb507-c01d-4543-8e06-6eca9f3dcc45/thread:delegated-task:command%3Amcp%3Aa415e883-48a6-491c-84e2-a04f577ef957%3Adelegate-task%3Af10d7d4f-5dd8-4272-b542-070cae036526)

- 24/12/2026 : A3 annonce prêt, rapport d'interface livré ; registre wiki raccordé, deux erreurs main corrigées. Le coordinateur a vérifié le typage après correction Markdown et audité 121 marqueurs HTML français. Correction ciblée dans window-text.ts : éviter de doubler l'espace insécable déjà présent dans les traductions Phase 1/2. Test de préservation/idempotence réussi (`tests/window-text.test.mjs`). Pas d'activation production à ce stade.

- 24/12/2026 : contrôle partagé coordinateur : 191 tests réussis, aucun échec ni test ignoré. Parité brute : 77 IDs Markdown FR = 77 EN ; neuf domaines JSON avec mêmes ensembles de clés. La parité n'est pas une relecture linguistique. Le typage ne signale plus main/stack, mais une erreur markdown.ts ligne 43 (attribut string|number) transmise à A7. A4 poursuit recette native EN, résultat FR IC5070 annoncé identique à référence historique. Activation globale toujours différée.

- 23/12/2026 : A3 annonce correction des deux erreurs main et contrôle WKWebView isolé FR/EN. Recontrôle coordinateur : erreurs main effectivement disparues ; erreurs nouvelles dans triageLine de stack-summary transmises à A4, et test parité catalogues échoue sur wiki.json non encore raccordé au registre (A3/A7 informés). Snapshot 191 tests, 190 réussis. La garde de production reste nécessaire ; aucune conclusion de recette complète.

- 23/12/2026 : build global essayé pendant migration active : échec sur `main.ts` (clé `ui.app.zoom` non déclarée et appel d'une variable numérique ligne 3371). Deux défauts transmis au propriétaire A3 ; ne pas annoncer compilation globale réussie à ce stade. Log `/tmp/hellophotons-i18n-integration-build.log`.

- 23/12/2026 : A4 annonce neuf vues raccordées, 112 tests stack FR et typage réussis, couverture EN/compatibilité et recette réelle encore en cours. Le coordinateur a exécuté le contrôle partagé : `npm test` depuis app, 186 tests réussis, aucun échec ni test ignoré dans cet instantané. Aucun verdict final sur la couverture anglaise n'en est déduit. A3 informé de garder la production sous garde jusqu'aux remises A4/A7.

- 23/12/2026 : métadonnées de distribution FR/EN ajoutées par coordinateur (NSIS English/French, Info.plist et ressources macOS localisées, description anglaise de repli). Deux tests configuration/ressources et plutil réussis. Vérification du paquet reconstruit et interfaces OS à reprendre à la recette finale, sans installation implicite.

- 23/12/2026 : A5 confirmé completed. Lot Rust/adaptateur livré avec 550 clés par langue et 318 tests selon rapport ; limites d'intégration et échecs frontend temporaires transmis à A3/A4. A7 lancé dans le créneau libre, gpt-6.2-astra high, pour terminer tout l'aide/accueil. Passation explicite du coordinateur : A7 est désormais seul propriétaire wiki/corpus/welcome, le coordinateur cesse d'y écrire.
  - A7 taskId : `node:delegated-task:command%3Amcp%3Aa415e883-48a6-491c-84e2-a04f577ef957%3Adelegate-task%3Abc5fc89d-818e-44e1-b4a7-9c7b8e65300d`
  - [I18N A7 — aide complète et mini-wiki bilingue](t3-thread://v2/8cacb507-c01d-4543-8e06-6eca9f3dcc45/thread:delegated-task:command%3Amcp%3Aa415e883-48a6-491c-84e2-a04f577ef957%3Adelegate-task%3Abc5fc89d-818e-44e1-b4a7-9c7b8e65300d)

- 23/12/2026 : A6 confirmé completed ; lot Qt autonome/intégré et packaging livrés, 80 tests et mesures natives documentés dans LOT6-BYEBYEDONUT.md. Scénario complet depuis bouton HelloPhotons restant pour l'assemblage. A3 informé de la livraison. A4 lancé dans le créneau libre, gpt-6.2-sol high, fichiers stack* et domaine stack réservés. A3 confirme API sessionLanguage/t/rich/display/native/escapeHtml disponible dans session.ts.
  - A4 taskId : `node:delegated-task:command%3Amcp%3Aa415e883-48a6-491c-84e2-a04f577ef957%3Adelegate-task%3A38c468a9-4b23-44e3-9601-458bc7d649d8`
  - [I18N A4 — empilement complet FR-EN](t3-thread://v2/8cacb507-c01d-4543-8e06-6eca9f3dcc45/thread:delegated-task:command%3Amcp%3Aa415e883-48a6-491c-84e2-a04f577ef957%3Adelegate-task%3A38c468a9-4b23-44e3-9601-458bc7d649d8)

- 23/12/2026 : notification de fin A1 reçue, `task_status` confirme completed. Outils T3 de nouveau accessibles. Socle/pilote/sélecteur livrés avec 185 tests et contrôle Tauri selon rapport, limites natives explicites. A3 lancé dans le créneau libéré sur gpt-6.2-sol high pour l'interface complète et l'API session. A5 et A6 gardent leurs périmètres. Le coordinateur continue le corpus wiki, sans lancer A7 en doublon.
  - A3 taskId : `node:delegated-task:command%3Amcp%3Aa415e883-48a6-491c-84e2-a04f577ef957%3Adelegate-task%3Aed3cbec0-7d91-40f7-a7de-a9c4a300eed5`
  - [I18N A3 — interface générale et traitements](t3-thread://v2/8cacb507-c01d-4543-8e06-6eca9f3dcc45/thread:delegated-task:command%3Amcp%3Aa415e883-48a6-491c-84e2-a04f577ef957%3Adelegate-task%3Aed3cbec0-7d91-40f7-a7de-a9c4a300eed5)

- 23/12/2026 : les appels de lecture des trois fils et de statut A1 retournent `user cancelled MCP tool call`. Ce retour ne prouve pas l'arrêt des agents : ne pas les recréer en double et ne pas reprendre leurs fichiers réservés sans état terminal établi. Le suivi T3 doit être rétabli/revérifié. Le travail indépendant reste possible.
- 23/12/2026 : [distribution bilingue](DISTRIBUTION-FREN.md) implémentée par le coordinateur. Pages FR/EN, notes anglaises de la version courante, schéma manifeste préservé ; 3 tests ciblés réussis. Suite complète d'assemblage à refaire avec minisign (absent actuellement). Aucun statut global terminé.
- 23/12/2026 : contrôle de distribution débloqué avec copie temporaire du binaire officiel Minisign 0.12, signature macOS vérifiée, sans installation système. Les 10 tests de distribution/textes passent. Le coordinateur prend le corpus anglais de l'aide comme périmètre indépendant tant que le suivi T3 est indisponible ; A7 n'a pas été lancé.
- 23/12/2026 : [aide en cours](LOT7-AIDE-EN-COURS.md) : 45 définitions anglaises rédigées, sections bilingues reconnues, génération FR/EN des 88 constellations avec calculs et données inchangés. Le chargement du corpus EN, les autres articles et libellés de vue restent à faire. Périmètre wiki désormais réservé au coordinateur jusqu'à passation explicite.

## Installation demandée après clôture

24/12/2026 : Arnaud demande explicitement « installe la dernier version ». HelloPhotons et ByeByeDonut validés par A8 sont installés dans `/Applications`. Les applications précédentes sont sauvegardées dans `/Users/apple/Library/Application Support/HelloPhotons/Sauvegardes/20261224-145857-avant-i18n`. Signatures strictes et SHA-256 conformes aux paquets testés. HelloPhotons lancé depuis son emplacement installé et processus vérifié. Trace locale : `target/diagnostics/i18n-final/installation.json`. Aucun autre déploiement.
