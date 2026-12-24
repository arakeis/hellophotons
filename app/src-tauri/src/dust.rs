//! La fenêtre privée examine une copie linéaire et renvoie uniquement les mesures.
//! Le projet ne fournit jamais le chemin d'un programme, d'une entrée ou d'une sortie.
use crate::{AppState, ProjectView, Shown, compute_step, with_project};
use hp_core::UiMessage;
use hp_core::{Image, Job, Params, Process};
use hp_process::{dust::Dust, steps::DUST};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::ipc::Channel;

// Sous Linux, les ressources du .deb et de l’AppImage sont séparées du binaire.
#[cfg(target_os = "linux")]
pub static RESOURCES: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

pub fn editor() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let relative = if cfg!(target_os = "macos") {
        "ByeByeDonut.app/Contents/MacOS/ByeByeDonut"
    } else if cfg!(windows) {
        "ByeByeDonut/ByeByeDonut.exe"
    } else {
        "ByeByeDonut/ByeByeDonut"
    };
    #[cfg(target_os = "linux")]
    let dir = RESOURCES.get().map_or(dir, |root| root.as_path());
    let path = if cfg!(target_os = "macos") && dir.ends_with("MacOS") {
        dir.parent()?.join("Helpers").join(relative)
    } else {
        dir.join(relative)
    };
    #[cfg(debug_assertions)]
    if !path.is_file() {
        let local = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/hp-dust/dist")
            .join(relative);
        return local.is_file().then_some(local);
    }
    path.is_file().then_some(path)
}

// L'éditeur peut rester ouvert le temps que l'hôte vérifie et applique la sélection.
// En cas d'échec, fermer l'éditeur sans autoriser la demande de partage.
struct PendingEditor {
    dir: tempfile::TempDir,
    child: Child,
}

// Après validation seulement, renvoyer en local les pixels de référence du projet.
// Les rectangles privés ne font jamais partie des paramètres sauvegardés.
fn write_applied(dir: &Path, image: &Image) -> io::Result<()> {
    let path = dir.join("wait-for-apply");
    let meta = fs::symlink_metadata(&path)?;
    if !meta.is_file() || meta.len() > 16384 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let regions: Vec<[usize; 4]> = serde_json::from_slice(&fs::read(path)?)?;
    if regions.is_empty() || regions.len() > 200 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let temp = dir.join("applied.tmp");
    let mut output = io::BufWriter::new(fs::File::create_new(&temp)?);
    let mut total = 0;
    for [x, y, w, h] in regions {
        if !(1..=1024).contains(&w)
            || !(1..=1024).contains(&h)
            || w > image.width().saturating_sub(x)
            || h > image.height().saturating_sub(y)
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        total += w * h * image.channels() * 4;
        if total > 32 * 1024 * 1024 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        for channel in 0..image.channels() {
            for row in y..y + h {
                let start = row * image.width() + x;
                for value in &image.plane(channel)[start..start + w] {
                    output.write_all(&value.to_le_bytes())?;
                }
            }
        }
    }
    output.flush()?;
    drop(output);
    fs::rename(temp, dir.join("applied"))
}

impl PendingEditor {
    fn applied(mut self, shown: Arc<Shown>) {
        // Ne pas faire dépendre le résultat d'une réponse au partage facultatif.
        let _ = std::thread::Builder::new().spawn(move || {
            let ready = write_applied(self.dir.path(), shown.image()).is_ok();
            drop(shown);
            if ready {
                let _ = self.child.wait();
            }
            drop(self);
        });
    }
}

impl Drop for PendingEditor {
    fn drop(&mut self) {
        if !matches!(self.child.try_wait(), Ok(Some(_))) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

fn exchange(
    program: &Path,
    image: &Image,
    input: &Params,
    job: &Job,
) -> Result<(Params, Option<PendingEditor>), UiMessage> {
    let io = |e: std::io::Error| e.to_string();
    let mut builder = tempfile::Builder::new();
    builder.prefix("hp-dust-");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(fs::Permissions::from_mode(0o700));
    }
    let dir = builder.tempdir().map_err(io)?;
    let mut file = fs::File::create_new(dir.path().join("image.fits")).map_err(io)?;
    hp_io::write_fits(&mut file, image, &[]).map_err(UiMessage::from)?;
    drop(file);
    fs::write(dir.path().join("input.json"), input.to_string()).map_err(io)?;
    if job.is_cancelled() {
        return Err(UiMessage::cancelled());
    }
    let mut child = Command::new(program).arg(dir.path()).spawn().map_err(|e| {
        UiMessage::new(
            "error.dust.openEditor",
            format!("Ouverture de ByeByeDonut impossible. {e}"),
        )
        .detail(e)
    })?;
    let path = dir.path().join("selection.json");
    let waiting = dir.path().join("wait-for-apply");
    let pending = loop {
        if job.is_cancelled() {
            let _ = child.kill();
            let _ = child.wait();
            return Err(UiMessage::cancelled());
        }
        if let Some(status) = child.try_wait().map_err(io)? {
            if !status.success() {
                return Err(UiMessage::new(
                    "error.dust.editorStopped",
                    "La fenêtre ByeByeDonut s’est interrompue. L’image reste intacte.",
                ));
            }
            break None;
        }
        if path.exists() && waiting.exists() {
            // Le rendu est en mémoire dans l'éditeur. Ne pas conserver la copie FITS pendant le partage.
            let _ = fs::remove_file(dir.path().join("image.fits"));
            break Some(PendingEditor { dir, child });
        }
        std::thread::sleep(Duration::from_millis(120));
    };
    if !path.exists() {
        return Err(UiMessage::cancelled());
    }
    let meta = fs::symlink_metadata(&path).map_err(io)?;
    if !meta.is_file() || meta.len() > 8 * 1024 * 1024 {
        return Err(UiMessage::new(
            "error.dust.selectionInvalid",
            "Sélection de poussières invalide.",
        ));
    }
    let params = serde_json::from_slice(&fs::read(path).map_err(io)?).map_err(|e| e.to_string())?;
    Ok((params, pending))
}

fn editor_request(name: &str, previous: Params, ui_language: Option<&str>) -> Params {
    let mut request = serde_json::json!({"name": name, "previous": previous, "notifyApplied": true});
    if let Some(language @ ("fr" | "en")) = ui_language {
        request["uiLanguage"] = language.into();
    }
    request
}

pub async fn review(
    state: &AppState,
    progress: Channel<f32>,
    ui_language: Option<&str>,
) -> Result<ProjectView, UiMessage> {
    let program = editor().ok_or(UiMessage::new(
        "error.dust.editorMissing",
        "Éditeur ByeByeDonut absent de cette installation.",
    ))?;
    let step = DUST.number;
    let (source, ctx, request, current, generation) = with_project(state, |p| {
        if !p.dust_available() {
            return Err(UiMessage::new(
                "error.dust.reviewAfterCrop",
                "Reviens au recadrage pour examiner les poussières.",
            ));
        }
        let source = p.source(step);
        if source.image().width().min(source.image().height()) < 180 {
            return Err(UiMessage::new(
                "error.dust.minimumSize",
                "ByeByeDonut nécessite une image d’au moins 180 pixels de côté.",
            ));
        }
        let previous = p.default_params(step, None, &state.registry)?;
        let request = editor_request(&p.name, previous, ui_language);
        Ok((
            source,
            p.ctx.clone(),
            request,
            p.current.clone(),
            *state.generation.lock().expect("verrou"),
        ))
    })?;
    let job = Arc::new(Job::with_progress(move |f| {
        let _ = progress.send(f);
    }));
    {
        let mut running = state.running.lock().expect("verrou");
        if running.is_some() {
            return Err(UiMessage::new("error.operation.busy", "Un calcul est déjà en cours."));
        }
        *running = Some(job.clone());
    }
    let worker = job.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let (params, pending) = exchange(&program, source.image(), &request, &worker)?;
        let began = Instant::now();
        let label = Dust.history_label(source.image(), &params);
        let shown = compute_step(&Dust, step, source.image(), &ctx, &params, &worker).map_err(UiMessage::from)?;
        Ok::<_, UiMessage>((params, label, shown, began.elapsed().as_millis() as u64, pending))
    })
    .await;
    *state.running.lock().expect("verrou") = None;
    if job.is_cancelled() {
        return Err(UiMessage::cancelled());
    }
    let (params, label, shown, duration, pending) = result.map_err(|e| e.to_string())??;
    let mut guard = state.project.write().expect("verrou");
    let p = guard
        .as_mut()
        .ok_or(UiMessage::new("error.project.none", "Aucune image ouverte."))?;
    if *state.generation.lock().expect("verrou") != generation
        || !Arc::ptr_eq(&p.current, &current)
        || !p.dust_available()
    {
        return Err(UiMessage::new(
            "error.dust.sourceChanged",
            "L’image a changé pendant l’examen des poussières.",
        ));
    }
    p.apply(step, Dust.id(), &label, params, shown, duration);
    let applied = p.current.clone();
    let view = state.record(p);
    drop(guard);
    if let Some(editor) = pending {
        editor.applied(applied);
    }
    Ok(view)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn editor_language_is_optional_and_outside_treatment_parameters() {
        let previous = serde_json::json!({"version": 2, "zones": []});
        let legacy = serde_json::json!({"name": "M51", "previous": previous, "notifyApplied": true});
        assert_eq!(editor_request("M51", previous.clone(), None), legacy);
        assert_eq!(editor_request("M51", previous.clone(), Some("en-GB")), legacy);
        for language in ["fr", "en"] {
            let mut request = editor_request("M51", previous.clone(), Some(language));
            assert_eq!(request.as_object_mut().unwrap().remove("uiLanguage").unwrap(), language);
            assert_eq!(request, legacy);
        }
    }

    #[test]
    fn only_requested_pixels_are_returned_in_planar_order() {
        let temp = tempfile::tempdir().unwrap();
        let image = Image::from_planes(8, 8, 3, (0..192).map(|i| i as f32).collect()).unwrap();
        let request = temp.path().join("wait-for-apply");
        fs::write(&request, "[[7,1,2,2]]").unwrap();
        assert!(write_applied(temp.path(), &image).is_err());
        assert!(!temp.path().join("applied").exists());
        fs::remove_file(temp.path().join("applied.tmp")).unwrap();
        fs::write(request, "[[1,2,2,1],[0,0,1,1]]").unwrap();
        write_applied(temp.path(), &image).unwrap();
        let values = [17_f32, 18., 81., 82., 145., 146., 0., 64., 128.];
        assert_eq!(
            fs::read(temp.path().join("applied")).unwrap(),
            values.into_iter().flat_map(f32::to_le_bytes).collect::<Vec<_>>()
        );
    }

    #[test]
    fn editor_receives_confirmation_only_after_application() {
        let temp = tempfile::tempdir().unwrap();
        let program = temp.path().join("editor");
        let received = temp.path().join("editor.received");
        fs::write(
            &program,
            r#"#!/bin/sh
set -eu
cp "$1/image.fits" "$0.input.fits"
echo '[[2,3,7,8]]' > "$1/wait-for-apply"
echo '{"version":2}' > "$1/selection.tmp"
mv "$1/selection.tmp" "$1/selection.json"
for i in 1 2 3 4 5; do
    if test -f "$1/applied"; then
        cp "$1/applied" "$0.received"
        exit 0
    fi
    sleep 1
done
exit 1
"#,
        )
        .unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).unwrap();
        let image = Image::from_planes(180, 180, 1, vec![0.1; 180 * 180]).unwrap();
        let input_fits = temp.path().join("editor.input.fits");
        let start = |language| {
            let request = editor_request("M51", Params::Null, Some(language));
            let (params, pending) = exchange(&program, &image, &request, &Job::new()).unwrap();
            assert_eq!(params["version"], 2);
            let pending = pending.unwrap();
            let received: Params =
                serde_json::from_slice(&fs::read(pending.dir.path().join("input.json")).unwrap()).unwrap();
            assert_eq!(received, request);
            assert!(!pending.dir.path().join("image.fits").exists());
            assert!(!pending.dir.path().join("applied").exists());
            pending
        };
        let cancelled = start("fr");
        let french_fits = fs::read(&input_fits).unwrap();
        let private = cancelled.dir.path().to_owned();
        drop(cancelled);
        assert!(!private.exists());
        let committed = start("en");
        assert_eq!(fs::read(input_fits).unwrap(), french_fits);
        let private = committed.dir.path().to_owned();
        assert!(!received.exists());
        committed.applied(Arc::new(Shown::new(image, true)));
        let until = Instant::now() + Duration::from_secs(6);
        while private.exists() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(40));
        }
        assert_eq!(fs::read(received).unwrap(), 0.1_f32.to_le_bytes().repeat(7 * 8));
        assert!(!private.exists());
    }
}
