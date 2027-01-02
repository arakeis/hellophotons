# Le livret des processus HelloPhotons

> Ce que fait chaque traitement, pourquoi il existe, la science et les maths derrière, un parallèle PHP, une explication pour Arnaud, et ce qu'il pourrait devenir.
>
> Version du 18/12/2026. Rédigé à partir des fiches de traitement (`docs/fiches/`), des mini-plans des lots (`docs/lots/`) et du mini-wiki (`app/wiki/`).

---

## Comment lire ce livret

Chaque processus suit le même plan, en sept rubriques :

1. **Le concept** : ce que fait le traitement, en quelques phrases.
2. **L'intérêt face à AstroWizard** : ce que HelloPhotons change pour l'utilisateur.
3. **La science derrière** : le phénomène physique ou la méthode publiée.
4. **Les maths en œuvre** : les formules, pas à pas, avec un petit exemple chiffré.
5. **Parallèle PHP** : la même mécanique traduite en fonctions PHP ou en concepts objet (interfaces, objets valeur, patrons de conception).
6. **Pour Arnaud** : l'idée en langage simple et clair, sans formule ni prérequis mathématique.
7. **Évolutions possibles** : les pistes déjà repérées dans le backlog ou les études.

Deux remarques avant de commencer.

- **La comparaison avec AstroWizard** s'appuie sur la critique validée au bloc 2 : un logiciel gratuit, guidé en étapes, mais jugé confus. Ce livret ne prétend pas auditer AstroWizard fonction par fonction. Il décrit ce que HelloPhotons apporte, à partir de ses propres principes : un état visible par étape, une action principale, un aperçu avant d'appliquer, des explications à trois niveaux et les vrais termes expliqués.
- **Salle blanche.** Tous les traitements natifs sont codés à partir de publications scientifiques et de documentations publiques. Aucun code de Siril, GraXpert ou autre logiciel GPL n'a été lu ni copié. Les moteurs externes (RC Astro, GraXpert, StarNet, ASTAP) sont appelés comme des programmes séparés.

### Les idées qui reviennent partout

Quelques outils mathématiques servent à presque toutes les étapes. Mieux vaut les voir une fois.

**La médiane.** On range les valeurs et on prend celle du milieu. Une étoile isolée dans une case de ciel ne la déplace presque pas, contrairement à la moyenne.

```text
valeurs : 10, 11, 12, 11, 250   (250 = une étoile)
moyenne : 58,8   ← faussée par l'étoile
médiane : 11     ← le vrai niveau du ciel
```

**L'écart absolu médian (MAD).** C'est la médiane des distances à la médiane. Pour un bruit gaussien, l'écart-type se déduit ainsi :

$$\sigma \approx 1{,}4826 \times \operatorname{MAD}$$

**Linéaire et non linéaire.** Juste après l'empilement, l'image est **linéaire** : un pixel deux fois plus lumineux a reçu deux fois plus de lumière. La physique (gradient, couleurs, flou, bruit) se corrige mieux à ce stade. Après l'**étirement**, l'image est faite pour l'œil, plus pour la mesure. C'est pourquoi le parcours a deux phases.

**Parallèle PHP.** Une image est un grand tableau : `$image[$canal][$y][$x]` donne la valeur d'un pixel entre 0 et 1. Chaque traitement HelloPhotons est un plugin qui respecte le même contrat. En Rust, ce contrat est un *trait* ; en PHP, ce serait une interface (version simplifiée) :

```php
interface Traitement
{
    public function id(): string;                                    // « crop », « stretch.ghs »…
    public function conseiller(Image $img, Contexte $ctx): Conseil;  // recommandé, disponible…
    public function reglagesParDefaut(Image $img, Contexte $ctx): array;
    public function executer(Image $img, array $reglages, Tache $tache): Image;
}
```

Le parcours ne connaît que cette interface. Ajouter un traitement revient à écrire une nouvelle classe, sans toucher aux autres : c'est le principe ouvert/fermé. Les rubriques « Parallèle PHP » montrent comment chaque étape s'inscrit dans ce modèle.

---

## Sommaire

- [Phase 1 · Préparation (image linéaire)](#phase-1--préparation-image-linéaire)
  - [1. Charger et identifier](#1-charger-et-identifier)
  - [1 bis. Reconnaître le ciel (astrométrie)](#1-bis-reconnaître-le-ciel-astrométrie)
  - [2. Recadrer](#2-recadrer)
  - [2 bis. Retirer les poussières](#2-bis-retirer-les-poussières)
  - [2 ter. Corriger les aberrations](#2-ter-corriger-les-aberrations)
  - [3. Retirer le gradient](#3-retirer-le-gradient)
  - [4. Régler les couleurs](#4-régler-les-couleurs)
  - [5. Améliorer la netteté (facultative)](#5-améliorer-la-netteté-facultative)
  - [6. Réduire le bruit (facultative)](#6-réduire-le-bruit-facultative)
- [Phase 2 · Révéler l'objet (image étirée)](#phase-2--révéler-lobjet-image-étirée)
  - [7. Étirer (GHS automatique)](#7-étirer-ghs-automatique)
  - [7 bis. Luminosité du ciel et excès de vert](#7-bis-luminosité-du-ciel-et-excès-de-vert)
  - [8. Séparer les étoiles (option)](#8-séparer-les-étoiles-option)
  - [9. Sublimer l'objet](#9-sublimer-lobjet)
  - [10. Finaliser et exporter](#10-finaliser-et-exporter)
- [Transversal · Le projet et la recette](#transversal--le-projet-et-la-recette)
- [Récapitulatif](#récapitulatif)
- [Sources publiques](#sources-publiques)

---

# Phase 1 · Préparation (image linéaire)

## 1. Charger et identifier

### Le concept

À l'ouverture d'un FITS, d'un XISF ou d'un TIFF, HelloPhotons regarde l'image avant toi. Il lit l'en-tête du fichier, mesure chaque canal et devine le **type d'image** : couleur classique (OSC), bi-bande, mono. Il cherche aussi le nom de l'objet. Le panneau « Voici ce que j'ai trouvé » résume tout. Tu confirmes en un clic, ou tu corriges avec le crayon.

Ce choix n'est pas décoratif. Le **type d'objet** (galaxie, nébuleuse, amas) et le **type d'image** adaptent toute la suite : étapes recommandées ou ignorées, réglages par défaut, explications.

### L'intérêt face à AstroWizard

- **L'appli propose, l'utilisateur confirme.** Pas de formulaire à remplir avant de commencer.
- **Chaque proposition dit pourquoi** : « 3 canaux qui se ressemblent ». Si la règle hésite, l'appli le dit et laisse choisir.
- **Le parcours devient adaptatif dès la première minute.** Une nébuleuse et une galaxie ne reçoivent pas les mêmes conseils.
- Les lignes lues dans le fichier n'ont pas de crayon : on distingue ce qui est mesuré de ce qui est deviné.

### La science derrière

- **L'en-tête FITS** est un dictionnaire de mots-clés : `OBJECT`, `INSTRUME`, `FILTER`, `EXPTIME`, `FOCALLEN`, `XPIXSZ`… On en tire la pose totale, l'**échelle** (secondes d'arc par pixel) et le **champ**.
- **Les filtres bi-bande** ne laissent passer que deux raies d'émission : l'hydrogène alpha (Hα, rouge profond, 656 nm) et l'oxygène III (OIII, bleu-vert, 496 et 501 nm). Le gaz d'hydrogène et le gaz d'oxygène ne sont pas répartis au même endroit dans une nébuleuse. Le canal rouge montre donc d'autres formes que le vert et le bleu.
- Avec une **caméra couleur sans filtre**, les trois canaux voient la même scène, plus ou moins fort. Ils se ressemblent.

### Les maths en œuvre

**L'échelle de l'image.**

$$\text{échelle}\ ('' / \text{px}) = 206{,}265 \times \frac{\text{taille du pixel (µm)}}{\text{focale (mm)}}$$

Exemple : pixels de 3,76 µm, focale de 530 mm → 206,265 × 3,76 / 530 ≈ **1,46″/px**.

**La ressemblance des canaux : le coefficient de corrélation de Pearson.**

$$r = \frac{\sum_i (R_i - \bar R)(V_i - \bar V)}{\sqrt{\sum_i (R_i - \bar R)^2}\ \sqrt{\sum_i (V_i - \bar V)^2}}$$

Il vaut 1 si les canaux montent et descendent ensemble, 0 s'ils n'ont aucun lien.

Exemple sur 4 pixels : R = (1, 3, 5, 7), V = (2, 3, 6, 9).
Moyennes : 4 et 5. Écarts : (−3, −1, 1, 3) et (−3, −2, 1, 4).
Produits : 9 + 2 + 1 + 12 = 24. Carrés : 20 et 30.
r = 24 / √(20 × 30) = 24 / 24,49 ≈ **0,98**. Très ressemblants.

**La règle de décision** (calculée sur une version réduite à 128 px, valeurs extrêmes écrêtées) :

- trois corrélations élevées → OSC ;
- vert et bleu ressemblants, rouge différent → bi-bande ;
- un seul canal → mono.

### Parallèle PHP

Le résultat de la pré-analyse est un **objet valeur** : immuable, sans comportement caché. Le type d'image est une **énumération** plutôt qu'une chaîne libre, ce qui interdit les fautes de frappe.

```php
enum TypeImage: string
{
    case Osc = 'osc';
    case BiBande = 'bibande';
    case Mono = 'mono';
}

final class Identification
{
    public function __construct(
        public readonly TypeImage $type,
        public readonly ?string $objet,     // « M51 », ou null si inconnu
        public readonly float $confiance,   // de 0 à 1 : l'appli peut dire qu'elle hésite
    ) {}
}
```

L'en-tête FITS se lit comme un tableau associatif : `$entete['FOCALLEN'] ?? null`. Une fois confirmée, l'identification est transmise à toutes les étapes dans un objet `Contexte` : c'est de l'**injection de dépendance**. Chaque étape lit `$ctx->objet` pour adapter ses conseils, sans relire le fichier.

### Pour Arnaud

> Une photo couleur est faite de trois photos superposées : une rouge, une verte, une bleue. Avec un appareil ordinaire, les trois montrent la même scène, simplement plus ou moins claire. Avec un filtre bi-bande, la photo rouge montre l'hydrogène et les deux autres montrent l'oxygène. Ces deux gaz ne sont pas au même endroit dans la nébuleuse : la photo rouge ne ressemble donc plus aux deux autres. L'appli compare les trois photos et en déduit comment l'image a été prise. Elle te propose sa conclusion, et tu valides ou tu corriges.

### Évolutions possibles

- **Combiner des images mono** (LRVB, SHO, HOO) et ajouter une couche Hα à une image couleur.
- **Masters séparés** SII/Hα/OIII et étoiles RVB (prévu après les essais narrowband).
- Réduire le cas ambigu connu : une nébuleuse en émission prise sans filtre peut être proposée « bi-bande, à vérifier ».
- À plus long terme : l'**empilement** lui-même (V2), qui fournirait ces informations directement.

---

## 1 bis. Reconnaître le ciel (astrométrie)

### Le concept

Même sans nom dans l'en-tête, HelloPhotons retrouve **où pointe l'image** dans le ciel. On appelle cela « résoudre le champ » (*plate solving*). Le moteur **ASTAP**, embarqué avec l'appli, compare les motifs d'étoiles de l'image à un catalogue. Le résultat donne le centre, l'échelle, la rotation, et permet de nommer l'objet, d'étalonner les couleurs avec Gaia et d'annoter l'image.

### L'intérêt face à AstroWizard

- **Rien à configurer** : ASTAP est embarqué, et le bon catalogue est proposé selon le **champ réel** de l'image.
- **Téléchargement consenti** : la taille est affichée avant, l'archive est vérifiée (SHA-256), puis réutilisée hors ligne. L'image ne quitte jamais l'ordinateur.
- La recherche s'interrompt à tout moment, et l'identification manuelle reste possible.
- L'astrométrie ouvre trois fonctions d'un coup : identification, Gaia, annotations.

### La science derrière

- **Les coordonnées célestes** : l'ascension droite (le long de l'équateur céleste) et la déclinaison (au nord ou au sud de cet équateur).
- **Les motifs de quatre étoiles.** Les rapports entre leurs distances ne changent pas quand on tourne, déplace ou agrandit l'image. On peut donc les comparer à un index préparé à partir d'un catalogue. Cette idée a été publiée par Lang, Hogg et al. (2010, *Astrometry.net*). ASTAP, de Han Kleijn, utilise des groupes de quatre étoiles.
- **Le WCS** (World Coordinate System) est la norme FITS qui décrit la correspondance pixel ↔ ciel. HelloPhotons le lit, l'écrit, et le remappe après un recadrage ou une rotation.

### Les maths en œuvre

**La taille du champ.** Une image de 6 000 px à 1,05″/px couvre 6 000 × 1,05 = 6 300″, soit 6 300 / 3 600 ≈ **1,75°**.

**Le choix du catalogue** suit la hauteur angulaire du champ : D50 sous 0,3°, D20 sous 0,6°, D05 jusqu'à 6°, G05 jusqu'à 20°, W08 au-delà. Plus le champ est petit, plus il faut d'étoiles par degré carré.

**La projection tangente (TAN).** Elle pose une petite calotte de la sphère céleste sur un plan, tangent au centre du champ $(\alpha_0, \delta_0)$ :

$$D = \sin\delta\sin\delta_0 + \cos\delta\cos\delta_0\cos(\alpha-\alpha_0)$$

$$\xi = \frac{\cos\delta\,\sin(\alpha-\alpha_0)}{D}, \qquad \eta = \frac{\sin\delta\cos\delta_0 - \cos\delta\sin\delta_0\cos(\alpha-\alpha_0)}{D}$$

Une matrice 2 × 2 (les mots-clés `CD`) transforme ensuite $(\xi, \eta)$ en pixels : elle tient compte de l'échelle et de l'orientation du capteur.

### Parallèle PHP

ASTAP est un programme séparé. En PHP, on l'appellerait avec `proc_open()` et on le cacherait derrière une interface, pour pouvoir changer de solveur sans toucher au reste :

```php
interface Solveur
{
    /** @throws SolutionIntrouvable */
    public function resoudre(string $cheminFits, ?float $hauteurChamp): Wcs;
}

final class SolveurAstap implements Solveur { /* proc_open('astap …') */ }
```

Un futur solveur maison serait une seconde classe `SolveurInterne implements Solveur` : c'est le patron **Stratégie**. Le résultat, `Wcs`, est un objet valeur avec une méthode `versPixel(float $ra, float $dec): array`. Les annotations de l'étape 10 n'ont besoin que de cette méthode, pas de savoir comment le champ a été résolu.

### Pour Arnaud

> Pour savoir où une photo du ciel a été prise, on fait comme avec une carte. On repère quelques étoiles proches qui forment un petit dessin, par exemple un losange. Ce dessin garde la même forme, que la photo soit tournée, agrandie ou décalée. Le logiciel ASTAP compare ce dessin à son atlas de millions d'étoiles et retrouve l'endroit exact. Il connaît alors le centre de l'image, sa taille dans le ciel et son orientation. L'appli peut ensuite nommer l'objet, vérifier les couleurs et écrire des noms sur l'image.

### Évolutions possibles

- **Un solveur maison** à partir de l'article d'Astrometry.net, avec un index construit sur Gaia, utilisé quand l'en-tête donne déjà une position approximative.
- **Projections avec distorsions** (SIP) pour les grands champs et les optiques courbées.
- **Recadrage centré sur l'objet** grâce à la solution WCS.
- **Grille de coordonnées** sur l'image exportée.

---

## 2. Recadrer

### Le concept

L'empilement laisse des **bords abîmés** : bandes noires, bandes plus bruitées, parfois une marche de luminosité. HelloPhotons les détecte, dessine le cadre propre et colore chaque côté coupé selon sa raison (rouge = vide, ambre = bruit, violet = marche sombre). Un clic sur « Recadrer » suffit. Le cadre reste ajustable à la main, avec format, quart de tour et miroir.

### L'intérêt face à AstroWizard

- **Le diagnostic est montré, pas seulement appliqué** : « À gauche : 302 colonnes · pixels vides ».
- **Une seule action** si les bords sont abîmés. Si l'image est propre, l'étape est seulement « disponible » et un bouton « Passer » apparaît.
- La règle a été corrigée après une vraie démo (IC 5070) : un **ciel naturellement sombre** n'est plus pris pour un bord abîmé.
- Le recadrage est **exact** : on recopie les pixels, sans interpolation.

### La science derrière

- Entre deux poses, le télescope bouge un peu (suivi imparfait, *dithering* volontaire, rotation du champ). Après alignement, les poses ne se recouvrent plus sur les bords.
- Sur les bords, **moins de poses** sont empilées. Or le bruit d'un empilement baisse comme la racine du nombre de poses. Les bords sont donc plus bruités.
- Ces bords trompent les étapes suivantes : le gradient et l'équilibrage des couleurs les prendraient pour du ciel.

### Les maths en œuvre

**Le bruit et le nombre de poses.**

$$\sigma_{\text{empilement}} \propto \frac{1}{\sqrt{N}}$$

Exemple : 100 poses au centre, 25 au bord → √(100/25) = **2**. Le bord est deux fois plus bruité.

**Le bruit mesuré par écarts entre voisins** (insensible à une galaxie qui varie lentement) :

$$\widehat{\sigma} \approx \frac{\operatorname{médiane}(|x_i - x_{i+1}|)}{0{,}6745\,\sqrt{2}}$$

**L'algorithme d'épluchage.** Tant qu'un des quatre côtés est abîmé, on retire une ligne **du côté le plus abîmé**. Un côté est abîmé si :

- plus de 1 % de ses pixels sont vides ;
- ou son bruit dépasse 1,5 fois celui du centre ;
- ou il fait une **marche brusque** : plus de 6 fois le bruit et plus de 25 % du niveau, comparé à la ligne située 48 lignes plus à l'intérieur.

Une marge de 2 pixels est ajoutée, et on ne coupe jamais plus d'un quart d'un côté.

### Parallèle PHP

L'épluchage est une boucle `while` sur les quatre bords :

```php
while ($pire = $this->bordLePlusAbime($cadre)) {   // null quand les 4 bords sont sains
    $cadre = $cadre->retirerUneLigne($pire);         // nouvel objet : le cadre est immuable
}
```

`Cadre` est immuable : `retirerUneLigne()` renvoie un nouveau cadre au lieu de modifier l'ancien, comme `DateTimeImmutable::modify()`. On peut ainsi garder le cadre automatique et le comparer au cadre retouché à la main. La méthode `conseiller()` de l'interface `Traitement` renvoie « recommandé » au-delà de 0,5 % de bords abîmés, « disponible » sinon : c'est elle qui fait apparaître le bouton « Passer ».

### Pour Arnaud

> Une bonne image du ciel est faite de dizaines de photos superposées. Comme le télescope bouge un peu entre deux photos, elles ne se superposent pas exactement. Au centre, toutes les photos se recouvrent et l'image est propre. Sur les bords, il en reste moins, parfois aucune : on voit des bandes noires ou granuleuses. L'appli repère ces bords et propose de les couper. Elle colore chaque bord selon la raison : vide, trop de grain ou changement brusque de luminosité.

### Évolutions possibles

- **Rotation fine** en degrés, avec interpolation.
- **Recadrage centré sur l'objet** grâce à l'astrométrie.
- Seuils de détection réglables en options avancées, si des images réelles le demandent.

---

## 2 bis. Retirer les poussières

Après le recadrage, ByeByeDonut cherche les poussières et montre l’image corrigée en aperçu. Vérifie les ombres et halos, puis garde les zones qui améliorent le fond du ciel. [Fiche Retirer les poussières](../app/wiki/parcours/retirer-les-poussieres.md)

## 2 ter. Corriger les aberrations

### Le concept

L’étape facultative se place avant **Retirer le gradient**. HelloPhotons est le moteur par défaut. Il mesure les étoiles dans le champ et lance l’aperçu à l’arrivée. Ouvre **Avant / après** pour comparer les coins et le centre, puis clique sur **Appliquer la correction optique**.

Si le CLI RC Astro est disponible, choisis **BlurXTerminator** dans la rangée **Moteur** et clique sur **Prévisualiser BlurXTerminator**. Son mode **Correct Only** corrige la forme des étoiles. [Fiche Corriger les aberrations](../app/wiki/parcours/corriger-les-aberrations.md)

HelloPhotons ajoute sa propre **protection du fond** : après le passage du moteur externe, on retire toute variation lente qu'il aurait introduite dans le ciel, et une alerte informative signale les variations suspectes.

### L'intérêt face à AstroWizard

- **Un outil professionnel intégré au parcours**, sans quitter l'appli, avec aperçu avant application.
- **Le même résultat sert d'aperçu et d'application** : pas de second calcul si les réglages n'ont pas changé.
- La protection du fond a corrigé un vrai problème mesuré (des plaques visibles sur une mosaïque de 5 577 × 5 549 px). Ce correctif est **notre post-traitement**, distinct des paramètres du moteur externe.
- **Honnêteté** : l'alerte ne bloque rien et n'est jamais présentée comme une certification de qualité, ni comme la preuve d'un défaut de l'outil externe.

### La science derrière

- Une optique n'est jamais parfaite partout. Les étoiles des coins sont souvent plus déformées que celles du centre : le flou **varie dans le champ**.
- Les outils RC Astro reposent sur des réseaux de neurones entraînés. HelloPhotons ne connaît pas leur fonctionnement interne et ne s'appuie que sur leur documentation publique.
- Un moteur qui traite l'image **par tuiles** peut créer de légères différences de niveau entre tuiles. D'où le recouvrement de 50 %, la marge réfléchie de 64 px retirée ensuite, et la protection du fond.

### Les maths en œuvre

**Le résidu.** On compare l'entrée et la sortie :

$$r(x, y) = \text{sortie}(x, y) - \text{entrée}(x, y)$$

Une vraie correction d'étoile est **ponctuelle**. Un décalage de tuile est **large et lent**.

**La carte médiane.** On calcule la médiane du résidu par grandes zones. Les étoiles corrigées, peu nombreuses dans chaque zone, ne la déplacent pas. On lisse cette carte, puis on la soustrait :

$$\text{résultat} = \text{sortie} - \operatorname{lisse}\big(\operatorname{médiane\_par\_zones}(r)\big)$$

L'image n'est pas floutée : seule la composante large du résidu est retirée.

**L'alerte** compare les variations de cette carte, après retrait d'une pente globale, au bruit des mesures. Une structure déjà présente dans l'entrée s'annule dans le résidu et ne déclenche rien.

### Parallèle PHP

La protection du fond est un **décorateur** : un objet qui enveloppe le moteur externe, respecte la même interface et ajoute son travail après lui.

```php
final class FondProtege implements Moteur
{
    public function __construct(private Moteur $moteur) {}

    public function executer(Image $entree): Image
    {
        $sortie = $this->moteur->executer($entree);            // BlurXTerminator travaille
        return $this->retirerVariationLarge($entree, $sortie);  // on nettoie derrière lui
    }
}
```

On active ou désactive la protection sans toucher au code du moteur. L'appel au CLI RC Astro lui-même ressemble à un `exec()` sur un fichier de travail temporaire.

### Pour Arnaud

> Aucune optique n'est parfaite. Dans les coins de l'image, les étoiles sont souvent un peu allongées ou déformées. BlurXTerminator, un logiciel externe, sait leur redonner une forme ronde. Il travaille par morceaux, et l'on devine parfois la limite de ces morceaux dans le fond du ciel. L'appli compare alors l'image avant et après. Elle garde la correction des étoiles et efface les grandes variations du fond. S'il reste un doute, elle te prévient, sans rien bloquer.

### Évolutions possibles

- **Alerte automatique « blocs détectés »** directement dans l'interface (pas encore affichée à ce stade).
- Valider la protection sur d'autres images que NGC 6960 et dirty-helene.
- À long terme, un **moteur natif de correction optique** avec PSF variable dans le champ (voir l'étape 5).

---

## 3. Retirer le gradient

### Le concept

La pollution lumineuse, la Lune ou l'humidité ajoutent un **voile** qui varie doucement d'un bord à l'autre. HelloPhotons mesure le ciel dans des petites cases, ajuste une **surface lisse** sur ces mesures, puis soustrait sa variation. Trois vues aident à juger : l'image, le gradient retiré, le ciel détecté. Deux moteurs au choix : le moteur intégré ou GraXpert.

### L'intérêt face à AstroWizard

- **Automatique d'abord, manuel si besoin** : points, boîtes et **zones à préserver** (halo, nébulosité faible que l'appli ne doit jamais prendre pour du ciel).
- **L'appli sait s'abstenir.** Si aucun modèle fiable ne se dégage, elle propose « Passer » plutôt que d'abîmer l'image.
- **Validation croisée** : une courbure n'est retenue que si elle prédit mieux des mesures gardées à part.
- Les repères montrent clairement les cases retenues et celles seulement candidates.
- **Deux moteurs comparables** avant d'appliquer, chacun avec son aperçu.

### La science derrière

- La pollution lumineuse **s'ajoute** au signal. On la corrige donc par **soustraction**.
- Le **vignettage**, lui, **multiplie** le signal (l'optique reçoit moins de lumière sur les bords). Il se corrige par division avec un flat, lors de la calibration. Ce n'est pas le rôle de cette étape.
- Le contraste d'un filament reste intact si le voile retiré est le même de part et d'autre.
- GraXpert estime le fond avec un modèle entraîné sur des images. Selon l'image, il peut conserver ou lisser différemment certaines structures faibles : d'où l'intérêt de comparer.

### Les maths en œuvre

**Le modèle.** Un plan incliné par défaut :

$$f(x, y) = a + b\,x + c\,y$$

et, si la validation croisée le justifie, une courbure (termes en $x^2$, $xy$, $y^2$).

**Les moindres carrés.** On cherche $a, b, c$ qui minimisent la somme des écarts au carré entre les mesures $m_k$ et le modèle :

$$\min_{a,b,c} \sum_k \big(m_k - f(x_k, y_k)\big)^2$$

On écarte ensuite les mesures incompatibles avec le modèle et on ajuste à nouveau.

**La soustraction, par canal.**

$$\text{image corrigée} = \text{image} - \text{intensité} \times \big(f(x, y) - \text{fond\_normal}\big)$$

`fond_normal` est la médiane du modèle aux positions de ciel : le niveau moyen du fond est conservé, seule la variation disparaît.

**Exemple.** Quatre cases en (0,0), (2,0), (0,2), (2,2) valent 100, 120, 110, 130. On trouve $a = 100$, $b = 10$, $c = 5$. Au point (1,1), le modèle prévoit 115. Un pixel à 121 contient donc un filament de **6 unités** au-dessus du fond, et ce contraste survit à la correction.

### Parallèle PHP

Deux moteurs, un même contrat : encore le patron **Stratégie**.

```php
interface MoteurGradient
{
    public function apercu(Image $img, array $reglages): Image;
}

final class GradientIntegre implements MoteurGradient { /* moindres carrés */ }
final class GradientGraXpert implements MoteurGradient { /* programme externe */ }
```

Les zones à préserver agissent comme un filtre sur le tableau des mesures :

```php
$mesuresRetenues = array_filter(
    $mesures,
    fn (Mesure $m) => !$zonesAPreserver->contient($m->x, $m->y),
);
```

### Pour Arnaud

> La lumière des villes, la Lune ou l'humidité ajoutent un voile sur la photo. Ce voile est souvent plus fort d'un côté que de l'autre. L'appli mesure le ciel à des dizaines d'endroits où il n'y a ni étoile ni nébuleuse. Elle en déduit la forme du voile, une sorte de pente douce, puis elle la retire. La nébuleuse garde son contraste, car on lui retire autant qu'au ciel juste à côté. Si une partie faible de la nébuleuse risque d'être prise pour du ciel, tu la signales avec « Zone à préserver ».

### Évolutions possibles

- **Correction du vignettage résiduel** par division, avec une référence fiable, hors du moteur de gradient.
- Modèles plus souples (surfaces par morceaux) pour les gradients complexes, toujours avec validation croisée.
- Meilleure gestion des nébuleuses qui remplissent tout le champ, cas ambigu par nature.

---

## 4. Régler les couleurs

### Le concept

Une caméra et ses filtres ne voient pas les couleurs comme l'œil. L'étape **Régler les couleurs** corrige cette dominante. Deux méthodes :

- **Équilibrage des couleurs** (moteur intégré) : la médiane des couleurs d'une population d'étoiles sert de « blanc » de référence, et le fond du ciel est neutralisé.
- **Étalonnage avec Gaia** : chaque étoile de l'image est comparée à sa vraie couleur, mesurée par le satellite Gaia de l'ESA. Proposé par défaut quand l'astrométrie a réussi sur une image couleur large bande.

En bande étroite, on rapproche les niveaux des canaux, sans prétendre retrouver des couleurs « naturelles ».

### L'intérêt face à AstroWizard

- **Une vraie référence scientifique** quand c'est possible : Gaia DR3, avec un graphique qui compare couleurs mesurées et couleurs du catalogue.
- **Repli explicite** : si Gaia est inaccessible, l'équilibrage intégré est proposé avec la raison affichée.
- Au survol, chaque étoile de référence montre sa couleur mesurée et sa couleur Gaia.
- **Profil spectral** caméra et filtre importable (CSV), mémorisé et enregistré dans le projet.
- Mesure sur M8 : écart médian de l'indice B − R à Gaia de **0,498 mag** avec l'équilibrage intégré, **0,144 mag** avec Gaia.

### La science derrière

- **La photométrie d'ouverture** mesure la lumière d'une étoile dans un disque, et le fond local dans un anneau autour. Les étoiles saturées, étendues, proches du bord ou d'une voisine sont écartées.
- **Les magnitudes** mesurent la luminosité sur une échelle logarithmique. La différence de magnitude entre deux bandes est un **indice de couleur**.
- **Gaia** a mesuré, depuis l'espace, la couleur de plus d'un milliard d'étoiles. Ses magnitudes synthétiques B, V, R (système Johnson-Kron-Cousins) servent de référence. Avec un profil spectral, HelloPhotons intègre directement les **spectres Gaia** à travers les courbes de ta caméra.

### Les maths en œuvre

**Le flux d'une étoile.**

$$F = \sum_{\text{disque}} p_i \;-\; n_{\text{disque}} \times \operatorname{médiane}_{\text{anneau}}$$

**Les gains (équilibrage intégré).** Pour chaque étoile, on calcule R/V et B/V. On prend la médiane de chaque rapport, puis on l'inverse. Le vert sert de référence (gain 1).

Exemple : la médiane des étoiles donne R = 120, V = 100, B = 80. Gains : R × 0,833, V × 1, B × 1,25. Les trois flux de référence valent alors 100.

**L'application, canal par canal.**

$$\text{sortie}_c = (\text{pixel}_c - \text{fond}_c) \times \text{gain}_c + \text{fond\_de\_sortie}$$

On enlève le fond, on corrige le signal, puis on remet un fond commun : le ciel devient neutre.

**Les magnitudes (Gaia).**

$$m_1 - m_2 = -2{,}5\,\log_{10}\frac{F_1}{F_2}$$

Une magnitude de moins = un flux environ 2,512 fois plus fort. Pour chaque étoile appariée, on convertit les magnitudes attendues en rapports de flux. Si le rouge/vert attendu vaut 0,60 et que l'image donne 0,50, le gain rouge estimé est 0,60 / 0,50 = **1,20**. Le gain final est la médiane des écarts logarithmiques, après exclusion des mesures atypiques.

**Avec un profil spectral**, le flux attendu dans une bande est l'intégrale du spectre (converti en photons) par la réponse de la caméra et la transmission du filtre :

$$F_{\text{bande}} = \int S_\lambda \cdot \frac{\lambda}{hc} \cdot R(\lambda)\, T(\lambda)\, d\lambda$$

### Parallèle PHP

Les deux méthodes sont deux stratégies, avec un **repli** si Gaia ne répond pas :

```php
try {
    $gains = $etalonnageGaia->calculerGains($image, $wcs);
} catch (CatalogueInaccessible $e) {
    $gains = $equilibrage->calculerGains($image);   // repli explicite
    $raison = $e->getMessage();                      // affichée à l'utilisateur
}
```

La médiane, utilisée pour chaque rapport de flux, tient en quelques lignes :

```php
function mediane(array $valeurs): float
{
    sort($valeurs);
    $n = count($valeurs);
    return $n % 2 ? $valeurs[intdiv($n, 2)]
                  : ($valeurs[$n / 2 - 1] + $valeurs[$n / 2]) / 2;
}
```

### Pour Arnaud

> Une caméra ne voit pas les couleurs comme l'œil : l'image tire souvent vers une teinte. Pour corriger, il faut une référence. Première méthode : en moyenne, les étoiles sont à peu près blanches, alors on règle le rouge et le bleu pour qu'elles le soient. Seconde méthode, plus précise : le satellite Gaia a mesuré depuis l'espace la vraie couleur d'un très grand nombre d'étoiles. L'appli compare chaque étoile de ta photo à sa mesure Gaia et corrige l'écart. Le fond du ciel est aussi rendu neutre, ni vert ni bleu.

### Évolutions possibles

- **Bibliothèque de profils** caméra et filtre courants, choisis automatiquement d'après l'en-tête.
- Étalonnage Gaia étendu aux filtres anti-pollution à bandes multiples, avec avertissement sur les limites.
- **Étoiles RVB séparées** pour les images en bande étroite (sans présenter des couleurs estimées comme des mesures).
- Hors du but de l'appli : la photométrie absolue scientifique.

---

## 5. Améliorer la netteté (facultative)

### Le concept

L'atmosphère, l'optique et le suivi étalent chaque point lumineux en une petite tache. La **déconvolution** cherche l'image nette qui, une fois étalée par cette tache, redonnerait l'image observée. HelloPhotons mesure la tache sur les étoiles, puis applique la méthode de **Richardson-Lucy** freinée et protégée. Étape facultative, recommandée pour les galaxies. Moteur au choix : HelloPhotons ou BlurXTerminator en mode complet, avec réglages séparés pour les étoiles et pour les détails de l'objet.

### L'intérêt face à AstroWizard

- **Le flou est mesuré, pas supposé** : le diagnostic affiche la largeur des étoiles (FWHM) et le nombre d'étoiles mesurées.
- **Si la mesure est trop incertaine**, l'appli l'explique et propose de passer l'étape.
- **Loupe avant/après** de 50 % à 400 %, avec le même éclaircissement des deux côtés. L'aperçu correspond au résultat **pixel par pixel**.
- **Protections par défaut** contre les anneaux sombres autour des étoiles et contre l'amplification du bruit du fond.
- Deux réglages seulement : la force et la protection des étoiles.

### La science derrière

- **La PSF** (fonction d'étalement du point) décrit la tache que devient une étoile. Les étoiles la montrent directement, puisqu'elles sont ponctuelles à cette échelle.
- **Le profil de Moffat** (1969) décrit bien une étoile réelle : un cœur et des ailes plus étendues qu'une gaussienne.
- **Richardson-Lucy** (Richardson 1972, Lucy 1974) corrige par petites passes multiplicatives. Trop de passes amplifient le bruit et créent des anneaux.
- **La régularisation** est apparentée à Richardson–Lucy avec variation totale ([Dey et al. 2006](https://doi.org/10.1002/jemt.20294), contexte microscopie 3D). HelloPhotons en utilise une variante discrète, avec coefficient adaptatif et protections supplémentaires ; elle ne garantit pas de séparer tout détail réel du bruit.
- La déconvolution se fait sur l'image **linéaire**, là où le modèle « image floue = image nette étalée » est physiquement vrai.

### Les maths en œuvre

**La convolution.** Flouter une ligne avec la tache [0,25 · 0,5 · 0,25] :

```text
ligne nette : 0   0   4   0   0
ligne floue : 0   1   2   1   0
```

Chaque pixel devient la moyenne pondérée de ses voisins. On note $d = u \otimes P$ (image observée = image nette convoluée par la PSF).

**Le profil de Moffat et la FWHM.**

$$I(r) = I_0\left(1 + \frac{r^2}{\alpha^2}\right)^{-\beta}, \qquad \text{FWHM} = 2\alpha\sqrt{2^{1/\beta} - 1}$$

**La boucle de Richardson-Lucy.**

$$u_{k+1} = u_k \cdot \left(\frac{d}{u_k \otimes P} \otimes P^{*}\right)$$

En mots : on floute l'estimation actuelle, on la compare à l'observation (un rapport), on renvoie ce rapport à travers la PSF retournée $P^*$, et on corrige. Là où l'estimation est trop sombre, le rapport dépasse 1 et la remonte.

**Le frein par variation totale : modèle de référence.**

$$u_{k+1} = \frac{u_k}{1 - \lambda\,\operatorname{div}\!\left(\dfrac{\nabla u_k}{|\nabla u_k|}\right)} \cdot \left(\frac{d}{u_k \otimes P} \otimes P^{*}\right)$$

Cette équation continue donne le contexte de RL-TV ; elle n’est pas une transcription exacte du moteur. Celui-ci somme les différences vers les quatre voisins, chacune divisée par `sqrt(différence² + bruit²)`, et borne le coefficient selon le bruit et la luminance. Il atténue aussi la correction fine par seuillage et la pondère par un support spatial. Les [sources et adaptations](REFERENCES-SCIENTIFIQUES.md#déconvolution-et-psf) détaillent ces différences.

**Fourier pour aller vite.** Une convolution devient une simple multiplication dans l'espace des fréquences :

$$f \otimes g = \mathcal{F}^{-1}\big(\mathcal{F}(f)\cdot\mathcal{F}(g)\big)$$

C'est ce qui permet de traiter 26 mégapixels en 2,2 s sur le Mac de test.

**Le calcul actuel V2** (`sharp.deconvolution.v2`, 30/12/2026) utilise six itérations pour toute force positive, puis dose le résultat par rapport à l’original. Son support combine deux différences entre trois lissages successifs de pas 1, 2 et 4. La correction fine est régularisée à chaque tour ; le cœur **et** les ailes des étoiles brillantes sont protégés. À force nulle, les pixels restent intacts sans mesure de PSF. Le rejeu V1 (`sharp.deconvolution`) conserve la force fractionnaire introduite le 18/12 et son ancien support. Voir [LOT-11](lots/LOT-11.md).

### Parallèle PHP

Exemple pédagogique de la boucle Richardson–Lucy non régularisée, avec une annulation possible à chaque tour. Les protections et le dosage du moteur décrit plus haut ne figurent pas dans cet exemple :

```php
for ($tour = 0; $tour < $nbTours; $tour++) {
    $tache->verifierAnnulation();   // lance une exception Annulee si l'utilisateur a cliqué
    $floue      = convoluer($estimation, $psf);
    $rapport    = diviser($observee, $floue);
    $estimation = multiplier($estimation, convoluer($rapport, $psfRetournee));
    $tache->progression(($tour + 1) / $nbTours);
}
```

L'objet `Tache` est passé à tous les traitements longs. Il sert de barre de progression et de bouton d'annulation : une seule responsabilité, « suivre l'exécution ». L'annulation par exception garantit qu'une image à moitié calculée ne remplace jamais l'image de travail.

### Pour Arnaud

> L'air, les lentilles et les petits mouvements du télescope étalent chaque point lumineux en une petite tache. Une étoile devrait être un point : sa tache montre donc exactement comment l'image a été floutée. L'appli mesure cette tache sur plusieurs étoiles. Ensuite, elle cherche pas à pas l'image nette qui, floutée de la même façon, redonnerait ta photo. Si l'on insiste trop, on invente des détails, et des anneaux sombres apparaissent autour des étoiles. C'est pourquoi la force est réglable et la loupe permet de vérifier.

### Évolutions possibles

- **PSF elliptique** (étoiles allongées) puis **PSF variable** dans le champ, à partir d'étoiles réparties.
- **Arrêt adaptatif** des itérations, complété par des mesures de bruit et d'artefacts.
- **Carte de confiance locale** du signal, pour doser la correction région par région.
- Force proposée selon la FWHM, le bruit mesuré et une éventuelle correction optique antérieure.

---

## 6. Réduire le bruit (facultative)

### Le concept

Sur un fond de ciel, des pixels voisins sont tantôt un peu trop clairs, tantôt un peu trop sombres : c'est le **bruit**, ou grain. HelloPhotons le mesure sur plusieurs zones de ciel, sépare l'image en couches de détails de différentes tailles, et atténue dans chaque couche ce qui ressemble au bruit. Trois moteurs au choix : HelloPhotons, NoiseXTerminator ou GraXpert. L'étape agit sur l'image linéaire, mais reste ajustable après l'étirement et la finition.

### L'intérêt face à AstroWizard

- **Une loupe à 100 %** déplaçable, de 50 % à 400 %, avec le même éclaircissement d'écran des deux côtés.
- **L'appli surveille le lissage** : « Grain irrégulier » si le fond est plus lissé que le voisinage des étoiles, « Lissage marqué » si le grain a fortement baissé. Elle propose alors un aperçu plus doux sur la zone mesurée.
- **Chaque moteur garde son aperçu** pendant la session : changer de moteur retrouve son dernier résultat, sans relancer de calcul externe.
- **Revenir en arrière intelligemment** : modifier le débruitage après la finition repart de l'image linéaire et recalcule la suite avec les réglages enregistrés.

### La science derrière

- Le bruit vient surtout du caractère aléatoire de l'arrivée des photons (bruit de photons) et de l'électronique du capteur.
- Un **filament** se reconnaît à une forme qui se prolonge sur plusieurs pixels. Le bruit, lui, change d'un pixel à l'autre. Mais un petit détail faible peut ressembler au grain : d'où la loupe.
- **La transformée en ondelettes « à trous »** (Starck et Murtagh) sépare l'image en couches de tailles croissantes. Chaque couche a son propre niveau de bruit, mesurable.
- La clarté et les écarts de couleur sont traités séparément : le bruit de couleur peut être réduit plus fort sans toucher aux détails.

### Les maths en œuvre

**Mesurer le grain.** Si deux pixels voisins ont un bruit indépendant de même écart-type σ, leur différence a un écart-type σ√2. Et pour une gaussienne, la médiane des valeurs absolues vaut 0,6745 σ. D'où :

$$\widehat{\sigma} \approx \frac{\operatorname{médiane}(|x_i - x_{i+1}|)}{0{,}6745\sqrt{2}}$$

**Séparer les tailles.** On lisse avec le noyau B3-spline $\frac{1}{16}[1, 4, 6, 4, 1]$, en espaçant les coefficients à chaque niveau (d'où le nom « à trous »). Chaque couche de détail est une différence entre deux lissages successifs :

$$w_j = c_{j-1} - c_j, \qquad \text{image} = c_J + \sum_{j=1}^{J} w_j$$

**Le seuillage doux.** Dans chaque couche, on rabote chaque coefficient d'un seuil $t$ adapté au bruit de cette couche :

$$\tilde d = \operatorname{signe}(d)\,\max(|d| - t,\ 0)$$

Exemple avec $t = 2$ sur `[-7, -3, -2, -1, 0, 1, 3, 8]` : on obtient `[-5, -1, 0, 0, 0, 0, 1, 6]`. Mélangé à 50 % avec l'original : `[-6 ; -2 ; -1 ; −0,5 ; 0 ; 0,5 ; 2 ; 7]`.

Dans le moteur, les cinq couches sont mesurées directement sur les références de ciel : `1,4826 × médiane(|détail|)` par zone, composante et couche, puis médiane des mesures. Les seuils de base valent 2,8 fois la mesure en luminance et 3,6 en chroma. La correction est pondérée selon l’échelle, décroît pour les coefficients significatifs et diminue près des structures cohérentes. Les pixels non finis ou atteignant 0,985 dans un canal sont conservés. Ces adaptations HelloPhotons ne reproduisent pas l’estimateur itératif complet de Starck et Murtagh.

**Remonter les creux.** L'étirement transforme les pixels les plus bas du grain en points noirs. Depuis la version 2, un pixel qui descend de plus de deux bruits sous la médiane d'un carré de 9 pixels est remonté à cette limite. Un creux aligné avec ses voisins est mieux conservé, car c'est peut-être un vrai trait sombre. Voir [LOT-10](lots/LOT-10.md) et les [sources](REFERENCES-SCIENTIFIQUES.md#ondelettes-et-débruitage).

### Parallèle PHP

Le seuil doux, appliqué à un coefficient :

```php
function seuilDoux(float $detail, float $seuil): float
{
    $amplitude = max(abs($detail) - $seuil, 0.0);
    return $detail < 0 ? -$amplitude : $amplitude;
}
```

Les aperçus des trois moteurs sont gardés dans un cache indexé par moteur et par réglages, comme une mémoïsation :

```php
$cle = $moteur->id() . ':' . md5(json_encode($reglages));
$apercu = $this->apercus[$cle] ??= $moteur->apercu($image, $reglages);
```

Revenir à un moteur relit le cache : NoiseXTerminator n'est pas relancé si son aperçu existe déjà.

### Pour Arnaud

> Le bruit, c'est le grain de la photo : des pixels voisins un peu trop clairs ou un peu trop sombres, au hasard. Un vrai détail, comme un filament, se prolonge sur plusieurs pixels. Le grain, lui, change d'un pixel à l'autre. L'appli sépare l'image en niveaux de détails, des plus fins aux plus larges. Les détails les plus fins contiennent surtout du grain : elle les atténue fortement. Les niveaux plus larges contiennent les structures : elle y touche peu. La loupe permet de vérifier qu'aucun vrai détail n'a disparu.

### Évolutions possibles

- **Modèle de bruit corrélé**, plus fidèle aux images empilées et interpolées.
- **Transformation stabilisant la variance** (type Anscombe) pour mieux traiter le bruit de photons dans les zones faibles.
- **Moteur natif à réseau de neurones**, entraîné sur nos propres données.
- Sauvegarde des aperçus de moteurs dans le projet (pour l'instant, mémoire de session uniquement, à la demande).

---

# Phase 2 · Révéler l'objet (image étirée)

## 7. Étirer (GHS automatique)

### Le concept

L'image linéaire est **exacte, mais invisible** : tout l'intéressant tient dans le premier pour cent de luminosité. L'**étirement** applique une courbe à chaque pixel pour écarter les nuances sombres sans brûler les zones claires. HelloPhotons utilise le **GHS** (Generalized Hyperbolic Stretch) et règle ses paramètres automatiquement en lisant l'histogramme. Les réglages (force D, point de symétrie SP, forme b, protections LP et HP) restent visibles en options avancées, avec des noms en français.

### L'intérêt face à AstroWizard

- **Un seul clic pour un bon point de départ**, adapté au type d'objet (le cœur des galaxies est protégé).
- **L'histogramme est montré avant et après**, en échelle logarithmique, avec un repère de pente en pointillés pour examiner sa forme. Ce repère ne pilote pas le réglage automatique.
- **La main reste à l'utilisateur** : modifier un réglage compare l'étirement automatique à l'étirement personnalisé, calculé sur la même image de départ.
- **Fond neutre** : chaque canal reçoit son propre point noir, pour qu'une petite dominante ne devienne pas un ciel vert.
- **Repartir avant l'étirement** reste possible après confirmation, sans perdre l'identification.

### La science derrière

- **La sensibilité de l'œil** est à peu près logarithmique : il perçoit des rapports, pas des différences. Une image linéaire paraît donc presque noire.
- **Le GHS** a été proposé par Dave Payne, puis développé avec Mike Cranfield. [Historique officiel](https://ghsastro.co.uk/information/). C'est une famille de courbes dont on choisit **où** l'éclaircissement est le plus fort (SP) et **à quel point** il est concentré (b).
- **Le réglage automatique HelloPhotons** s’inspire du [tutoriel GHS de David Payne](https://siril.org/fr/tutorials/ghs/) : une médiane et une dispersion mesurées placent SP ; la dichotomie cherche la force qui amène le niveau mesuré à une cible choisie selon l’objet. Le moteur ne teste ni la droiture d’une pente d’histogramme ni l’absence de second pic. Les équations proviennent de la documentation publique, pas du code d’un script existant. Voir [LOT-03](lots/LOT-03.md).

### Les maths en œuvre

**La force.** $D = e^{\text{force}} - 1$. Force 0 → D = 0 (rien). Force 2 → D ≈ 6,39.

**La courbe de base**, pour b > 0 :

$$T(x) = 1 - (1 + b\,D\,x)^{-1/b}$$

Pour b = 1 (« harmonique ») : $T(x) = 1 - \dfrac{1}{1 + D\,x}$. D'autres b donnent un logarithme (b = −1) ou une exponentielle (b = 0) : c'est le « généralisé ».

| x (avant) | T(x) | T(x)/T(1) (après) |
|---|---|---|
| 0,01 | 0,060 | **0,069** |
| 0,1 | 0,390 | **0,451** |
| 0,5 | 0,762 | **0,881** |
| 1 | 0,865 | **1** |

Le fond (0,01) devient 7 fois plus clair. Le cœur (0,5) gagne à peine.

**Le point de symétrie.** À droite de SP : $T(x - SP)$. À gauche : $-T(SP - x)$, la même courbe retournée.

**Les protections.** Sous LP et au-dessus de HP, la courbe devient une droite de même pente au raccord : pas de cassure.

**La normalisation et le point noir.**

$$x' = \frac{x - \text{noir}}{1 - \text{noir}}, \qquad \text{résultat} = \frac{T(x') - T(0)}{T(1) - T(0)}$$

Le point noir automatique vaut $\min(\text{centile}_{0,1\%},\ \max(0,\ m - 2{,}8\,\sigma))$.

Après le débruitage HelloPhotons, la médiane $m$ et le bruit $\sigma$ se mesurent sur une **image témoin**, moins nettoyée. Sinon, un ciel plus propre a un $\sigma$ plus petit, le point noir remonte et l'image durcit.

**La recherche de D par dichotomie.** La courbe monte toujours quand la force monte. On coupe l'intervalle en deux 60 fois, comme au jeu « plus grand, plus petit », jusqu'à ce que le fond atteigne sa cible (0,18 galaxie, 0,22 nébuleuse, 0,15 amas). Après 60 tours, la précision vaut 12 / 2⁶⁰.

**L'aperçu en direct** calcule la courbe sur 65 536 points (une table de correspondance), au lieu de recalculer 24 millions de pixels à chaque mouvement de curseur.

### Parallèle PHP

La recherche de la force, par dichotomie :

```php
function trouverForce(callable $courbe, float $fond, float $cible): float
{
    [$bas, $haut] = [0.0, 12.0];
    for ($i = 0; $i < 60; $i++) {
        $milieu = ($bas + $haut) / 2;
        if ($courbe($milieu, $fond) < $cible) { $bas = $milieu; } else { $haut = $milieu; }
    }
    return ($bas + $haut) / 2;
}
```

La courbe est un **objet valeur immuable** : `new CourbeGhs(force: 2.0, b: 10, sp: 0.01)`. Pour l'aperçu, on la précalcule une seule fois sur 65 536 points :

```php
$table = [];
for ($i = 0; $i < 65536; $i++) {
    $table[$i] = $courbe->appliquer($i / 65535);
}
// ensuite, pour chaque pixel : $table[(int) round($pixel * 65535)]
```

On paie le calcul une fois, puis chaque pixel ne coûte qu'une lecture de tableau.

### Pour Arnaud

> Après l'empilement, l'image est juste mais très sombre : presque tout ce qui est intéressant reste dans les ombres. L'étirement éclaircit énormément les zones sombres et très peu les zones claires. On voit alors la nébuleuse, sans que le cœur de la galaxie ou les étoiles deviennent des taches blanches. L'appli règle cet éclaircissement toute seule. Elle regarde comment les pixels se répartissent entre sombre et clair, et cherche une répartition régulière. Tu peux ensuite ajuster à la main.

### Évolutions possibles

- **Passes multiples guidées** avec contrôle automatique du « second pic ».
- **Étirement par canal** étendu aux cas bi-bande difficiles.
- Ajustements de type HDR pour les cœurs très brillants (M42, M31), en plus de la protection HP.
- Approximation plus fine de l'aperçu 16 bits sur les FITS très sombres (le calcul appliqué reste en flottants).

---

## 7 bis. Luminosité du ciel et excès de vert

### Le concept

Deux ajustements complètent l'étirement.

- **Luminosité du ciel** : un curseur direct, avec une proposition mesurée, pour assombrir le fond après le GHS sans couper de nuances.
- **Réduire l'excès de vert** : une correction suggérée seulement si une dominante verte diffuse est mesurée sur plusieurs zones de ciel fiables, en couleur naturelle.

### L'intérêt face à AstroWizard

- **Un réglage, un mot clair** : « Luminosité du ciel », aperçu immédiat, désactivable (« Sans ajustement du ciel »).
- **Les niveaux au-dessus de 75 % sont conservés**, et le nombre de pixels noirs ne change pas.
- **Suggestion, jamais imposition** : l'excès de vert est proposé près de l'image, appliqué seulement après validation. En bande étroite, il reste disponible sur demande, car le vert peut faire partie du rendu voulu.
- **Les anciennes recettes** sans ce réglage gardent exactement leur rendu.

### La science derrière

- Après étirement, un ciel trop clair écrase le contraste de l'objet. Mais le « bon » niveau de ciel est un **choix esthétique**, pas une mesure physique. HelloPhotons le dit.
- Dans la nature, très peu d'objets du ciel profond sont dominés par le vert pur. Une dominante verte diffuse vient généralement du capteur (deux fois plus de pixels verts dans une matrice de Bayer) ou d'un équilibrage imparfait.

### Les maths en œuvre

**La mesure du ciel.** On garde les cases valides et peu texturées, entre les **20e et 40e centiles** de luminosité. Cela écarte les bordures très sombres et les zones où l'objet domine.

**La cible proposée** : 12 % pour une galaxie, 14 % pour une nébuleuse ou un objet inconnu, 10 % pour un amas. Jamais d'éclaircissement d'un ciel déjà plus sombre. Une **courbe monotone commune** aux trois canaux ramène le ciel mesuré à la cible, sans nouveau seuil noir.

Exemple réel (dirty-helene) : ciel estimé 19,12 % → cible 14 % ; médianes globales d'environ 22 % → 16,86 %.

**L'excès de vert**, à luminance constante :

$$e = k \cdot \max\big(0,\ V - \max(R, B)\big), \qquad L = 0{,}7152\,e$$

$$(R', V', B') = (R + L,\ V - e + L,\ B + L)$$

Avec la luminance Rec. 709 $Y = 0{,}2126R + 0{,}7152V + 0{,}0722B$, la variation vaut $L - 0{,}7152\,e = 0$ : le pixel perd sa teinte verte sans s'assombrir.

La suggestion n'apparaît que si l'excès touche au moins trois quarts du champ et deux tiers des mesures de fond retenues.

### Parallèle PHP

La réduction du vert, pixel par pixel :

```php
function reduireVert(float $r, float $v, float $b, float $intensite): array
{
    $exces   = max(0.0, $v - max($r, $b)) * $intensite;
    $lumiere = 0.7152 * $exces;   // rendue aux trois canaux pour garder la luminosité
    return [$r + $lumiere, $v - $exces + $lumiere, $b + $lumiere];
}
```

La détection, elle, ne modifie rien : elle renvoie un `Conseil`. L'interface `Traitement` sépare bien `conseiller()` et `executer()` : une suggestion ne déclenche jamais le traitement d'elle-même.

### Pour Arnaud

> Après l'étirement, le fond du ciel peut rester un peu trop gris. Le curseur « Luminosité du ciel » l'assombrit sans toucher aux parties claires de l'objet. L'appli propose un niveau selon le type d'objet ; c'est un choix de goût, pas une mesure. Il arrive aussi que l'image entière tire vers le vert, souvent à cause du capteur. L'appli le signale seulement si ce vert est présent un peu partout dans le ciel. Elle propose de le retirer sans assombrir l'image, et attend ton accord.

### Évolutions possibles

- Mesure du ciel plus robuste quand une nébuleuse couvre tout le champ.
- Proposition de niveau de ciel apprise sur les choix de l'utilisateur, toujours désactivable.
- Validation de la suggestion de vert sur davantage d'images réelles.

---

## 8. Séparer les étoiles (option)

### Le concept

Les étoiles et la nébuleuse n'ont pas besoin des mêmes traitements : pousser le contraste du gaz fait gonfler les étoiles. Cette étape facultative sépare l'image en deux calques, **l'objet sans étoiles** et **les étoiles seules**. L'étape 9 travaille l'objet seul, l'étape 10 remet les étoiles avec un dosage. Moteurs : StarXTerminator ou StarNet (après acceptation de sa licence). Ignorée par défaut pour les amas, puisque les étoiles y sont l'objet.

### L'intérêt face à AstroWizard

- **Vraiment facultative** : certains astrophotographes refusent la séparation, et c'est respecté. Si elle est passée, l'étape 9 travaille l'image entière.
- **Deux onglets clairs** : « Sans étoiles » et « Étoiles seules », pour vérifier la qualité autour des halos.
- **Aucune perte** : recomposer sans rien changer redonne l'image d'origine, à l'arrondi près.
- La partie « Remettre les étoiles » de l'étape 10 n'apparaît que si la séparation a eu lieu.

### La science derrière

- Séparer une étoile du gaz derrière elle est un problème mal posé : il faut **deviner** ce qu'il y a sous l'étoile. Les outils actuels utilisent des **réseaux de neurones** entraînés à reconnaître et effacer les étoiles, puis à reconstituer le fond.
- Les zones délicates : les halos lumineux des étoiles brillantes et les petits nœuds de nébuleuse qui ressemblent à des étoiles.

### Les maths en œuvre

**La couche d'étoiles** est un résidu signé, pour chaque pixel et chaque canal :

$$\text{étoiles} = \text{image} - \text{objet\_sans\_étoiles}$$

Le résidu peut être légèrement négatif (là où le moteur a « inventé » un peu de fond). HelloPhotons le conserve signé, sans l'écrêter, pour garantir la recomposition exacte.

Exemple : pixel à 0,6 dans l'image et 0,5 dans l'objet seul → couche d'étoiles = **0,1**.

### Parallèle PHP

Après la séparation, le projet tient deux calques. En objet :

```php
final class ImageSeparee
{
    public function __construct(
        public readonly Image $objet,     // travaillé à l'étape 9
        public readonly Image $etoiles,   // résidu signé, mis de côté
    ) {}

    public function recomposer(float $quantite): Image
    {
        return $this->objet->ajouter($this->etoiles->multiplier($quantite));
    }
}
```

C'est de la **composition** : `ImageSeparee` réunit deux images et une règle pour les recoller. Recomposer à 100 % sans aucun traitement redonne l'image de départ.

### Pour Arnaud

> La nébuleuse et les étoiles n'ont pas besoin du même traitement. Quand on renforce le contraste de la nébuleuse, les étoiles grossissent et envahissent l'image. On les place donc dans une image à part, grâce à un logiciel spécialisé. Ce logiciel doit deviner ce qu'il y avait derrière chaque étoile. On travaille ensuite la nébuleuse seule. À la fin, on remet les étoiles, en choisissant leur quantité et leur taille. Sans aucun réglage, on retrouve exactement l'image de départ.

### Évolutions possibles

- **Moteur natif** de séparation (notre propre réseau de neurones), après la V1.
- **Essai de séparation avant l'étirement** (branches objet et étoiles traitées séparément dès le GHS), à valider par mesure avant adoption.
- Finition propre aux étoiles : luminosité et saturation sur leur seule branche.

---

## 9. Sublimer l'objet

### Le concept

Une fois étirée, l'image révèle l'objet. L'étape **Sublimer** renforce ce qui fait sa beauté : le **contraste local** des filaments et des bras, la **saturation** des couleurs, une **courbe de luminosité**, et en bande étroite des **palettes** (HOO, SHO). Tout est dosé par des masques qui protègent le fond du ciel et les étoiles.

### L'intérêt face à AstroWizard

- **Une proposition adaptée à l'objet**, puis des curseurs simples : contraste et saturation.
- **Pour aller plus loin**, des profils selon la clarté, la saturation par teinte (six courbes) et des histogrammes qui montrent où se trouvent les pixels concernés.
- **Le comparateur s'ouvre avec la bonne référence** : l'image étirée à gauche, la finition proposée à droite.
- **Un bouton rétablit tous les réglages proposés** pour l'objet.
- **Des garde-fous honnêtes** : le SHO exige trois bandes identifiées ; une image OSC n'a pas accès aux palettes à bande étroite.
- « Comprendre la finition » explique l'effet de chaque réglage dans le panneau.

### La science derrière

- **Les ondelettes « à trous »** séparent l'image en échelles, comme un égaliseur audio sépare graves, médiums et aigus. On renforce surtout les échelles intermédiaires, celles des filaments.
- **Oklab** (Björn Ottosson, 2020) est un espace de couleur perceptuellement uniforme. Il sépare la clarté L de la couleur (a, b). On peut augmenter la saturation **sans changer la teinte** ni la clarté perçue.
- **L'interpolation de Fritsch et Carlson** (1980) relie les points d'une courbe sans jamais la faire redescendre : un ton plus clair reste plus clair.
- **Les palettes** : en HOO, l'hydrogène donne le rouge, l'oxygène le vert et le bleu. En SHO (palette « Hubble »), soufre en rouge, hydrogène en vert, oxygène en bleu.

### Les maths en œuvre

**Les couches de détail.** Avec le lissage à trous :

$$\text{image} = c_J + \sum_j w_j$$

On pondère les couches moyennes selon la taille de l'objet, et on limite les corrections fortes pour éviter les halos :

$$\Delta = \text{masque} \times \text{gain} \times \frac{w}{1 + 8\,|w|}$$

Exemple : fond lisse 0,40, couche intermédiaire 0,06, couche fine −0,01. Le pixel vaut 0,45. En doublant la couche intermédiaire (avant masque et limitation) : 0,40 + 2 × 0,06 − 0,01 = **0,51**.

**La saturation dans Oklab.**

$$C = \sqrt{a^2 + b^2}, \qquad h = \operatorname{atan2}(b, a)$$

On multiplie a et b par le même facteur : la chroma C change, la teinte h ne bouge pas.

$$C' = C \times (1 + \text{masque} \times \text{gain})$$

Si la couleur sort de la gamme affichable, on réduit le facteur jusqu'à revenir dans la gamme.

**Le masque** vaut 0 sur le fond et sur le cœur des étoiles, 1 sur l'objet, avec des transitions progressives. La protection des cœurs saturés s'appuie sur les pixels **pleine résolution**, même dans l'aperçu.

### Parallèle PHP

La finition enchaîne de petites transformations, chacune dosée par un masque, comme un pipeline de fonctions :

```php
$etapes = [
    fn (Pixel $p) => $contrasteLocal->appliquer($p),
    fn (Pixel $p) => $saturation->appliquer($p),
    fn (Pixel $p) => $courbe->appliquer($p),
];

foreach ($etapes as $etape) {
    $pixel = $pixel->melanger($etape($pixel), $masque[$i]);   // 0 = intact, 1 = corrigé
}
```

Une couleur Oklab est un objet valeur à trois propriétés `l`, `a`, `b`. Saturer revient à appeler `$couleur->avecChroma($chroma * $facteur)`, qui renvoie une nouvelle couleur de même teinte.

### Pour Arnaud

> C'est l'étape qui met l'objet en valeur. L'appli renforce les détails de taille moyenne, comme les filaments d'une nébuleuse ou les bras d'une galaxie. Elle rend aussi les couleurs plus intenses, sans changer leur nature : un rouge reste rouge, il devient seulement plus vif. Ces effets portent sur l'objet. Le fond du ciel et le cœur des étoiles sont protégés, un peu comme avec du ruban de masquage en peinture.

### Évolutions possibles

Ces pistes viennent du [plan de finition après étirement](PLAN-FINITION-POST-ETIREMENT.md) et de l'[audit narrowband](NARROWBAND-POST-ETIREMENT.md). Elles ne sont pas encore validées pour implémentation.

- **Masques distincts** : ciel à préserver, structures crédibles mesurées à plusieurs échelles, couleurs crédibles.
- **Contraste adapté** : filaments et grandes structures dosés séparément, limites contre les liserés sombres.
- **Module couleur HOO** conservant la clarté, avec confiance par bande et par échelle. Sans jamais présenter un rendu HOO or et bleu comme un vrai SHO.
- Mélanges entre émissions et import de nouvelles bandes (reportés pour l'instant).

---

## 10. Finaliser et exporter

### Le concept

La dernière étape rassemble tout ce qui touche à l'image finale :

- **Remettre les étoiles** (si elles ont été séparées), avec la quantité et la taille ;
- **Annoter** les objets du champ (galaxies, nébuleuses, amas, étoiles nommées), si l'astrométrie a réussi ;
- **Signer** l'image (nom, date, matériel) ;
- **Exporter** en PNG, JPEG, TIFF 16 bits, FITS ou XISF 32 bits, avec la **recette** qui permet de tout refaire.

### L'intérêt face à AstroWizard

- **L'aperçu est l'export** : les étoiles, annotations et signature sont calculés avec les mêmes paramètres, et l'image exportée est identique à l'aperçu.
- **Image propre et image annotée**, au choix ou les deux. Les annotations sont des calques : l'image reste propre tant qu'on n'exporte pas.
- **Un nom survolé ouvre la fiche du mini-wiki** de l'objet quand elle existe.
- **Reproductibilité** : le projet rouvert redonne le même PNG, octet par octet (vérifié sur plusieurs variantes de dirty-helene).
- **Ouverture vers les autres logiciels** : le XISF s'ouvre dans PixInsight, les mots-clés FITS et la solution WCS sont conservés.

### La science derrière

- **La recomposition des étoiles** reprend la couche signée de l'étape 8.
- **La réduction des étoiles** utilise une **érosion morphologique** : chaque pixel prend la valeur la plus faible de son voisinage, ce qui rogne le bord des étoiles.
- **Les annotations** projettent les objets du catalogue **OpenNGC** et les étoiles nommées de **HYG** sur l'image, grâce à la projection TAN de l'étape 1 bis.
- **Le passage en 8 bits** range chaque valeur dans l'une des 256 nuances. Un **tramage** léger évite les bandes visibles dans les dégradés du ciel.

### Les maths en œuvre

**La recomposition.**

$$\text{final} = \text{objet} + q \times \text{étoiles}$$

Exemple : objet 0,5, couche d'étoiles 0,1, quantité 50 % → 0,5 + 0,05 = **0,55**.

**L'érosion, dosée.**

$$\text{étoiles}' = (1 - s)\times\text{étoiles} + s \times \min_{\text{voisinage}}(\text{étoiles})$$

**Une ellipse projetée.** Le catalogue donne les deux axes et l'angle. On projette des points le long du contour, puis on les relie dans l'image. Exemple : à 1,05″/px, un objet à 0,1° du centre est à 360″ / 1,05 ≈ **343 pixels**.

**Le tramage.** On ajoute un nombre aléatoire $t \in [0, 1[$ avant de garder la partie entière :

$$n = \lfloor 255\,x + t \rfloor$$

Pour 127,3 : 70 % des pixels donnent 127, 30 % donnent 128. Moyenne : 0,7 × 127 + 0,3 × 128 = **127,3**. La luminosité moyenne est exacte, et l'œil voit un dégradé régulier au lieu d'une marche.

| Format | Nuances par canal | Usage |
|---|---|---|
| PNG, JPEG | 256 | partager, écran, web |
| TIFF 16 bits | 65 536 | imprimer, retravailler |
| FITS, XISF 32 bits | des milliards | archive, autre logiciel astro |

### Parallèle PHP

Chaque format est une classe qui respecte la même interface :

```php
interface Exporteur
{
    public function extension(): string;
    public function ecrire(Image $img, string $chemin, Recette $recette): void;
}

final class ExporteurPng implements Exporteur { /* 8 bits, tramage */ }
final class ExporteurTiff16 implements Exporteur { /* 16 bits, arrondi */ }
final class ExporteurXisf implements Exporteur { /* 32 bits flottants */ }
```

Le tramage d'une valeur, en une ligne :

```php
$octet = (int) floor($valeur * 255 + mt_rand() / mt_getrandmax());
```

Annotations et signature sont des calques posés au moment de l'export. L'image de travail n'est jamais modifiée, comme un gabarit qui affiche des données sans les changer.

### Pour Arnaud

> C'est la dernière étape avant de partager. Si les étoiles ont été retirées, on les remet, en dosant leur quantité et leur taille. Tu peux ajouter le nom des objets sur l'image et ta signature dans un coin. Enfin, l'appli enregistre l'image dans le format choisi. Pour le web, elle doit ramener des milliards de nuances à 256. Pour éviter des marches visibles dans les dégradés du ciel, elle mélange très légèrement les pixels à chaque frontière. De loin, l'œil ne voit qu'un dégradé régulier.

### Évolutions possibles

- **Export web** redimensionné, **profils couleur** autres que sRGB (Adobe RGB, Display P3), profil ICC intégré.
- **Logo** dans la signature, **grille de coordonnées** sur l'image.
- **Réduction d'étoiles progressive**, adaptée à leur profil, qui protège les ailes, les petites étoiles et les couleurs.
- **Atténuation modérée des halos**, désactivée par défaut jusqu'à validation.
- Recette complète pour toutes les variantes d'export (quantité d'étoiles, annotations, signature), déjà corrigée pour l'outil `default_pipeline`.

---

# Transversal · Le projet et la recette

### Le concept

Chaque traitement appliqué laisse une ligne dans l'**historique** et ses paramètres dans la **recette**. Le **projet** est autonome : il contient des instantanés compressés de l'image, ce qui permet de revenir à une étape, de rouvrir le travail sur une autre machine et de reproduire exactement le résultat. Une sauvegarde de secours protège contre les fermetures inattendues.

### L'intérêt face à AstroWizard

- **L'historique est toujours visible**, du plus récent au plus ancien.
- **Ajuster une étape faite** : tant qu'elle est le dernier traitement, ses réglages restent modifiables et « Appliquer les nouveaux réglages » repart de l'image d'avant.
- **Le parcours unifié** Aperçu → comparer/ajuster → Appliquer → Étape suivante. La coche verte signifie seulement « appliqué », pas « réussi ».
- **Reproductible** : même projet, même PNG.

### La science derrière

La reproductibilité est un principe scientifique : un résultat doit pouvoir être refait à l'identique à partir des mêmes données et de la même méthode. La recette joue le rôle du cahier de laboratoire.

### Parallèle PHP

Chaque traitement appliqué est une **commande** sérialisée : son identifiant et ses réglages. La recette est la liste de ces commandes (valeurs d'exemple) :

```php
$recette = [
    ['id' => 'crop',        'reglages' => ['x' => 12, 'y' => 0]],
    ['id' => 'stretch.ghs', 'reglages' => ['force' => 2.1, 'b' => 10]],
];

foreach ($recette as $commande) {
    $traitement = $registre->get($commande['id']);
    $image = $traitement->executer($image, $commande['reglages'], $tache);
}
```

C'est l'idée de l'**event sourcing** : on ne garde pas seulement l'état final, mais la suite d'événements qui y mène. Le registre (`$registre->get('crop')`) associe un identifiant à sa classe, comme un conteneur de services.

### Pour Arnaud

> Chaque fois que tu appliques un traitement, l'appli note ce qu'elle a fait et avec quels réglages. Cette liste s'appelle la recette. Le projet garde aussi des copies de l'image à certaines étapes. Tu peux donc revenir en arrière sans tout refaire. Tu peux aussi rouvrir ton travail plus tard, même sur un autre ordinateur, et obtenir exactement la même image.

### Évolutions possibles

- **Reprendre une ancienne étape dans une variante**, avec copie préalable et annonce des traitements à refaire.
- Comparer deux variantes côte à côte.
- À plus long terme, **l'empilement** (V2), pour que la recette commence dès les brutes.

---

## Récapitulatif

| Étape | Méthode principale | Référence publique | Moteurs externes |
|---|---|---|---|
| 1. Identifier | Corrélation de Pearson, en-tête FITS | Norme FITS | — |
| 1 bis. Astrométrie | Motifs de 4 étoiles, projection TAN | Lang, Hogg et al. 2010 ; norme WCS | ASTAP (embarqué) |
| 2. Recadrer | Épluchage par bruit, vides et marches | Statistiques robustes (MAD) | — |
| 2 ter. Aberrations | Mesure locale des étoiles | Profils stellaires | BlurXTerminator (Correct Only) |
| 3. Gradient | Moindres carrés, validation croisée | — | GraXpert |
| 4. Couleurs | Photométrie d'ouverture, Gaia DR3 | Photutils, documentation Gaia | — |
| 5. Netteté | Moffat, Richardson-Lucy, variation totale | Moffat 1969 ; Richardson 1972 ; Lucy 1974 ; Dey et al. 2006 | BlurXTerminator |
| 6. Bruit | Ondelettes à trous, seuillage doux | Starck et Murtagh | NoiseXTerminator, GraXpert |
| 7. Étirer | GHS, automatisation HelloPhotons par dichotomie | Documentation GHS ; Payne et Cranfield | — |
| 7 bis. Ciel, vert | Courbe monotone, luminance Rec. 709 | — | — |
| 8. Étoiles | Résidu signé | — | StarXTerminator, StarNet |
| 9. Sublimer | À trous, Oklab, Fritsch-Carlson | Ottosson 2020 ; Fritsch et Carlson 1980 | — |
| 10. Exporter | Recomposition, érosion, tramage, TAN | OpenNGC, HYG | — |

---

## Sources publiques

- GHS — [documentation des équations](https://www.ghsastro.co.uk/doc/tools/GeneralizedHyperbolicStretch/GeneralizedHyperbolicStretch.html) ; idée de Dave Payne, script développé avec Mike Cranfield ([historique](https://ghsastro.co.uk/information/)) ; [tutoriel de David Payne](https://siril.org/fr/tutorials/ghs/).
- Lang, D., Hogg, D. W. et al. (2010) — *Astrometry.net: Blind astrometric calibration of arbitrary astronomical images*.
- Kleijn, H. — documentation d'ASTAP : https://www.hnsky.org/astap.htm
- Greisen, E. W. et Calabretta, M. R. — représentation des coordonnées célestes dans FITS (norme WCS).
- Moffat, A. F. J. (1969) — [profil des images stellaires](https://ui.adsabs.harvard.edu/abs/1969A%26A.....3..455M/abstract). Les critères d’estimation HelloPhotons restent distincts du profil publié.
- [Richardson, W. H. (1972)](https://doi.org/10.1364/JOSA.62.000055) ; [Lucy, L. B. (1974)](https://doi.org/10.1086/111605) — déconvolution itérative.
- [Dey, N. et al. (2006)](https://doi.org/10.1002/jemt.20294) — Richardson-Lucy avec variation totale en microscopie 3D ; contexte de la variante HelloPhotons, pas reproduction exacte.
- Starck, J.-L. et Murtagh, F. (1998) — [Automatic Noise Estimation from the Multiresolution Support](https://doi.org/10.1086/316124).
- Starck, J.-L. et Bobin, J. (2009) — [Astronomical Data Analysis and Sparsity: from Wavelets to Compressed Sensing](https://arxiv.org/abs/0903.3383).
- Photutils, photométrie d'ouverture : https://docs.astropy.org/projects/photutils/en/stable/user_guide/aperture.html
- Gaia DR3, documentation et photométrie synthétique : https://gea.esac.esa.int/archive/documentation/GDR3/index.html
- Ottosson, B. (2020) — Oklab : https://bottosson.github.io/posts/oklab/
- Fritsch, F. N. et Carlson, R. E. (1980) — interpolation cubique monotone : https://doi.org/10.1137/0717021
- RC Astro, manuels publics : https://www.rc-astro.com/blurxterminator-technical-manual/
- GraXpert, documentation publique : https://graxpert.com/
- Norme XISF 1.0 (PixInsight).
- Catalogues OpenNGC et HYG (CC BY-SA 4.0).

Pour aller plus loin sur chaque traitement : les fiches détaillées de `docs/fiches/` (intuition, maths, pseudo-code, code commenté, exercice) et le mini-wiki intégré à l'application.

Les [références scientifiques et adaptations](REFERENCES-SCIENTIFIQUES.md) relient ces sources au code actuel, y compris le drizzle simplifié, l’estimation de type Theil–Sen et les heuristiques internes.
