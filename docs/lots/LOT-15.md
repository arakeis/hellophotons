# Lot 15 · Astrométrie

> Implémenté et vérifié avec ASTAP sur NGC 7000, M 8, IC 5070 et NGC 7023.

## État de la livraison

HelloPhotons lit un WCS TAN existant ou appelle ASTAP CLI en local. NGC 7000 a été résolu via un FITS temporaire. Le recadrage, les quarts de tour et le miroir remappent la projection TAN. Le solveur interne et les projections avec distorsions restent hors de cette livraison.

À l’ouverture d’un fichier image sans WCS exploitable, la résolution se lance si ASTAP est détecté. L’étape d’identification affiche la progression et permet d’interrompre la résolution. Un objet trouvé par sa position est indiqué comme tel. La validation de l’identification reste disponible en cas d’annulation ou d’échec.

## Astrométrie sans installation manuelle

Les builds Tauri via npm embarquent ASTAP CLI par architecture. HelloPhotons peut aussi utiliser une installation existante à l’ouverture. Une relance manuelle privilégie les catalogues gérés par l’application. Lors du premier besoin, l’étape d’identification affiche la base proposée et la taille du téléchargement. Après vérification de l’archive, l’application conserve le catalogue pour les résolutions hors ligne. ASTAP accepte le chemin et le nom de la base avec `-d` et `-D`. [Téléchargements et ligne de commande ASTAP](https://hnsky.org/astap.htm)

Le choix automatique part du champ angulaire de l’image, obtenu à partir de la focale effective, de la taille des pixels et des dimensions actuelles, y compris le recadrage et la rotation. Le solveur reçoit la hauteur angulaire. D05 est une base de départ pour les champs courants, G05 et W08 couvrent les champs beaucoup plus larges, et D20 ou D50 fournissent une densité d’étoiles croissante pour les champs plus étroits. Si l’échelle manque, une résolution à échelle automatique peut commencer avec les catalogues présents. Le réglage « Champ de l’image » permet de préciser sa hauteur en degrés. Le choix initial est D50 sous 0,3°, D20 sous 0,6°, D05 jusqu’à 6°, G05 jusqu’à 20°, puis W08. Ces seuils sont indicatifs. D80 ne fait pas partie des archives ZIP prises en charge. [Guide des catalogues et du champ d’ASTAP](https://hnsky.org/astap.htm)

Prototype vérifié sur macOS Apple Silicon avec le CLI ASTAP 2026.12.12 et l’archive D05 officielle de 102 151 943 octets. Les deux archives ont été vérifiées par leur SHA-256 publié. Le CLI, signé ad hoc pour l’essai, a résolu le FITS NGC 7000 de 3,99° de haut avec D05 dans un dossier privé, y compris après retrait du pointage et du WCS. Une découpe du même champ de 0,25° a aussi été résolue avec la base D50 choisie explicitement. Le téléchargement exige une confirmation et vérifie le SHA-256 avant extraction. La diffusion publique reste soumise au contrôle des notices et des conditions de redistribution. [Archive du CLI](https://sourceforge.net/projects/astap-program/files/macOS%20installer/astap_command-line_version_macOS_M1.zip/download) · [Archive D05](https://sourceforge.net/projects/astap-program/files/star_databases/d05_star_database.zip/download) · [Suivi de distribution](../DISTRIBUTION.md)

## Vérifications du 18 décembre 2026

Le test Rust `managed_astap_blind_and_offline` a téléchargé D05 dans un dossier vide, vérifié l’archive, extrait 1 476 fichiers et résolu NGC 7000 sans position initiale avec le CLI Apple Silicon préparé par Tauri. La hauteur de 3,986° était fournie. Le test vérifie les coordonnées centrales et l’échelle. Le lecteur accepte désormais le remplissage FITS de la valeur ICRS produit par le CLI. La sélection des cinq catalogues, le réemploi local, le rejet d’une archive invalide et l’annulation sont testés séparément. Les exécutables Intel, Windows et Linux ont été contrôlés par empreinte, leur exécution native reste à vérifier.

## But

Reconnaître **où pointe l'image dans le ciel**, à partir des étoiles qu'elle contient (on appelle cela « résoudre le champ », en anglais *plate solving*).
Ensuite :
- l'objet est reconnu au chargement, en un clic, même sans mot-clé OBJECT dans l'en-tête ;
- l'échelle, l'orientation et le champ sont exacts ;
- les lots 16 (Gaia) et 17 (annotations) deviennent possibles.

## L'idée

- Les étoiles forment des **motifs** : quatre étoiles proches dessinent une forme qui ne dépend ni du zoom, ni de la rotation.
- On calcule une « empreinte » de ces formes dans l'image, et on la cherche dans un **index** préparé à l'avance à partir d'un catalogue d'étoiles.
- Une correspondance donne la position, l'échelle et la rotation. On la vérifie avec toutes les autres étoiles.
- C'est la méthode publiée par Lang, Hogg et al. (2010, *Astrometry.net*). On la code à partir de l'article.

## Étude préalable (début du lot, résultat présenté avant de coder)
Trois pistes, à comparer sur la licence, la vitesse, la taille des fichiers à télécharger et la fiabilité :
1. **Notre propre solveur**, codé d'après les articles publiés, avec un index construit à partir de Gaia (licence des données à vérifier : CC BY-SA 3.0 IGO, ESA).
2. **Appeler un solveur installé à part** (ASTAP, astrometry.net en local) comme plugin externe (lot 12), avec ses propres catalogues. On vérifie leurs licences.
3. **Mixte** : notre solveur quand l'en-tête donne une position approximative (cas le plus courant : la monture l'écrit), plugin externe sinon.
Ma préférence de départ : la piste 3, pour un résultat rapide sans dépendre d'un autre logiciel dans le cas courant.

## Ce que tu verras à la démo

1. À l'ouverture, une ligne « Astrométrie… » dans le panneau d'identification, puis : « Champ résolu · centre 13 h 29 min 52 s, +47° 11′ · 1,05″ par pixel · rotation 12° ».
2. L'objet principal est proposé à partir de la position, avec « Valider l'identification » (un clic).
3. Si la résolution échoue : un message simple, et l'identification par l'en-tête ou à la main reste possible.
4. La console technique indique la durée, l’échelle et les nombres d’étoiles et de motifs concordants lorsque ASTAP les fournit.
5. La solution est enregistrée dans l'en-tête à l'export (mots-clés WCS standard des FITS).

## Ce qui est construit
- Le moteur externe ASTAP résout un FITS de travail avec son catalogue installé séparément. La recherche est limitée autour du pointage si celui-ci est connu.
- Lecture et écriture des mots-clés **WCS** (norme FITS publique).
- Le catalogue d'objets du lot 2 (Messier, NGC, IC célèbres) sert à nommer l'objet au centre du champ.

## Hors du lot
- Annotation de tous les objets du champ : lot 17.

## Comment on vérifie
- Les tests synthétiques du module WCS vérifient la projection TAN et le remappage après recadrage, rotation ou miroir.
- Sur une brute FITS d’IC 5070 et une découpe publique de l’Iris (NGC 7023), ASTAP a résolu le champ avec et sans pointage de départ, en conservant une estimation du champ. L’écart entre les deux projections est inférieur à deux pixels sur les trois points contrôlés de chaque image. Pour l’Iris, le test utilise une découpe POSS-II rouge de 48′ × 48′, centrée sur 21 h 01 min 36,9 s et +68° 09′ 48″ (J2000). [Archive du Digitized Sky Survey](https://archive.stsci.edu/dss/) · [Position de NGC 7023 dans SIMBAD](https://simbad.cds.unistra.fr/simbad/sim-id?Ident=NGC+7023)
- Avec le pointage, la résolution a pris moins d’une seconde pour chaque champ lors de l’essai sur le Mac. La recherche sur tout le ciel a pris environ 6 s sur IC 5070 et 24 s sur NGC 7023.
- Une découpe FITS de l’Iris ouverte sans nom d’objet ni WCS a proposé NGC 7023 après résolution. Les pixels et l’identification à valider ont été vérifiés. La réouverture avec le WCS enregistré ne programme aucune résolution. Le parcours Chromium couvre aussi l’échec, l’annulation au clavier, la saisie manuelle pendant la résolution et l’absence d’ASTAP.

Le test réel se lance avec les deux FITS déjà disponibles localement.

```bash
HP_ASTAP_IC5070=/chemin/ic5070.fits HP_ASTAP_NGC7023=/chemin/ngc7023-dss-red.fits \
  cargo test -p hellophotons real_astap_resolves_fields_with_and_without_pointing -- --ignored --nocapture

HP_ASTAP_NGC7023=/chemin/ngc7023-dss-red.fits \
  cargo test -p hellophotons --lib real_opening_schedules_solution -- --ignored --nocapture
```

## Fiche pédagogique du lot
[Reconnaître le ciel](../../app/wiki/parcours/reconnaitre-le-ciel.md)

## Ce qu'il me faut
Ta validation de la piste choisie, après l'étude.

## Taille
L (le lot le plus incertain du plan).
