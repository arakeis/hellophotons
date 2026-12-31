# GraXpert · fond du ciel noir à l’écran

[Ticket #14](https://github.com/arakeis/hellophotons/issues/14) · 30 décembre 2026

## Ce que montre la capture

Dans [le signalement de Luc](https://discord.com/channels/1586705839673311264/1587465930475180122/1587465930475180122), le débruitage est à 60 %. L’affichage est éclairci. Le côté « Après » est presque noir dans le comparateur et dans la loupe à 100 %. Quelques étoiles restent visibles. Il s’agit d’un aperçu. La capture ne donne ni les valeurs du FITS ni la version de GraXpert. Elle ne permet pas de confirmer la cause sur son fichier.

## Reproduction sur NGC 7023

GraXpert 4.0.0, processeur, extraction de fond 1.0.1 par soustraction à 10 %, débruitage 3.0.2 à 60 % par lots de 1. Le retrait du gradient porte sur les 4 141 × 2 809 pixels de l’image après correction optique. Le débruitage porte sur le même extrait de 640 × 432 pixels, origine (2 392, 2 116), avant ou après cette soustraction. L’extrait contient le maximum RVB de 1,0185759.

Médianes du vert en unités linéaires multipliées par 65 535. La dernière colonne compte les pixels verts affichés à zéro avec la courbe initiale du vert. Cette mesure ne signifie pas que les pixels du FITS sont nuls.

| Opération | Entrée | Envoi direct | Échelle préservée | Noirs à l’écran, direct → protégé |
| --- | ---: | ---: | ---: | ---: |
| Gradient seul | 798,84 | 224,63 | 836,14 | 98,35 % → 0 % |
| Débruitage seul | 800,18 | 57,62 | 800,35 | 98,20 % → 0 % |
| Débruitage après gradient protégé | 836,59 | 32,88 | 836,28 | 98,23 % → 0 % |

La chute apparaît déjà dans le FITS produit par GraXpert quand le maximum envoyé dépasse 1. La version précédente protégeait le gradient depuis le 22 décembre. La colonne « Envoi direct » du gradient reproduit l’ancien comportement. Le débruitage restait exposé, y compris après un gradient correctement traité.

Le lecteur général n’a modifié aucune des sorties réelles de cet essai. Leur maximum avant remise à l’échelle vaut 1. Sur un FITS de contrôle, une seule valeur à 1,02 suffit à déclencher la division de tout le champ par 65 535. Le risque est distinct de la cause observée.

**Mise à jour du 31 décembre 2026.** Le [lecteur général](../../crates/hp-io/src/fits_read.rs) tient désormais compte de `HPWHITE` et des anciens empilements `HPSTACK`. Pour les autres FITS flottants, le [centile 99,9](../../crates/hp-core/src/scale.rs) évite qu’un pic isolé change l’échelle. Seul le rejeu des anciennes recettes GraXpert reproduit encore la règle du maximum.

## Changement de l’échange

Les nouvelles recettes `denoise.graxpert.v2` et `gradient.graxpert.v3` divisent les trois canaux du FITS temporaire par le même maximum si celui-ci dépasse 1. Après traitement, le lecteur dédié conserve l’échelle physique des flottants, puis HelloPhotons rétablit le gain. Le zéro est conservé. Les valeurs non finies sont refusées. Le laboratoire peut rejouer les anciens échanges.

Pour une image déjà enregistrée avec le fond déplacé, reprendre le débruitage depuis l’image linéaire précédente. Recalculer le stretching permet de lire le résultat mais ne rétablit pas le niveau du ciel dans le fichier.

## Contrôle reproductible

Utiliser une copie du projet NGC 7023 avec l’étape 3 révisable, les modèles installés et un dossier de diagnostic vide. Le test écrit les journaux et rendus dans ce dossier.

```sh
export HP_IRIS="/chemin/vers/subtraction.hellophotons"
export HP_REAL_GRAXPERT="/Applications/GraXpert.app/Contents/MacOS/GraXpert"
export HP_REPORT="$(mktemp -d)"
cargo test --locked -p hellophotons --lib iris_graxpert_audit -- --ignored --nocapture
```

Le test compare les pixels du FITS d’entrée au tableau envoyé et les valeurs physiques du FITS de sortie au tableau importé. Il exécute séparément le CLI et l’intégration HelloPhotons à réglages identiques, puis compare les résultats dans les unités d’origine. Il vérifie aussi l’empreinte des pixels linéaires avant et après le rendu des deux stretchings.

Le 30 décembre, l’écart maximal entre HelloPhotons et le CLI à entrée identique, après rétablissement du gain, vaut **0** pour chacun des trois parcours. Tous les tableaux de pixels relus sont identiques aux valeurs physiques des FITS échangés. Sur l’extrait débruité après gradient avec l’ancien échange, le recalcul du stretching ramène de 98,23 % à 0 % la part du vert affichée en noir. L’empreinte des pixels reste identique et la médiane linéaire reste à 32,88.

Les 122 tests actifs de l’application, les 34 tests de lecture et d’échange et les 13 tests ciblés d’interface passent. L’audit réel ci-dessus a été exécuté séparément. Sur le Mac de test, lancer les tests de l’application par le chemin physique du binaire pour le contrôle Tauri de mise à jour, car `target` est un lien symbolique.

## Affichage intégré · maquette 51 v3

Arnaud a validé la v3. Les aperçus du gradient et du débruitage GraXpert utilisent le grand comparateur sans loupe. Le bouton d’affichage existant donne toujours accès à la vue linéaire. L’affichage s’ajuste si nécessaire, sans action de l’utilisateur. La comparaison reste ouverte, le séparateur garde sa position et la même courbe s’applique aux deux images. Le bouton « Avant / après » et la touche C restent indépendants de l’ajustement. Le sélecteur d’exemples sert uniquement à la démonstration.

Pour chaque paire, on mesure la médiane du vert (ou du canal unique pour une image mono) sur le champ linéaire et on regarde sa valeur à l’écran avec la courbe initiale. La proposition déclenche l’adaptation quand le fond d’au moins un côté est sous 16 sur 255 et que la courbe commune ramène les deux à 16 ou plus. Ce seuil de lisibilité est provisoire. Il correspond au quart de la cible d’affichage de 64. Aucun réglage ne dépend du déplacement de la séparation. L’image linéaire et l’export ne changent pas.

Sur NGC 7023, les trois cas assombris passent de 0 à 31 sur 255 pour le fond du résultat. Les trois parcours protégés conservent leurs niveaux initiaux de 74 pour le gradient, 64 pour le débruitage seul et 74 pour leur enchaînement. La visionneuse affiche « Affichage ajusté automatiquement » seulement quand la courbe change. Les tests vérifient les deux côtés du seuil à 15 et 16 sur 255.

Prendre la courbe du résultat comme seule référence affiche en noir 55,73 % des pixels verts de l’avant sur le retrait de gradient. Le [calcul de la visionneuse](../../app/src-tauri/src/graxpert/display.rs) établit une courbe automatique sur chaque fond, puis fait la moyenne des deux courbes à chaque niveau d’entrée. Cette table commune est appliquée aux deux images, sur les trois canaux. Les pixels des images ne sont jamais mélangés. Sur ce même avant, la part du vert affichée en noir tombe à 0,0048 %.

La décision est calculée sur le champ complet et mise en cache pour la source, le résultat et le mode de correction. La soustraction utilise la courbe du vert pour les trois canaux dès le départ pour respecter le fond neutralisé. La division et le débruitage reprennent le réglage de la source. Une courbe de remplacement qui laisse l’un des deux fonds sous le seuil est écartée. La vue linéaire contourne ce calcul.

Un test avec deux résultats de débruitage à 60 % en cache, l’un lisible et l’autre assombri, vérifie le rendu à 100 % des deux côtés avant application, après application et à la réouverture. Le projet conserve les valeurs négatives et supérieures à 1.

### Contrôle du seuil sur trois autres empilements

Essai du 30 décembre sur les FITS RVB complets, avec GraXpert sur processeur et un lissage de 10 %. Les valeurs représentent le fond du vert à l’écran sur 255, mesuré au même pas que le stretching automatique (un pixel sur 16). Les deux côtés utilisent la même courbe. L’essai évalue les deux courbes pour vérifier la décision de la maquette.

| Série | Gradient | Fond avant / après avec le réglage initial | Fond avant / après avec la nouvelle courbe | Décision |
|---|---|---:|---:|---|
| M8 | Soustraction | 60 / 65 | 59 / 63 | Conserver |
| M8 | Division | 60 / 80 | 49 / 71 | Conserver |
| NGC 7000 | Soustraction | 61 / 24 | 78 / 44 | Conserver |
| NGC 7000 | Division | 61 / 79 | 47 / 70 | Conserver |
| NGC 6960 | Soustraction | 59 / 4 | 77 / 32 | Adapter |
| NGC 6960 | Division | 59 / 106 | 30 / 84 | Conserver |

NGC 6960 illustre le second mécanisme du ticket. Même avec l’échange corrigé, la médiane linéaire du vert passe de 0,0137441 à 0,0136360 après soustraction (−0,79 %). Cette petite variation suffit à placer le fond très près du point noir de la courbe initiale. La courbe commune le rend visible sans relancer le gradient. Le seuil de 16 distingue ce cas de NGC 7000 à 24. Ces séries ne permettent pas de départager tous les seuils entre 4 et 24, ni de conclure sur les images monochromes.

Pour reproduire cet essai, renseigner `HP_REAL_GRAXPERT` et `HP_REPORT` comme ci-dessus, puis `HP_AUDIT_FITS` avec les chemins des trois FITS séparés par `:` sur macOS. Lancer `cargo test --locked -p hellophotons --lib graxpert_display_threshold -- --ignored --nocapture`. Le test conserve les rendus des paires pour lesquelles la règle propose un ajustement.

### Contrôle dans la fenêtre HelloPhotons

Le 30 décembre 2026, sur le FITS complet de NGC 6960, la fenêtre Tauri affiche un fond à 32 sur 255 en soustraction avec l’indication d’ajustement, et à 106 en division sans indication. Le test compare les pixels transmis à la visionneuse lors de l’aperçu, après application et à la réouverture des deux projets. Il vérifie également la position du séparateur, la vue du résultat seul, le retour depuis la vue linéaire et le changement de moteur à l’étape 6. La loupe disparaît pour GraXpert et revient avec le moteur intégré.

Pour reproduire ce scénario, compiler l’interface et le binaire avec son protocole embarqué. Lancer le binaire avec `HP_UI_GRAXPERT=1`, `HP_FILE` pointant vers le FITS NGC 6960 de 5 577 × 5 549 pixels et `HP_AUTOTEST` vers un nouveau rapport JSON. Les projets de contrôle sont créés dans un sous-dossier temporaire à côté du rapport. Le scénario de débruitage à 60 % sur un véritable extrait de NGC 7023 est couvert séparément par l’audit du moteur. Le FITS original de Luc n’était pas disponible.
