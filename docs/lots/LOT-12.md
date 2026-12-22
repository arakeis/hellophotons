# Lot 12 · Socle des plugins externes

> Jalon C · mini-plan **validé** et lot **implémenté** le 17/12/2026. Vérifications automatisées sur macOS. Lot accepté par Arnaud le 17/12/2026.

## But

Mettre en commun la mécanique utilisée par **NoiseXTerminator et BlurXTerminator** pour accueillir d’autres programmes installés séparément. Ce lot branche les deux outils RC Astro déjà livrés sur le socle commun. GraXpert et StarNet seront raccordés dans leurs lots respectifs.

## L'idée

- On ne mélange jamais leur code au nôtre (salle blanche, licences).
- On leur passe l'image par un **fichier temporaire**, on lance le programme, on attend, on relit le résultat.
- C'est comme un appel `exec()` en PHP : on lance une commande, on lit ce qu'elle a produit.

## Ce que tu verras à la démo

1. **Réglages → Logiciels externes** affiche le chemin et la version du CLI RC Astro quand ils sont connus. Un bouton « Choisir l’emplacement… » permet de remplacer ou de renseigner le chemin. Les instructions d’installation renvoient au site officiel.
2. Le même écran indique séparément la disponibilité de NoiseXTerminator et de BlurXTerminator. Les deux outils partagent un exécutable et ont chacun leur licence. L’étape de correction optique et le choix du moteur de débruitage suivent cet état.
3. La démo utilise les outils RC Astro déjà intégrés. Un programme factice réservé aux tests couvre les erreurs et l’annulation sans dépendre d’une licence.
4. Si le programme plante ou dépasse le délai : un message simple (« GraXpert s'est arrêté avant la fin ») et le détail dans la console technique. L'image n'est pas modifiée.

## Ce qui est construit

### Crate `hp-external` (nouvelle)
- **Description d'un plugin** : nom, site, chemins habituels par système (macOS, Windows, Linux), façon de lire la version, étapes qu'il couvre.
- **Détection** au démarrage, en tâche de fond (sans ralentir l'ouverture).
- **Appel** : écriture de l'image en FITS ou XISF 32 bits dans un dossier temporaire propre à l'appli ; lancement du programme ; lecture de sa sortie pour la progression quand il en donne une ; **annulation** (arrêt du programme) ; délai maximum ; nettoyage des fichiers temporaires.
- **Contrat** : le socle gère l’exécutable, le cycle du processus et les fichiers temporaires. Chaque intégration connaît ses paramètres, son format d’échange et ses réponses. La recette note le logiciel, sa version si elle est connue et les réglages appliqués.

### Application
- Réglages mémorisés (chemins choisis à la main).
- Écran « Logiciels externes ».
- Choix du moteur relié à la détection.

## Hors du lot
- GraXpert est prévu au lot 13, StarXTerminator au lot 13.5 et StarNet au lot 14.
- Installation automatique des logiciels : on ne fait que pointer vers leur site.

## Comment on vérifie
- Le programme de test couvre le socle sans installation externe. Sur macOS, refaire un aperçu puis une application avec chacun des deux outils RC Astro et vérifier que le résultat validé correspond à l’aperçu.
- Annulation : le programme est bien arrêté, aucun fichier temporaire ne reste.
- Programme absent, qui plante, ou trop lent : message clair, image intacte.
- Démo sur ton Mac.

Le programme factice a vérifié les échanges FITS et XISF, les messages de progression, l’exécutable absent, l’échec du calcul, le délai et l’annulation avec nettoyage. Avec le CLI RC Astro 2.7.0 sur NGC 7000 recadré, NoiseXTerminator et BlurXTerminator ont chacun produit un aperçu que le chemin d’application réutilise. Les vérifications locales ont été effectuées sur macOS.

## Fiche pédagogique du lot
« Appeler un autre logiciel » : processus, fichiers temporaires, code de retour. Parallèle PHP : `proc_open()` et ses tuyaux d'entrée et de sortie.

## Ce qu'il me faut
Rien.

## Taille
M.
