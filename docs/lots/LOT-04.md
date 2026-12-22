# Lot 4 · Étape 10 · Exporter (version simple)

> Jalon A · mini-plan **validé** le 17/12/2026 · **validé** en démo le 17/12/2026.

## But

Fermer la boucle du jalon A : tu ouvres ton FITS, tu l'étires, tu l'**exportes**.
L'étape 10 enregistre l'image finale dans les formats courants, en un clic.
Les « touches finales » du mockup 10 (étoiles, signature, annotations) viendront dans des lots suivants.

## Ce que tu verras à la démo

1. À l'étape 10, une phrase : « Enregistre ton image pour la partager ou l'imprimer. »
2. Le choix des **formats**, en cases à cocher (comme le mockup 10) :
   - **PNG** · partager (8 bits, sans perte) ;
   - **JPEG** · léger (8 bits) ;
   - **TIFF 16 bits** · imprimer, retravailler ;
   - **FITS 32 bits** · archive brute ;
   - **XISF 32 bits** · pour PixInsight (déjà écrit, lot XISF).
   PNG et TIFF 16 bits sont cochés par défaut.
3. Le bouton principal « Exporter » : il demande **un dossier** et **un nom**, puis enregistre un fichier par format coché (`NGC7023.png`, `NGC7023.tif`…). Le nom proposé vient de l'objet identifié.
4. Le retour : « 2 fichiers enregistrés », avec un bouton « Afficher dans le Finder ».
5. Options avancées :
   - qualité JPEG (92 % par défaut) ;
   - « Enregistrer la recette avec l'image » (coché) : un fichier `.recette.json` qui liste toutes les étapes et leurs réglages.
6. Si l'image n'est **pas encore étirée**, l'appli te prévient : « Ton image est encore linéaire : en PNG ou JPEG, elle paraîtra presque noire. » Tu peux exporter quand même (FITS ou TIFF pour un autre logiciel).
7. L'étape 10 devient « faite » et l'historique note les fichiers créés. On peut exporter à nouveau (autres formats, autre nom).

## Ce qui est construit

### Écriture des fichiers (`hp-io`)
- **PNG 8 bits** : crate `png` (MIT ou Apache).
- **JPEG 8 bits** : crate `jpeg-encoder` (MIT ou Apache), qualité réglable.
- **TIFF 16 bits** : crate `tiff`, déjà utilisée pour la lecture.
- **FITS 32 bits** : déjà écrit (lot 1), mots-clés de l'en-tête conservés.
- **XISF 32 bits** : déjà écrit (validé dans PixInsight le 17/12/2026), mots-clés FITS conservés.
- Passage des valeurs 0–1 en 8 ou 16 bits par arrondi, avec un léger **tramage** en 8 bits pour éviter les bandes dans les dégradés du ciel.
- Les fichiers sont en espace couleur **sRGB**, le standard des écrans et du web (PNG : bloc sRGB ; JPEG et TIFF : sRGB par convention, sans profil intégré pour ce lot).

### Le traitement `export` (`hp-process`)
- Branché sur l'étape 10 dans le registre : il n'a pas d'aperçu et ne modifie pas l'image.
- Conseil : « recommandé » si l'image est étirée, « disponible » avec l'avertissement sinon.

### Application
- Commande `export_image` : dossier, nom, formats, qualité, recette ; écrit les fichiers en parallèle avec progression.
- Panneau de l'étape 10 : cases à cocher, bouton « Exporter », retour avec le nombre de fichiers et « Afficher dans le Finder ».
- Le bouton « Enregistrer… » du haut reste : il enregistre l'image de travail (XISF ou FITS 32 bits) pour la reprendre plus tard.

## Hors du lot
- Remettre les étoiles, signature, annotation des objets : lots suivants (jalons C et D).
- Profils couleur autres que sRGB (Adobe RGB, Display P3) : plus tard.
- Redimensionner à l'export (taille pour le web) : à ajouter au backlog si tu le souhaites.

## Comment on vérifie
- Tests : chaque format est relu et comparé à l'image (écart d'au plus un niveau en 8 bits, valeurs exactes en 16 et 32 bits) ; dimensions et nombre de canaux respectés, mono compris.
- Test de la recette : relue, elle redonne les mêmes étapes et réglages.
- Démo sur ton Mac : ouvrir les fichiers dans Aperçu, Photoshop ou PixInsight.
- Intégration continue verte, licences vérifiées (pas de GPL).

## Fiche pédagogique du lot
« De 32 bits à 8 bits : enregistrer une image » :
- intuition : pourquoi un FITS garde des millions de nuances et un JPEG seulement 256 par couleur ;
- visuel : des bandes dans un dégradé, et le tramage qui les efface ;
- maths pas à pas : passer de 0–1 à 0–255 ou 0–65 535, l'arrondi, l'erreur d'arrondi ;
- pseudo-code, code commenté, parallèle PHP (`imagepng`, `imagejpeg` de GD) ;
- exercice : combien de niveaux perd-on entre 16 et 8 bits ?

## Ce qu'il me faut
Rien de particulier.

## Taille
S.

## Bilan du codage (17/12/2026)
- **Écriture** (`hp-io/src/export.rs`) : PNG 8 bits (bloc sRGB), JPEG 8 bits (qualité réglable), TIFF 16 bits, FITS et XISF 32 bits (mots-clés conservés). Tramage reproductible en 8 bits (même image → mêmes fichiers). Les fichiers sont écrits en parallèle. L'extension s'ajoute au nom choisi (« M51 v1.2 » garde son « .2 »).
- **Commande `export_image`** : formats, qualité JPEG, recette (`nom.recette.json`). L'historique note « Image exportée : PNG, TIFF 16 bits » ; l'image ne change pas.
- **Écart avec le mini-plan** : pas de « traitement » `export` dans le registre. L'export ne modifie pas l'image, il ne rentre pas dans le contrat d'un traitement. Le conseil de l'étape 10 (recommandé si étirée, disponible avec l'avertissement sinon) est donné par le projet.
- **Panneau de l'étape 10** : cinq formats en cases (PNG et TIFF cochés), bouton « Exporter » (grisé sans format), puis « Exporter à nouveau » ; la liste des fichiers créés et « Afficher dans le Finder » (« l'Explorateur » sous Windows). Options avancées : qualité JPEG, recette. Phrase de l'étape : « Enregistre ton image pour la partager ou l'imprimer. »
- **Licences** : `png` (MIT ou Apache), `jpeg-encoder` (MIT ou Apache, et IJG pour une petite partie : mention ajoutée dans `CREDITS.md`), `tauri-plugin-opener` (MIT ou Apache).
- **Dictionnaire** : profondeur (bits), tramage, FITS, XISF, recette.
- **Tests** : tramage (écart sous un niveau, sans dérive), PNG relu identique, JPEG relu proche, TIFF 16 bits relu exact, FITS et XISF relus exacts, un fichier par format, historique de l'export.
- **Fiche** : [04-de-32-bits-a-8-bits.md](../fiches/04-de-32-bits-a-8-bits.md).
