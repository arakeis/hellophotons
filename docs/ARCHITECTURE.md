# Architecture — HelloPhotons

> Bloc 5.1 · **validé** le 16/12/2026.

## 1. Vue d'ensemble

```mermaid
flowchart LR
  subgraph UI["Interface (Tauri · HTML/CSS/TypeScript)"]
    P[Parcours 10 étapes] --> V[Visionneuse WebGL2]
    P --> W[Mini-wiki]
  end
  subgraph APP["Application Tauri (Rust)"]
    C[Commandes] --> S[État du projet]
  end
  subgraph CORE["Moteur (crates Rust)"]
    IO[hp-io<br/>lire / écrire]
    AN[hp-analyze<br/>pré-analyse]
    PR[hp-process<br/>plugins internes]
    PV[hp-preview<br/>aperçus]
    EX[hp-external<br/>plugins externes]
    K[hp-core<br/>image, recette, contrat Plugin]
  end
  UI -- "commandes + octets bruts" --> APP
  APP --> CORE
  EX -- "programme séparé" --> G[(GraXpert, StarNet…)]
```

Trois couches :
1. **L'interface** affiche et demande. Elle ne calcule jamais une image.
2. **L'application Tauri** reçoit les demandes, garde l'état du projet, envoie la progression.
3. **Le moteur** fait tout le calcul. Il ne connaît pas l'interface : on peut le tester seul, ou le réutiliser plus tard en ligne de commande.

> Parallèle PHP : c'est un découpage contrôleur (Tauri) / modèle et services (moteur) / vue (interface). Le moteur est comme une bibliothèque Composer sans aucune dépendance au framework.

## 2. Découpage du moteur (workspace Cargo)

| Crate | Rôle | Contient |
|---|---|---|
| `hp-core` | Le socle commun | Type `Image`, métadonnées, **recette** (historique), contrat `Process`, conseils (recommandé / disponible / indisponible), annulation et progression |
| `hp-io` | Lire et écrire | FITS 16/32 bits, XISF (lecture et écriture, norme XISF 1.0), TIFF 8/16/32 bits en lecture, export PNG et JPEG 8 bits (tramage), TIFF 16 bits |
| `hp-analyze` | Pré-analyse | Codé au lot 2 : mesures des canaux (fond, bruit, saturation), ressemblance des canaux et type d'image, lecture de l'en-tête (FITS et XISF), échelle et champ, catalogue intégré (Messier + NGC/IC célèbres). Lot 3 : histogramme et forme de l'histogramme (sommet, pente, second pic). Plus tard : détection d'étoiles, largeur des étoiles (FWHM), rapport signal/bruit (SNR) |
| `hp-analyze` (bords) | Bords d'empilement | `edges.rs` : cadre propre trouvé en « épluchant » les bords vides, plus bruités ou plus sombres (lot 5) |
| `hp-analyze` (ciel) | Mesures du ciel | `sky.rs` mesure les niveaux par canal sur des cases automatiques ou manuelles et écarte les zones à préserver (lot 6) |
| `hp-process` | Plugins internes | Catalogue des 10 étapes, registre (étape → traitement), un module par traitement : recadrer, gradient, couleurs, netteté, bruit, GHS, contraste local, saturation, recombinaison, signature, annotations. GHS codé au lot 3 (`ghs.rs`), avec un aperçu par courbe (`Process::curves`). Gradient intégré au lot 6 (`gradient.rs`), avec un modèle validé sur des mesures mises de côté |
| `hp-preview` | Aperçus | Pyramide de résolutions, tuiles, conversion en 8 bits pour l'écran |
| `hp-external` | Plugins externes | Détection des logiciels installés, appel en programme séparé, échange de fichiers temporaires |
| `src-tauri` | L'application | Commandes, état du projet, événements de progression |

Chaque crate a ses tests. Les traitements se testent sur des images de synthèse (un ciel avec un gradient connu, des étoiles de taille connue…).

## 3. L'image en mémoire

- Valeurs en **nombres à virgule 32 bits** (`f32`), un plan par canal. Le [contrat des pixels de travail](../crates/hp-core/src/scale.rs) fixe le noir à 0 et le blanc de référence à 1. Les flottants peuvent dépasser ces deux repères.
- À la lecture, `ImageFile.scale` indique l’origine de l’échelle, le décalage, le diviseur et le nombre de valeurs non finies remplacées. En FITS flottant, `HPWHITE` donne le diviseur après application de `BSCALE` et `BZERO`. Il vaut 1 pour un export du traitement. Les anciens `HPSTACK` sont déjà convertis. Leur `HPSCALE` décrit la division effectuée pendant l’empilement.
- Phase 1 : image **linéaire**. Phase 2 : image étirée. Le moteur sait toujours dans quelle phase il est.
- Ordre de grandeur : 6 248 × 4 176 px × 3 canaux × 4 octets = **313 Mo**. On évite donc de garder plusieurs copies en mémoire.
- Calcul en parallèle sur tous les cœurs (crate `rayon`), par bandes de lignes.

## 4. Le contrat d'un traitement (plugin interne)

Chaque traitement suit le même contrat. Il correspond directement aux écrans validés.

```rust
/// Un traitement du parcours (comme une interface PHP que chaque classe implémente).
pub trait Process {
    /// Identifiant stable, écrit dans la recette : "gradient.integre".
    fn id(&self) -> &'static str;

    /// Regarde l'image et dit si l'étape est recommandée, seulement disponible ou indisponible.
    /// C'est ce qui colore le bouton principal et fait apparaître « Passer ».
    fn advise(&self, img: &Image, ctx: &Context) -> Advice;

    /// Réglages par défaut, adaptés au type d'objet (galaxie, nébuleuse, amas).
    fn default_params(&self, img: &Image, ctx: &Context) -> Params;

    /// Le calcul lui-même. Il signale sa progression et s'arrête si on annule.
    fn run(&self, img: &Image, p: &Params, job: &Job) -> Result<Image>;
}
```

- `Advice` = { état, phrase pour l'utilisateur, diagnostic chiffré }. Exemple : « Gradient faible : cette étape est possible, mais pas indispensable. »
- Les moteurs externes s’intègrent au parcours via des adaptateurs. Chaque adaptateur traduit les réglages de l’étape en arguments, puis exploite `hp-external` pour l’exécution et l’échange d’image.

## 5. Affichage de l'image

```mermaid
sequenceDiagram
  participant UI as Interface
  participant R as Rust
  UI->>R: aperçu(zone visible, zoom, taille écran)
  R->>R: réduit l'image + étirement d'affichage + 8 bits
  R-->>UI: octets bruts RGBA (pas de JSON)
  UI->>UI: texture WebGL2, affichée par la carte graphique
```

- Rust ne renvoie **que ce qui se voit à l'écran** : ~2 à 8 Mo au lieu de 313 Mo.
- Envoi en octets bruts (réponse binaire des commandes Tauri 2), sans conversion en texte.
- À 100 % : découpage en **tuiles** de 512 px, chargées à la demande.
- Comparateur avant/après : deux textures, la ligne de partage est faite par la carte graphique. Le curseur reste fluide.
- Aperçu pendant un réglage : calcul d'abord sur une image réduite (rapide), puis en pleine résolution au relâchement.

**Ce que le prototype (bloc 5.2) doit prouver**, sur une image FITS 32 bits de 6 000 × 4 000 px, sur macOS, Windows et Linux :

| Critère | Objectif |
|---|---|
| Ouverture jusqu'au premier affichage | < 2 s |
| Zoom et déplacement | fluide (60 images/s) |
| Nouvel aperçu après un curseur | < 150 ms |
| Mémoire utilisée | < 1,5 Go |

Si Linux (WebKitGTK) ne tient pas ces objectifs, plan B : affichage natif dans une fenêtre dédiée (`wgpu`), le reste de l'interface restant en web.

## 6. Progression, annulation, erreurs

- Chaque calcul long tourne dans un fil séparé. L'interface ne gèle jamais.
- Progression envoyée par un canal Tauri (« En cours… 55 % »). Bouton « Annuler » = jeton d'annulation vérifié par le calcul.
- Les erreurs ont deux textes : une phrase simple pour l'utilisateur, le détail technique pour la console cachée.

## 7. Projet, recette et historique

- La **recette** = la liste des traitements avec leurs réglages, en JSON. C'est l'historique affiché à gauche.
- À l’étape 6, le projet en mémoire conserve l’image linéaire d’entrée du débruitage. Une modification tardive repart de cette image et rejoue les opérations enregistrées après l’étape 6 qui modifient encore les pixels (étirement, réduction du vert et finition). Le calcul s’effectue sur une copie de l’état du projet. Après réussite, l’appli publie ensemble l’image et la recette si le projet est toujours le même. [Retour de démo du lot 10](lots/LOT-10.md#reprendre-le-bruit-après-létirement-ou-la-finition).
- « Revenir ici » : on rejoue la recette jusqu'à ce point. Pour aller vite, des **instantanés** de l'image sont gardés sur disque (cache), pas en mémoire.
- Un projet = le fichier d'origine (jamais modifié) + la recette + le cache.
- À l'export, la recette est enregistrée à côté de l'image (et dans l'en-tête FITS).

## 8. Plugins externes

- Au démarrage, l’interface lance la détection en arrière-plan. Les réglages mémorisent un chemin manuel et permettent de revenir à la recherche automatique dans le `PATH` et les emplacements connus.
- `hp-external` crée un espace de travail temporaire par calcul, écrit l’image en FITS ou XISF flottant, suit le processus et valide la géométrie du résultat. L’annulation et le délai arrêtent le programme. L’espace temporaire est nettoyé en fin de calcul.
- L’adaptateur RC Astro lit la version et interroge séparément les licences NoiseXTerminator et BlurXTerminator. Il interprète les lignes de progression JSON. La recette enregistre l’outil et sa version connue. GraXpert et StarNet seront raccordés dans leurs lots respectifs.
- **Salle blanche** : on appelle ces programmes, on ne lit ni ne copie leur code.

## 9. Mini-wiki

- Une fiche = un fichier Markdown dans `wiki/`, avec un en-tête : rubrique, titre, **résumé**, mots liés.
- Le résumé alimente automatiquement les infobulles. Le reste de la fiche s'ouvre au centre de l'écran.
- Les fiches pédagogiques d'Arnaud (intuition, maths, pseudo-code, exercice) sont la source : on écrit une fois, l'appli et la formation s'en servent.

## 10. Interface

- **TypeScript sans framework lourd**, avec des composants web natifs (une balise HTML par élément : tuile d'étape, bouton à états, comparateur, infobulle). Le code reste proche du HTML des mockups.
- Les mockups validés servent de référence visuelle et de base pour le CSS.
- Outil de construction : Vite (celui recommandé par Tauri).

## 11. Qualité et licences

- Intégration continue (GitHub Actions) : compilation et tests sur macOS, Windows et Linux à chaque envoi.
- **Licences** : seulement des dépendances permissives (MIT, Apache, BSD). L'outil `cargo-deny` **bloque automatiquement toute dépendance GPL**. La salle blanche devient vérifiée par machine.
- Formatage et analyse du code automatiques (`rustfmt`, `clippy`).

## 12. Points ouverts (à trancher pendant le bloc 5)

1. **Astrométrie** (reconnaître l'objet) : moteur local à choisir, avec une licence compatible. À étudier.
2. **RC Astro** : NoiseXTerminator et BlurXTerminator vérifiés avec le CLI autonome. Intégration de StarXTerminator prévue au lot 13.5.
3. **StarNet** : vérifier sa licence et sa ligne de commande.
4. ~~Lecture FITS~~ : **tranché**, crate `fitsrs` (MIT ou Apache, éditée par le CDS de Strasbourg).
