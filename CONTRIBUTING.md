# Contribuer à HelloPhotons

## Avant de commencer

Lire le [README](README.fr.md) pour l’installation et les commandes de vérification, puis
l’[architecture](docs/ARCHITECTURE.md) et la documentation du domaine concerné.

Le code original du projet et les contributions à ce code sont sous **GPL-3.0-only** ; voir
[LICENSE](LICENSE). Ne soumettre que des contributions dont on possède les droits nécessaires.
Les ressources tierces conservent leurs licences et leurs notices ; voir [CREDITS.md](CREDITS.md).

Les changements d’interface suivent l’approche **Image vraie, interface parlante** :
montrer les images de l’utilisateur et des aperçus réellement calculés, expliquer les actions
et les alertes là où elles servent, et supprimer les éléments sans utilité. Une maquette
avec de vraies images est validée par Arnaud avant le code, puis le résultat est contrôlé
dans l’application sur de vraies séries. Les vues et aperçus ne doivent jamais modifier
les pixels produits. Les maquettes de travail sont conservées localement.

## Branches et commits

- `main` porte le développement intégré.
- Créer des branches courtes et descriptives pour les travaux isolés, par exemple `feat/import-fits`, `fix/stack-report` ou `docs/installation`.
- Garder chaque changement centré sur un objectif et préserver les modifications locales des autres travaux.
- Rédiger les commits en français, avec un titre qui décrit le résultat. Les commits sont signés avec la clé SSH d’Arnaud et son adresse GitHub noreply, selon les règles du projet. Les [traductions](#traductions) font exception.
- Supprimer une branche devenue inutile après vérification de son intégration. Pour un transfert par cherry-pick, vérifier aussi l’équivalence des changements : l’ascendance seule ne suffit pas.
- Ne pas réécrire l’historique partagé pour un nettoyage courant.

## Traductions

Le [guide des traducteurs](docs/TRANSLATING.md), en anglais, explique comment ajouter ou compléter une langue. Une traduction peut être incomplète : les textes absents s’affichent en anglais. Le français et l’anglais restent toujours complets.

- Les traductions sont sous **GPL-3.0-only**, comme le code.
- Le [README anglais](README.md) est la page d’accueil du dépôt. Reporter chaque changement dans le [README français](README.fr.md).
- Les commits des traducteurs, y compris ceux de Weblate, sont conservés avec leur auteur et leur message. Ils n’ont pas à être signés par Arnaud ni rédigés en français.
- Arnaud intègre la pull request avec un commit de fusion signé, sans regrouper les commits : sinon, Weblate ne reconnaît plus son travail et crée des conflits.
- `npm run translations`, depuis `app/`, affiche l’avancement et les erreurs. Les tests refusent une clé inconnue ou un paramètre, un lien ou une balise modifiés.
- Une langue est publiée par Arnaud, dans `app/src/i18n/language.ts`, après une lecture dans l’application.

## Fichiers à conserver dans Git

Versionner les sources, les fichiers de verrouillage Cargo et npm, les tests, les petites données de test et la documentation utile au projet. Conserver les crédits et les notices des ressources distribuées.

Garder hors Git :

- images astronomiques de travail et projets personnels ;
- exécutables, installeurs, téléchargements ASTAP, caches et dépendances installées ;
- environnements locaux, clés privées, certificats de signature et secrets ;
- maquettes, fichiers intermédiaires de conception et instructions locales des agents ;
- exports générés, dont le PDF du livret : sa source est [LIVRET-PROCESSUS.md](docs/LIVRET-PROCESSUS.md).

Les projets synthétiques sous `fixtures/` restent versionnables pour les tests. Un nouveau besoin de données doit être évalué avant d’ajouter une exception à [`.gitignore`](.gitignore).

## Vérification et revue

Exécuter les contrôles adaptés au changement, décrits dans le [README](README.fr.md#vérifier-les-changements). Ajouter un test quand il couvre un comportement utile. Pour un traitement d’image, vérifier la reproductibilité, les anciens projets et recettes concernés, et le résultat sur des données représentatives.

Décrire le problème, le comportement obtenu, les vérifications effectuées et les limites restantes. Les explications visibles par l’utilisateur viennent du mini-wiki ; mettre à jour les décisions et les validations dans la documentation concernée.

Les traitements natifs sont implémentés à partir de publications et de documentations publiques. Ne pas lire ni copier le code de Siril, GraXpert ou d’un autre logiciel GPL. Les programmes externes restent séparés ; les dépendances suivent la politique de [deny.toml](deny.toml).

Une modification du dépôt n’autorise pas une diffusion publique, une installation ou un déploiement. Suivre les conditions du [dossier de distribution](docs/DISTRIBUTION.md).
