# Aperçus, applications et brouillons — 18 décembre 2026

Décision validée par Arnaud : Aperçu → comparer et ajuster → Appliquer → Étape suivante. Une coche verte signifie « appliqué », sans jugement sur la qualité du résultat.

## Comportement commun

- Les propositions rapides apparaissent à l’entrée dans une étape. Les aperçus de netteté et de bruit intégrés restent limités à la loupe ; le panneau l’indique explicitement.
- Les calculs externes longs sont explicites. L’action principale prévisualise d’abord, puis permet d’appliquer aux mêmes réglages.
- Une application laisse son résultat affiché. Les traitements ne passent pas automatiquement à l’étape suivante. L’identification et le passage sans traitement conservent leur annonce de deux secondes.
- Les réglages non appliqués sont conservés par source et étape pendant la session. Le bruit, les couleurs, la netteté et le gradient gardent leurs réglages alternatifs.
- En quittant des réglages non appliqués : Appliquer ces réglages, Continuer sans les appliquer ou Rester ici. Appliquer est indisponible si le traitement nécessite encore son aperçu ou ses références. Continuer conserve le brouillon. Une préférence mémorise le choix des experts ; le panneau permet de réactiver la question.
- La suite reçoit uniquement les pixels appliqués. La restauration d’un cache ne transforme jamais le résultat appliqué en brouillon.

## Aperçus externes

Les caches dépendent de la source, du moteur et des paramètres. Les aperçus BXT, NXT, GraXpert, Gaia et de séparation sont réutilisables après application tant que leur source reste présente en mémoire. Aucun cache d’aperçu n’est ajouté au fichier projet. Le cache BXT est borné à deux configurations par source pour permettre notamment la comparaison avec et sans protection du fond.

Les aperçus couleur intégrés utilisent la même fonction de traitement que l’application et une même courbe d’affichage avant/après. Le gradient automatique fiable utilise maintenant le même aperçu que le gradient manuel ; la référence est l’image de départ de cette étape des deux côtés.

## Alerte BXT et options avancées

Le détecteur examine les médianes du résidu avant/après par cellules de 32 pixels, enlève une pente globale et compare les variations spatiales au bruit local. Il recherche des variations du fond introduites par le traitement. Ce signal est heuristique : il ne prouve ni la présence de blocs ni leur origine.

L’alerte « Fond du ciel à vérifier » est informative, sans boîte de confirmation ni bouton bloqué. Elle reste indépendante de la correction et est enregistrée avec les paramètres appliqués. Elle est restituée lors du retour à un aperçu en cache.

Options BXT : Préserver le fond du ciel (activé par défaut), Protéger les bords, recouvrement des tuiles 0–50 %, estimation automatique ou largeur manuelle de PSF pour le mode complet. Désactiver la protection du fond donne le résultat sans cette correction HelloPhotons. Pour obtenir le résultat sans aucune protection supplémentaire HelloPhotons, désactiver aussi la protection des bords. Le recouvrement reste un paramètre natif du CLI. Les réglages exposés ont été vérifiés avec l’aide du CLI RC Astro 2.7.0 installé.

## Reprise d’une ancienne étape

Quand son instantané est encore disponible, une étape appliquée plus ancienne propose Ajuster dans une variante. Les traitements à refaire sont annoncés. L’utilisateur choisit le fichier de variante ; une copie complète de l’état courant est enregistrée à côté, avec un nom daté, avant de restaurer l’instantané. Les deux fichiers figurent dans les projets récents. Si la limite mémoire a supprimé l’instantané, cette reprise n’est pas proposée.

## Vérifications

- Tests du détecteur sur blocs colorés, pente, structures préexistantes, étoiles ponctuelles, dimensions et annulation.
- Projet réel dirty-helene, passe complète BXT, images 5 577 × 5 549 : alerte vraie sur le résultat original ; fausse sur le résultat corrigé.
- Tests du CLI factice : marges, recouvrement, mode Correct Only, résultat brut et PSF manuelle.
- Tests des clés de cache, isolation brut/protégé, paramètres et versions.
- Test de cohérence pixel par pixel entre aperçu couleur et application, et réutilisation du calcul.
- Tests UI purs : isolation des brouillons, décisions de navigation, protections désactivables, préparation de variante.
- Parcours de contrôle natif activable avec HP_UI_CONTRACT=1 et HP_AUTOTEST sur le petit projet synthétique : conservation du brouillon, annulation et continuation, application, état affiché et proposition d’étirement.

Validation finale : 46 tests Rust applicatifs réussis (13 tests externes ou volumineux laissés ignorés), 6 tests ciblés du détecteur et 21 tests UI purs. Le parcours natif HP_UI_CONTRACT réussit aussi la conservation du brouillon de finition, la réouverture et le rétablissement du projet synthétique. Un délai de secours de 100 ms évite qu’une fenêtre macOS masquée suspende indéfiniment la validation d’un calcul en attendant requestAnimationFrame.

Les brouillons de réduction du vert sont également conservés à l’étape 7. La révision du bruit après étirement/finition, lorsque le recalcul est possible, exige d’abord la création d’une variante et d’une copie de la version précédente ; la suite à recalculer est annoncée, sans modifier les exports existants.

## Bouton principal unique — 21 décembre 2026

Les étapes 3 (GraXpert), 4 (Gaia) et 6 (NoiseXTerminator/GraXpert) utilisent le seul bouton principal pour prévisualiser puis appliquer. Les boutons secondaires lançant le même aperçu sont supprimés, comme aux étapes 2 bis, 5 BXT et 8. Le changement de réglage rend à nouveau l’aperçu nécessaire. Pendant un aperçu externe du bruit, le bouton Annuler reste disponible avec la progression. Les aperçus intégrés de bruit et de netteté continuent à s’actualiser dans la loupe.

Les étapes 7 et 9 gardent leur aperçu interactif et leur action d’application. À l’étape 10, l’aperçu se met à jour automatiquement et « Exporter l’image » est l’action principale. Les réglages, choix de moteur, remises à zéro et commandes de navigation ne sont pas des doublons d’application.

## Consultation et réactivation des étapes — 21 décembre 2026

Sélectionner une ancienne étape dans le parcours affiche son résultat enregistré, y compris au zoom et après réouverture. Le comparateur utilise la source de ce traitement. Après plusieurs ajustements de couleur, il compare donc la dernière version à l’image qui précédait le premier étalonnage. Cette consultation laisse l’historique et les actions à rétablir intacts. Les aperçus temporaires des moteurs externes restent propres à la session.

Une étape passée conserve l’image et désactive la comparaison. Si « Passer » est la dernière action, « Réactiver cette étape » revient directement aux réglages de l’étape concernée. L’action reste rétablissable tant que le parcours n’a pas été modifié. Si d’autres actions suivent, « Réactiver dans une variante… » utilise la copie de sécurité et la reprise avant le saut. Les traitements à refaire sont indiqués avant de créer la variante.

Si la limite de l’historique a évincé une image, un message signale que le dernier résultat est affiché. La reprise requiert encore l’instantané précédent.

Le scénario natif `HP_UI_STEP_FRAMES=1` avec `HP_AUTOTEST` et `HP_FILE` utilise le projet de contrôle M51 au blanc solaire. Il compare les pixels transmis à la visionneuse pour les étapes 2 bis, 3 et 4, puis passe et réactive le bruit en mémoire.
