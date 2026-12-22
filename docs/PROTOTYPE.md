# Prototype d'affichage — HelloPhotons

> Bloc 5.2 · plan **validé** le 16/12/2026. Prototype codé (étapes 1 à 7), mesures sur Mac à faire.
> But : confirmer (ou non) le choix Rust + Tauri avant d'écrire l'appli.

## 1. La question à trancher

Une interface web (Tauri) peut-elle afficher **une image 32 bits de 6 000 × 4 000 px** aussi fluidement qu'un logiciel natif, sur macOS, Windows et Linux ?

## 2. Ce que fait le prototype

Une petite fenêtre, sans design, qui :
1. **ouvre un fichier FITS** 32 bits (bouton « Ouvrir ») ;
2. l'**affiche ajusté à la fenêtre**, avec un étirement d'affichage automatique (l'image linéaire serait noire sinon) ;
3. permet le **zoom** (molette, jusqu'à 100 % et au-delà) et le **déplacement** (glisser) ;
4. propose un **comparateur à curseur** avant/après (avant = étirement léger, après = étirement fort) ;
5. a un **curseur de réglage** qui change l'étirement : on mesure le temps du nouvel aperçu ;
6. affiche un **compteur de performances** dans un coin : temps d'ouverture, images par seconde, temps d'aperçu, mémoire.

Il ne fait aucun traitement astro. Il ne suit pas encore le design des mockups.

## 3. Comment il est construit

Le prototype n'est pas jetable : il pose les premières pierres de l'architecture validée.

| Morceau | Rôle | Gardé ensuite ? |
|---|---|---|
| `crates/hp-core` | Type `Image` (f32, un plan par canal) | Oui |
| `crates/hp-io` | Lecture FITS avec la crate **`fitsrs`** (licence MIT ou Apache, éditée par le CDS de Strasbourg) | Oui |
| `crates/hp-preview` | Réduction de l'image, tuiles de 512 px, étirement d'affichage, conversion 8 bits | Oui |
| `app/src-tauri` | Commandes Tauri 2 : ouvrir, aperçu, tuile. Réponses en octets bruts | Oui, enrichi |
| `app/ui` | Canvas WebGL2 en TypeScript : textures, zoom, déplacement, comparateur | Base de la visionneuse |
| `tools/genfits` | Génère une image FITS de test (galaxie + étoiles + bruit + gradient) | Oui, pour les tests |
| `deny.toml` | `cargo-deny` : refuse toute dépendance GPL | Oui |

## 4. Les images de test

- **Image de synthèse** générée par `tools/genfits` : 6 000 × 4 000 px, 3 canaux, 32 bits flottants (~290 Mo). Toujours la même, pour comparer les machines.
- **Une vraie image** de ton matériel, si tu en as une (FITS empilé, couleur). Elle ne sera pas mise dans le dépôt (les `.fits` sont ignorés par git).

## 5. Les mesures

| Critère | Objectif | Comment on mesure |
|---|---|---|
| Ouverture jusqu'au premier affichage | < 2 s | chronomètre interne, affiché |
| Zoom et déplacement | 60 images/s | compteur d'images par seconde |
| Nouvel aperçu après le curseur | < 150 ms | du mouvement du curseur à l'image affichée |
| Mémoire | < 1,5 Go | mémoire du processus, affichée |

Le compteur permet de **copier un rapport** en un clic, pour le coller ici.

## 6. Sur quelles machines

- **Ton Mac** : c'est la mesure principale. Je lance la compilation et l'appli sur ton Mac à distance (avec ton accord à l'écran), ou tu la lances toi-même avec une commande.
- **Windows et Linux** : l'intégration continue GitHub compile l'appli sur les trois systèmes à chaque envoi. Les mesures de fluidité sur ces systèmes demandent une vraie machine : si tu n'en as pas, on les fera plus tard (avant la première version publique).

## 7. Décision à la fin

- **Objectifs tenus** : Tauri est confirmé. On passe au plan de développement (5.3).
- **Linux ou Windows trop lents** : plan B de l'architecture (affichage natif `wgpu` pour l'image seule).
- **Tout trop lent** : on revoit le choix de l'interface avant d'aller plus loin.

## 8. Étapes

1. Créer le workspace Cargo et l'application Tauri vide, avec `cargo-deny` et l'intégration continue.
2. `tools/genfits` : générer l'image de test.
3. `hp-io` : lire le FITS. Tests sur l'image générée.
4. `hp-preview` : aperçu ajusté et tuiles. Tests unitaires.
5. Visionneuse WebGL2 : affichage, zoom, déplacement.
6. Comparateur et curseur de réglage.
7. Compteur de performances et rapport.
8. Mesures sur ton Mac, puis décision.

Chaque étape est un commit propre et commenté, en français dans les commentaires.

## 9. Lancer le prototype

### Prérequis (une seule fois)
- macOS : outils de développement Apple (`xcode-select --install`).
- Rust : <https://rustup.rs> (`curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`).
- Node.js 22 ou plus récent.

### Compiler et lancer (version optimisée, celle qu'on mesure)
```bash
cd app
npm install
npx tauri build --no-bundle
../target/release/hellophotons
```
Pour développer (rechargement automatique de l'interface) : `npx tauri dev`.

### Mesurer
- Depuis le lot 1, le bouton **Test automatique** est dans la « Console technique » (en bas de la fenêtre), et le rapport s'y copie.
- Bouton **Test automatique** : joue toujours le même parcours (zoom, déplacement, comparateur, curseur), environ 30 s. Ne pas toucher à la fenêtre pendant le test.
- Le test utilise l'image déjà ouverte (un vrai FITS par exemple). Sans image ouverte, il crée l'image de test.
- Puis **Copier le rapport** et le coller dans la discussion.
- Sans clic : `HP_AUTOTEST=rapport.txt ../target/release/hellophotons` lance le test et écrit le rapport dans `rapport.txt`. Ajouter `HP_FILE=mon-image.fits` pour tester une vraie image.

## 10. Premières mesures (conteneur Linux, sans carte graphique)

Machine de développement : 4 cœurs, **affichage logiciel** (pas de carte graphique), version de développement. C'est le pire cas : ces chiffres valident le fonctionnement, pas la fluidité.

| Critère | Objectif | Conteneur |
|---|---|---|
| Ouverture → affichage | < 2 s | 2,8 s, dont 2,4 s de **création** de l'image de test (un vrai FITS se lit en 0,4 s) |
| Images par seconde | 60 | 43 (médiane), sans carte graphique |
| Aperçu après le curseur | < 150 ms | 121 ms (médiane), 146 ms (max) |
| Mémoire | < 1,5 Go | 578 Mo |

Écart avec le plan : l'affichage zoomé utilise une « zone nette » (la partie visible, recalculée quand on s'arrête de bouger, ~50 ms) plutôt qu'un pavage en tuiles de 512 px. C'est plus simple et suffit ; les tuiles restent possibles si les mesures le demandent.

## 11. Mesures sur le Mac d'Arnaud (16/12/2026)

Mac Intel, écran 3360 × 1890 (densité 2), image de test 6000 × 4000 couleur, version optimisée.

| Mesure | Objectif | Résultat |
|---|---|---|
| Ouverture → affichage | < 2 s | 1,1 s ✅ |
| Images/s (médiane · 95 %) | 60 | 59 · 56 ✅ |
| Aperçu après curseur (méd. · max) | < 150 ms | 17 · 20 ms ✅ |
| Zone nette après arrêt | — | 17 ms |
| Mémoire | < 1,5 Go | 504 Mo ✅ |

Vrai FITS empilé (4144 × 2822 couleur) : ouverture → affichage 128 ms (lecture 86 ms, préparation 21 ms), 59 · 56 images/s, aperçu 17 · 20 ms, zone nette 18 ms, 367 Mo.

Tous les objectifs sont atteints avec une bonne marge, sur l'image de test comme sur un vrai FITS.

