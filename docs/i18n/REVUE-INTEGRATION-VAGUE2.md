# Revue d'intégration — vague 2

23 décembre 2026 · coordinateur · sources présentes après la norme des étapes lot 7.

## Verdict

Aucun défaut bloquant relevé dans le périmètre intégré. Socle et pilote techniquement acceptables pour poursuivre après validation de la présentation. Le lot complet n'est pas déclaré terminé : validation visuelle d'Arnaud et contrôle dans la fenêtre complète restent attendus. Aucun sélecteur intégré, aucune installation et aucune vague 3 lancée.

## Périmètre relu

- `app/src/i18n/` : sélection de langue, préférence, catalogues FR/EN, schéma, contrôles, interpolation, pluriels, texte riche et formatage.
- `app/src/ui/recipe-viewer.ts` et portion `#sd-viewer` de `app/index.html` : extractions françaises inchangées, langue du dialogue, noms accessibles, chargement, navigation, erreurs et fermeture.
- Tests du socle et du lecteur ; rapports A1/A2 et concordance des textes de maquette.
- Différences applicatives préexistantes, notamment comparateur : préservées, hors périmètre de cette revue FR/EN.

Le choix automatique cible est disponible dans le socle mais n'est pas activé sur l'ensemble de l'application encore française. Le pilote EN exige un diagnostic explicite en développement ; ce choix transitoire est conforme à la mission. Les libellés historiques restent littéraux, même dans le lecteur anglais. Aucune traduction de données enregistrées ou de pixels.

Les paramètres sont insérés comme texte, sans réinterprétation des balises ou liens fournis par les données. Le résolveur de liens riches reste réservé aux cibles explicites du catalogue ; le branchement au wiki est un travail ultérieur. Les fonctions de formatage et de saisie n'ont pas remplacé des champs métier dans cette vague.

## Vérifications du coordinateur

- `npm test` depuis `app/` : **178 tests réussis**, aucun échec ni test ignoré.
- `npm run build -- --outDir /tmp/hellophotons-i18n-review-build` depuis `app/` : TypeScript et Vite réussis. Avertissement de taille du bloc principal (~734 ko minifié), déjà signalé par A1 ; pas de nouvelle dépendance.
- Maquette : prévisualisation HTML intégrée à 728 px, sans message console. Écran de réglages FR lisible dans ce rendu ; cela ne prouve pas tous les scénarios ni l'accessibilité native.
- Les contrôles WebKit isolés et les 52 combinaisons Node sont documentés par les agents. Ils ne sont pas présentés comme une recette du bureau complet, ni relancés ici.

Pour l'affichage dans la conversation, une copie temporaire `/tmp/hellophotons-i18n-review.html` adapte seulement l'enveloppe au cadre T3 (fond transparent, hauteur fixe de la scène, commandes de revue compactes). Les images et la source `mockups/i18n-vague2/index.html` sont inchangées. Le rendu HTML initial a refusé les unités de hauteur de viewport ; elles ont été remplacées dans la copie temporaire.

## Validation restante

Recommandation du coordinateur : variante A, trois choix directement visibles, noms Français et English dans leur langue. Emplacement, variante et avis de prochain démarrage restent à valider par Arnaud. Ensuite vérifier dans HelloPhotons complet : lecture d'une recette réelle, petite fenêtre et texte agrandi, focus/clavier, sélecteur de fichier et annonces accessibles. Vérifier la détection de langue sur les plateformes réellement testées avant activation globale.
