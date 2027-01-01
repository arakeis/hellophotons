//! Aperçu intégré calculé sur la même source et avec les mêmes paramètres que l’application.
use crate::locks::RecoverMutex;
use crate::{AppState, project::Shown, with_project};
use hp_core::UiMessage;
use hp_core::{Job, ProcessError};
use hp_preview::{Pyramid, Region, render};
use hp_process::color::{self, ColorAnalysis, ColorParams};
use std::sync::Arc;
use tauri::ipc::Response;

pub fn prepare(source: &Shown, settings: &ColorParams) -> Result<(ColorAnalysis, Arc<Pyramid>), ProcessError> {
    let mut cache = source.integrated_color.acquire();
    if let Some((_, report, pyramid)) = cache.as_ref().filter(|(saved, _, _)| saved == settings) {
        return Ok((report.clone(), pyramid.clone()));
    }
    let (image, report) = color::run(source.image(), settings, &Job::new())?;
    let pyramid = Arc::new(Pyramid::build(image, 1024));
    *cache = Some((settings.clone(), report.clone(), pyramid.clone()));
    Ok((report, pyramid))
}

pub async fn preview(
    state: &AppState,
    params: serde_json::Value,
    after: bool,
    raw: bool,
    region: Region,
) -> Result<Response, UiMessage> {
    let (source, settings) = with_project(state, |p| {
        Ok((p.source(4), p.color_settings(&params).map_err(|e| e.to_string())?))
    })?;
    tauri::async_runtime::spawn_blocking(move || {
        let (_, result) = prepare(&source, &settings).map_err(|e| e.to_string())?;
        Ok(Response::new(render(
            if after { &result } else { &source.pyramid },
            source.color_display(after, raw),
            region,
        )))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preview_reuses_source_and_matches_applied_pixels() {
        let source = Shown::new(genfits::generate(128, 128), false);
        let settings = ColorParams::default();
        let (report, preview) = prepare(&source, &settings).unwrap();
        let applied = color::apply(source.image(), &settings, &report, &Job::new()).unwrap();
        assert_eq!(preview.full(), &applied);
        let (_, again) = prepare(&source, &settings).unwrap();
        assert!(Arc::ptr_eq(&preview, &again));
        let other = ColorParams {
            neutralize: false,
            ..settings
        };
        let (_, changed) = prepare(&source, &other).unwrap();
        assert!(!Arc::ptr_eq(&preview, &changed));
    }

    #[test]
    fn color_comparison_keeps_the_previous_screen_appearance() {
        let mut project = crate::project::Project::open("couleur.fits".into(), genfits::generate(128, 128));
        let source = project.current.clone();
        let settings = ColorParams::default();
        let (_, result) = prepare(&source, &settings).unwrap();
        let region = Region {
            x: 0.,
            y: 0.,
            w: 128.,
            h: 128.,
            out_w: 128,
            out_h: 128,
        };
        let preview = render(&result, source.color_display(true, false), region);
        assert!(std::ptr::eq(source.color_display(true, true), &source.raw));
        assert!(std::ptr::eq(source.color_display(false, false), &source.stretch));
        project.apply(
            4,
            "color.balance",
            "Couleurs",
            serde_json::json!({}),
            Shown::with_pyramid(result, source.stretch.clone()),
            0,
        );
        assert_eq!(
            preview,
            render(&project.current.pyramid, &project.current.stretch, region)
        );
        let before = project.previous.as_ref().unwrap();
        assert_eq!(
            render(&source.pyramid, &source.stretch, region),
            render(&before.pyramid, &before.stretch, region)
        );
    }
}
