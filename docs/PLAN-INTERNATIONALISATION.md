# Internationalisation de HelloPhotons — plan et suivi

Plan accepté le 23 décembre 2026. Première vague autorisée le même jour.

Autorisation ultérieure : terminer l'ensemble du plan. [Registre actif et enchaînement des délégations](i18n/EXECUTION-COMPLETE.md).

**Clôture d’intégration le 24/12/2026.** Lots 0 à 8 terminés sur le périmètre local macOS Apple Silicon testé. Français/anglais activés en production selon préférence et système. [Recette finale indépendante](i18n/REVUE-ET-RECETTE-FINALE.md), preuves relues par le coordinateur. Aucun défaut bloquant ouvert. Cette clôture ne qualifie pas la diffusion : Windows, Linux, Mac Intel, VoiceOver et parcours exhaustif des sélecteurs système restent à vérifier. Aucune installation ni publication effectuée.

## Objectif et décisions

- HelloPhotons et ByeByeDonut entièrement disponibles en français et en anglais, hors ligne.
- Français de référence rédactionnelle pendant la migration ; anglais complet pour la diffusion.
- Première ouverture : français si le système est francophone, anglais sinon. Choix explicite mémorisé dans les réglages, prioritaire sur le système. Un redémarrage peut être demandé pour appliquer un changement.
- Catalogues séparés, clés sémantiques stables en anglais, phrases complètes et paramètres nommés. Pluriels et formatage adaptés à la langue.
- Conservation des formulations françaises validées, sauf correction explicitement justifiée.
- Aucun renommage général des fonctions, fichiers ou commentaires. Nouveaux identifiants en anglais.
- Identifiants persistants, recettes, projets, paramètres et pixels indépendants de la langue. Compatibilité des anciens projets préservée.
- Ajouter une langue ne doit plus nécessiter de modifier chaque écran.

## Périmètre et limites

Inclus : interface générale, post-traitement, empilement, messages utilisateurs Rust, ByeByeDonut Python/Qt autonome et intégré, aide et mini-wiki, contenus d'accueil, nombres, dates, pluriels et accessibilité.

Hors périmètre : refonte des traitements, traduction générale des commentaires, renommage des formats persistants, traduction automatique des sorties des moteurs tiers, site public et documents internes de développement. Les textes de distribution destinés aux utilisateurs seront inventoriés et leur prise en charge explicitée avant la livraison.

Pas d'installation, publication, déploiement, commit ou push implicite. Après les premières vagues, Arnaud autorise explicitement le 23/12/2026 de terminer toute l'intégration multilingue et tout ce plan. Tous les lots restants sont autorisés, sans nouvelle validation de lancement.

Les règles de CLAUDE.md font foi. Toute nouvelle présentation, notamment le choix de langue, nécessite une maquette avec de vraies images et la validation d'Arnaud avant son code. Les travaux indépendants continuent pendant cette validation. Pas de validation répétée pour chaque chaîne extraite.

## Organisation

Huit agents spécialisés ; le coordinateur principal assure l'intégration et le suivi. Au maximum trois sous-agents actifs simultanément. Un seul responsable écrit un fichier partagé à un instant donné, en particulier main.ts, les types et les catalogues communs. Les dictionnaires seront répartis par domaine après définition du contrat.

| Agent | Mission | Modèle | Raisonnement |
|---|---|---|---|
| A1 | Architecture, inventaire et socle | gpt-6.3-astra | high |
| A2 | Terminologie astrophoto et rédaction FR/EN | gpt-6.3-astra | high |
| A3 | Interface générale et post-traitement | gpt-6.2-sol | high |
| A4 | Empilement | gpt-6.2-sol | high |
| A5 | Rust et compatibilité | gpt-6.2-sol | high |
| A6 | Python et Qt | gpt-6.2-sol | high |
| A7 | Mini-wiki et aide | gpt-6.2-astra | high |
| A8 | Revue indépendante et recette | gpt-6.3-astra | high |

Disponibilité de gpt-6.3-astra vérifiée dans T3 Code le 23/12/2026. Vérifier les autres modèles au lancement des vagues concernées ; ne pas substituer silencieusement un modèle indisponible.

## Lots et Definition of Done

### Lot 0 — Inventaire et contrat commun · A1

Recenser les contenus visibles, leurs sources, les textes persistés et les dépendances à la langue. Définir clés, paramètres, pluriels, formatage, repli, contenus riches et transmission de langue entre applications.

Terminé lorsque :
- Chaque zone possède un responsable et un périmètre explicite, avec chemins et exemples observés.
- Les données métier et les textes affichés sont distingués ; les dépendances à des libellés français sont qualifiées (fonctionnement ou diagnostic/test).
- Les erreurs Rust et externes, les anciens projets, les identifiants du wiki et les formats machine ont une stratégie documentée.
- Les lots suivants disposent d'un contrat concret et d'exemples cohérents pour TypeScript, Rust et Python/Qt, sans implémentation.
- Les volumes sont mesurés ou explicitement annoncés comme estimés, et les inconnues sont recensées.

Livrable exclusif A1 pour la vague 1 : [Inventaire et contrat](i18n/INVENTAIRE-ET-CONTRAT.md).

### Lot 1 — Glossaire et échantillon de référence · A2

Établir les termes anglais usuels en astrophotographie. Préparer un échantillon réel : étape, erreur, bilan, aide et choix de langue. Distinguer stretching d'affichage et traitement appliqué ; ne pas modifier les formulations françaises validées sans le signaler.

Terminé lorsque :
- Un glossaire fixe les termes, distinctions, unités et conventions de rédaction.
- Les traductions conservent le sens, les actions et le niveau de prudence ; les choix sont appuyés sur des documentations publiques lorsque nécessaire, jamais sur du code tiers.
- Les marques, crédits et licences à préserver sont recensés.
- L'échantillon cite ses sources dans le projet et les arbitrages ouverts sont explicites.
- Les besoins de maquette sont définis. La validation visuelle reste à faire avant le code des nouvelles présentations ; un glossaire documentaire n'est pas une maquette validée.

Livrable exclusif A2 pour la vague 1 : [Glossaire et échantillon](i18n/GLOSSAIRE-ET-ECHANTILLON.md).

### Lot 2 — Socle bilingue · A1

Implémenter catalogues, sélection initiale, préférence, traduction et formatage ; migrer une petite zone pilote avant généralisation.

Terminé lorsque :
- FR et EN se chargent hors ligne ; priorité préférence/système/repli vérifiée.
- Clés et paramètres manquants détectés automatiquement ; pluriels zéro/un/plusieurs couverts.
- Les chaînes riches et paramètres ne permettent pas une injection HTML par les données.
- La préférence ne modifie aucun traitement ; la zone pilote française reste conforme.
- Le contrat est éprouvé avant le lancement des migrations de domaines.

### Lot 3 — Interface générale et post-traitement · A3

Accueil, menus, réglages, étapes, comparateurs, historique, export, confirmations, infobulles et accessibilité.

Terminé lorsque :
- Tous les textes du périmètre passent par les catalogues ; aucune dépendance fonctionnelle aux libellés.
- Actions, raccourcis et accessibilité utilisables en FR/EN.
- Textes essentiels lisibles dans une petite fenêtre ; langue du document mise à jour.
- Formulations et comportements français validés conservés.

### Lot 4 — Empilement · A4

Importation, inventaire, calibration, progression, exclusions et rapports ; durées, dates, températures, nombres et pluriels.

Terminé lorsque :
- États et motifs compréhensibles en FR/EN, y compris sans flats, poses rejetées et en-têtes incomplets.
- Associations, seuils et exclusions inchangés.
- Rapports affichés dans la langue choisie sans casser les anciens projets.
- Progression réelle préservée ; formats affichés distincts des formats machine.

### Lot 5 — Messages Rust et compatibilité · A5

Séparer messages utilisateurs et détails techniques avec codes stables et paramètres lorsque nécessaire.

Terminé lorsque :
- Erreurs maîtrisées traduisibles sans analyser leur phrase ; diagnostics utiles conservés.
- Sorties externes brutes identifiées comme telles avec contexte traduit, sans traduction hasardeuse de chemins ou messages tiers.
- Projets et recettes anciens lisibles ; aucun identifiant persistant renommé pour sa langue.
- Changement de langue sans effet sur les pixels des cas de référence déterministes, à entrée et paramètres identiques.

### Lot 6 — ByeByeDonut · A6

Éditeur Qt commun, dialogues, états des points, export et partage facultatif.

Terminé lorsque :
- Version intégrée dans la langue de HelloPhotons ; version autonome conforme à la politique commune.
- Traductions communes aux deux usages, cohérence terminologique avec l'application principale.
- Consentements de même portée ; pointage, correction, annulation et export inchangés.
- FR/EN vérifiés dans la vraie fenêtre, y compris erreurs et pluriels.

### Lot 7 — Mini-wiki et aide · A7, relecture A2

Fiches, résumés, définitions, descriptions d'accueil et recherche.

Terminé lorsque :
- Corpus prévu disponible en FR/EN hors ligne.
- Liens, renvois et identifiants historiques conservés ; recherche et infobulles dans la langue choisie.
- Formules, références, crédits et licences préservés.
- Aucun contenu français dans le parcours anglais hors exception explicitement recensée.

### Lot 8 — Recette indépendante · A8

Terminé lorsque :
- Contrôles de catalogues et tests pertinents réussis ; couverture rapportée sans prétendre qu'une simple recherche textuelle prouve l'exhaustivité.
- Parcours FR/EN couvrant ouverture, empilement, traitement, ByeByeDonut, sauvegarde et réouverture.
- Affichage localisé et saisie numérique non ambiguë ; sérialisation machine indépendante de la langue.
- Paramètres et résultats des cas de référence inchangés par la langue.
- Contrôles natifs réalisés et plateformes restant à vérifier explicitement distingués.
- Aucun défaut bloquant ouvert ; limites non bloquantes consignées.

## Séquencement

| Vague | Travail | Condition de sortie |
|---|---|---|
| 1 | A1 lot 0 + A2 lot 1 documentaire | Inventaire, contrat et glossaire relus par le coordinateur ; arbitrages visibles recensés |
| 2 | A1 lot 2 + A2 traductions et références | Pilote bilingue vérifié ; maquette validée avant code de la nouvelle présentation |
| 3 | A3 lot 3 + A5 lot 5 + A6 lot 6 | Interface principale, messages Rust et Qt intégrables |
| 4 | A4 lot 4 + A7 lot 7 ; relecture A2 dans la limite de concurrence | Couverture fonctionnelle complète |
| 5 | A8 lot 8 ; corrections par responsables | Recette finale réussie |

Toutes les vagues sont désormais autorisées. Le coordinateur enchaîne les lots selon leurs dépendances et la limite de trois agents. La variante A et la relance sont déjà validées ; conserver les présentations existantes pendant extraction, sans refonte. Les phases peuvent se chevaucher pour des périmètres indépendants.

## Règles de remise et de suivi

Chaque agent remet : périmètre et fichiers modifiés, clés/traductions ou décisions ajoutées, vérifications et résultats, exceptions, points ouverts et verdict sur sa Definition of Done. Aucun sous-agent supplémentaire sans demande du coordinateur.

Le coordinateur est seul responsable du présent tableau et de l'intégration. Un lot compilé n'est pas nécessairement terminé. États : À faire / En cours / À relire / Bloqué / Terminé.

| Lot | Responsable | État | Preuves / prochaine action |
|---|---|---|---|
| 0 | A1 | Terminé | Inventaire et contrat relus ; décomptes principaux et dépendances critiques vérifiés. Contrat proposé prêt pour le pilote, sans validation native. |
| 1 | A2 | Terminé | Livrable documentaire relu : glossaire, 23 états, erreurs, bilans, aide et consentement. Choix proposés et validation visuelle restent ouverts avant implémentation. |
| 2 | A1 + A2 | Terminé | Socle/pilote/sélecteur validé livrés ; A1 rapporte 185 tests, build et compilation native réussis, contrôle Tauri petite fenêtre. Activation globale et limites a11y/OS reprises par intégration finale/A8. |
| 3 | A3 | Terminé | Interface et post-traitement raccordés ; préférence/session, variantes, brouillons et comparaisons vérifiés. Dialogues et wiki corrigés à 760 × 540 / 130 %. Recette finale macOS arm64, limites a11y/OS explicites. |
| 4 | A4 | Terminé | IC5070 auto FR/EN identique à la référence ; arrêt/reprise réel, détaillé 11 poses / 1 320 s, archive sans sources et consentements FITS vérifiés sur copies. Associations et données préservées. |
| 5 | A5 | Terminé | 550 clés natives par langue, transport structuré et compatibilité historique. 328 tests Rust réussis, 25 ignorés ; reprises ciblées finales hp-stack/GHS. Références pixels et paramètres relues après réouverture. |
| 6 | A6 | Terminé | 81 tests Python réussis ; helper embarqué lancé depuis HelloPhotons en langue opposée au système, application/annulation/rétablissement et autonome FR/EN contrôlés. Pixels FITS/XISF comparés. |
| 7 | A7 puis A2 | Terminé | 77 articles et 88 constellations par langue ; relecture A2 et corrections A7 terminées. Recherche, liens, photos, formules, solutions et clavier contrôlés dans quatre parcours natifs FR/EN à 100/130 %. |
| 8 | A8 | Terminé | Rapport indépendant reçu : 14 parcours du paquet final réussis, aucun bloquant. Coordinateur : preuves check-final/compare/proof, 417 empreintes sources et signature stricte vérifiées. Limites plateformes/VoiceOver/OS consignées. |

## Journal

- 23/12/2026 : Arnaud demande de terminer toute l'intégration et tout le plan. Autorisation globale enregistrée ; aucune demande de lancement de vague supplémentaire requise. A1 termine le socle/sélecteur, A5 et A6 lancés sur périmètres indépendants. Prochains créneaux : A3 puis A4/A7, relecture A2 et revue A8. Installation et publication restent exclues.

- 23/12/2026 : plan accepté puis enregistré ; première vague autorisée. Changements utilisateur préexistants dans docs/DISTRIBUTION.md, docs/lots/LOT-20.md, website/index.html et docs/PLAN-NORME-ETAPES.md : à préserver.
- 23/12/2026 : première vague lancée en arrière-plan sur gpt-6.3-astra, reasoningEffort=high, checkout partagé et périmètres d'écriture disjoints. Les résultats réveillent le coordinateur ; aucune vague suivante déclenchée.

- 23/12/2026 : A2 terminé et livrable relu par le coordinateur. Les 53 occurrences de liens locaux du document livré pointent vers des chemins présents. Cohérence vérifiée avec les propositions en-GB et repli documentaire A1, sans conclure la revue technique du lot 0. Le lot 1 documentaire est terminé ; anglais britannique, statuts Accepted/Added/Rejected, numérotation 2 bis/2 ter et sélecteur restent des propositions pour le pilote. Aucun code modifié dans ce lot ; aucun essai natif revendiqué. Les changements applicatifs observés dans l'arbre partagé proviennent d'autres travaux et sont préservés.

- 23/12/2026 : A1 terminé et livrable relu par le coordinateur. Décomptes principaux reproduits : 56 TS, 97 Rust applicatifs/bibliothèques, 23 Python hors tests, 75 Markdown et 88 constellations. Chemins des liens locaux présents ; dépendances actives à « annulé », « saturé », « hors plage » et à l'ancre des notes de version vérifiées dans les sources. Contrat cohérent avec A2. Première vague documentaire terminée, sans implémentation ni validation native. Pilote proposé : lecteur SD de recette, zone en lecture seule. La maquette du sélecteur reste à préparer/valider avant son code. Distribution et MCP à qualifier explicitement avant diffusion ; aucun lancement automatique de la vague 2.

- 23/12/2026 : Arnaud autorise « lance la vague 2 ». A1 et A2 relancés dans leurs fils existants, mêmes modèles et raisonnement. A1 possède le socle, les tests et le pilote lecteur SD ; rapport attendu dans [Vague 2 — socle et pilote](i18n/VAGUE2-SOCLE-ET-PILOTE.md). A2 possède la rédaction et la maquette dans `mockups/i18n-vague2/` ; rapport attendu dans [Rédaction et maquette](i18n/PILOTE-REDACTION-ET-MAQUETTE.md). Sélecteur à valider avant intégration ; pas de bascule globale prématurée d'une application encore majoritairement FR. Aucun lancement de vague 3.

### Délégations de la vague 2

23/12/2026 : Arnaud répond « ok » à la validation de la variante A (trois choix visibles) et du changement de langue au prochain démarrage. A1 poursuit seul l'intégration et les contrôles restants. Ne pas proposer en usage normal une traduction globale encore incomplète ; contexte de diagnostic explicite pendant la transition. Aucune nouvelle validation de cette variante à demander. Installation et vague 3 non autorisées par cet accord.

- Tâche A1 après validation : `node:delegated-task:command%3Amcp%3Aa415e883-48a6-491c-84e2-a04f577ef957%3Athread-send%3A31944552-7515-4c17-9112-d1ef8c52ad33`

23/12/2026 : [revue d'intégration du coordinateur](i18n/REVUE-INTEGRATION-VAGUE2.md) effectuée à la demande d'Arnaud. Tests et build réussis ; prévisualisation de la maquette sans erreur console à 728 px. Variante A recommandée, validation d'Arnaud et contrôle natif restant avant clôture du lot.

Point d'avancement du 23/12/2026 : les deux agents ont remis leurs livrables dans leurs fils. Rapports présents dans `docs/i18n/VAGUE2-SOCLE-ET-PILOTE.md` et `docs/i18n/PILOTE-REDACTION-ET-MAQUETTE.md`, maquette dans `mockups/i18n-vague2/index.html`. Les résultats de tests sont rapportés par A1, non relancés par le coordinateur lors de ce point de situation. Ne pas confondre contrôles WebKit isolés/DOM substitué et recette dans l'application complète. Aucun déploiement ni vague 3.

**Reprise autorisée par Arnaud le 23/12/2026 (« tu peux relancer »).** Les tâches précédentes ont été confirmées interrompues. Reprise dans les mêmes fils avec les mêmes périmètres, sur les sources actuelles après la norme des étapes lot 7. Les modifications utilisateur et travaux partiels sont préservés.

Tâches actives après reprise :

- A1 : `node:delegated-task:command%3Amcp%3Aa415e883-48a6-491c-84e2-a04f577ef957%3Athread-send%3Afa623024-77df-43e6-8fc4-eb70830b42ef`
- A2 : `node:delegated-task:command%3Amcp%3Aa415e883-48a6-491c-84e2-a04f577ef957%3Athread-send%3A1d45ab12-fdb0-4743-a17f-a634c8c7c0d3`

Tâches interrompues avant reprise, conservées pour traçabilité :

- A1 : `node:delegated-task:command%3Amcp%3Ad1e04e9c-a2e4-4b97-9f09-5632cf2ac835%3Athread-send%3A7da564a9-8aef-434d-81b7-f629812114e8`
- A2 : `node:delegated-task:command%3Amcp%3Ad1e04e9c-a2e4-4b97-9f09-5632cf2ac835%3Athread-send%3Aa5806b0c-2595-44a2-a226-47a74a58804b`

### Délégations de la vague 1

- [I18N A1 — inventaire et contrat technique](t3-thread://v2/8cacb507-c01d-4543-8e06-6eca9f3dcc45/thread:delegated-task:command%3Amcp%3Ad1e04e9c-a2e4-4b97-9f09-5632cf2ac835%3Adelegate-task%3A7c122e27-0010-49fc-8cb5-a48c3819cde7)
  - taskId : `node:delegated-task:command%3Amcp%3Ad1e04e9c-a2e4-4b97-9f09-5632cf2ac835%3Adelegate-task%3A7c122e27-0010-49fc-8cb5-a48c3819cde7`
- [I18N A2 — glossaire et rédaction FR-EN](t3-thread://v2/8cacb507-c01d-4543-8e06-6eca9f3dcc45/thread:delegated-task:command%3Amcp%3Ad1e04e9c-a2e4-4b97-9f09-5632cf2ac835%3Adelegate-task%3A2cd9c0f7-deee-4ca1-9575-2eb7a3d3f147)
  - taskId : `node:delegated-task:command%3Amcp%3Ad1e04e9c-a2e4-4b97-9f09-5632cf2ac835%3Adelegate-task%3A2cd9c0f7-deee-4ca1-9575-2eb7a3d3f147`
