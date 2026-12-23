//! La fenêtre privée examine une copie linéaire et renvoie uniquement les mesures.
//! Le projet ne fournit jamais le chemin d'un programme, d'une entrée ou d'une sortie.
use crate::{AppState, ProjectView, compute_step, with_project};
use hp_core::{Image, Job, Params, Process};
use hp_process::{dust::Dust, steps::DUST};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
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

fn exchange(program: &Path, image: &Image, input: &Params, job: &Job) -> Result<Params, String> {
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
    hp_io::write_fits(&mut file, image, &[]).map_err(|e| e.to_string())?;
    drop(file);
    fs::write(dir.path().join("input.json"), input.to_string()).map_err(io)?;
    if job.is_cancelled() {
        return Err("annulé".into());
    }
    let mut child = Command::new(program)
        .arg(dir.path())
        .spawn()
        .map_err(|e| format!("Ouverture de ByeByeDonut impossible. {e}"))?;
    let status = loop {
        if job.is_cancelled() {
            let _ = child.kill();
            let _ = child.wait();
            return Err("annulé".into());
        }
        if let Some(status) = child.try_wait().map_err(io)? {
            break status;
        }
        std::thread::sleep(Duration::from_millis(120));
    };
    if !status.success() {
        return Err("La fenêtre ByeByeDonut s’est interrompue. L’image reste intacte.".into());
    }
    let path = dir.path().join("selection.json");
    if !path.exists() {
        return Err("annulé".into());
    }
    let meta = fs::symlink_metadata(&path).map_err(io)?;
    if !meta.is_file() || meta.len() > 8 * 1024 * 1024 {
        return Err("Sélection de poussières invalide.".into());
    }
    serde_json::from_slice(&fs::read(path).map_err(io)?).map_err(|e| e.to_string())
}

pub async fn review(state: &AppState, progress: Channel<f32>) -> Result<ProjectView, String> {
    let program = editor().ok_or("Éditeur ByeByeDonut absent de cette installation.")?;
    let step = DUST.number;
    let (source, ctx, request, current, generation) = with_project(state, |p| {
        if !p.dust_available() {
            return Err("Reviens au recadrage pour examiner les poussières.".into());
        }
        let source = p.source(step);
        if source.image().width().min(source.image().height()) < 180 {
            return Err("ByeByeDonut nécessite une image d’au moins 180 pixels de côté.".into());
        }
        let previous = p.default_params(step, None, &state.registry)?;
        let request = serde_json::json!({"name": p.name, "previous": previous});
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
            return Err("Un calcul est déjà en cours.".into());
        }
        *running = Some(job.clone());
    }
    let worker = job.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let params = exchange(&program, source.image(), &request, &worker)?;
        let began = Instant::now();
        let label = Dust.history_label(source.image(), &params);
        let shown = compute_step(&Dust, step, source.image(), &ctx, &params, &worker).map_err(|e| e.to_string())?;
        Ok::<_, String>((params, label, shown, began.elapsed().as_millis() as u64))
    })
    .await;
    *state.running.lock().expect("verrou") = None;
    if job.is_cancelled() {
        return Err("annulé".into());
    }
    let (params, label, shown, duration) = result.map_err(|e| e.to_string())??;
    let mut guard = state.project.write().expect("verrou");
    let p = guard.as_mut().ok_or("Aucune image ouverte.")?;
    if *state.generation.lock().expect("verrou") != generation
        || !Arc::ptr_eq(&p.current, &current)
        || !p.dust_available()
    {
        return Err("L’image a changé pendant l’examen des poussières.".into());
    }
    p.apply(step, Dust.id(), &label, params, shown, duration);
    Ok(state.record(p))
}
