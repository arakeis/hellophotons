# Passer ByeByeDonut en Rust

Plan du 25 décembre 2026. Les six lots sont validés par Arnaud, les lots 4 à 6 le 25 décembre 2026. L’installeur Windows reste à essayer sur un vrai PC.

Objectif : une seule application. L’étape 2 bis se règle dans HelloPhotons, sans fenêtre à part. Python, Qt et PyInstaller quittent les installeurs.

Trois règles pour tous les lots :

- À image et réglages égaux, les corrections restent celles du moteur Python. La comparaison se fait avec `compare_rust.py` pour la recherche et `compare_session.py` pour les réglages, dans `tools/dust-lab`.
- Les projets existants se rouvrent avec les mêmes pixels. Le format `dust.v1` ne change pas.
- Rien en double entre ByeByeDonut et HelloPhotons, demande d’Arnaud du 25 décembre 2026 : un moteur, une séance, un écran.

## Ce que HelloPhotons apporte déjà

| Besoin | Repris de HelloPhotons |
| --- | --- |
| Appliquer une correction | `crates/hp-dust`, déjà commun aux deux applications |
| Lire et écrire FITS et XISF | `hp-io` |
| Afficher, zoomer, comparer avant et après | la zone image et son comparateur |
| Boutons, progression, brouillons, annulation | la [norme des étapes](PLAN-NORME-ETAPES.md) |
| Textes français et anglais | `app/src/i18n/fr/dust.json` et `en/dust.json` |

## Lot 1 · La recherche des poussières (terminé)

Le crate `hp-dust-detect` reprend tout le détecteur V4 : ombres, halos, taches diffuses, paires ombre et halo, croix, repères, changement de rayon, images Bayer.

- Mêmes décisions que Python sur M51, NGC 6960, IC 5070, IC 405 et quatre images de synthèse.
- Positions identiques à 0,0001 px près, corrections à 0,0001 % près, sauf aux bords de M51. L’écart y atteint 0,12 % sur deux repères : le filtre médian de SciPy n’a pas de résultat défini quand des pixels manquent. Le calcul Rust les ignore.
- Sur NGC 6960, 1,3 s au lieu de 2,9 s, préparation comprise, avec une autre comparaison lancée en même temps.
- 10 tests, Clippy strict sans remarque.

Sur la vraie image Bayer d’IC 443, comparée au lot 5, les deux moteurs ne proposent rien et refusent les quatre mêmes repères. Une mesure acceptée sur Bayer n’est donc vérifiée que sur une mosaïque de synthèse.

## Lot 2 · Les réglages d’un point (terminé)

Le crate reprend la séance de l’éditeur : cocher, régler l’intensité, le rayon, le bord intérieur, la douceur et le sens, déplacer, annuler, enregistrer, rouvrir. Aucun écran dans ce lot.

- Les sept sélections différentes trouvées dans les projets du Mac se rouvrent avec les mêmes pixels, comparés à l’image enregistrée dans chaque projet. Elles couvrent les trois versions de recette.
- Réglages identiques à ceux de Python sur NGC 6960, M51 et quatre images de synthèse. Des séances de 21 à 39 gestes donnent les mêmes acceptations et les mêmes refus.
- Écart maximal des pixels après une séance : 0,01 %, sur M51, pour un repère posé exprès sur le cœur de la galaxie. Ailleurs, l’écart se limite aux arrondis.
- 16 tests pour le crate, Clippy strict sans remarque.

Deux différences voulues avec l’éditeur Python :

- La sélection enregistrée fait toujours foi. Si une zone ne se retrouve plus, elle est reprise telle quelle, alors que Python refusait d’ouvrir. Les gestes de l’ancienne séance ne s’annulent alors plus.
- Au rejeu, un bord intérieur décalé d’un simple arrondi garde le profil mesuré. Python le remplaçait par une couronne type, ou refusait le geste pour une paire.

Conséquence : l’ancien éditeur peut mal relire une séance réglée avec le nouveau. Les pixels du projet ne sont pas concernés.

## Lot 3 · L’écran dans HelloPhotons (terminé)

L’étape 2 bis suit la maquette `39-byebyedonut-integre.html`, validée par Arnaud le 25 décembre 2026 et conservée hors Git comme les autres. La fenêtre Qt ne s’ouvre plus.

- La recherche démarre à l’arrivée sur l’étape et l’aperçu s’affiche seul.
- Chaque réglage agit tout de suite, en 30 à 45 ms sur NGC 6960. « Garder la correction » disparaît.
- Un clic sur un anneau manqué le mesure aussitôt. ⌘Z revient en arrière.
- Le bouton principal inscrit les pixels de l’aperçu, sans nouveau calcul.

Ce que l’étape partage maintenant avec les autres : l’aperçu automatique et son arrêt (avec 2 ter), les tracés sur l’image (avec Gradient et Couleurs), les onglets de vue, le comparateur, les brouillons, « Modifier » et l’annulation. Les légendes du comparateur passent sous les onglets de vue dans toutes les étapes qui en ont.

Contrôles dans la vraie fenêtre, version signée dans `target/diagnostics/byebyedonut-lot3` :

- NGC 6960, le parcours entier par les vrais boutons : PNG et FITS identiques octet pour octet avant et après réouverture, et d’un essai à l’autre.
- Face à la fenêtre Python, même PNG linéaire. FITS linéaire à 0,000000025 près. Après étirement, trois valeurs du PNG sur environ 37 millions changent d’un niveau, à cause des arrondis.
- Recherche en 1,2 à 1,5 s, jusqu’à 4,3 s quand le Mac est chargé.
- Le projet enregistré se rouvre aussi dans l’outil Python, avec les mêmes points et les mêmes pixels. L’ancien projet `Poussieres.hellophotons` se rouvre dans la nouvelle étape.
- Recherche et réglages comparés de nouveau à Python sur NGC 6960 et M51, mêmes décisions.
- L’étape 2 ter et la visite de toutes les étapes, dont les outils ont été mis en commun, passent dans la même version.
- 359 tests Rust, 219 tests d’interface, Clippy strict sur les quatre crates touchés.

Limites connues :

- Un des premiers essais a échoué sans message lisible. Il ne s’est pas reproduit dans les suivants. Cause non établie. Un échec indique désormais son détail.
- La vue « Fond de ciel » a été contrôlée à l’œil, sans comparaison chiffrée avec celle de Python. Elle ne change pas l’image.
- Dans la fenêtre par défaut d’un écran de 1920 × 1115, ouvrir un point pousse en partie le bouton principal sous le bord du panneau. Il faut faire défiler.

L’éditeur Qt, encore présent dans les paquets à ce stade, est parti au lot 6.

## Lot 4 · Le partage facultatif (terminé)

L’envoi des extraits est en Rust. Le récepteur PHP et le format ne changent pas.

- La question s’affiche sous « Étape suivante », une fois la correction appliquée. Elle suit la maquette 39.
- « Voir et partager » reprend le contenu de la fenêtre validée le 23 décembre : statut de chaque point, volume et destination. Les cadres sur l’image montrent les extraits.
- Le lot est calculé à ce moment, sans connexion. C’est lui qui part à l’accord, donc le volume annoncé est exact.
- Un nouveau réglage retire la demande. « Non merci » aussi, jusqu’à la prochaine correction appliquée.
- En cas d’échec, « Réessayer » reste un choix. Rien ne repart seul.
- Sans serveur configuré, aucune question.

Rien en double : la liste des points sert aux deux usages, et l’image avec son comparateur remplace les vignettes de l’ancienne fenêtre.

Pendant un parcours de contrôle automatique, l’application ignore toute adresse en `https`. Elle ne peut donc envoyer d’essai qu’à un récepteur local.

Contrôles dans la vraie fenêtre, version signée, avec un récepteur local :

- NGC 6960 : une demande refusée, une nouvelle correction, puis un partage accepté. Le récepteur n’a reçu que ce second lot, quatre points et 7,9 Mo.
- Les pixels reçus, avant et après, sont identiques à l’octet près à l’original et à l’image exportée.
- PNG et FITS identiques à ceux du lot 3, avant et après réouverture. Le partage ne touche pas l’image.
- Sur NGC 6960 et M51, les pixels reconstruits par le récepteur sont les mêmes que ceux de l’ancienne application.

L’échec sans message du lot 3 s’est reproduit une fois. Cause la plus probable : une demande d’image déjà dépassée, refusée par Rust au moment de quitter l’étape. Ces refus sont maintenant ignorés. Un nouvel échec de ce type donnerait son détail.

Rien n’a été envoyé au site pendant ces essais. L’envoi réel a été vérifié au lot 6.

## Lot 5 · Le serveur MCP (terminé)

**L’application autonome est supprimée**, décision d’Arnaud du 25 décembre 2026. ByeByeDonut vit dans HelloPhotons. Deux usages disparaissent avec elle : corriger une mosaïque Bayer avant dématriçage et enregistrer une copie corrigée sans créer de projet.

Le serveur MCP 2.1 appelle le crate Rust, sans programme compagnon. L’ancien argument `--dust-helper` est accepté et ignoré.

- Mêmes zones que l’ancien compagnon Python sur NGC 6960, M51 et quatre fichiers d’IC 443, avec et sans taches diffuses. Écart maximal de 0,003 sur les mesures.
- Environ 1 s par recherche au lieu de 3.
- Le dossier du serveur pèse 7 Mo.

Le serveur installé sur le Mac reste l’ancien, avec son compagnon. Il continue de fonctionner.

## Lot 6 · Retirer Python des installeurs (terminé)

- L’éditeur Qt, PyInstaller et leurs étapes de construction sont retirés, sur Mac, Windows et Linux.
- L’application Mac passe de 195 à 40 Mo.
- La licence de SciPy est lisible dans **À propos → Crédits et licences → Licences des bibliothèques**.
- Les scripts d’étude restent dans `tools/dust-lab`, avec leurs textes dans `messages.json`. Le catalogue de HelloPhotons ne garde que ce qu’il affiche.

Contrôles de la version signée dans `target/diagnostics/byebyedonut-lot6` :

- NGC 6960 : PNG et FITS identiques à ceux du lot 4, avant et après réouverture.
- M51, l’ancien projet `Poussieres.hellophotons`, l’étape 2 ter et la visite de toutes les étapes réussis.
- 371 tests Rust, 222 tests d’interface, 52 tests Python, Clippy strict sur les crates touchés.
- Un essai a échoué, « Recherche des poussières sans réponse », à la réouverture du projet. La session du Mac s’est verrouillée au même moment. Les deux relances ont réussi, session verrouillée du début à la fin. Le lien est probable, pas prouvé.
- Écran de partage contrôlé en français dans la vraie fenêtre, avec le récepteur local : détails, cadre de l’extrait, envoi et réception.
- Partage réel vers www.hellophotons.org le 25 décembre, avec l’accord d’Arnaud : NGC 6960, quatre points, 7,9 Mo, un seul envoi, « Sélection reçue ». Le contenu enregistré côté serveur n’a pas été relu.

Reste à faire :

- Essayer l’[installeur Windows](DISTRIBUTION.md) sur un vrai PC. Il est refait, 20 Mo, mais n’a jamais été lancé.

Suite proposée : [sur-correction des flats](SPEC-SUR-CORRECTION-FLATS.md), à valider.
