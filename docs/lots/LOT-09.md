# Lot 9 · Mini-wiki

> Jalon B · mini-plan **validé** et lot **codé** le 17/12/2026 · **validé pour la V1** le 17/12/2026.

## But

Mettre en place la **source unique** de toutes les explications (principe UX n° 10).
- Chaque terme souligné en pointillés montre au survol le **résumé** de sa fiche.
- « Lire la fiche complète » ouvre la fiche au centre, les deux colonnes floutées et voilées (mockup 11).
- Les fiches pédagogiques des lots (`docs/fiches/`) deviennent des fiches de l'appli.

## Ce que tu verras à la démo

1. Survol d'un terme : infobulle avec le résumé et « Lire la fiche complète ». Elle reste ouverte quand la souris passe dessus, se ferme avec un léger délai, et reste ouverte au clic (règle validée).
2. Clic sur « Lire la fiche complète » : la fiche s'ouvre au centre, avec des onglets **L'idée · Les maths · Exercice**. Fermeture par ✕ ou Échap.
3. Dans une fiche, les termes sont eux aussi soulignés : on passe d'une fiche à l'autre, avec un bouton « Retour ».
4. Un bouton **Mini-wiki** dans la barre du haut ouvre l'index : rubriques **Dictionnaire**, **Traitements**, **Objets**, **Parcours**, et une recherche.
5. Les formules s'affichent proprement (fractions, racines, indices).
6. « En savoir plus » de chaque étape ouvre la fiche du traitement.

## Ce qui est construit

### Les fiches (`app/wiki/`)
- Une fiche = un fichier **Markdown** avec un en-tête : rubrique, titre, résumé, mots liés, abréviation éventuelle (règle n° 11 : « rapport signal/bruit (SNR) »).
- Sections reconnues pour les onglets : `## L'idée`, `## Les maths`, `## Exercice` (une fiche courte du dictionnaire n'a que l'idée).
- Migration :
  - les 30 termes environ de `app/src/wiki/dictionary.ts` deviennent des fiches du dictionnaire (puis le fichier `.ts` disparaît) ;
  - les 10 objets de l'écran d'accueil deviennent la rubrique **Objets** ;
  - les fiches des lots 1 à 8 (`docs/fiches/`) deviennent la rubrique **Traitements**, avec leur en-tête existant.
- Les fiches sont **intégrées à l'appli** à la compilation : tout marche hors ligne.

### Le moteur
- Lecture du Markdown avec une bibliothèque permissive (vérifiée par `cargo-deny` ou la liste des licences npm), formules avec KaTeX (MIT). Dépendances npm retenues : Markdown-it (MIT), KaTeX (MIT) et YAML (ISC).
- Les liens `[[terme]]` deviennent des mots soulignés. Un lien vers une fiche absente est **signalé par un test** (aucun lien cassé dans l'appli).
- Index et recherche simple (titre, résumé, mots liés).

### Application
- Composant d'infobulle unique (il existe déjà, il lira désormais les fiches).
- Composant « fiche au centre » avec flou et voile, onglets, historique de lecture (Retour).

## Hors du lot
- Rubrique **Constellations** (hémisphères nord et sud, visibilité selon ton lieu) : lot 19.
- Images et schémas animés dans les fiches : au fil des lots, quand une fiche en a besoin.

## Comment on vérifie
- `npm --prefix app run test:wiki` vérifie les liens wiki, les résumés, la recherche et les liens des dix étapes.
- Test : chaque fiche a un résumé de moins de 200 caractères (taille d'une infobulle).
- À l'écran : survol, ouverture, onglets, Retour, Échap, recherche.
- Démo sur ton Mac.

## Fiche pédagogique du lot
[« Comment le mini-wiki est construit »](../../app/wiki/parcours/construire-le-mini-wiki.md) : un fichier, un en-tête, un résumé réutilisé partout. Parallèle PHP : un gabarit (template) rempli à partir de données, comme une page générée depuis une base.

## Ce qu'il me faut
Une relecture des fiches existantes, si tu veux corriger le ton avant qu'elles entrent dans l'appli.

## Taille
M.
