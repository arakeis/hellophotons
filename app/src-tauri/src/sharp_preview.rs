use hp_analyze::Frame;
use hp_core::UiMessage;
use hp_core::{Advice, Job};
use hp_preview::{Pyramid, Region, render};
use hp_process::{
    deconvolution::{self, Settings},
    denoise::extract,
};
use serde::Serialize;
use tauri::{State, ipc::Response};

use crate::{AppState, with_project};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preparation {
    #[serde(serialize_with = "crate::native_message::serialize_advice")]
    advice: Advice,
    reliable: bool,
}

#[tauri::command(rename = "prepare_sharp")]
pub async fn prepare_sharp_ipc(
    state: State<'_, AppState>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<Preparation, tauri::ipc::InvokeError> {
    native_messages.reply(prepare_sharp(state).await)
}

async fn prepare_sharp(state: State<'_, AppState>) -> Result<Preparation, UiMessage> {
    let (source, object) = with_project(&state, |p| Ok((p.source(5), p.ctx.object)))?;
    tauri::async_runtime::spawn_blocking(move || {
        let psf = source.psf(&Job::new()).map_err(|error| error.to_string())?;
        Ok(Preparation {
            advice: deconvolution::diagnosis(psf, object),
            reliable: psf.is_some(),
        })
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn render_sharp(
    frame: Frame,
    params: hp_core::Params,
    applied: bool,
    preview: Option<bool>,
    raw: bool,
    out_width: usize,
    out_height: usize,
    state: State<'_, AppState>,
) -> Result<Response, UiMessage> {
    let (source, result) = with_project(&state, |p| {
        let source = p.source(5);
        let result = if applied && p.can_adjust(5) {
            Some(p.current.pyramid.clone())
        } else if params["engine"] == "bxt" && preview == Some(true) {
            let sharp: crate::rc_astro::Sharpen = serde_json::from_value(params.clone()).map_err(|e| e.to_string())?;
            let options: crate::rc_astro::BlurOptions =
                serde_json::from_value(params["optics"].clone()).unwrap_or_default();
            Some(
                p.optics_cli
                    .as_ref()
                    .and_then(|cli| source.optics.lock().expect("verrou").get(cli, Some(sharp), options))
                    .ok_or(UiMessage::new(
                        "error.optics.bxtPreviewRequired",
                        "Lance l’aperçu BlurXTerminator.",
                    ))?,
            )
        } else {
            None
        };
        Ok((source, result))
    })?;
    let image = source.image();
    if frame.width == 0
        || frame.height == 0
        || frame.width > 1536
        || frame.height > 1040
        || out_width == 0
        || out_width > frame.width.min(768)
        || out_height == 0
        || out_height > frame.height.min(520)
        || frame.x.saturating_add(frame.width) > image.width()
        || frame.y.saturating_add(frame.height) > image.height()
    {
        return Err(UiMessage::new(
            "error.preview.invalidLoupeRegion",
            "Zone de loupe invalide.",
        ));
    }
    tauri::async_runtime::spawn_blocking(move || {
        let stretch = if raw { &source.raw } else { &source.stretch };
        let region = Region {
            x: 0.0,
            y: 0.0,
            w: frame.width as f64,
            h: frame.height as f64,
            out_w: out_width,
            out_h: out_height,
        };
        let patch = |img| render(&Pyramid::build(img, 384), stretch, region);
        let mut pixels = patch(extract(source.image(), frame));
        let after = if let Some(result) = result {
            extract(result.full(), frame)
        } else if params["engine"] == "bxt" {
            return Ok(Response::new(pixels));
        } else {
            let params = Settings::parse(&params).map_err(|error| error.to_string())?;
            let job = Job::new();
            let psf = if params.strength == 0 {
                None
            } else {
                source.psf(&job).map_err(|error| error.to_string())?
            };
            deconvolution::apply(source.image(), frame, psf, params, &job).map_err(|error| error.to_string())?
        };
        pixels.extend(patch(after));
        Ok(Response::new(pixels))
    })
    .await
    .map_err(|error| error.to_string())?
}
