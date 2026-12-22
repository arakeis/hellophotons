# Lot 13 · GraXpert

## Vignettage et choix de la correction · 22/12/2026

À l’étape 3, le diagnostic de HelloPhotons reste visible quand on choisit GraXpert. La division est proposée si les quatre coins sont assombris dans le modèle de ciel et que le bilan confirme l’absence de flat sur toutes les poses utilisées. La soustraction reste le premier choix pour une série mixte, une série calibrée, un simple FITS et une calibration inconnue. Un choix manuel ou enregistré garde la priorité. Aucun traitement ne démarre au changement de mode.

Le passage du bilan au traitement conserve `stackOrigin.flatCoverage` dans le projet. L’information est calculée par empreinte sur les poses retenues. Les anciens projets peuvent la retrouver en rouvrant explicitement leur bilan. La réouverture du traitement ne dépend pas du disque des brutes.

Le menu de 40 px et l’explication du mode précèdent l’action de prévisualisation. Chaque aperçu fournit l’écart absolu maximal entre les médianes de quatre coins de 128 × 128 px et celle du champ entier, en pourcentage de cette dernière. Mesure sur le canal vert ou l’image mono linéaire. Les deux valeurs sont comparables à source, logiciel et lissage identiques. Une seule pyramide est conservée. Le graphique se limite aux essais réellement calculés pendant la session. Ces chiffres ne déterminent jamais le mode proposé.

Le scénario `HP_UI_GRAXPERT=1` accepte aussi le chemin du bilan de NGC 7023 sans flat dans `HP_FILE`. Il vérifie le passage au traitement, le recadrage, la correction optique, le menu, le mode proposé, le changement de moteur, les mesures et la réouverture. Sur le bilan de 18 h 27 (148 poses, 30 darks, aucun flat), l’écart maximal initial de 16,2 % descend à 1,4 % en division et 1,2 % en soustraction avec un lissage de 10 %. Un fond uniforme ne suffit pas à valider la photométrie.

## Gradient après correction optique · 22/12/2026

Sur NGC 7023 (148 poses, 4 141 × 2 809 après recadrage), la correction optique V6 donne un maximum de 1,018576. Envoyer directement ce FITS à GraXpert 4.0.0 déplace le fond du ciel. En soustraction, il passe sous le point noir du comparateur. En division, les coins gauches présentent aussi un écart de niveau dans les pixels linéaires.

Pour `gradient.graxpert.v2`, si le maximum dépasse 1, HelloPhotons divise les trois canaux du FITS temporaire par ce maximum, puis multiplie le résultat par le même facteur. Le zéro reste fixe, les hautes lumières ne sont pas coupées à l’envoi. Le laboratoire conserve l’échange direct pour le rejeu de `gradient.graxpert`. Le débruitage est inchangé.

L’avant garde ses courbes. Après soustraction, le fond RVB neutralisé utilise la courbe du vert pour les trois canaux. Après division, chaque canal garde sa courbe. Ces choix d’affichage ne touchent ni les pixels linéaires ni les exports.

Le scénario macOS `HP_UI_GRAXPERT=1` utilise `HP_FILE` avec une copie de la variante NGC 7023 modifiable à l’étape 3 et `HP_AUTOTEST` avec le chemin du rapport. Il contrôle les deux coins gauches et les pixels envoyés à la vue avant et après application, puis après réouverture.

Contrôle réussi avec le modèle 1.0.1 et un lissage de 10 %. En soustraction, la part des valeurs vertes sous le seuil d’affichage passe de 98,35 % à 0 %. En division, l’écart de médiane du vert linéaire par rapport au champ entier passe de +16,01 % à +0,95 % en haut à gauche et de +15,88 % à +0,89 % en bas à gauche (128 × 128 px). À l’extrême bord (32 × 32 px), il reste respectivement −2,73 % et −1,29 %. Les deux résultats sauvegardés sont identiques pixel par pixel aux calculs directs avec remise à l’échelle. Le fond réel peut encore varier.

Décision du 18/12/2026 : garder en mémoire de session un aperçu distinct par moteur (HelloPhotons, NoiseXTerminator, GraXpert). Le changement de moteur retrouve automatiquement le résultat pour la même source et les mêmes réglages ; un moteur externe jamais prévisualisé attend un lancement explicite. Le réglage d’intensité reste commun, mais les pourcentages des moteurs ne garantissent pas la même réduction physique du bruit. Le résultat appliqué réutilise la pyramide calculée et ne consomme pas les aperçus concurrents. Ces caches ne sont pas ajoutés aux fichiers projet. Cinq tests couvrent les deux caches externes simultanés, l’invalidation par source/réglages/CLI, le cache natif, son application et la disparition des caches à la réouverture.


## Correction Core ML · 18/12/2026

GraXpert 4.0.0, modèle de débruitage 3.0.2, s’arrêtait sur NGC 7000 lors de la création du modèle Core ML (`Failed to create MLModel`, plan d’exécution refusé). HelloPhotons reprend désormais automatiquement sur processeur, par lots de 1, uniquement pour cet échec reconnu. Une annulation ou une autre erreur ne déclenche pas de reprise. Après une reprise réussie et une image valide, ce choix est retenu pour la même opération et le même chemin/version de CLI jusqu’à la fermeture de HelloPhotons. Les préférences GraXpert restent inchangées.

La progression du CLI alimente celle de l’aperçu. Après échec, la loupe affiche un message d’échec et l’image reste conservée ; les messages de progression tardifs ne peuvent plus rétablir « Calcul · 10 % ». Le préfixe du moteur n’est plus affiché deux fois dans l’erreur.

Vérifications automatiques : reprise Core ML, réutilisation ciblée du mode processeur, absence de reprise sur une erreur indépendante, échec du second essai, annulation avant reprise, lecture de la progression et collecte du diagnostic final d’un programme qui s’arrête immédiatement. Les 36 tests automatiques de l’application et les 5 tests du socle externe passent (les tests nécessitant des logiciels/données externes sont séparés).

Essai réel du 18/12/2026 : depuis l’application installée, aperçu GraXpert à 43 % sur NGC 7000 (2 100 × 3 789 pixels, RGB). L’échec Core ML a déclenché la reprise CPU, le calcul est arrivé au bout et l’aperçu a été affiché dans l’image et la loupe. Environ huit minutes sur processeur avec le modèle 3.0.2. L’image de travail et les dix actions de l’historique sont restées inchangées. Les préférences du logiciel indiquent toujours GPU activé et lots de 4 ; seul l’appel de secours utilise `-gpu false -batch_size 1`.

À la demande d’Arnaud, une barre de progression est également placée dans le panneau de l’étape 6 pour les trois moteurs, en aperçu et en application. Les aperçus locaux HelloPhotons, sans mesure d’avancement, sont indiqués comme calcul en cours sans pourcentage inventé. Les traitements et aperçus externes affichent leur progression réelle et leur annulation. Trois tests vérifient l’état indéterminé, les bornes et la monotonie, ainsi que l’ignorance des retours tardifs d’un ancien aperçu.

> Implémenté et vérifié sur macOS avec GraXpert 3.0.2.

## État de la livraison

Les deux commandes ont produit des FITS flottants relus par HelloPhotons. Les aperçus et les recettes conservent le moteur et ses réglages. La version installée séparément doit proposer les deux commandes documentées.

## But

Proposer **GraXpert** (gratuit, à installer à part) comme moteur au choix :
- étape 3, **retirer le gradient** ;
- étape 6, **réduire le bruit**.

## L'idée

- GraXpert propose un modèle automatique pour estimer le fond et un autre pour réduire le bruit.
- Le socle du lot 12 appellera les deux opérations décrites dans la [documentation du CLI GraXpert](https://github.com/Steffenhir/GraXpert#command-line-usage), `background-extraction` et `denoising`.
- GraXpert est sous licence GPL : on l'**appelle** comme un programme séparé, on ne lit ni ne copie son code.

## Ce que tu verras à la démo

1. **Réglages → Logiciels externes** indique le chemin, la version connue et les opérations disponibles. Une version compatible rend GraXpert sélectionnable aux étapes 3 et 6.
2. À l’étape 3, GraXpert propose une correction par soustraction ou division et un réglage de lissage. Il choisit le fond automatiquement. Les outils de marquage restent accessibles avec le moteur HelloPhotons.
3. À l’étape 6, GraXpert propose un curseur **Intensité**. Le comparateur et la loupe utilisent la même image de départ et le même éclaircissement pour chaque moteur.
4. **Prévisualiser** lance le calcul. Une progression s’affiche selon ce que rapporte le moteur, avec un bouton **Annuler**. **Appliquer** réutilise le résultat si la source, le moteur et les réglages correspondent à l’aperçu.
5. L’historique indique le moteur et la recette enregistre ses réglages et sa version si elle est connue.

## Ce qui est construit
- Description du plugin GraXpert pour `hp-external` : chemins habituels sur les 3 systèmes, lecture de la version, options passées en ligne de commande.
- Deux traitements : `gradient.graxpert` et `denoise.graxpert`.
- Vérification des conditions de licence de la version utilisée. HelloPhotons lancera un exécutable installé séparément et échangera des fichiers d’image avec lui. La [FAQ de la FSF](https://www.gnu.org/licenses/gpl-faq.html#MereAggregation) distingue les programmes indépendants des composants d’un même programme selon leurs échanges.
- Les options exactes de la ligne de commande sont relues dans la documentation de la version installée, au moment du lot.

## Hors du lot
- Les autres commandes de GraXpert (déconvolution) : à voir après la V1.

## Comment on vérifie
- Sur le Mac, exécuter les deux commandes sur une image linéaire et vérifier que l’aperçu correspond au résultat appliqué. Comparer les moteurs sur NGC 7000 pour regarder en particulier le fond et la nébulosité.
- Un programme factice vérifie les arguments, les sorties et les erreurs sans installation de GraXpert. Vérifier également qu’un changement de moteur ne cumule pas les traitements sur l’image de départ.

## Fiche pédagogique du lot
[Pourquoi plusieurs moteurs ?](../../app/wiki/parcours/pourquoi-plusieurs-moteurs.md)

## Installation locale

Le bundle macOS trouvé dans `/Applications` annonce `Beta-Release (v1.0.6cAI)` dans ses métadonnées. Le test des deux opérations nécessite un exécutable qui prend en charge les deux commandes documentées. La compatibilité du bundle existant sera vérifiée au début du lot.

## Taille
S.
