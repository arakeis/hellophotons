//! Une capture ouverte en lecture seule, sans toucher au projet de traitement.
use hp_planetary::video::{Description, SerReader, VideoReader};
use std::fs::File;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::{State, ipc::Response};
use uuid::Uuid;
mod tasks;
pub use tasks::*;

struct Capture {
    id: String,
    reader: Mutex<SerReader<File>>,
    tasks: tasks::Tasks,
}

#[derive(Default)]
pub struct PlanetaryState(Mutex<Option<Arc<Capture>>>);

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Inspection {
    session_id: String,
    name: String,
    description: Description,
    resumed: Option<serde_json::Value>,
}

#[tauri::command]
pub async fn planetary_inspect(
    path: PathBuf,
    resume: Option<PathBuf>,
    state: State<'_, PlanetaryState>,
) -> Result<Inspection, String> {
    let (capture, info) = tauri::async_runtime::spawn_blocking(move || {
        let file = File::open(&path).map_err(|_| "unreadableFrame")?;
        if !file.metadata().is_ok_and(|m| m.is_file()) {
            return Err("unreadableFrame".to_string());
        }
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let tasks = tasks::Tasks::new(&file, &path).map_err(|_| "unreadableFrame")?;
        let reader = SerReader::open(file).map_err(|e| e.to_string())?;
        let info = Inspection {
            session_id: Uuid::new_v4().to_string(),
            name,
            resumed: resume
                .as_deref()
                .map(|p| tasks::session::resume(p, &tasks, reader.description()))
                .transpose()?,
            description: reader.description().clone(),
        };
        Ok((
            Capture {
                id: info.session_id.clone(),
                reader: Mutex::new(reader),
                tasks,
            },
            info,
        ))
    })
    .await
    .map_err(|_| "unreadableFrame")??;
    if let Some(old) = state
        .0
        .lock()
        .map_err(|_| "unreadableFrame")?
        .replace(Arc::new(capture))
    {
        old.tasks.close();
    }
    Ok(info)
}

impl Capture {
    fn render(&self, index: u32, side: u32, recover: bool, swap: bool, track: bool) -> Result<Vec<u8>, String> {
        let mut reader = self.reader.lock().map_err(|_| "unreadableFrame")?;
        self.tasks.check()?;
        let info = reader.description();
        if info.readable < info.declared && !recover {
            return Err("partialFrames".into());
        }
        let frame = reader.frame(index).map_err(|e| e.to_string())?;
        let mut prefix = frame.utc_ticks.unwrap_or_default().to_le_bytes().to_vec();
        let disk = track
            .then(|| hp_planetary::quality::inspect_disk(&frame, swap))
            .flatten();
        if track {
            for coord in disk.map(|d| [d.x, d.y]).unwrap_or([f32::NAN; 2]) {
                prefix.extend(coord.to_le_bytes());
            }
        }
        let preview = match disk {
            Some(disk) => frame.disk_preview(&disk, swap),
            None => frame.preview(side, swap),
        };
        self.tasks.check()?;
        // Une seule réponse binaire associe l'instant exact à ses pixels.
        encode(prefix, preview.width, preview.height, &preview.rgb)
    }
}

fn encode(mut bytes: Vec<u8>, width: u32, height: u32, rgb: &[u8]) -> Result<Vec<u8>, String> {
    let mut encoder = png::Encoder::new(&mut bytes, width, height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    let mut writer = encoder.write_header().map_err(|_| "unreadableFrame")?;
    writer.write_image_data(rgb).map_err(|_| "unreadableFrame")?;
    writer.finish().map_err(|_| "unreadableFrame")?;
    Ok(bytes)
}

#[tauri::command]
pub async fn planetary_frame(
    session_id: String,
    index: u32,
    side: u32,
    recover: bool,
    swap: bool,
    track: Option<bool>,
    state: State<'_, PlanetaryState>,
) -> Result<Response, String> {
    let capture = state
        .0
        .lock()
        .map_err(|_| "unreadableFrame")?
        .as_ref()
        .filter(|s| s.id == session_id)
        .cloned()
        .ok_or("missingSource")?;
    let data = tauri::async_runtime::spawn_blocking(move || {
        capture.render(index, side, recover, swap, track.unwrap_or(false))
    })
    .await
    .map_err(|_| "unreadableFrame")??;
    Ok(Response::new(data))
}

#[tauri::command]
pub fn planetary_close(session_id: String, state: State<'_, PlanetaryState>) {
    if let Ok(mut slot) = state.0.lock()
        && let Some(old) = slot.take_if(|capture| capture.id == session_id)
    {
        old.tasks.close();
    }
}
