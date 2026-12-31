//! Calques d'export non destructifs. L'aperçu et les fichiers partagent le même rendu.
use crate::locks::RecoverRwLock;
use hp_core::UiMessage;
use std::sync::Arc;

use font8x8::{BASIC_FONTS, LATIN_FONTS, UnicodeFonts};
use hp_analyze::{field_catalog, wcs::Wcs};
use hp_core::Image;
use hp_preview::{Pyramid, Region, render};
use serde::{Deserialize, Serialize};
use tauri::{State, ipc::Response};

use crate::{AppState, project::Shown, star_layers::Layers, with_project};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub catalog: bool,
    pub galaxies: bool,
    pub clusters: bool,
    pub nebulae: bool,
    pub named_stars: bool,
    pub magnitude: Option<f64>,
    pub marker: Marker,
    pub signature: String,
    pub corner: String,
    pub size: Option<u8>,
    pub opacity: Option<u8>,
    pub clean_copy: bool,
    pub clean_only: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Marker {
    #[default]
    Ellipse,
    Circle,
    Point,
}

impl Options {
    pub fn overlays(&self) -> bool {
        self.catalog || !self.signature.trim().is_empty()
    }

    /// Ce qui est dessiné sur l’image principale. « Image propre » retire tout.
    pub fn drawn(self) -> Self {
        if self.clean_only { Self::default() } else { self }
    }
}

#[derive(Clone)]
pub struct Source {
    pub image: Arc<Shown>,
    pub layers: Option<Layers>,
    pub stars_v2: Option<crate::star_layers::StarFinish>,
    pub wcs: Option<Wcs>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LabelArea {
    name: &'static str,
    x: usize,
    y: usize,
    width: usize,
    height: usize,
}

impl Source {
    pub fn from_project(
        p: &crate::Project,
        stars_v2: Option<crate::star_layers::StarFinish>,
    ) -> Result<Self, UiMessage> {
        if let Some(layers) = &p.star_layers {
            layers.validate_for(p.current.image())?;
        }
        Ok(Self {
            image: p.current.clone(),
            layers: p.star_layers.clone(),
            stars_v2,
            wcs: p.wcs,
        })
    }

    pub fn rasterize(&self, options: &Options, amount: u8, size: u8) -> Image {
        self.render(options, amount, size).0
    }

    fn render(&self, options: &Options, amount: u8, size: u8) -> (Image, Vec<LabelArea>) {
        let mut image = self.layers.as_ref().map_or_else(
            || self.image.image().clone(),
            |layers| {
                layers.finish(
                    self.image.image(),
                    crate::star_layers::Mix {
                        stars_amount: amount,
                        stars_size: size,
                        stars_v2: self.stars_v2,
                    },
                )
            },
        );
        let w = image.width();
        let h = image.height();
        let scale = (w.min(h) / 370).clamp(1, 12);
        let mut areas: Vec<LabelArea> = Vec::new();
        if options.catalog
            && let Some(wcs) = self.wcs
        {
            for label in field_catalog::labels(wcs, w, h)
                .into_iter()
                .filter(|l| {
                    let show = match l.kind {
                        "galaxie" => options.galaxies,
                        "amas" => options.clusters,
                        "étoile" => options.named_stars,
                        _ => options.nebulae,
                    };
                    show && options
                        .magnitude
                        .is_none_or(|limit| l.magnitude.is_some_and(|mag| mag <= limit))
                })
                .take(180)
            {
                let path = outline(wcs, &label, options.marker, scale);
                let [rx, ry] = path.iter().fold([0.0_f64; 2], |[rx, ry], &[x, y]| {
                    [rx.max((x - label.x).abs()), ry.max((y - label.y).abs())]
                });
                let dx = rx.ceil() as usize + 3 * scale;
                let dy = ry.ceil() as usize + 3 * scale;
                let width = label.name.chars().count() * 8 * scale;
                let height = 8 * scale;
                if width >= w || height >= h {
                    continue;
                }
                let x = label.x as usize;
                let y = label.y as usize;
                for (left, top) in [
                    (x + dx, y),
                    (x.saturating_sub(width + dx), y),
                    (x, y + dy),
                    (x, y.saturating_sub(height + dy)),
                    (x.min(w - width - 1), y.min(h - height - 1)),
                ] {
                    let right = left + width;
                    let bottom = top + height;
                    if right >= w
                        || bottom >= h
                        || areas.iter().any(|area| {
                            left < area.x + area.width
                                && right > area.x
                                && top < area.y + area.height
                                && bottom > area.y
                        })
                    {
                        continue;
                    }
                    areas.push(LabelArea {
                        name: label.name,
                        x: left,
                        y: top,
                        width,
                        height,
                    });
                    for segment in path.windows(2) {
                        line(&mut image, segment[0], segment[1], scale);
                    }
                    text(&mut image, label.name, left, top, scale, 0.9);
                    break;
                }
            }
        }
        let signature = options.signature.trim();
        if !signature.is_empty() {
            let scale = ((scale * usize::from(options.size.unwrap_or(100).clamp(25, 200))) / 100).max(1);
            let margin = 4 * scale;
            let fit = w.saturating_sub(2 * margin) / (8 * scale);
            let signature: String = signature
                .chars()
                .filter(|c| !c.is_control())
                .take(fit.min(160))
                .collect();
            let tw = signature.chars().count() * 8 * scale;
            let x = if options.corner.ends_with("left") {
                margin
            } else {
                w.saturating_sub(tw + margin)
            };
            let y = if options.corner.starts_with("top") {
                margin
            } else {
                h.saturating_sub(8 * scale + margin)
            };
            text(
                &mut image,
                &signature,
                x,
                y,
                scale,
                f32::from(options.opacity.unwrap_or(80).min(100)) / 100.0,
            );
        }
        (image, areas)
    }
}

fn outline(wcs: Wcs, label: &field_catalog::Label, marker: Marker, scale: usize) -> Vec<[f64; 2]> {
    let [x, y] = [label.x, label.y];
    let Some([major, mut minor, angle]) = label.axes.filter(|_| marker != Marker::Point) else {
        let r = 2.0 * scale as f64;
        return vec![[x - r, y], [x, y - r], [x + r, y], [x, y + r], [x - r, y]];
    };
    if marker == Marker::Circle {
        minor = major;
    }
    let [ra, dec] = label.sky.map(f64::to_radians);
    let (sin_pa, cos_pa) = angle.to_radians().sin_cos();
    let (sin_dec, cos_dec) = dec.sin_cos();
    (0..=96)
        .filter_map(|step| {
            let (sin, cos) = (std::f64::consts::TAU * f64::from(step) / 96.0).sin_cos();
            let along = (major * cos / 120.0).to_radians();
            let across = (minor * sin / 120.0).to_radians();
            let east = along * sin_pa + across * cos_pa;
            let north = along * cos_pa - across * sin_pa;
            let q = cos_dec - north * sin_dec;
            wcs.sky_to_pixel(
                (ra + east.atan2(q)).to_degrees(),
                (sin_dec + north * cos_dec).atan2(q.hypot(east)).to_degrees(),
            )
        })
        .collect()
}

fn line(image: &mut Image, [x, y]: [f64; 2], [end_x, end_y]: [f64; 2], scale: usize) {
    let steps = ((end_x - x).abs().max((end_y - y).abs()).ceil() as usize).clamp(1, 8192);
    for step in 0..=steps {
        let t = step as f64 / steps as f64;
        let px = (x + t * (end_x - x)).round() as isize;
        let py = (y + t * (end_y - y)).round() as isize;
        if px >= 0 && py >= 0 {
            for offset in 0..(scale / 3).max(1) {
                paint(image, px as usize + offset, py as usize, 0.75, 0.8);
                paint(image, px as usize, py as usize + offset, 0.75, 0.8);
            }
        }
    }
}

fn paint(image: &mut Image, x: usize, y: usize, tint: f32, alpha: f32) {
    if x >= image.width() || y >= image.height() {
        return;
    }
    let i = y * image.width() + x;
    for c in 0..image.channels() {
        let value = &mut image.plane_mut(c)[i];
        *value = tint.mul_add(alpha, *value * (1.0 - alpha));
    }
}

pub(crate) fn text(image: &mut Image, value: &str, x: usize, y: usize, scale: usize, alpha: f32) {
    for (column, ch) in value.chars().enumerate() {
        let Some(glyph) = BASIC_FONTS
            .get(ch)
            .or_else(|| LATIN_FONTS.get(ch))
            .or_else(|| BASIC_FONTS.get('?'))
        else {
            continue;
        };
        for (row, glyph_row) in glyph.into_iter().enumerate() {
            for bit in 0..8 {
                if glyph_row & (1 << bit) == 0 {
                    continue;
                }
                let left = x + (8 * column + bit) * scale;
                let top = y + row * scale;
                for dy in 0..scale {
                    for dx in 0..scale {
                        paint(image, left + dx + 1, top + dy + 1, 0.0, alpha * 0.6);
                        paint(image, left + dx, top + dy, 0.96, alpha);
                    }
                }
            }
        }
    }
}

#[tauri::command(rename = "prepare_finish_preview")]
pub async fn prepare_finish_preview_ipc(
    options: Options,
    stars_amount: u8,
    stars_size: u8,
    stars_v2: Option<crate::star_layers::StarFinish>,
    state: State<'_, AppState>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<Vec<LabelArea>, tauri::ipc::InvokeError> {
    native_messages.reply(prepare_finish_preview(options, stars_amount, stars_size, stars_v2, state).await)
}

async fn prepare_finish_preview(
    options: Options,
    stars_amount: u8,
    stars_size: u8,
    stars_v2: Option<crate::star_layers::StarFinish>,
    state: State<'_, AppState>,
) -> Result<Vec<LabelArea>, UiMessage> {
    use std::sync::atomic::Ordering;
    let ticket = state.finish_revision.fetch_add(1, Ordering::SeqCst) + 1;
    let source = with_project(&state, |p| Source::from_project(p, stars_v2))?;
    let input = source.clone();
    let (preview, areas) = tauri::async_runtime::spawn_blocking(move || {
        let (image, areas) = input.render(&options.drawn(), stars_amount, stars_size);
        (Arc::new(Pyramid::build(image, 1024)), areas)
    })
    .await
    .map_err(|e| e.to_string())?;
    let mut guard = state.project.write_safe();
    let p = guard
        .as_mut()
        .ok_or(UiMessage::new("error.project.none", "Aucune image ouverte."))?;
    if ticket != state.finish_revision.load(Ordering::SeqCst) || !Arc::ptr_eq(&p.current, &source.image) {
        return Err(UiMessage::new(
            "error.preview.sourceChanged",
            "L’image a changé pendant l’aperçu.",
        ));
    }
    p.finish_preview = Some(preview);
    Ok(areas)
}

pub async fn preview(state: &AppState, region: Region) -> Result<Response, UiMessage> {
    let (fresh, source) = with_project(state, |p| Ok((p.finish_preview.clone(), p.current.clone())))?;
    tauri::async_runtime::spawn_blocking(move || {
        Response::new(render(
            fresh.as_deref().unwrap_or(&source.pyramid),
            &source.stretch,
            region,
        ))
    })
    .await
    .map_err(UiMessage::unknown)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projected_ellipse_follows_catalog_angle_and_scale() {
        let wcs = Wcs {
            reference: [80.0, 60.0],
            sky: [35.0, 80.0],
            cd: [[-1.0 / 3600.0, 0.0], [0.0, 2.0 / 3600.0]],
        };
        let label = field_catalog::Label {
            name: "Test",
            kind: "galaxie",
            x: 80.0,
            y: 60.0,
            magnitude: None,
            axes: Some([2.0, 1.0, 90.0]),
            sky: wcs.sky,
        };
        let ellipse = outline(wcs, &label, Marker::Ellipse, 1);
        assert!((ellipse[0][0] - 20.0).abs() < 0.01);
        assert!((ellipse[24][1] - 45.0).abs() < 0.01);
        let circle = outline(wcs, &label, Marker::Circle, 1);
        assert!((circle[24][1] - 30.0).abs() < 0.01);
    }

    #[test]
    fn signature_leaves_working_image_intact() {
        let image = Image::black(90, 40, 1).unwrap();
        let source = Source {
            image: Arc::new(Shown::new(image.clone(), true)),
            layers: None,
            stars_v2: None,
            wcs: None,
        };
        let decorated = source.rasterize(
            &Options {
                signature: "M8".into(),
                ..Options::default()
            },
            100,
            100,
        );
        assert!(decorated.data().iter().any(|&pixel| pixel > 0.6));
        assert_eq!(source.image.image(), &image);
        assert_eq!(source.rasterize(&Options::default(), 100, 100), image);
    }

    #[test]
    fn clean_image_has_no_overlay() {
        let options = Options {
            signature: "M8".into(),
            catalog: true,
            ..Options::default()
        };
        assert_eq!(options.clone().drawn(), options);
        let clean = Options {
            clean_only: true,
            ..options
        };
        assert!(!clean.drawn().overlays());
    }

    #[test]
    fn save_image_uses_the_same_stars_and_annotations_as_the_finish_preview() {
        use crate::{FinishExport, Project, save_image};
        let state = AppState::default();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("image.fits");
        let mut original = Image::black(90, 40, 1).unwrap();
        original.data_mut()[100] = 0.8;
        let object = Image::black(90, 40, 1).unwrap();
        let mut p = Project::open("ciel.fits".into(), object.clone());
        p.star_layers = Some(Layers::new(
            Arc::new(Shown::new(original.clone(), true)),
            p.current.clone(),
        ));
        let settings = FinishExport {
            stars_amount: Some(50),
            annotation: Some(Options {
                signature: "M51".into(),
                ..Default::default()
            }),
            ..Default::default()
        };
        let source = Source::from_project(&p, settings.stars_v2).unwrap();
        let (preview, _) = source.render(settings.annotation.as_ref().unwrap(), 50, 100);
        assert_eq!(preview.data()[100], 0.4);
        assert!(preview.data().iter().filter(|v| **v > 0.).count() > 1);
        *state.project.write_safe() = Some(p);
        tauri::async_runtime::block_on(save_image(path.clone(), Some(settings), &state)).unwrap();
        assert_eq!(hp_io::read_image(&path).unwrap().image, preview);
        tauri::async_runtime::block_on(save_image(path.clone(), None, &state)).unwrap();
        assert_eq!(hp_io::read_image(&path).unwrap().image, original);
        let guard = state.project.read_safe();
        let p = guard.as_ref().unwrap();
        assert_eq!(p.current.image(), &object);
        assert_eq!(p.recipe.entries().len(), 1);
    }

    #[test]
    fn mismatched_layers_cannot_overwrite_an_image() {
        let state = AppState::default();
        let mut p = crate::Project::open("test.fits".into(), Image::black(80, 40, 1).unwrap());
        let frame = Arc::new(Shown::new(Image::black(40, 80, 1).unwrap(), true));
        p.star_layers = Some(Layers::new(frame.clone(), frame));
        *state.project.write_safe() = Some(p);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("image.xisf");
        std::fs::write(&path, b"intact").unwrap();
        assert!(tauri::async_runtime::block_on(crate::save_image(path.clone(), None, &state)).is_err());
        assert_eq!(std::fs::read(path).unwrap(), b"intact");
    }

    #[test]
    #[ignore = "nécessite un FITS de M8 et sa solution ASTAP"]
    fn real_m8_annotation_survives_export() {
        use hp_core::{Context, Job, Process};
        use hp_io::ExportFormat;
        use hp_process::ghs::Ghs;
        use std::{env, fs, path::PathBuf};

        let dir = PathBuf::from(env::var_os("HP_REAL_M8").unwrap());
        let file = hp_io::read_fits(&dir.join("field.fits")).unwrap();
        let wcs = crate::astrometry::read_solution(&fs::read_to_string(dir.join("field.wcs")).unwrap()).unwrap();
        let params = Ghs.default_params(&file.image, &Context::default());
        let image = Ghs.run(&file.image, &params, &Job::new()).unwrap();
        let source = Source {
            image: Arc::new(Shown::new(image.clone(), true)),
            layers: None,
            stars_v2: None,
            wcs: Some(wcs),
        };
        let labels = field_catalog::labels(wcs, image.width(), image.height());
        assert!(labels.iter().any(|label| label.name == "M 8"));
        let (painted, areas) = source.render(
            &Options {
                catalog: true,
                nebulae: true,
                clusters: true,
                signature: "M8 · HelloPhotons".into(),
                ..Options::default()
            },
            100,
            100,
        );
        let clean = source.rasterize(&Options::default(), 100, 100);
        assert_ne!(painted, clean);
        assert_eq!(clean, image);
        let lagoon = areas.iter().find(|area| area.name == "M 8").unwrap();
        assert!(lagoon.x + lagoon.width <= image.width() && lagoon.y + lagoon.height <= image.height());
        assert!(areas.iter().enumerate().all(|(i, a)| areas[i + 1..].iter().all(|b| {
            a.x + a.width <= b.x || b.x + b.width <= a.x || a.y + a.height <= b.y || b.y + b.height <= a.y
        })));
        let temp = tempfile::tempdir().unwrap();
        let base = temp.path().join("m8");
        let mut header = file.header;
        wcs.write_header(&mut header);
        let files = hp_io::export(&base, &painted, &header, &[ExportFormat::Fits, ExportFormat::Png], 95).unwrap();
        assert_eq!(files.len(), 2);
        let exported = hp_io::read_fits(&base.with_extension("fits")).unwrap();
        assert_eq!(exported.image, painted);
        assert_eq!(Wcs::from_header(&exported.header), Some(wcs));
        if let Some(output) = env::var_os("HP_M8_PNG") {
            fs::copy(base.with_extension("png"), output).unwrap();
        }
        if let Some(output) = env::var_os("HP_M8_LABELS") {
            fs::write(output, serde_json::to_vec(&areas).unwrap()).unwrap();
        }
    }
}
