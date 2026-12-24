# Corrections des fiches après relecture FR/EN

24 décembre 2026. Toutes les remarques de la relecture linguistique portant sur le Markdown de l’aide ont été traitées.

| Fiches et lignes | Correction et vérification |
| --- | --- |
| [Logiciels externes FR](../../app/wiki/parcours/logiciels-externes.md#L10) et [EN](../../app/wiki-en/parcours/logiciels-externes.md#L10) | Le chemin mène à Réglages → RC Astro. Les trois outils sont nommés, avec un exécutable commun et des licences individuelles. La rubrique réelle les énumère dans [la fenêtre de réglages](../../app/index.html#L123). |
| [Reconnaître le ciel FR](../../app/wiki/parcours/reconnaitre-le-ciel.md#L14) et [EN](../../app/wiki-en/parcours/reconnaitre-le-ciel.md#L14) | Le champ non résolu renvoie à Étape 1 → Options avancées → Hauteur du champ en degrés. Le champ numérique et le bouton ASTAP figurent dans [le panneau de l’étape 1](../../app/src/ui/step-panel.ts#L1355). |
| [Empilement FR](../../app/wiki/dictionnaire/empilement.md) et [EN](../../app/wiki-en/dictionnaire/empilement.md), lignes 20, 26, 40 et 83 | Les deux noms comparés sont ceux du filtre dans le FITS et dans le projet. L’aide reprend « Tous les lots » / « All sets » et « Enregistrer le FITS… » / « Save FITS… ». L’aperçu permet de comparer le grain. Le rejet activé peut atténuer les traînées là où cinq poses au moins se recouvrent. Le [moteur](../../crates/hp-stack/src/integrate.rs#L1068) vérifie ce seuil à la position considérée. |
| [Logiciels externes EN](../../app/wiki-en/parcours/logiciels-externes.md#L20), [netteté EN](../../app/wiki-en/parcours/nettete.md#L14), [guide bruit EN](../../app/wiki-en/parcours/reduire-le-bruit.md#L12), [traitement bruit EN](../../app/wiki-en/traitements/10-reduire-le-bruit.md#L4), [gradient FR](../fiches/06-retirer-le-gradient.md#L21) | « Loupe » et « Protéger une zone » reprennent les libellés de commande. Le résumé du débruitage utilise aussi « loupe ». |
| [Fiche 01 FR](../fiches/01-lancer-un-traitement.md#L106) et [EN](../../app/wiki-en/traitements/01-lancer-un-traitement.md#L94) | La boucle d’étirement est présentée comme exemple. Le chemin obsolète a été retiré et l’extrait est conservé. |
| [Fiche 03 EN](../../app/wiki-en/traitements/03-etirement-ghs.md#L116) | Le seuil de 0,1 % est explicite. Le [calcul GHS](../../crates/hp-process/src/ghs.rs#L351) trie les valeurs finies échantillonnées et utilise l’indice entier correspondant à leur nombre divisé par 1 000. |
| [Fiche 04 FR](../fiches/04-de-32-bits-a-8-bits.md#L31) et [EN](../../app/wiki-en/traitements/04-de-32-bits-a-8-bits.md#L29) | La rampe va de 26/255 à 27/255. Contrôle numérique sur 1 000 positions également espacées, extrémités incluses, sans tramage : 500 pixels arrondis à 26 et 500 à 27. Aux lignes 89 FR et 65 EN, la répétabilité concerne les valeurs 8 bits par canal. Le [convertisseur](../../crates/hp-io/src/export.rs#L96) applique le tramage à la position de chaque échantillon. |
| [M42 FR](../../app/wiki/objets/m42-orion.md#L4) et [EN](../../app/wiki-en/objets/m42-orion.md#L4), résumé et corps | La proximité concerne les **grandes** régions de formation d’étoiles. Le lien vers la définition reste présent aux deux endroits. [Fiche M42 de la NASA](https://science.nasa.gov/mission/hubble/science/explore-the-night-sky/hubble-messier-catalog/messier-42/) |

## Recherche et tests

Les mots-clés anglais de six définitions ont été complétés à la ligne 5 de chaque fichier. Le [test de recherche](../../app/tests/wiki-corpus.test.mjs#L40) appelle le moteur avec chaque requête et vérifie que les résultats contiennent la définition attendue.

| Requête | Définition retrouvée |
| --- | --- |
| speed of light | annee-lumiere |
| statistics | mad |
| deconvolution | fwhm |
| contrast | etirement |
| coordinates | declinaison |
| Bayer | osc |

Depuis `app/`, `node --test tests/wiki*.test.mjs tests/constellations-i18n.test.mjs` réussit les 15 tests, dont la parité des sections, la résolution des renvois, les destinations des étapes et les crédits des dix photos. Les chemins d’interface ont été contrôlés dans les sources et les catalogues actuels. Le parcours en fenêtre avec un catalogue ASTAP absent et une série à deux filtres relève de la recette native A8.
