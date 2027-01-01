# Roadmap — HelloPhotons

## Phase de conception (terminée)
| Bloc | Contenu | État |
|---|---|---|
| 1 | Cadrage : cible, plateforme, périmètre, moteur | ✅ Validé |
| 2 | Critique d'AstroWizard et principes UX | ✅ Validé |
| 3 | Parcours en 10 étapes et fonctions | ✅ Validé |
| 4 | Mockups d'UI (un par étape + panneau élargi) | ✅ Validé (16/12/2026) |
| 5 | Architecture technique et plan de dev détaillé | ✅ Validé (16/12/2026) |

## Bloc 3 — détail des étapes
1. **Charger et identifier** ✅ — ouvrir FITS/XISF/TIFF ; pré-analyse automatique (type d'image, capteur, filtre), astrométrie, reconnaissance de l'objet ; l'utilisateur confirme. Avancé : combiner des images mono (LRVB, SHO, HOO), ajouter une couche Hα.
2. **Recadrer** ✅ — recadrage auto des bords d'empilement. Avancé : manuel, rotation, formats.
3. **Retirer le gradient** ✅ — bouton unique, moteur au choix (intégré ou GraXpert). Avancé : marquage manuel du ciel (points, boîtes, zones « pas du ciel »), intensité. Visuel : trois vues par onglet (image, gradient retiré, ciel détecté).
4. **Régler les couleurs** ✅ — équilibrage des couleurs (lot 7) ou étalonnage avec Gaia après astrométrie (lot 16) ; équilibrage des canaux en bi-bande et en bande étroite. Avancé : profil caméra et filtres.
5. **Améliorer la netteté** (facultative, recommandée pour les galaxies) ✅ — déconvolution intégrée ou BlurXTerminator en mode complet. Réglages des étoiles et de l’objet séparés avec BlurXTerminator. Loupe avant/après.
6. **Réduire le bruit** (facultative) ✅ — moteur intégré, NoiseXTerminator facultatif via le CLI RC Astro. GraXpert est prévu au lot 13. Loupe à 100 % sur le fond ou les détails, intensité et protection des détails avec le moteur intégré.
7. **Étirer** ✅ — étirement auto adapté au type d'objet (protège le cœur des galaxies) ; étirement par canal en bi-bande. Avancé : courbe sur l'histogramme, point noir, protection des hautes lumières. Visuel : histogramme avant/après.
8. **Séparer les étoiles (option)** ✅ — étape facultative (bouton « Passer ») ; moteur au choix via plugins externes (StarNet ou StarXTerminator) ; moteur intégré plus tard (réseau de neurones). Ignorée par défaut pour les amas. Visuel : onglets « étoiles » / « sans étoiles ».
9. **Sublimer l'objet** ✅ — amélioration auto (contraste local, saturation). Avancé : courbes, saturation par couleur, palette (SHO, HOO…).
10. **Finaliser et exporter** ✅ — si les étoiles ont été séparées : réduction des étoiles et recombinaison avec curseur de dosage ; signature ; annotation des objets (noms des objets du champ) ; export TIFF 16 bits, PNG/JPEG, FITS 32 bits ; enregistrement de la « recette » (historique) pour rouvrir le projet.

## Bloc 4 — mockups (un écran par étape, décision du 16/12/2026)
Chaque étape du parcours a sa maquette de travail, conservée localement hors du dépôt, sur le même modèle d'écran (phrase, diagnostic, moteur si besoin, un bouton principal, options avancées).
1. ✅ **Étape 1 · Accueil et identification** : chargement, résultat de la pré-analyse (type d'image, objet reconnu), confirmation.
2. ✅ **Étape 2 · Recadrer** : bords d'empilement détectés, cadre proposé, format et rotation en options.
3. ✅ **Étape 3 · Retirer le gradient** : écran type, avec les 5 états de bouton et les trois vues par onglet.
4. ✅ **Étape 4 · Couleurs** : dominante détectée, étoiles de référence Gaia en onglet, étalonnage avec Gaia ou équilibrage des couleurs.
5. ✅ **Étape 5 · Netteté (option)** : loupe 100 % avec comparateur à curseur, moteur intégré ou BlurXTerminator, bouton « Passer cette étape ».
6. ✅ **Étape 6 · Réduire le bruit (option)** : loupe 100 % sur du ciel sombre avec comparateur, trois moteurs (intégré, GraXpert, NoiseXTerminator), appliquer ou passer.
7. ✅ **Étape 7 · Étirer** : étirement GHS automatique ; comparateur à curseur sur toute l'image (linéaire / étirée) ; histogramme en échelle log avant/après, avec la courbe et la pente cible ; réglages GHS en options.
8. ✅ **Étape 8 · Séparer les étoiles (option)** : étape facultative avec « Passer », onglets « Sans étoiles » et « Étoiles seules » ouverts après la séparation, moteur StarNet ou StarXTerminator.
9. ✅ **Étape 9 · Sublimer l'objet** : comparateur à curseur, calque travaillé affiché (objet sans étoiles ou image entière), options : contraste local, saturation, courbe, saturation par couleur, palette.
10. ✅ **Étape 10 · Finaliser et exporter** : remettre les étoiles (quantité, taille) si séparées, signature, annotation des objets, formats PNG/JPEG/TIFF 16 bits/FITS 32 bits, recette enregistrée.
11. ✅ **Panneau élargi** : colonne de gauche à 560 px (mémorisée), historique détaillé (réglages de chaque action, « Revenir ici » au survol) ; fiche du mini-wiki ouverte au centre, les deux colonnes floutées et voilées au second plan (onglets L'idée, Les maths, Exercice).
Style : thème sombre ; une couleur fixe par état, toujours associée à une icône.

## Développement
Voir [PLAN.md](PLAN.md) : jalons A à E, 20 lots. Mini-plans rédigés jusqu’au lot 20. Les lots 11 à 20 sont en revue. Mini-plans dans `docs/lots/`, fiches dans `docs/fiches/`.
- ✅ Lot 1 · socle de l'appli : validé le 17/12/2026.
- ✅ Lot 2 · étape 1, charger et identifier (FITS, XISF, TIFF, pré-analyse, panneau « Voici ce que j'ai trouvé ») : validé en démo le 17/12/2026.
- ✅ Hors plan : ouverture et enregistrement XISF, validé le 17/12/2026 (relu dans PixInsight).
- ✅ Hors plan : écran d'accueil (10 images NASA/ESA, fiche de l'objet au centre), codé le 17/12/2026.
- ✅ Lot 3 · étape 7, étirer (GHS automatique, fond neutre, histogramme, réglages ajustables après coup, avant/après à la demande) : validé en démo le 17/12/2026.
- ✅ Lot 4 · étape 10, exporter (PNG, JPEG, TIFF 16 bits, FITS, XISF, recette) : validé en démo le 17/12/2026. Jalon A terminé.
- ✅ Lot 5 · étape 2, recadrer (bords d'empilement détectés, cadre à poignées, format, rotation 90°, miroir) : codé le 17/12/2026. Corrigé après la 1re démo (marche brusque, zones colorées par raison). Validé en démo le 17/12/2026.

- Lot 6 · étape 3, retirer le gradient : mini-plan validé et lot codé le 17/12/2026. Vérifié sur des images de synthèse et des images publiques. Retour de démo intégré au mini-plan. Mesure du ciel automatique ou manuelle. Sélection automatique resserrée après le retour sur NGC 7000, avec abstention si le fond reste ambigu. Démo initiale validée le 17/12/2026.

- Lot 7 · étape 4, couleurs : mini-plan validé et lot codé le 17/12/2026. Équilibrage sur les étoiles en large bande ou sur les canaux en bande étroite. Démo validée le 17/12/2026.

- Lot 8 · étape 9, sublimer l’objet : mini-plan validé et lot codé le 17/12/2026. Contraste local, courbe de luminosité, saturation par couleur et palettes avec masques du ciel et des étoiles. Démo validée le 17/12/2026.
- Lot 9 · mini-wiki : mini-plan validé et lot codé le 17/12/2026. Index, fiches Markdown hors ligne, infobulles et liens « En savoir plus ». Validé pour la V1 le 17/12/2026.
- [Lot 10 · étape 6, réduire le bruit](lots/LOT-10.md) · codé et vérifié sur macOS avec NGC 7000. Loupe de 50 % à 400 % avec départ à 100 %, moteur intégré et NoiseXTerminator en option. L’appli signale un lissage marqué ou irrégulier. Le débruitage reste ajustable après l’étirement et la finition. Le comparateur de l’étape 6 préserve la même référence couleur quand on change de moteur. Validation de la démo par Arnaud en attente.
- [Lot 11 · étape 5, netteté intégrée](lots/LOT-11.md) · moteur vérifié sur synthèse et sur M51. Mesure du flou sur les étoiles, déconvolution facultative avant l’étirement, protection des étoiles et du fond, loupe avant/après. Lot accepté le 17/12/2026.
- Lot 13.5 · volet BlurXTerminator implémenté et testé sur NGC 7000. Étape facultative « Corriger les aberrations » juste après le recadrage, avant le gradient. Avec la norme du 23 décembre, elle propose HelloPhotons par défaut et BlurXTerminator en mode « Correct Only » si son CLI est disponible. Volet accepté le 17/12/2026.
- [Lot 12 · socle des plugins externes](lots/LOT-12.md) · mini-plan validé et socle implémenté. Réglages communs et réutilisation de l’aperçu vérifiée pour les deux outils RC Astro sur macOS. Lot accepté le 17/12/2026.
- [Lot 13 · GraXpert](lots/LOT-13.md) · intégration livrée et testée sur macOS pour le gradient et le bruit, avec GraXpert 3.0.2.

- [Lot 14 · séparation des étoiles](lots/LOT-14.md) · StarXTerminator vérifié avec le CLI RC Astro. StarNet conditionné à l’acceptation de sa licence. Dosage et recomposition à l’export.
- [Lots 15 à 17 · champ, couleurs et finition](lots/LOT-15.md) · astrométrie ASTAP et appariement Gaia vérifiés sur NGC 7000 et M8. La résolution avec et sans pointage a aussi été vérifiée sur IC 5070 et NGC 7023. À l’ouverture d’un fichier sans WCS, ASTAP lance la résolution s’il est disponible. L’identification reste à valider. La console affiche les mesures du solveur. Gaia est proposé par défaut après résolution du champ sur une image couleur linéaire à large bande. En cas d’échec, l’équilibrage intégré est proposé. Le graphique Gaia compare les couleurs mesurées à celles du catalogue. Un profil spectral caméra et filtre est importable en CSV et conservé dans le projet. Sur M8, le calcul avec un profil de test a retenu 27 étoiles parmi 42 spectres Gaia récupérés. Sur M8, le rendu du test est identique avant et après validation de l’aperçu Gaia. Les trois formes d’annotation OpenNGC et HYG, l’export avec signature et l’accès au mini-wiki depuis l’image sont intégrés.
- [Lots 18 et 19 · projets et finitions](lots/LOT-18.md) · projets autonomes et sauvegarde de secours. Le projet M8 se rouvre et rétablit l’étirement sous Ubuntu. L’historique expose les paramètres de la recette, et Espace maintenu permet de déplacer l’image. Les 88 fiches de constellation indiquent la visibilité locale, les étoiles principales et les objets remarquables, dont les 110 entrées Messier. Le contrôle Chromium couvre le clavier et les repères visuels des dix étapes sous quatre filtres de vision des couleurs. VoiceOver reste à vérifier sur le Mac.
- [Lot 20 · distribution](lots/LOT-20.md) · réouverture d’un projet vérifiée depuis les DMG Apple Silicon et Intel, avec Rosetta pour la candidate Intel. Paquets Linux x64 testés et installeur Windows x64 de test produit. Mises à jour signées vérifiées en HTTPS sur des copies locales du bundle macOS arm64 et de l’AppImage Linux. Les essais natifs Windows et Intel ainsi que la notarisation Apple restent à valider. Voir [le suivi de distribution](DISTRIBUTION.md).

Règles de travail : vrais termes expliqués (principe UX n° 9, 17/12/2026) ; commits faits et poussés depuis le Mac d'Arnaud, signés avec sa clé SSH (« Verified »), adresse noreply, sans mention de l'outil d'IA.

## Versions du produit
- **V1** : post-stacking, 10 étapes, galaxies, nébuleuses et amas. Moteurs RC Astro, GraXpert, StarNet et ASTAP facultatifs, installés séparément.
- **V2** : stacking (calibration + empilement), complété par le [parcours planétaire depuis les vidéos de caméra](PLAN-PLANETAIRE-V2.md), milestone `v2` : lecture SER, sélection, alignement local, empilement, traitement puis séries et dérotation. [Conception P0.1 à P0.4 et mesures](PLAN-PLANETAIRE-V2-P0.md) du 31/12/2026. Parcours validé. [P1 validé sur Mac, inspection des SER retenus](PLAN-PLANETAIRE-V2-P1.md). [P2 validé sur Mac, tri, empilement, FITS brut et reprise](PLAN-PLANETAIRE-V2-P2.md). [Finition P3](PLAN-PLANETAIRE-V2-P3.md) et [séries P4](PLAN-PLANETAIRE-V2-P4.md) intégrées. [Qualification P5](PLAN-PLANETAIRE-V2-P5.md) réussie sur Mac Apple Silicon, Mac Intel, Windows et Linux. Lecture des AVI non compressés reportée.
- **Plus tard** : étoiles doubles.

## Notes de version

### 0.4.0

- Ouvrez une vidéo planétaire SER, triez les images par netteté, empilez les meilleures et affinez les détails sur quatre échelles.
- Empilez les images XISF de PixInsight. Les poses déjà calibrées peuvent être empilées directement.
- Suivez l’analyse des brutes et des calibrations. HelloPhotons écarte les darks incompatibles avant de lire leurs pixels et réutilise les mesures des fichiers inchangés après redémarrage.
- Sur Mac, l’empilement sur un partage SMB est plus fiable. Les dossiers de calibration inaccessibles sont signalés.

### 0.3.5

- HelloPhotons signale les nouvelles versions. Ouvrez À propos pour les consulter ou choisissez « Plus tard ».
- La netteté répartit ses corrections selon la taille des détails. La correction optique s’adapte mieux aux champs pauvres en étoiles.
- Le bouton d’acceptation de la licence StarNet reste visible. Les listes déroulantes ont des dimensions cohérentes.

### 0.3.0

- Consultez les bandes de vos filtres et vérifiez la compatibilité du montage avec Gaia.
- Si le gain des darks diffère, vous pouvez accepter l’écart groupe par groupe.
- Avec GraXpert, l’affichage s’ajuste automatiquement des deux côtés du comparateur.
- Le séparateur retrouve sa position à la réouverture. Les curseurs restent stables quand une alerte disparaît.
- ByeByeDonut repère mieux les grands anneaux de poussière. Le mini-wiki propose huit nouvelles animations 3D.

### 0.2.0

- L’étape « Retirer les poussières » se règle directement dans HelloPhotons, avec l’aperçu et les tracés sur l’image. La fenêtre séparée de ByeByeDonut disparaît.
- Un flat décalé laisse des couples ombre et halo. À partir d’un couple net, ByeByeDonut suggère les plus pâles, décochés et à vérifier.
- Un halo clair coupé par le bord se corrige avec la même force qu’une ombre.
- Les Réglages sont regroupés en cinq onglets, avec les crédits des outils externes.
- Application Mac allégée. Les projets de la version 0.1.0 restent lisibles. Un projet corrigé avec la 0.2.0 peut être refusé par la 0.1.0.

### 0.1.0

- Parcours guidé du recadrage à l’export, avec retrait du gradient, équilibrage des couleurs, étirement et finition.
- Outils externes facultatifs pour la correction optique, le gradient, le bruit et la séparation des étoiles, selon les moteurs installés.
- Astrométrie et étalonnage Gaia sur les images compatibles. Annotations et signature à l’export.
- Projets autonomes avec restauration des réglages, historique et sauvegarde de secours. Mini-wiki accessible depuis l’application.

## Release notes

### 0.4.0

- Open a planetary SER video, rank frames by sharpness, stack the best ones and fine-tune details at four scales.
- Stack PixInsight XISF images. You can stack previously calibrated frames directly.
- Follow the analysis of light and calibration frames. HelloPhotons skips incompatible darks before reading their pixels and reuses measurements for unchanged files across sessions.
- Stacking on SMB shares is more reliable on Mac. HelloPhotons flags unavailable calibration folders.

### 0.3.5

- HelloPhotons lets you know when a new version is available. Open About to view it or choose “Later”.
- Sharpening works at several detail scales. Optical correction adapts better to fields with few stars.
- The StarNet licence acceptance button stays visible. Dropdowns use consistent sizing.

### 0.3.0

- Check your filters’ passbands and see if your setup supports Gaia calibration.
- If your dark frames have a different gain, review the warning and choose which groups to accept.
- With GraXpert, the display stretch adjusts automatically on both sides of the comparison.
- Reopen projects with the before/after divider in its saved position. Sliders stay in place when a warning clears.
- ByeByeDonut detects large dust rings more reliably. The mini-wiki adds eight 3D animations.

### 0.2.0

- The “Remove dust spots” step is now adjusted directly in HelloPhotons, with a preview and outlines on the image. The separate ByeByeDonut window is gone.
- A shifted flat leaves shadow and halo couples. Starting from a clear one, ByeByeDonut suggests the fainter ones, unticked and ready to check.
- A bright halo cut by the edge is corrected as strongly as a shadow.
- Settings are grouped into five tabs, with credits for the external tools.
- Smaller Mac app. Projects from version 0.1.0 still open. A project corrected with 0.2.0 may be refused by 0.1.0.

### 0.1.0

- Guided workflow from cropping to export, with gradient removal, colour balancing, stretching and finishing.
- Optional external tools for optical correction, gradient removal, noise reduction and star separation, depending on the engines installed.
- Astrometry and Gaia colour calibration for compatible images. Annotations and a signature on export.
- Self-contained projects with restored settings, history and recovery backups. Mini-wiki available within the application.
