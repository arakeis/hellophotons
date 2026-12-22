---
rubrique: Traitements
titre: "Comment l'appli lance un traitement"
resume: "Chaque étape demande un conseil, lance son calcul à part et suit sa progression. Le résultat devient l’image courante et s’ajoute à l’historique."
lot: 1
---

# Comment l'appli lance un traitement

## L’idée

### 1. L'intuition

Imagine un atelier avec dix postes de travail, un par étape.
Chaque poste a le même règlement affiché au mur :

1. **Regarde la pièce** et dis si ton travail est utile (recommandé), possible (disponible) ou impossible (indisponible).
2. **Propose tes réglages** habituels.
3. **Fais le travail**, en annonçant régulièrement où tu en es, et arrête-toi si on te le demande.

Le chef d'atelier (l'application) ne sait pas *comment* chaque poste travaille.
Il sait seulement que tous respectent ce règlement. C'est ce qui permet d'ajouter un poste sans rien changer au reste.

### 2. Le visuel

```mermaid
sequenceDiagram
  participant I as Interface
  participant A as Application
  participant T as Traitement (fil séparé)
  I->>A: conseil de l'étape 7 ?
  A-->>I: recommandé · « Image encore linéaire »
  I->>A: lancer l'étape 7 (réglages)
  A->>T: run(image, réglages, suivi)
  loop toutes les 64 lignes
    T-->>I: progression 12 %, 13 %…
  end
  I->>A: (Annuler ?) → suivi.cancel()
  T-->>A: nouvelle image (ou « annulé »)
  A-->>I: projet à jour : tuiles, historique, comparateur
```

### 3. Le principe pas à pas

Ici, pas de maths : c'est de l'organisation de code. Quatre idées suffisent.

**Le contrat (trait `Process`).**
En PHP, tu écrirais une `interface Process` avec quatre méthodes.
En Rust, c'est un `trait`. Chaque traitement est une structure qui l'implémente.

**Le calcul à part (fil séparé).**
Étirer 24 millions de pixels prend une demi-seconde. Si l'interface attendait, la fenêtre gèlerait.
Le calcul part donc dans un autre fil d'exécution. L'interface reste libre.

**Le suivi (`Job`).**
C'est un petit objet partagé entre l'interface et le calcul. Il contient deux choses :
- la progression (un nombre de 0 à 1000) ;
- un drapeau « stop ».

Le calcul appelle `job.step(0.42)` régulièrement. Cet appel fait deux choses : il note la progression, et il répond « arrête-toi » si le drapeau est levé.

**La recette.**
Chaque action terminée (ou passée) devient une ligne : étape, traitement, réglages, heure.
C'est l'historique affiché à gauche. Elle s'enregistre en JSON.

### 4. Pseudo-code

```text
quand l'utilisateur clique sur « Étirer automatiquement » :
    traitement ← registre.pour_étape(7)
    suivi ← nouveau suivi, qui envoie chaque pour-cent à l'interface
    dans un autre fil :
        résultat ← traitement.run(image courante, réglages, suivi)
    si résultat = « annulé » : on ne change rien
    sinon :
        image précédente ← image courante     (pour le comparateur)
        image courante ← résultat
        recette.ajouter(étape 7, « Image étirée », réglages, heure)
        l'interface redessine tuiles, historique et image
```

### 5. Le code commenté

Le contrat, dans `crates/hp-core/src/process.rs` :

```rust
pub trait Process: Send + Sync {          // Send + Sync : utilisable depuis plusieurs fils
    fn id(&self) -> &'static str;         // "stretch.provisoire", écrit dans la recette
    fn done_label(&self) -> &'static str; // « Image étirée (provisoire) », pour l'historique
    fn advise(&self, img: &Image, ctx: &Context) -> Advice;
    fn default_params(&self, img: &Image, ctx: &Context) -> Params;
    fn run(&self, img: &Image, params: &Params, job: &Job) -> Result<Image, ProcessError>;
}
```

Parallèle PHP :

```php
interface Process {
    public function id(): string;
    public function advise(Image $img, Context $ctx): Advice;
    public function run(Image $img, array $params, Job $job): Image; // lève CancelledException
}
```

La boucle de calcul, dans `crates/hp-process/src/provisional_stretch.rs` :

```rust
// par_chunks_mut : découpe l'image en bandes de 64 lignes, traitées en parallèle sur tous les cœurs.
out.plane_mut(c).par_chunks_mut(w * 64).try_for_each(|band| {
    for v in band.iter_mut() {
        *v = curve.apply(*v);            // le calcul lui-même, pixel par pixel
    }
    let n = done.fetch_add(lines, Ordering::Relaxed) + lines;
    job.step(0.05 + 0.95 * n as f32 / rows as f32) // progression… et arrêt si demandé
})?;                                     // le « ? » remonte l'erreur « annulé » tout de suite
```

Le `?` est l'équivalent d'un `throw` qui sort de la fonction : dès que `job.step` répond « annulé », le calcul s'arrête.

## Exercice

### 6. Exercice : un traitement « inverser l'image »

But : écrire un traitement qui transforme chaque valeur `v` en `1 − v` (le noir devient blanc).

1. Crée `crates/hp-process/src/invert.rs` avec une structure `Invert`.
2. Implémente `Process` :
   - `id` : `"invert"` ; `done_label` : `"Image inversée"` ;
   - `advise` : toujours `Level::Available` ;
   - `default_params` : `json!({})` ;
   - `run` : copie l'image, remplace chaque valeur, appelle `job.step` à chaque canal.
3. Écris un test : une image de valeurs 0,2 doit donner des valeurs 0,8.
4. Bonus : enregistre-le à l'étape 9 dans `Registry::new()` et regarde le bouton apparaître dans l'appli.

<details>
<summary>Une solution</summary>

```rust
use hp_core::{Advice, Context, Image, Job, Level, Params, Process, ProcessError};
use serde_json::json;

pub struct Invert;

impl Process for Invert {
    fn id(&self) -> &'static str { "invert" }
    fn done_label(&self) -> &'static str { "Image inversée" }
    fn advise(&self, _: &Image, _: &Context) -> Advice {
        Advice::new(Level::Available, "Inversion possible", "Le noir devient blanc, et l'inverse.")
    }
    fn default_params(&self, _: &Image, _: &Context) -> Params { json!({}) }
    fn run(&self, img: &Image, _: &Params, job: &Job) -> Result<Image, ProcessError> {
        let mut out = img.clone();
        for c in 0..img.channels() {
            for v in out.plane_mut(c) {
                *v = 1.0 - *v;
            }
            job.step((c + 1) as f32 / img.channels() as f32)?;
        }
        Ok(out)
    }
}

#[test]
fn inverts() {
    let img = Image::from_planes(2, 2, 1, vec![0.2; 4]).unwrap();
    let out = Invert.run(&img, &json!({}), &Job::new()).unwrap();
    assert!(out.plane(0).iter().all(|v| (v - 0.8).abs() < 1e-6));
}
```

</details>
