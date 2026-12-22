# Plan de développement — HelloPhotons V1

> Bloc 5.3 · **validé** le 16/12/2026.

## 1. Le principe

- On construit d'abord un **chemin complet, même simple** : ouvrir → étirer → exporter. Ensuite, on ajoute les étapes une à une.
- Chaque lot donne une appli **qui marche** et que tu peux essayer sur ton Mac.
- Les traitements intégrés passent avant les plugins externes. L'appli doit être utile sans rien installer d'autre.
- L'astrométrie (le point le plus incertain) arrive tard. En attendant, l'objet se lit dans l'en-tête FITS ou se saisit à la main.

## 2. Le déroulé d'un lot

1. **Mini-plan** du lot + intuition du traitement en mots simples. Tu valides.
2. **Code et tests** sur des images de synthèse (gradient connu, étoiles de taille connue…).
3. **Fiche pédagogique** complète : intuition → maths pas à pas → pseudo-code → code commenté → exercice. Elle alimente aussi le mini-wiki.
4. **Démo** sur ton Mac, sur tes vrais FITS.
5. Tu valides. La documentation du projet, la roadmap et le backlog sont mis à jour.

## 3. Les lots

Chaque lot a son mini-plan dans `docs/lots/LOT-NN.md`. Les lots 11 à 20 sont en revue.

Taille : S = petit, M = moyen, L = gros.

### Jalon A · « Ma première image » (un chemin complet)

| Lot | Contenu | Taille |
|---|---|---|
| **1. Socle de l'appli** | Écran en trois colonnes repris des mockups : tuiles d'étapes, boutons à états, historique, comparateur. Contrat `Process`, recette, progression et annulation. La visionneuse du prototype devient le cœur de l'écran. | L |
| **2. Étape 1 · Charger et identifier** | Ouverture FITS (déjà faite) et TIFF. Pré-analyse : statistiques, couleur ou mono, ressemblance des canaux, type d'image proposé. Objet lu dans l'en-tête (mot-clé OBJECT) ou saisi. | M |
| **3. Étape 7 · Étirer (GHS automatique)** | Équations GHS publiées, réglage automatique (pente log, point de symétrie, D). Histogramme log avant/après. Réglages GHS en options avancées. | L |
| **4. Étape 10 · Exporter (version simple)** | Export PNG, JPEG, TIFF 16 bits, FITS 32 bits. Recette enregistrée à côté de l'image. | S |

À la fin du jalon A : tu ouvres ton FITS, tu l'étires, tu l'exportes. Les autres étapes apparaissent, en « indisponible ».

### Jalon B · « Le parcours intégré » (sans logiciel externe)

| Lot | Contenu | Taille |
|---|---|---|
| **5. Étape 2 · Recadrer** | Détection des bords d'empilement, cadre proposé. Manuel, rotation, formats en options. | S |
| **6. Étape 3 · Retirer le gradient** | Mesure du ciel automatique, modèle de gradient lisse, soustraction. Marquage manuel : Points, Boîtes, Zone à préserver. Trois vues par onglet. | L |
| **7. Étape 4 · Équilibrer les couleurs** | Neutralisation du fond de ciel et équilibrage sur les étoiles, sans Gaia. Équilibrage des canaux en bande étroite. | M |
| **8. Étape 9 · Sublimer l'objet** | Contraste local, saturation, courbes, saturation par couleur, palettes (SHO, HOO). | M |
| **9. Mini-wiki** | Moteur de fiches Markdown, infobulles générées, fiche ouverte au centre (flou + voile). Premières fiches : vocabulaire de base et fiches des lots 2 à 8. | M |
| **10. Étape 6 · Réduire le bruit** | Moteur intégré et NoiseXTerminator facultatif. Loupe à 100 %, contrôle du lissage et réglage du bruit révisable après l’étirement et la finition. | M |
| **11. Étape 5 · Netteté (intégrée)** | Déconvolution (Richardson-Lucy) avec protection des étoiles. Loupe 100 %. Appliquer ou passer. | L |

À la fin du jalon B : les 10 étapes existent, sauf la séparation des étoiles. Le parcours de base fonctionne avec les moteurs intégrés.

### Jalon C · « Les plugins externes »

| Lot | Contenu | Taille |
|---|---|---|
| **12. Socle des plugins externes** | Détection des logiciels installés, réglage manuel du chemin, appel en programme séparé, fichiers temporaires. | M |
| **13. GraXpert** | Moteur au choix aux étapes 3 (gradient) et 6 (bruit). | S |
| **13.5. RC Astro standalone** | Réutiliser l’intégration CLI de NoiseXTerminator. BlurXTerminator intégré et testé en mode « Correct Only » après le recadrage et avant le gradient. StarXTerminator reste prévu. | M |
| **14. Étape 8 · Séparer les étoiles** | StarNet en plugin externe (licence à vérifier avant). Étape 10 : remettre les étoiles, réduction, dosage. | M |

### Jalon D · « Reconnaître le ciel »

| Lot | Contenu | Taille |
|---|---|---|
| **15. Astrométrie** | Moteur local, licence compatible (étude préalable). Objet reconnu au chargement, en un clic. | L |
| **16. Étalonner les couleurs avec Gaia** | Étalonnage sur les étoiles Gaia grâce à l'astrométrie. Onglet des étoiles de référence. | M |
| **17. Annotation et signature** | Noms des objets du champ sur l'image, signature. | M |

### Jalon E · « Prêt pour le public » (V1)

| Lot | Contenu | Taille |
|---|---|---|
| **18. Projet** | Enregistrer et rouvrir un projet, « Revenir ici » dans l'historique, instantanés sur disque. | M |
| **19. Finitions** | Panneau élargi, plein écran, raccourcis, accessibilité (lecteur d'écran, daltoniens), constellations dans le mini-wiki. | M |
| **20. Diffusion** | Installeurs macOS, Windows, Linux. Signature et notarisation Apple. Mises à jour automatiques. Vérification des marques et des licences. | M |

Après la V1 : **V2** empilement.

## 4. Études à mener en avance

À faire pendant les lots précédents, pour ne pas bloquer :

| Étude | Avant le lot | Question |
|---|---|---|
| Astrométrie | 15 | Quel moteur local, avec quelle licence ? Taille des catalogues à télécharger ? |
| StarNet | 14 | Licence compatible ? Ligne de commande stable sur les 3 systèmes ? |
| RC Astro | 10 et 13.5 | CLI indépendant sur macOS, Windows et Linux. Activation gérée par RC Astro. |
| TIFF, PNG, JPEG | 2 et 4 | Crates permissives (vérifiées par `cargo-deny`). |

## 5. Ce qui ne change pas d'un lot à l'autre

- Chaque traitement est un plugin interne qui suit le contrat `Process`.
- Les mockups validés sont la référence visuelle.
- Salle blanche : publications et documentation seulement, jamais de code GPL.
- Intégration continue verte sur macOS, Windows et Linux avant chaque démo.
