---
rubrique: Traitements
titre: "How the app runs a processing step"
resume: "Each step offers advice, runs its calculation separately and reports progress. Its result becomes the current image and is added to the history."
lot: 1
mots: ["process", "thread", "job", "recipe", "cancel"]
---

# How the app runs a processing step

## The idea

### 1. The intuition

Imagine a workshop with ten stations, one per step. Every station follows the same instructions:

1. **Inspect the workpiece** and say whether your work is useful (recommended), possible (available) or impossible (unavailable).
2. **Suggest your usual settings.**
3. **Do the work**, reporting progress regularly and stopping if asked.

The workshop manager (the application) need not know how each station works. Because every station follows the same rules, a new one can join without changing the others.

### 2. Follow the messages

```mermaid
sequenceDiagram
  participant I as Interface
  participant A as Application
  participant T as Processing (separate thread)
  I->>A: advice for step 7?
  A-->>I: recommended · “Image is still linear”
  I->>A: start step 7 (settings)
  A->>T: run(image, settings, job)
  loop every 64 rows
    T-->>I: progress 12%, 13%…
  end
  I->>A: (Cancel?) → job.cancel()
  T-->>A: new image (or “cancelled”)
  A-->>I: updated project, tiles, history and comparison
```

### 3. How it works

There are four ideas behind the code.

**The contract (the Process trait).** In PHP you might write an `interface Process` with four methods. Rust calls this a trait. Each processing operation is a structure that implements the trait.

**A separate thread.** Stretching 24 million pixels takes half a second. Waiting for the calculation would freeze the window. A separate thread does the work so the interface stays responsive.

**Tracking progress (Job).** The interface and the calculation share a small object containing a progress value from 0 to 1000 and a stop flag. The calculation regularly calls `job.step(0.42)`. This records progress and tells the calculation to stop if the flag is set.

**The recipe.** Every completed or skipped action produces a row recording the step, operation, settings and time. This is the history on the left. It is saved as JSON.

### 4. Pseudocode

```text
when the user clicks “Stretch automatically”:
    process ← registry.for_step(7)
    job ← new job that sends each percentage point to the interface
    in another thread:
        result ← process.run(current image, settings, job)
    if result = “cancelled”: keep the current state
    otherwise:
        previous image ← current image      (for the comparison)
        current image ← result
        recipe.add(step 7, “Image stretched”, settings, time)
        redraw tiles, history and image
```

### 5. Annotated code

The contract in `crates/hp-core/src/process.rs`:

```rust
pub trait Process: Send + Sync {          // Send + Sync: usable from several threads
    fn id(&self) -> &'static str;         // "stretch.provisoire", written to the recipe
    fn done_label(&self) -> &'static str; // Completed-action label for the history
    fn advise(&self, img: &Image, ctx: &Context) -> Advice;
    fn default_params(&self, img: &Image, ctx: &Context) -> Params;
    fn run(&self, img: &Image, params: &Params, job: &Job) -> Result<Image, ProcessError>;
}
```

The PHP equivalent:

```php
interface Process {
    public function id(): string;
    public function advise(Image $img, Context $ctx): Advice;
    public function run(Image $img, array $params, Job $job): Image; // throws CancelledException
}
```

Example of a stretch loop:

```rust
// Split the image into bands of 64 rows and process them in parallel across all cores.
out.plane_mut(c).par_chunks_mut(w * 64).try_for_each(|band| {
    for v in band.iter_mut() {
        *v = curve.apply(*v);            // Apply the curve pixel by pixel.
    }
    let n = done.fetch_add(lines, Ordering::Relaxed) + lines;
    job.step(0.05 + 0.95 * n as f32 / rows as f32) // Record progress and stop if requested.
})?;                                     // Propagate the cancellation error immediately.
```

The `?` works like a throw that exits the function. As soon as job.step reports cancellation, processing stops.

## Exercise

### 6. Write an image inversion process

Replace every pixel value v with 1 − v, turning black to white.

1. Create `crates/hp-process/src/invert.rs` containing an Invert structure.
2. Implement Process. Use “invert” for id and “Image inverted” for done_label. Have advise always return Level::Available and default_params return `json!({})`. In run, copy the image, replace each value and call job.step after each channel.
3. Test that an image filled with 0.2 gives an image filled with 0.8.
4. As a bonus, register the process at step 9 in Registry::new() and look for the button in the application.

<details>
<summary>One solution</summary>

```rust
use hp_core::{Advice, Context, Image, Job, Level, Params, Process, ProcessError};
use serde_json::json;

pub struct Invert;

impl Process for Invert {
    fn id(&self) -> &'static str { "invert" }
    fn done_label(&self) -> &'static str { "Image inverted" }
    fn advise(&self, _: &Image, _: &Context) -> Advice {
        Advice::new(Level::Available, "Inversion available", "Black becomes white and white becomes black.")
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
