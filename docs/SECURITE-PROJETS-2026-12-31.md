# Projets non fiables : corrections du 31 décembre 2026

## Défaut corrigé

Les paramètres JSON des recettes pouvaient être rendus comme du HTML avant
validation. Certains champs déclarés numériques en TypeScript acceptaient en
réalité des chaînes venant d'un fichier. La CSP était désactivée. Le même
problème concernait les identifiants de cases et les métadonnées de
l'empilement.

## Protections

- CSP de production : scripts locaux uniquement, gestionnaires d'événements
  interdits, connexions limitées à l'origine de l'application et au canal IPC.
  Objets, cadres, formulaires et changements de base URL interdits. Les images
  locales, aperçus `data:`/`blob:` et polices locales restent disponibles.
- Les styles en ligne sont conservés pour les curseurs, les graphiques et les
  mises en page calculées. Seule la modification automatique de `style-src`
  par Tauri est désactivée ; la protection des scripts reste active. Voir la
  [documentation CSP de Tauri](https://v2.tauri.app/security/csp/).
- Validation de toutes les recettes à la lecture, avant le décodage des images
  et avant leur transmission à la fenêtre : état actif, annulations et
  rétablissements. Deuxième contrôle avant le retour des réglages appliqués.
  Types des moteurs intégrés, champs d'affichage, rotations, formats,
  pourcentages, options externes et sélections de poussières sont contrôlés.
- Les champs HTML signalés sont protégés indépendamment de la CSP : valeurs
  numériques finies pour le recadrage, gradient, bruit, netteté et étirement ;
  échappement des identifiants, du gain et de l'offset de l'empilement.
- Les projets `.hpstack` passent par des types de lecture avant affichage ou
  sauvegarde. Un contrôle commun couvre les bilans autonomes et ceux inclus
  dans un projet, notamment les empreintes des poses et des calibrations.
- RC Astro, GraXpert et StarNet se lancent sans question supplémentaire dans deux
  cas : le programme se trouve à un emplacement d'installation examiné par la
  détection automatique, ou l'utilisateur l'a choisi dans la fenêtre du système
  ouverte depuis les Réglages. Ce choix vaut accord. Il est enregistré par le code
  natif, hors du stockage de la WebView, et lié au chemin réel. Un chemin transmis
  par la WebView sans ce choix n'est jamais lancé : les Réglages invitent à choisir
  à nouveau le programme. Une mise à jour au même emplacement garde l'accord.
  Cet accord ne certifie pas l'identité de l'éditeur du programme.
  *Règle modifiée le 1er janvier 2027. Une confirmation native était auparavant
  demandée, puis redemandée à chaque changement de contenu.*

## Compatibilité

La validation ne réécrit pas les paramètres et ne recalcule aucun traitement.
Les champs historiques absents et les marqueurs `null` des premières archives
restent admis. Les anciennes mesures ne sont pas comparées aux dimensions de
l'image finale, qui peut avoir été recadrée entre-temps. Les aperçus stockés en
annexe sont réattachés à la lecture comme auparavant.

Contrôles effectués sur le Mac :

- 7 projets de traitement : trois NGC 7000 du 18 décembre, le témoin ancien
  sans source, et des projets GraXpert, poussières et étirements successifs.
  Leurs 43 états d'historique passent la réouverture, l'enregistrement dans un
  dossier temporaire et une seconde réouverture. Empreintes des pixels et
  recettes identiques ; étape et espace de travail conservés.
- 11 projets d'empilement et un bilan existants passent les nouveaux contrôles
  sans modification des fichiers, sans exiger la présence des acquisitions.
- Réouverture et affichage dans Tauri d'un NGC 7000 ancien et du témoin avec
  rétablissement de son historique.
- Dans la vraie WebView, violations observées pour `script-src-elem`,
  `script-src-attr` et `connect-src` ; aucun marqueur de script exécuté.
- Une copie de projet dont l'angle contient une balise hostile est refusée
  par la commande native (`expected u16`). Contrôle réussi avec le dernier
  binaire compilé, puis réouverture et affichage d'un NGC 7000 ancien dans
  ce même binaire.
- 293 tests d'interface, dont 7 nouveaux contrôles de sécurité ; 139 tests
  natifs de l'application, 107 des traitements et 51 de l'empilement réussis.
  Compilation TypeScript/Vite et Clippy strict réussis.

Le test du mécanisme de mise à jour échoue depuis le lien `target` sur la
carte SD, comme déjà documenté dans la mémoire du projet. Les 139 tests de
l'application passent avec le même exécutable de test copié sur le disque
local. Les contrôles nécessitant d'autres acquisitions ou des accès externes
restent ignorés ; les deux corpus locaux sont lancés explicitement.

Les vérifications natives portent sur macOS. Les WebViews Windows et Linux
n'ont pas été exécutées dans cette passe.

## Installation locale sur Mac

La compilation Apple Silicon du correctif conserve le numéro 0.3.5. Elle a
été installée et signée localement. Le tag public 0.3.5 et les installeurs
déjà diffusés restent inchangés.

Les contrôles ont été rejoués depuis l'application installée, avec un profil
de test séparé. Le projet hostile a été refusé et les trois blocages CSP ont
été observés. NGC 7000 et le projet témoin se sont rouverts. Une copie de
récupération d'IC 5070 a retrouvé ses huit actions à l'étape Netteté, puis
le rétablissement du débruitage a été vérifié.

Les preuves locales sont dans `target/diagnostics/security-2026-12-31/`.

## Rejouer les contrôles

```sh
cd app
npm test
npm run build
cd ..
cargo test -p hellophotons --lib
cargo test -p hp-process --lib
cargo test -p hp-stack --lib
cargo clippy -p hellophotons -p hp-process -p hp-stack --lib -- -D warnings
```

Les tests `legacy_security_corpus_preserves_recipes_pixels_and_workspace` et
`legacy_stack_corpus_reopens_offline_without_rewriting` prennent respectivement
`HP_SECURITY_CORPUS` et `HP_SECURITY_STACK_CORPUS`, listes JSON de chemins
locaux, puis se lancent avec `--ignored --nocapture`. Ils ne modifient pas les
originaux.

`HP_AUTOTEST=rapport.json HP_UI_SECURITY=1` contrôle la CSP dans le binaire
Tauri compilé avec ses ressources locales. Ajouter `HP_FILE` avec une copie
hostile permet de vérifier son refus par la commande native sans devoir
fermer manuellement le dialogue d'erreur du parcours normal.
