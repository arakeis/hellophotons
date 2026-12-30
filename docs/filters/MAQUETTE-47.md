# Caractéristiques des filtres · Maquette 47

[Ticket #11](https://github.com/arakeis/hellophotons/issues/11) · [Catalogue et arbitrages](CATALOGUE.md) · [Volet Mes filtres](MAQUETTE-44.md) · [Spectre des fiches personnelles](MAQUETTE-46.md)

[Maquette validée et intégrée](IMPLEMENTATION-11.md) le 30 décembre 2026. Le prototype autonome `mockups/47-caracteristiques-des-filtres.html` s’ouvre sur le CLS-CCD. Il contient les 33 fiches intégrées du 30 décembre 2026. Le bouton « Catalogue » permet de chercher une marque, un modèle, une référence ou un alias. Les menus de démonstration choisissent le contexte et le nom simulé du filtre.

## Ce que montre chaque signe

- **Deux points reliés sur la règle** délimitent une plage dont le fabricant publie les bornes. La règle se lit uniquement en nanomètres. La luminosité ne code aucun taux de transmission.
- **Un point** situe un centre ou une raie de référence, selon la légende. « Largeur » compare les largeurs de la fiche à la même échelle avec des traits de cote. Les valeurs et tolérances restent lisibles sous le dessin.
- **Un cadre en pointillés** rassemble les raies documentées d’une même fenêtre quand la position manque. La taille des cadres est indépendante des largeurs.
- **Deux disques à la même échelle** distinguent les formats nominaux du SV240. Leur aspect est schématique. Les trois largeurs publiées par format restent en note, sans affectation incertaine aux fenêtres.
- **Une remarque ambrée** signale une divergence ou une limite de lecture à côté de la donnée. « Sources et conditions » précise la provenance, la révision, la date de revue et donne accès aux liens. Les liens externes demandent une connexion.

Les fiches intégrées ne contiennent aucune série de points de transmission. Une courbe, qu’elle soit rectangulaire ou lissée, suggérerait une mesure absente. La lecture des courbes importées dans les fiches personnelles relève de la maquette 46.

## Parcours à essayer

1. **CLS-CCD**. Repérer les bornes 450–520 et 640–690 nm et consulter la source Astronomik.
2. **Askar D1**. Passer de « Position » à « Largeur », puis ouvrir les sources pour comprendre l’écart de 0,3 nm.
3. **Antlia Tri-Band**. Comparer les deux générations. Le nom simulé laisse le choix ouvert. La première fiche documente un exemplaire testé, la seconde des spécifications fabricant.
4. **SV240**. Choisir le diamètre puis changer de variante pour contrôler la référence et les largeurs associées à chaque format.
5. **L-eNhance, ancien projet**. Comparer la révision 1 du catalogue au commit `7fe0eb6` avec la révision 2. La copie historique conserve ses deux largeurs. La consultation laisse le choix inchangé.
6. **NBZ**. Essayer une fiche dont seules les largeurs et les tolérances sont connues. Le choix reste possible, avec annulation dans la maquette.

## Périmètre et vérification

Le prototype en français garde les choix en mémoire par exemple et par contexte. Un rechargement les efface. Aucun traitement, changement de projet ou de bibliothèque, ni nouvelle calibration Gaia. La [photo de l’Iris](../../app/public/stack/CREDITS.md) est le résultat de 148 poses au filtre L par Arnaud de Villèle, recadré à l’affichage sous [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Le choix du filtre d’essai ne modifie aucun pixel.

Contrôle local aux largeurs 360, 728 et 1 280 px. Ouverture des 33 fiches et des sources, recherche, état vide, choix ambigus, lecture des bornes, comparaison des largeurs, copie historique, annulation et séparation des contextes. Fichier téléchargé comparé octet par octet au prototype puis rouvert hors ligne. Les pages des fabricants ne sont pas embarquées.
