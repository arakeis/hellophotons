---
rubrique: Dictionnaire
titre: Empilement
resume: "HelloPhotons aligne les étoiles de plusieurs poses puis combine les mesures du même endroit du ciel. Les détails communs ressortent mieux du bruit."
mots: [stacking, intégration, brutes, dark, flat, bias, offset, dark-flat, master, calibration, alignement, pondération, drizzle]
---

## L’idée

Dans **Fichier → Empiler des images**, dépose le dossier de ta nuit dans la fenêtre ou clique sur **Choisir un dossier**. Les sous-dossiers sont lus aussi. Tu peux mélanger des brutes FITS et des masters XISF de PixInsight. Un master dark ou flat est une calibration déjà combinée. Un « Master Light » est une image déjà empilée, à ouvrir avec **Fichier → Ouvrir une image…**. HelloPhotons compte les brutes et les calibrations pendant la lecture. Pour plusieurs nuits, ajoute tous les dossiers. Réunis uniquement les vues du même champ prises avec le même filtre. Deux nuits marquées « L » peuvent correspondre à deux filtres différents. Vérifie ton carnet d’observation avant de les associer.

Quand le dossier contient à la fois une brute et ses versions traitées par PixInsight, HelloPhotons vérifie le nom, l’heure, la caméra et la durée pour éviter de compter plusieurs fois la même pose. Pour empiler uniquement les versions traitées, choisis directement leurs fichiers. Quand l’historique XISF indique que le dark ou le flat a déjà été appliqué, cette correction est écartée. Si les réglages d’un master sont incomplets, ouvre sa carte pour vérifier son association. Un filtre absent doit être renseigné dans le projet avant d’utiliser un master flat.

### Choisir les poses

Si le dossier contient plusieurs cibles, choisis celle que tu reconnais sur les aperçus. Les durées indiquées précèdent le tri. Pour une seule cible, cette étape disparaît.

- **Réunir les nuits** est proposé par défaut. Tu obtiens une image par filtre et par format de capteur compatible.
- **Choisir une seule nuit** conserve les autres dans le projet pour plus tard.
- **Traiter chaque nuit séparément** lance tous les empilements en une fois. Deux filtres présents chaque nuit pendant deux nuits donnent quatre images.

Dans **Quels filtres as-tu utilisés ?**, compare le nom du filtre dans l’en-tête de l’image avec le nom du filtre dans le projet. Donne un nom commun aux séries prises avec le même filtre physique. Décoche une série pour l’écarter de ce calcul. En cas de doute, sépare les nuits.

### Vérifier les fichiers

Pour un dark possible, compare le fond du capteur et celui d’une brute affichés avec le même éclaircissement. Une image sombre peut aussi être une brute ratée. Vérifie la date, la durée, le gain, l’offset et la température. Classe uniquement les images prises capteur couvert. Dans la synthèse, **Utiliser** relie les darks compatibles aux brutes. **Retirer** défait ce lien.

**Vérifier les fichiers** regroupe les points à examiner et permet d’annuler le classement. **Tous les lots** permet de choisir des fichiers ou une plage. Les corrections restent dans le projet. Les XISF restent intacts. Si tu veux aussi corriger les FITS originaux, ouvre le détail des en-têtes FITS, prévisualise les changements et confirme l’écriture. Une sauvegarde de chaque en-tête sera conservée.

### Le récapitulatif

Sélectionne une série pour voir ses poses, ses darks et ses flats. Les poses écartées apparaissent à côté de la pile. **Voir** explique chaque proposition. Le bouton de lancement indique combien d’empilements seront réalisés. Vérifie chaque série avant de les lancer, notamment le montage optique des flats.

- Un cadre en pointillés signale une calibration absente. L’empilement reste possible. Le texte explique pourquoi les fichiers trouvés ne sont pas reliés.
- Un lot est relié sans question s’il a les mêmes réglages que les brutes, une température à moins de 3 °C et au moins cinq images. Un flat demande aussi un dark ou un bias, et des dark-flats ou un bias pour lui-même.
- La température des **dark-flats** ne compte pas jusqu’à 10 secondes de pose : un flat court reçoit beaucoup de lumière et très peu de signal thermique. Au-delà, un écart de plus de 3 °C empêche de les relier d’office. La limite se change dans **Réglages → Empilement**. Avec 0, la température compte toujours.

**Régler chaque étape** ouvre le parcours détaillé avec ces choix déjà remplis. Ce que tu y modifies n’est plus remplacé par une proposition.

### Pendant le calcul

Le calcul suit quatre étapes : [[calibration]], [[alignement]], empilement et vérification. La pile montre les poses déjà alignées. À côté, l’**aperçu provisoire** est la moyenne de ces poses, au centre du champ. L’éclaircissement reste fixe pour que tu puisses comparer le grain à celui d’une seule pose. Cet aperçu est indépendant du résultat final. Pendant l’empilement, si le rejet est activé, il peut atténuer les traînées de satellites là où au moins cinq poses se recouvrent.

Avec une caméra couleur, chaque pose passe d’abord par le [[debayering]], puis elle est alignée. Les deux opérations se suivent pose après pose et le journal les nomme séparément. Avec une caméra [[mono]], il n’y a pas de debayering.

Le point bat à chaque message du moteur et le journal garde la trace de chaque opération.

### Examiner les poses

La barre bleue situe la pose dans le temps. La hauteur verte indique sa note par rapport aux poses comparables de la nuit. Sélectionne une barre pour lire les mesures et regarder la brute. Une traînée peut traverser une petite partie d’une bonne pose. Vérifie le rejet dans le bilan avant de renoncer à toute sa durée.

La note compare chaque pose à la médiane de la nuit. Si la plupart des poses sont moins nettes, elle ne le voit pas. HelloPhotons cherche donc aussi un **changement de netteté** au cours de la nuit. Le récapitulatif le signale quand les étoiles deviennent au moins 15 % plus larges, par exemple après un retournement au méridien. Rien n’est écarté d’office : sans ces poses, les étoiles sont plus fines, mais le fond est plus bruité.

Le bouton **N’empiler que les poses nettes** les met à part. La largeur des étoiles et le temps de pose restant sont affichés à côté. Le bruit du fond suit la racine carrée du temps de pose : avec quatre fois moins de temps, il double. Pour une nébuleuse faible, tout garder est souvent préférable. Pour des détails fins, essaie les poses nettes. **Les reprendre** annule ce choix.

### Relier les calibrations

- Une **brute** enregistre le ciel et les signaux du capteur.
- Un **dark** enregistre le signal du capteur dans le noir, à la durée des brutes. Vérifie aussi le gain, l’offset et la température. Le dark contient déjà le niveau de lecture.
- Un **bias** ou **offset** mesure ce niveau avec une pose très courte dans le noir.
- Un **flat** photographie un champ uniforme pour mesurer l’éclairement, les poussières et les différences de sensibilité. Vérifie le filtre, l’orientation et le montage optique. Un **dark-flat** mesure le signal du capteur dans le noir à la durée du flat. Il est prioritaire sur le bias pour corriger le flat.
- Un **master** rassemble les mesures d’un lot par médiane. HelloPhotons conserve les masters sur le volume de travail et ajoute leur dossier à la bibliothèque.

L’aperçu compare la même brute avant et après correction. Inspecte en particulier les poussières, les bords et les pixels brillants. Si un flat amplifie un défaut, reviens au choix du lot.

### Aligner et combiner

Après calibration, les étoiles donnent le déplacement, la rotation et l’échelle de chaque pose. Un écart résiduel indique la distance entre les positions des étoiles après alignement. Compare le centre et les angles. Une pose impossible à aligner, souvent à cause des nuages, est mise de côté. Le bilan donne son nom et la raison. Le fichier reste intact. Des étoiles dédoublées dans un seul angle peuvent signaler une déformation que le déplacement global ne corrige pas.

La normalisation globale ajuste la luminosité sur les étoiles communes et le fond du champ. La variante locale mesure aussi les écarts de fond par zone. La moyenne pondérée favorise les poses les plus utiles. La médiane donne la valeur centrale des contributions conservées. Le rejet statistique écarte les valeurs aberrantes à chaque position, canal par canal. Il faut au moins cinq poses au même endroit. Le mode automatique tient compte du bruit de chaque pose, pour garder le signal des poses prises sous un voile.

Un **pixel défectueux** (chaud ou mort) reste à la même place sur le capteur, alors que les étoiles se déplacent d’une pose à l’autre. HelloPhotons repère les pixels isolés présents sur au moins la moitié des poses examinées. Il vérifie ensuite que le ciel a bougé derrière eux, ou qu’une étoile aurait éclairé davantage leurs voisins. En cas de doute, il ne touche à rien. Il les remplace par la médiane de leurs voisins de même couleur, sans modifier tes fichiers. Un léger décalage du cadrage entre les poses facilite ce tri.

Le **drizzle × 2** répartit chaque échantillon sur une grille deux fois plus fine dans les deux directions. Il faut des décalages entre les poses pour apporter de nouvelles informations. Le calcul demande environ quatre fois plus d’espace. Le champ maximal inclut des bords moins exposés que le centre. Tu pourras les recadrer à l’étape 2 du traitement.

### Reprendre un calcul et libérer de l’espace

Si tu interromps l’empilement, garde le même dossier de travail. HelloPhotons vérifie les poses déjà alignées et peut les réutiliser même si tu changes les seuils de rejet ou la pondération.

En **mode économique**, les poses alignées sont supprimées après vérification du résultat. Quand tu prépares un autre empilement dans le même dossier, les reprises de ce mode peuvent être supprimées après 30 jours d’inactivité.

Pour faire de la place, va dans **Réglages → Empilement → Libérer de l’espace…**. Choisis le dossier de travail et vérifie le volume annoncé. Si tu confirmes, il faudra recalculer les mesures et les poses alignées de ce dossier, même celles que tu avais conservées. Tes brutes, masters, projets et résultats restent sur le disque.

### Continuer le traitement

Le bilan affiche ton image empilée. L’aperçu est éclairci pour l’écran. Le FITS reste linéaire. Clique sur l’image pour l’agrandir. Une barre par nuit montre sa part du temps de pose total. **Poses à l’écart** indique les fichiers que le moteur a écartés et pourquoi.

- **Étoiles** permet d’examiner le centre et les quatre coins. Vérifie que les étoiles restent rondes.
- **Fond du ciel** agrandit une zone calme pour examiner le grain.
- **Traînée** apparaît quand une trace a été détectée sur une pose. Regarde si elle reste visible dans le résultat. Tu peux aussi voir les rejets de cette pose.
- **Détails du calcul** donne accès aux réglages, aux mesures et à l’emplacement du FITS.

Si plusieurs images ont été produites, utilise le sélecteur de bilans pour choisir la nuit ou le filtre. **Enregistrer le FITS…** crée une copie du résultat affiché. **Poursuivre le traitement** vérifie le FITS et lance l’analyse à l’étape **Charger et identifier**.

Enregistre le projet d’empilement pour retrouver tes images, tes choix et les bilans. Enregistre le traitement séparément pour conserver ses pixels même si le disque des images est absent. Le bouton **Empilement d’origine** permet de revoir le bilan. Si le FITS a changé de dossier, utilise **Retrouver le FITS…**. HelloPhotons vérifie qu’il s’agit du même résultat avant de l’utiliser.

À lire aussi [[Normalisation des poses|normalisation]] · [[Pondération des poses|ponderation]] · [[Rejet des valeurs aberrantes|rejet]] · [[Drizzle × 2|drizzle]] · [[Médiane|mediane]] · [[Décalage entre les poses (dithering)|dithering]] · [[Couverture du champ|couverture]].

## Les maths

La note expérimentale prend le plus faible des cinq rapports à la médiane du groupe, plafonné à 100 %. Elle favorise davantage d’étoiles, une plus grande rondeur, des étoiles plus fines et un fond plus bas et plus uniforme. Une mesure insuffisante laisse la note indisponible.

La pondération est indépendante du tri. Avec une largeur stellaire L et un bruit B ramené à la même échelle de signal, les poids sont proportionnels à 1/(L × B²) pour l’équilibre, à 1/L² pour la netteté et à 1/B² pour le signal faible. Leur moyenne vaut 1.

Le rejet sigma estime la dispersion par 1,4826 fois l’écart absolu médian. Le mode winsorisé limite d’abord les écarts extrêmes pour réestimer le centre et la dispersion, puis vérifie les valeurs originales.

Le mode automatique divise chaque écart par le bruit B de la pose. Une valeur v est écartée si |v − centre| > 3,5 × √((d × B)² + (t × R)²). Ici d est la dispersion des écarts, au moins égale à 1 (0,5 à partir de douze poses). R est le relief local : la hauteur du pixel au-dessus de son entourage, plus l’écart avec ses voisins. Il est fort sur une étoile, dont l’éclat varie avec la turbulence, et presque nul sur une nébuleuse étendue. Une traînée y est donc bien écartée. La tolérance t vaut 0,1 pour une pose ordinaire. Elle augmente si les étoiles de la pose sont nettement plus fines ou plus larges que la médiane, par exemple après un changement de mise au point. Sinon, le calcul écarterait les poses les plus nettes et creuserait le cœur des étoiles. Le bruit B se mesure sur la différence entre deux poses, ce qui annule les étoiles faibles du champ.

## Exercice

Deux nuits comptent 94 et 136 poses de 120 secondes avec le même filtre. Quelle durée couvre le centre si chaque pose le contient ?

<details>
<summary>Vérifier</summary>
230 × 120 secondes donnent 27 600 secondes, soit 7 h 40. Une zone visible seulement pendant la première nuit totalise au plus 3 h 08.
</details>
