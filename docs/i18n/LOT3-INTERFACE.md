# Lot 3 · Interface générale et post-traitement

## Contrat de session pour l’empilement et l’aide

Importer `sessionLanguage` depuis `app/src/i18n/session.ts`. Cette constante est résolue une seule fois à l’évaluation du module, avant les vues et index qui l’importent. Le même module expose `t`, `rich`, `display` et `native`, déjà liés à la session. Un changement dans Réglages enregistre le prochain choix sans modifier cette session. `main.ts` initialise l’attribut `lang` du document et transmet `uiLanguage` hors de la recette à ByeByeDonut.

Tant que le coordinateur n’a pas intégré l’empilement et l’aide, `allDomainsReady` maintient la production en français. Les builds de développement permettent la vérification des deux langues par le réglage ordinaire. Une fois la couverture vérifiée, retirer la garde avec le masquage conditionnel du sélecteur. Les domaines de l’empilement et du wiki sont raccordés dans le registre. La recette conjointe détermine le retrait de la garde.

## Couverture de l’interface

Les domaines `ui` et `steps` contiennent respectivement 335 et 471 clés par langue. Le registre commun rassemble aussi `common`, `settings`, `recipe`, `native`, `stack` et `wiki`. Les ressources Qt restent contrôlées par le test de parité du catalogue autonome.

| Surface | Raccordement vérifié dans le code |
|---|---|
| Fenêtre principale | Les titres, menus natifs, réglages, raccourcis, commandes de la vue, réglages de l’empilement, dialogues système, crédit, mise à jour et accessibilité passent par `index.html`, `window-text.ts`, `main.ts`, `app-menu.ts` et `external-tools.ts`. |
| Navigation et traitements | Titres et introductions du moteur, tuiles, annonces des transitions, brouillons, variantes, options et progression dans `step-panel.ts`, `step-tile.ts`, `step-status.ts`, `draft-navigation.ts` et `action-button.ts`. Les diagnostics de scénarios utilisent les données d’état et vérifient les légendes via les mêmes clés lorsqu’une assertion de texte est nécessaire. |
| Formulaires | Identification, recadrage, gradient, Gaia, netteté, optique, bruit, étirement, étoiles, finition et export. Liens vers les identifiants historiques, valeurs des contrôles et identifiants d’étape inchangés. Les noms et les constellations du catalogue de l’identification utilisent le point d’entrée A7. |
| Comparaison et loupe | Légendes, états d’indisponibilité, mesure de zoom, commandes et indications clavier dans `comparison.ts`, `step-comparison.ts`, `detail-loupe.ts` et les calques voisins. Les unités, heures, nombres et pluriels affichés emploient le socle. Le pourcentage français conserve son espace d’origine. |
| Historique, export et lecteur SD | Libellés anglais reconstruits à partir des actions stables, des traitements et des réglages connus. Les libellés historiques sont accessibles dans le détail ou l’infobulle. Le lecteur garde les JPEG de la recette et leur ordre, sans réinterpréter un fichier source ou des réglages. |
| Frontière Rust et Qt | `ipc.ts` demande les rejets structurés en anglais pour les commandes raccordées. `nativeCancelled` reconnaît les deux formes du signal d’annulation. Le diagnostic externe garde son détail original. À l’étape 12, `main.ts` envoie `uiLanguage` hors de `params`. Les reçus, brouillons, paramètres d’export et calculs utilisent les valeurs métier existantes. |

## Valeurs conservées

- Les noms et chemins saisis, marques, crédits, licences, identifiants de formats, champs de modèles de nommage et valeurs du CSV de profils restent des données. Les numéros d’étape intercalés gardent « 2 bis » et « 2 ter » en anglais.
- Les textes techniques de l’OS, de Tauri et des moteurs tiers restent disponibles dans leur forme d’origine. Les boîtes système suivent leur propre localisation. La console continue à exposer le JSON machine de la recette. Les libellés historiques inconnus et les anciens champs non reconnus restent lisibles tels quels.
- Les noms dessinés et la signature dans les exports restent ceux du calcul. Les noms accessibles des repères sont localisés côté fenêtre. Le nom de repli sur disque conserve sa valeur historique.
- Le texte d’accueil et les articles relèvent du lot 7. Le détail de l’empilement relève du lot 4. La garde de production demeure active pour leur recette conjointe.

## Vérifications et remise

- Contrôle TypeScript et build Vite hors ligne dans un dossier temporaire. Avertissement de taille du bloc principal Vite.
- 40 tests ciblés réussis sur le socle, le choix différé de langue, la fermeture pendant ByeByeDonut, le lecteur SD anglais, la progression, les états, l’historique et les comparateurs. Le lecteur conserve l’URL JPEG et le détail original. La suite globale passe avec 195 tests après le raccordement des catalogues de l’empilement et du wiki.
- Contrôle WebKit du bundle de développement en FR et EN à 760 × 540, avec le pont Tauri substitué. Titre de l’étape 1, libellé de langue, réglages et options de taille affichés dans la bonne langue. Dialogue de 608 × 508, marge verticale de 16 px. Aucun rejet JavaScript rapporté sur ce parcours. Contrôle exécuté sans serveur.
- `git diff --check` réussi. L’arbre partagé conserve les changements des autres lots.
- Le code A3 est prêt pour la recette commune. Le parcours Tauri bilingue sur séries réelles, les comparaisons de pixels et le passage HelloPhotons vers la fenêtre Qt réelle restent à vérifier à l’intégration. Les contrôles WebKit et Node portent sur le rendu et le contrat, avec des commandes substituées.
