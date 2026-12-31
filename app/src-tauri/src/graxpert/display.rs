//! Une seule courbe d'écran par couple source/résultat, indépendante du cadrage.
use crate::locks::RecoverMutex;
use std::sync::{Arc, Mutex, Weak};

use hp_core::{
    UiMessage,
    stats::{AutoCurve, ChannelStats},
};
use hp_preview::{DisplayStretch, Pyramid, Region, render};
use tauri::ipc::{Channel, Response};

use crate::project::{DISPLAY_TARGET, Project, Shown};

const MIN_SKY: u8 = 16;

pub(super) fn shared_stretch(stats: [ChannelStats; 2]) -> DisplayStretch {
    let [a, b] = stats.map(|s| AutoCurve::from_stats(&s, DISPLAY_TARGET));
    let curve = (0..=u16::MAX)
        .map(|i| {
            let x = f32::from(i) / f32::from(u16::MAX);
            (a.apply(x) + b.apply(x)) * 0.5
        })
        .collect();
    DisplayStretch::from_curves(&[curve])
}

fn adjustment(source: &Shown, result: &Pyramid, initial: &DisplayStretch) -> Option<DisplayStretch> {
    let channel = source.image().channels() / 2;
    let stats = [source.image(), result.full()].map(|image| ChannelStats::measure(image, 16)[channel]);
    let readable = |curve: &DisplayStretch| stats.iter().all(|s| curve.apply(channel, s.median) >= MIN_SKY);
    if readable(initial) {
        return None;
    }
    let curve = shared_stretch(stats);
    readable(&curve).then_some(curve)
}

// Le cache appartient à la source. Il ne maintient aucun ancien aperçu en mémoire.
struct Cached {
    result: Weak<Pyramid>,
    linked: bool,
    adjusted: Option<Arc<DisplayStretch>>,
}

#[derive(Default)]
pub(crate) struct Cache(Mutex<Option<Cached>>);

pub(crate) struct Pair {
    source: Arc<Shown>,
    result: Arc<Pyramid>,
    linked: bool,
}

impl Pair {
    pub fn new(source: Arc<Shown>, result: Arc<Pyramid>, linked: bool) -> Self {
        Self { source, result, linked }
    }

    pub fn applied(project: &Project, step: u8) -> Option<Self> {
        if !matches!(step, 3 | 6) || !project.can_adjust(step) {
            return None;
        }
        let entry = project.recipe.entries().iter().rev().find(|e| e.step == step)?;
        let linked = Self::linked(step, &entry.process, &entry.params)?;
        let result = if step == 6 {
            project.noise_result().unwrap_or_else(|| project.current.clone())
        } else {
            project.current.clone()
        };
        Some(Self::new(project.source(step), result.pyramid.clone(), linked))
    }

    pub fn linked(step: u8, process: &str, params: &hp_core::Params) -> Option<bool> {
        match (step, process) {
            (3, "gradient.graxpert" | "gradient.graxpert.v2" | super::GRADIENT) => {
                Some(!params["division"].as_bool().unwrap_or(false))
            }
            (6, "denoise.graxpert" | super::DENOISE) => Some(false),
            _ => None,
        }
    }

    fn initial(&self) -> &DisplayStretch {
        self.source.graxpert_display(!self.linked)
    }

    fn adjusted(&self) -> Option<Arc<DisplayStretch>> {
        let mut cache = self.source.graxpert_display_cache.0.acquire();
        let result = Arc::downgrade(&self.result);
        if let Some(hit) = cache.as_ref()
            && hit.linked == self.linked
            && hit.result.ptr_eq(&result)
        {
            return hit.adjusted.clone();
        }
        let adjusted = adjustment(&self.source, &self.result, self.initial()).map(Arc::new);
        *cache = Some(Cached {
            result,
            linked: self.linked,
            adjusted: adjusted.clone(),
        });
        adjusted
    }

    pub fn stretch(&self) -> DisplayStretch {
        self.adjusted().as_deref().unwrap_or_else(|| self.initial()).clone()
    }

    pub async fn render(
        self,
        after: bool,
        raw: bool,
        region: Region,
        notify: Option<Channel<bool>>,
    ) -> Result<Response, UiMessage> {
        tauri::async_runtime::spawn_blocking(move || {
            let adjusted = if raw { None } else { self.adjusted() };
            let curve = if raw {
                &self.source.raw
            } else {
                adjusted.as_deref().unwrap_or_else(|| self.initial())
            };
            let image = if after { &self.result } else { &self.source.pyramid };
            let pixels = render(image, curve, region);
            if let Some(channel) = notify {
                let _ = channel.send(adjusted.is_some());
            }
            Response::new(pixels)
        })
        .await
        .map_err(UiMessage::unknown)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hp_core::Image;

    fn sky(level: f32, channels: usize) -> Image {
        let data = (0..128 * 128 * channels)
            .map(|i| level * (0.95 + (i % 31) as f32 / 300.))
            .collect();
        Image::from_planes(128, 128, channels, data).unwrap()
    }

    #[test]
    fn threshold_is_strict_and_applies_to_either_side() {
        let source = |value| Shown::new(sky(value, 1), true);
        let result = |value| Pyramid::build(sky(value, 1), 1024);
        let initial = DisplayStretch::identity(1);
        let visible = 16. / 255.;
        let dark = 15. / 255.;
        assert!(adjustment(&source(visible), &result(visible), &initial).is_none());
        assert!(adjustment(&source(visible), &result(dark), &initial).is_some());
        assert!(adjustment(&source(dark), &result(visible), &initial).is_some());
    }

    #[test]
    fn one_curve_for_both_sides_only_if_it_rescues_the_sky() {
        for channels in [1, 3] {
            let source = Arc::new(Shown::new(sky(0.2, channels), false));
            let pair = |level| {
                Pair::new(
                    source.clone(),
                    Arc::new(Pyramid::build(sky(level, channels), 1024)),
                    false,
                )
            };
            let normal = pair(0.2);
            assert!(normal.adjusted().is_none());
            let dark = pair(0.02);
            let original = dark.result.full().clone();
            let curve = dark.adjusted().unwrap();
            assert!(Arc::ptr_eq(&curve, &dark.adjusted().unwrap()));
            for c in 0..channels {
                assert!(dark.initial().apply(c, 0.02) < MIN_SKY);
                assert!(curve.apply(c, 0.02) >= MIN_SKY);
                assert!(curve.apply(c, 0.2) > curve.apply(c, 0.02));
            }
            assert!(dark.result.full() == &original);
            assert!(pair(0.).adjusted().is_none());
            assert!(normal.adjusted().is_none());
        }
    }
}
