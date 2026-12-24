# Aide bilingue — progression du coordinateur

23/12/2026. A7 non lancé ; le coordinateur travaille dans ce périmètre indépendant pendant l'indisponibilité des outils de suivi T3. Ne pas dupliquer ces modifications à une reprise de délégation.

## Réalisé

- 45 définitions anglaises dans `app/wiki-en/dictionnaire/`, noms de fichiers et clés de structure historiques conservés. Les corps développés, exercices et formules sont traduits ; renvois explicites vers les mêmes identifiants.
- 11 fiches d'objets anglaises dans `app/wiki-en/objets/` : mêmes images, désignations et crédits ; textes visibles traduits, valeurs machine et liens conservés.
- Le parseur reconnaît les sections anglaises The idea / The maths / Exercise en plus des sections françaises, sans modifier les catégories machine.
- Les 88 fiches de constellation peuvent produire leur résumé et leur section en FR/EN, par paramètre de langue. Le catalogue français reste le défaut de compatibilité jusqu'au raccordement de la langue de session.
- Textes générés des constellations dans deux ressources de contenu séparées ; noms et données astronomiques existants conservés, calcul de hauteur inchangé. Les [conventions de l'UAI](https://www.iau.org/IAU/Astronomy-FAQs/Constellations.aspx) ont été consultées pour confirmer le maintien des noms latins et abréviations.

## Restant — lot non terminé

Les articles Parcours et Traitements, les descriptions d'accueil, les libellés de la vue wiki, la recherche par langue et le raccordement des index à la langue globale restent à faire. Les corps anglais ne sont pas encore chargés par le catalogue de l'application. La relecture A2 et la recette complète restent attendues. Aucune prétention de couverture complète de l'aide.

## Vérifications

Tests ciblés : parité des 45 identifiants, intégrité des liens anglais explicites, sections et formule d'alignement inchangée, 88 identifiants de constellation et listes d'objets identiques, même hauteur dans les deux langues sur cinq latitudes. Les tests français existants restent exécutés.
