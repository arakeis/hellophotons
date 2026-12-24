//! Réduction du vert résiduel sur une image déjà étirée.

use hp_analyze::sky;
use hp_core::{Advice, Context, Image, Job, Level, Params, Process, ProcessError, stats::median_in_place};
use rayon::prelude::*;
use serde::Deserialize;

pub struct Green;

#[derive(Deserialize)]
struct Settings {
    intensity: u8,
}

impl Process for Green {
    fn id(&self) -> &'static str {
        "stretch.green"
    }
    fn done_label(&self) -> &'static str {
        "Excès de vert réduit"
    }

    fn history_label(&self, _img: &Image, params: &Params) -> String {
        match params["intensity"].as_u64() {
            Some(0) => "Réduction du vert retirée".into(),
            Some(value) => format!("Excès de vert réduit ({value} %)"),
            None => self.done_label().into(),
        }
    }

    fn advise(&self, img: &Image, ctx: &Context) -> Advice {
        if img.channels() != 3 || !ctx.stretched {
            return Advice::localized(
                Level::Unavailable,
                hp_core::UiMessage::new("advice.green.unavailable.title", "Réduction du vert indisponible"),
                hp_core::UiMessage::new(
                    "advice.green.unavailable.sentence",
                    "Ce réglage s’applique aux images couleur étirées.",
                ),
            );
        }
        Advice::localized(
            Level::Available,
            hp_core::UiMessage::new("advice.green.compare.title", "Réduire l’excès de vert"),
            hp_core::UiMessage::new(
                "advice.green.compare.sentence",
                "Compare la correction avec l’image étirée.",
            ),
        )
    }

    fn default_params(&self, _img: &Image, _ctx: &Context) -> Params {
        serde_json::json!({ "intensity": 0 })
    }

    fn run(&self, img: &Image, params: &Params, job: &Job) -> Result<Image, ProcessError> {
        let settings: Settings =
            serde_json::from_value(params.clone()).map_err(|e| ProcessError::BadParams(e.to_string().into()))?;
        if settings.intensity > 100 || img.channels() != 3 {
            return Err(ProcessError::BadParams(hp_core::UiMessage::new(
                "error.green.invalidSettings",
                "image couleur et intensité entre 0 et 100 requises",
            )));
        }
        job.step(0.0)?;
        let mut output = img.clone();
        if settings.intensity != 0 {
            let count = img.plane_len();
            let (r, rest) = output.data_mut().split_at_mut(count);
            let (g, b) = rest.split_at_mut(count);
            let band = img.width() * 16;
            let intensity = f32::from(settings.intensity) / 100.0;
            r.par_chunks_mut(band)
                .zip(g.par_chunks_mut(band))
                .zip(b.par_chunks_mut(band))
                .enumerate()
                .try_for_each(|(i, ((r, g), b))| {
                    job.step((i * band) as f32 / count as f32)?;
                    for ((r, g), b) in r.iter_mut().zip(g).zip(b) {
                        [*r, *g, *b] = reduce([*r, *g, *b], intensity);
                    }
                    Ok::<_, ProcessError>(())
                })?;
        }
        job.step(1.0)?;
        Ok(output)
    }
}

/// Réduit la part de vert au-dessus du plus fort des deux autres canaux.
/// On répartit la luminance retirée pour préserver la luminance Rec.709 du pixel.
pub fn reduce([r, g, b]: [f32; 3], intensity: f32) -> [f32; 3] {
    let excess = (g - r.max(b)).max(0.0) * intensity;
    let light = 0.7152 * excess;
    [r + light, g - excess + light, b + light]
}

pub fn detect(img: &Image, job: &Job) -> Result<bool, ProcessError> {
    if img.channels() != 3 {
        return Ok(false);
    }
    let samples = sky::sample(img, None, &[], &[], job)?;
    let mut luminances: Vec<_> = samples
        .iter()
        .filter(|s| s.accepted)
        .map(|s| luminance(&s.levels))
        .collect();
    if luminances.len() < 24 {
        return Ok(false);
    }
    let dark_limit = median_in_place(&mut luminances);
    let background = samples
        .iter()
        .filter(|s| s.accepted && luminance(&s.levels) <= dark_limit);
    let mut positive = [0; 4];
    let mut valid = [0; 4];
    for s in background {
        let &[r, g, b] = s.levels.as_slice() else { continue };
        let level = luminance(&s.levels);
        if !(0.035..=0.55).contains(&level) {
            continue;
        }
        let x = s.frame.x + s.frame.width / 2;
        let y = s.frame.y + s.frame.height / 2;
        let q = usize::from(x >= img.width() / 2) + 2 * usize::from(y >= img.height() / 2);
        valid[q] += 1;
        if g - r.max(b) >= (0.012_f32).max(0.08 * level) {
            positive[q] += 1;
        }
    }
    // Exige un excès dans au moins trois quarts du champ et sur une majorité du fond.
    let widespread = (0..4)
        .filter(|&q| valid[q] >= 4 && positive[q] * 3 >= valid[q] * 2)
        .count();
    Ok(widespread >= 3 && positive.iter().sum::<usize>() * 3 >= valid.iter().sum::<usize>() * 2)
}

fn luminance(rgb: &[f32]) -> f32 {
    0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene(weight: impl Fn(usize, usize) -> [f32; 3]) -> Image {
        let mut data = Vec::new();
        for c in 0..3 {
            data.extend((0..240 * 160).map(|i| weight(i % 240, i / 240)[c]));
        }
        Image::from_planes(240, 160, 3, data).unwrap()
    }

    #[test]
    fn recommends_a_diffuse_cast_and_ignores_local_green_and_cyan() {
        let widespread = scene(|_, _| [0.20, 0.25, 0.21]);
        let neutral = scene(|_, _| [0.20, 0.20, 0.20]);
        let cyan = scene(|_, _| [0.16, 0.25, 0.25]);
        let local = scene(|x, y| if x < 60 && y < 60 { [0.12, 0.23, 0.11] } else { [0.2; 3] });
        assert!(detect(&widespread, &Job::new()).unwrap());
        for img in [neutral, cyan, local] {
            assert!(!detect(&img, &Job::new()).unwrap());
        }
    }

    #[test]
    fn preserves_luminance_and_cyan_with_exact_zero() {
        let pixel = [0.19, 0.45, 0.25];
        let result = reduce(pixel, 1.0);
        assert_eq!(reduce(pixel, 0.0), pixel);
        assert!((luminance(&pixel) - luminance(&result)).abs() < 1e-6);
        assert!((result[1] - result[2]).abs() < 1e-6);
        assert_eq!(reduce([0.1, 0.45, 0.46], 1.0), [0.1, 0.45, 0.46]);
    }
}
