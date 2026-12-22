# M51 : correction optique sur un champ peu étoilé

Le 21 décembre 2026, l’aperçu HelloPhotons refusait le FITS local `M_51.fits` après recadrage avec « Pas assez d’étoiles isolées et mesurables ».

## Diagnostic et correction

Sur une coupe centrale de 2 399 × 2 363 pixels (origine 301, 315, indices depuis zéro), les critères précédents retenaient sept références, pour un minimum de huit. L’image complète en fournissait huit. La présence d’étoiles visibles avec l’éclaircissement d’écran ne garantissait donc pas leur admission par le moteur.

- Le contraste du pic exigé pour mesurer les moments passe de douze à huit fois le bruit local. Les contrôles de forme, d’isolement, de saturation et de pixels invalides restent actifs. La passe de redistribution des profils garde son seuil distinct de dix fois le bruit.
- Les quatre références par petite case sont prises parmi les profils acceptés. Un pic rejeté ne consomme plus une place de référence.
- Un nœud disposant de moins de huit références dans un rayon de 256 pixels examine un rayon de 512 pixels. Le minimum de huit mesures et l’estimation robuste restent en place. Les nœuds insuffisamment soutenus ne corrigent pas les pixels ; les champs denses gardent le voisinage initial.

Le contrôle local obtient désormais 50 références / 38 nœuds actifs sur l’image complète et 41 références / 31 nœuds actifs sur la coupe. La seconde passe de profils n’agit pas sur cette coupe ; les changements viennent du premier modèle de correction. Neuf positions de recadrage de mêmes dimensions, entre les quatre coins et le centre du FITS, ont également terminé sans erreur : 34 à 43 références. Ces nombres ne constituent pas une garantie de qualité visuelle.

## Vérification

Onze tests optiques réussissent, notamment trois nouvelles régressions : champ peu étoilé, pics brillants rejetés avant une étoile valide et bruit seul. Les contrôles existants couvrent les axes/diagonales, les décalages chromatiques, les masques, la saturation, les bordures, le flux et l’annulation.

Le test applicatif local `sparse_m51_crop_produces_a_cached_native_preview` vérifie le FITS réel, la présence de changements dans les pixels et la réutilisation exacte du résultat mis en cache. Ce test a réussi. Il se lance avec `HP_OPTICS_TEST_IMAGE` pointant sur le FITS et `cargo test --locked -p hellophotons --lib sparse_m51_crop_produces_a_cached_native_preview -- --ignored`.

Les journaux de cette intervention sont dans `target/diagnostics/optics-m51/`. Le FITS original n’est jamais modifié.

Le parcours natif complet sur M51 a réussi : aperçu en 157 ms, comparaison sur 512 × 512 pixels, application depuis le cache, sauvegarde puis réouverture avec les mêmes rendus. Le bundle a été signé localement et installé dans `/Applications/HelloPhotons.app` sans fermer la session utilisateur. Signature, identité du binaire copié et réouverture du projet de contrôle vérifiées ; mise à jour active au prochain lancement.
