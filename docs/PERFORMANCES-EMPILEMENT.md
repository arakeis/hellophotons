# Empilement sur HDD et SSD · 22 décembre 2026

## Choix automatique du stockage

Le moteur conserve le dossier de travail choisi. Les brutes et les masters restent en place. Le calcul du champ maximal donne la taille d’une image alignée, en flottants de 32 bits. Le moteur vérifie l’espace libre nécessaire pour pouvoir sauvegarder une reprise, même quand les poses tiennent en mémoire.

- En mode économique, un nouveau calcul peut garder toutes les images alignées en mémoire sur les architectures little-endian, dont Apple Silicon et x86-64. Le moteur réserve 512 Mio et le volume de cinq images pour le reste du calcul. Les images conservées peuvent occuper au plus un tiers de la mémoire disponible après cette réserve, dans la limite de 3 Gio. La mémoire disponible est contrôlée à nouveau toutes les quatre poses. Si la marge devient insuffisante, les images sont écrites sur disque et le calcul continue avec les fichiers.
- Si la série dépasse le budget, le moteur écrit les premières poses sur disque et garde en mémoire autant des dernières poses que possible. Il combine les deux groupes dans l’ordre initial, bande par bande. Lors d’une reprise ou quand les fichiers intermédiaires doivent être conservés, il utilise le disque pour toute la série.
- Quand plusieurs poses nécessitent un fichier, un seul fil écrit une pose pendant que le moteur prépare la suivante. Aucune file d’images ne s’accumule. Le moteur attend la fin de la dernière écriture avant de lire les résultats. En cas de marge trop faible, de mémoire inconnue, de petites images de moins de 1 Mio ou de fil indisponible, il écrit chaque image avant de poursuivre.
- Les couches RVB utilisent les mêmes coordonnées pour l’interpolation. Le dématriçage prépare les positions des voisins pour chaque motif de Bayer et conserve l’ordre des additions, y compris au bord du capteur. Le calcul du relief, le rejet et les comparaisons utilisent les mêmes valeurs, quel que soit le stockage.

## Annulation, erreurs et reprise

Quand l’utilisateur annule ou que le moteur renvoie une erreur, les poses alignées en mémoire sont enregistrées avant de rendre la main, si le support est encore accessible. Cela peut prendre plusieurs secondes. Une erreur de sauvegarde est signalée. Chaque fichier de reprise conserve son format, sa synchronisation et son empreinte. Seules les poses valides sont réutilisées.

En cas d’arrêt brutal du processus, de panne ou de perte du disque, les poses qui n’ont pas encore été enregistrées devront être recalculées. Désactiver le mode économique conserve les fichiers intermédiaires sur disque au fil du calcul. Le bilan ne compte comme espace libéré que les fichiers réellement supprimés après vérification.

## Protocole de mesure

Comparer la version `651e871` et le nouveau moteur compilés en mode release sur le même Mac. Utiliser l’exemple `stack` de `hp-stack` avec des copies des brutes de NGC 7023 de 180 s, les réglages par défaut et le mode économique actif. Chaque essai utilise un dossier de travail neuf sur le même support que les copies. Le temps du moteur va des mesures au contrôle du FITS et au nettoyage. L’inventaire initial et la réouverture de contrôle par l’exemple sont exclus.

Comparer l’empreinte du FITS relu, les contributions, les rejets, les zones sans couverture, les défauts et les extraits du bilan. Vérifier séparément la taille des fichiers supprimés, qui dépend du choix de stockage. Ne pas extrapoler les résultats aux séries de taille différente.

## Résultats sur Apple M1 Pro avec 32 Gio

| Support et poses | Moteur avant | Moteur après | Temps gagné | Fichiers de poses alignées avant → après |
|---|---:|---:|---:|---:|
| HDD Toshiba Untitled, 12 poses | 34,12 s | 11,15 s | 67,3 % | 1,71 Go → 0 |
| SSD SanDisk SD Orange, 12 poses | 18,03 s | 9,11 s | 49,5 % | 1,71 Go → 0 |
| HDD Toshiba Untitled, 24 poses | 62,22 s | 19,94 s | 67,9 % | 3,42 Go → 285 Mo |

À 12 poses, médianes de trois passages par version et par support. Le gain vient surtout du dématriçage, de la projection et du stockage, qui passent de 23,87 à 1,37 s sur le HDD. La combinaison seule varie peu sur ce disque, de 2,35 à 2,41 s. Sur le SSD, elle passe de 2,29 à 2,12 s.

À 24 poses, un passage de référence et deux passages optimisés de 20,43 et 19,46 s. Le moteur a écrit deux images alignées et gardé les 22 autres en mémoire. Lors d’un contrôle supplémentaire après ajustement de la taille de la dernière bande de lecture, la répartition automatique a changé. Avec 20 poses en mémoire et 4 sur disque (570 Mo), le moteur a pris 24,06 s. Le gain varie donc avec la mémoire disponible. Les essais utilisent les caches normaux du système. Ils portent sur le moteur sans aperçu en direct.

Pour chaque série, les empreintes SHA-256 du FITS et des extraits de comparaison, ainsi que les compteurs contrôlés, concordent sur tous les passages. Les dossiers d’essai ont été supprimés des deux supports.
