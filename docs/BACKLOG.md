# Backlog — HelloPhotons

Légende : 🔴 haute · 🟠 moyenne · 🟢 basse

## Conception
- 🟠 Plugin externe StarNet (séparation des étoiles).
- 🟠 Nom du projet : HelloPhotons. Vérifier les marques proches dans les registres INPI et EUIPO avant la diffusion publique, notamment les logiciels photo Photon by Aftershoot et Photon Studio. Les résultats RDAP des domaines et les usages proches sont consignés dans le [dossier de diffusion](DISTRIBUTION.md#vérification-du-nom).

## Fonctionnel
- 🔴 Étirement GHS automatique : algorithme qui cherche D (et SP, b) pour obtenir une pente log presque droite après le sommet, sans second pic. Sources : équations publiées par Cranfield & Shelley, tutoriel GHS sur siril.org (documentation seulement, pas de code). ✅ Validé (lot 3, 17/12/2026).
- 🔴 Architecture de plugins (internes et externes) — à poser dès le départ.
- 🔴 Pré-analyse de l'image et astrométrie au chargement. ✅ Pré-analyse et reconnaissance de l'objet par l'en-tête validées (lot 2, 17/12/2026). Astrométrie (résolution du champ) : plus tard.
- 🔴 Format XISF (PixInsight) : ouvrir et enregistrer des fichiers .xisf, en plus du FITS. Lecture : entiers 8/16/32 bits et flottants 32/64 bits, mono ou couleur, compression zlib, LZ4, Zstandard (avec ou sans brassage d'octets), mots-clés FITS. Écriture : flottants 32 bits, mots-clés FITS conservés. Codé à partir de la norme publique XISF 1.0 (demande du 17/12/2026). ✅ Codé le 17/12/2026 : lecture complète, écriture en flottants 32 bits non compressés, bouton « Enregistrer… ». Vérifié le 17/12/2026 sur le texte intégral de la norme (révision 2, octobre 2026), avec un test sur l’exemple officiel. **Validé** par Arnaud le 17/12/2026 : un fichier enregistré par l’appli s’ouvre bien dans PixInsight.
- ✅ Gradient intégré (lot 6), démo validée le 17/12/2026.
- 🔴 Plugin externe GraXpert (gradient, bruit).
- 🟢 Vignettage résiduel : étudier une correction par division avec une référence fiable, en dehors du moteur de gradient du lot 6.
- 🟠 Plugins externes RC Astro. NoiseXTerminator est intégré en option et vérifié sur macOS au lot 10. BlurXTerminator est intégré en mode « Correct Only » après le recadrage et vérifié sur macOS avec NGC 7000. StarXTerminator reste prévu au lot 13.5.
- ✅ Mini-wiki, source des infobulles, validé pour la V1 au lot 9. Les constellations et leur visibilité selon le lieu sont prévues au lot 19.
- 🟠 Écran d'accueil : au lancement, la zone centrale montre une belle image HD (5 NASA + 5 ESA, hémisphères nord et sud), une nouvelle à chaque démarrage, avec crédits, description et lien vers une fiche du mini-wiki sur l'objet (demande du 17/12/2026). ✅ Codé le 17/12/2026 : 10 images (licences vérifiées, voir `app/public/welcome/CREDITS.md`), fiche de l'objet au centre. Les fiches alimentent la rubrique « Objets » du mini-wiki depuis le lot 9.
- [Lot 10 · Réduire le bruit](lots/LOT-10.md) · le contrôle du lissage et la reprise du débruitage après la finition sont codés et vérifiés sur NGC 7000. Validation de la démo par Arnaud en attente.
- 🟢 Export : redimensionner pour le web, profils couleur autres que sRGB (Adobe RGB, Display P3), profil ICC intégré au JPEG et au TIFF.
- 🟢 Recadrage : réglage des seuils de détection des bords en options avancées, si des images réelles le demandent.
- 🟢 Recadrage : rotation fine en degrés (avec interpolation), recadrage centré sur l'objet grâce à l'astrométrie.
- 🟢 Icône de l'appli : piste « la galaxie » choisie le 17/12/2026. ✅ Formats macOS, Windows et Linux générés.
- 🟢 Lieu de l'utilisateur (pour dire si une constellation est visible chez lui).
- 🟢 Étoiles doubles (version ultérieure).
- 🟢 [Stacking (V2)](PLAN-STACKING.md).

## Pistes pour les versions suivantes de l’empilement

Idées reportées le 21 décembre 2026, hors première version de l’empilement.

- **Carte de couverture prévisionnelle.** Afficher après alignement le nombre de poses couvrant chaque zone du champ maximal pour repérer les bords moins couverts et anticiper le recadrage.
- **Graphe de traitement manipulable.** Étudier le déplacement libre des blocs et la création ou modification de liens à la souris. Conserver les contrôles de compatibilité et l’explication des conséquences d’un changement.

## Pédagogie
- 🔴 Fiche pédagogique par traitement (intuition → maths → pseudo-code → code → exercice).

## À vérifier
- 🟠 Revoir les conditions de diffusion des images et des outils externes (GraXpert et RC Astro) avant diffusion publique. Vérifier les conditions d’autorisation de l’ESA pour l’usage commercial de Gaia et obtenir un avis juridique avant toute commercialisation. [Dossier de diffusion](DISTRIBUTION.md#images-et-données-astronomiques)

## Réduire l’excès de vert après l’étirement

- Traitement, suggestion et réglage manuel implémentés. Le parcours macOS a vérifié la suggestion sur une image de synthèse, le comparateur, le retour à 0 %, le cas monochrome et l’absence de suggestion en bi-bande. Démo sur des images réelles à valider.
- Après avoir appliqué ou réappliqué l’étirement, analyser l’image obtenue. Chercher un excès de vert par rapport au rouge et au bleu dans plusieurs zones de fond de ciel fiables et dispersées. Une région isolée ou un fond mal échantillonné ne suffit pas à déclencher la suggestion.
- Si l’excès est net en couleur naturelle, afficher « Dominante verte détectée » et proposer « Réduire l’excès de vert » près de l’image, même si le panneau a déjà avancé à l’étape suivante. C’est une suggestion. La correction est appliquée après validation de l’utilisateur.
- En l’absence de suggestion, garder le réglage dans **Étirer → Options avancées**, après l’étirement. Intensité ajustable, luminosité préservée et aperçu comparant l’image étirée avant et après correction. À 0 %, l’image est identique.
- En bande étroite ou avec des couleurs assignées, garder le réglage sur demande. Le vert ou le cyan peut faire partie du rendu recherché. Sur une image monochrome, masquer l’option. [Réduction du bruit vert dans Siril](https://siril.readthedocs.io/en/stable/processing/colors.html#remove-green-noise) · [Guide des palettes dans Siril](https://siril.org/fr/tutorials/rgb_composition/)
- Vérifier sur une dominante diffuse, un témoin sans dominante, une structure verte ou cyan localisée et un champ avec peu de fond fiable. Le seuil initial exige un excès dans au moins trois quarts du champ et sur deux tiers des mesures de fond retenues. À confronter aux images de la démo.
