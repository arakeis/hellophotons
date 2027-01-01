# Lot 2 · Étape 1 · Charger et identifier

> Jalon A · mini-plan **validé** le 17/12/2026 · **codé** le 17/12/2026 · **validé** en démo le 17/12/2026.

## But

À l'ouverture, l'appli regarde l'image et propose une identification. L'utilisateur vérifie d'un coup d'œil et valide en un clic (mockup 1).

Sans astrométrie pour l'instant (lot 15). L'objet vient donc de l'en-tête du fichier, ou de la saisie.

## Ce que tu verras à la démo

1. Ouvrir un FITS, un XISF (déjà fait) ou un TIFF (16 ou 32 bits).
2. Le panneau de l'étape 1 affiche « Voici ce que j'ai trouvé », comme le mockup :
   - **Objet** : nom lu dans l'en-tête (mot-clé `OBJECT`), par exemple « M51, galaxie du Tourbillon », avec la constellation ;
   - **Type d'objet** : galaxie, nébuleuse ou amas ;
   - **Type d'image** : couleur (OSC), bi-bande, mono… avec la raison (« 3 canaux qui se ressemblent ») ;
   - **Capteur**, **filtre**, **pose totale**, **champ** et **échelle** (″/pixel) quand l'en-tête les donne.
3. Chaque ligne modifiable a un crayon. Les lignes lues dans le fichier n'en ont pas.
4. Si l'objet est inconnu : un champ de saisie et le choix galaxie / nébuleuse / amas.
5. Bouton « Valider l'identification », avec « Ensuite : 2. Recadrer ». La tuile 1 passe au vert, une ligne s'ajoute à l'historique.
6. La phrase de l'étape 7 s'adapte au type d'objet (premier exemple du parcours adaptatif).
7. Console technique : les mesures brutes (statistiques par canal, ressemblance des canaux, mots-clés lus).

## Ce qui est construit

### Lecture (`hp-io`)
- TIFF 8, 16 et 32 bits, mono ou couleur, avec la crate `tiff` (MIT, celle du projet image-rs).
- Les TIFF flottants suivent le [contrat des pixels du moteur](../../crates/hp-core/src/scale.rs), comme les FITS flottants sans échelle déclarée.

### Pré-analyse (`hp-analyze`, nouveau)
- **Statistiques par canal** : fond de ciel (médiane), dispersion, part de pixels saturés.
- **Couleur ou mono** : nombre de canaux, puis ressemblance des canaux.
- **Ressemblance des canaux** : corrélation entre R, V et B, mesurée sur une version réduite de l'image (rapide).
  - Trois canaux très semblables : couleur large bande (OSC).
  - Vert et bleu semblables, rouge différent : bi-bande (type HOO, filtre double bande).
  - Un seul canal : mono.
  - La règle donne aussi un niveau de confiance. Si elle hésite, l'appli le dit et laisse choisir.
- **En-tête** : `OBJECT`, `INSTRUME`, `FILTER`, `EXPTIME`, `STACKCNT` / `NCOMBINE`, `FOCALLEN`, `XPIXSZ`, `XBINNING`, `BAYERPAT`. Échelle et champ calculés à partir de la focale et de la taille des pixels.
- **Petit catalogue intégré** : les 110 objets de Messier et une cinquantaine d'objets NGC/IC connus. Pour chacun : noms, type, constellation. Il sert à reconnaître « M 51 », « M51 », « NGC5194 » ou « Whirlpool ». Données écrites par nous à partir de listes publiques.

### Application
- Commande `analyze` à l'ouverture, `confirm_identification` (type d'image, objet, type d'objet).
- L'identification validée est enregistrée dans la recette et transmise au contexte des étapes (`Context.object`).
- Panneau de l'étape 1 fidèle au mockup 1. Crayons d'édition, choix dans une petite liste.

## Hors du lot
- Astrométrie et reconnaissance de l'objet sans en-tête (lot 15).
- Combinaison d'images mono, couche Hα (options avancées, plus tard).
- Mini-wiki et infobulles (lot 9) : les mots soulignés sont prévus mais sans fiche.

## Comment on vérifie
- Tests : lecture TIFF 8/16/32 bits ; règle couleur / bi-bande / mono sur des images de synthèse ; lecture des mots-clés ; calcul de l'échelle ; recherche dans le catalogue (« M 51 », « ngc5194 »…).
- `genfits` sait produire une image bi-bande et une image mono pour tester.
- Intégration continue verte, licences vérifiées (`cargo-deny`).
- Démo sur ton Mac avec ton vrai FITS.

## Fiche pédagogique du lot
« Comment l'appli reconnaît le type d'image » : la corrélation entre deux canaux, expliquée avec des nuages de points (intuition), puis la formule pas à pas, le pseudo-code, le code commenté. Parallèle PHP : lire l'en-tête comme un tableau associatif. Exercice : calculer à la main la corrélation de deux petites listes.

## Taille
M.

## Bilan du codage (17/12/2026)
- **TIFF** : lecture 8, 16 et 32 bits (entiers ou flottants), gris ou couleur, crate `tiff` (MIT).
- **Crate `hp-analyze`** : `channels` (fond, bruit, saturation), `image_type` (corrélation de Pearson sur l'image réduite à 128 px et écrêtée, règle de décision, filtres bi-bande connus), `header` (mots-clés FITS et propriétés XISF, pose totale, échelle et champ), `catalog` (110 Messier + 60 NGC/IC/Barnard, nord et sud, noms français et anglais).
- **Application** : pré-analyse à l'ouverture (mesurée dans la console), commandes `confirm_identification` et `lookup_object`. L'étape 1 n'est « faite » qu'après la validation. Le type d'objet passe dans `Context.object` et la phrase de l'étape 7 s'y adapte.
- **Panneau** : « Voici ce que j'ai trouvé », crayons sur l'objet, le type d'objet et le type d'image ; les autres lignes sont lues dans le fichier. Termes soulignés reliés au dictionnaire du mini-wiki (OSC, bi-bande, constellation, champ, échelle, en-tête).
- **genfits** : `--sorte osc|bibande|mono`.
- **Tests** : 18 tests dans `hp-analyze` (corrélation, règle, en-tête, catalogue, analyse complète), 3 tests TIFF, test du projet (identification puis étape 7).
- **Choix à valider en démo** : seuil de ressemblance (0,8 / 0,85), et une limite connue : une nébuleuse en émission prise **sans** filtre peut être proposée « bi-bande, à vérifier ».

