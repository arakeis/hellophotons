//! Analyse indépendante des curseurs. Une seule source conservée par session,
//! identifiée avec son guide linéaire et son profil d'échelles.
use crate::locks::RecoverMutex;
use crate::project::Shown;
use hp_core::{Job, ProcessError};
use hp_process::boost::{BoostBasis, BoostParams};
use std::sync::{Arc, Mutex, Weak};

struct Entry {
    source: Weak<Shown>,
    guide: Option<Weak<Shown>>,
    wide: bool,
    adaptive: bool,
    basis: Arc<BoostBasis>,
}

#[derive(Default)]
pub struct Cache(Mutex<Option<Entry>>);
impl Cache {
    pub fn basis(
        &self,
        source: &Arc<Shown>,
        guide: Option<&Arc<Shown>>,
        settings: &BoostParams,
        job: &Job,
    ) -> Result<Arc<BoostBasis>, ProcessError> {
        let wide = settings.wide;
        let adaptive = settings.finish_v2.is_some();
        let mut slot = self.0.acquire();
        job.step(0.)?;
        if let Some(e) = slot.as_ref()
            && e.wide == wide
            && e.adaptive == adaptive
            && e.source.ptr_eq(&Arc::downgrade(source))
            && match (&e.guide, guide) {
                (Some(a), Some(b)) => a.ptr_eq(&Arc::downgrade(b)),
                (None, None) => true,
                _ => false,
            }
        {
            return Ok(e.basis.clone());
        }
        *slot = None;
        let basis = Arc::new(if adaptive {
            BoostBasis::adaptive(source.image(), guide.map(|g| g.image()), wide, job)?
        } else {
            BoostBasis::prepare(source.image(), source.image(), wide, 1, job)?
        });
        if source.image().plane_len().saturating_mul(15) <= 512 * 1024 * 1024 {
            *slot = Some(Entry {
                source: Arc::downgrade(source),
                guide: guide.map(Arc::downgrade),
                wide,
                adaptive,
                basis: basis.clone(),
            });
        }
        Ok(basis)
    }
}

/// Reproduire les moyennes 2 × 2 de Pyramid::build après transformation.
/// Seuls les pixels couverts par la vue sont calculés, sans copie de l'image.
pub fn average(i: usize, width: usize, side: usize, pixel: &impl Fn(usize) -> [f32; 3]) -> [f32; 3] {
    if side == 1 {
        return pixel(i);
    }
    let half = side / 2;
    let a = average(i, width, half, pixel);
    let b = average(i + half, width, half, pixel);
    let c = average(i + half * width, width, half, pixel);
    let d = average(i + half * width + half, width, half, pixel);
    std::array::from_fn(|k| 0.25 * (a[k] + b[k] + c[k] + d[k]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::star_layers::{Layers, Mix, StarFinish};
    use hp_core::Image;
    use hp_process::boost::{BoostEdit, FinishV2};

    #[test]
    fn cache_tracks_guide_version_and_source_and_respects_cancellation() {
        let cache = Cache::default();
        let image = || Arc::new(Shown::new(genfits::generate(80, 64), true));
        let input = image();
        let guide = image();
        let job = Job::new();
        let mut settings = BoostParams::default();
        let old = cache.basis(&input, None, &settings, &job).unwrap();
        settings.finish_v2 = Some(FinishV2::default());
        let adaptive = cache.basis(&input, None, &settings, &job).unwrap();
        assert!(!Arc::ptr_eq(&old, &adaptive));
        let guided = cache.basis(&input, Some(&guide), &settings, &job).unwrap();
        assert!(!Arc::ptr_eq(&guided, &adaptive));
        settings.contrast = 68;
        assert!(Arc::ptr_eq(
            &guided,
            &cache.basis(&input, Some(&guide), &settings, &job).unwrap()
        ));
        let cancel = Job::new();
        cancel.cancel();
        assert!(matches!(
            cache.basis(&input, Some(&guide), &settings, &cancel),
            Err(ProcessError::Cancelled)
        ));
        assert!(!Arc::ptr_eq(
            &guided,
            &cache.basis(&image(), Some(&guide), &settings, &job).unwrap()
        ));
    }

    #[test]
    fn reduced_preview_uses_full_resolution_profiles_and_matches_export() {
        let (w, h) = (137, 121);
        let object = Arc::new(Shown::new(
            Image::from_planes(
                w,
                h,
                3,
                (0..3 * w * h)
                    .map(|i| 0.13 + 0.07 * ((i % w) as f32 / 8.).sin())
                    .collect(),
            )
            .unwrap(),
            true,
        ));
        let mut original = object.image().clone();
        for c in 0..3 {
            for i in 0..w * h {
                let r = (i % w) as f32 - 68.5;
                let t = (i / w) as f32 - 61.;
                original.plane_mut(c)[i] += [0.6, 0.3, 0.2][c] * (-(r * r + t * t) / 10.).exp();
            }
        }
        let layers = Layers::new(Arc::new(Shown::new(original, true)), object.clone());
        let mix = Mix {
            stars_amount: 47,
            stars_size: 68,
            stars_v2: Some(StarFinish {
                brightness: 112,
                saturation: 80,
            }),
        };
        let settings = BoostParams {
            contrast: 65,
            finish_v2: Some(FinishV2::default()),
            ..Default::default()
        };
        let basis = Cache::default().basis(&object, None, &settings, &Job::new()).unwrap();
        let adjusted = basis.apply(object.image(), &settings, &Job::new()).unwrap();
        let pyramid = hp_preview::Pyramid::build(layers.finish(&adjusted, mix), 16);
        let edit = BoostEdit::new(&settings).unwrap();
        for (level, img) in pyramid.levels().iter().enumerate() {
            let side = 1 << level;
            for i in 0..img.plane_len() {
                let offset = (i / img.width() * w + i % img.width()) * side;
                let rgb = average(offset, w, side, &|j| {
                    let rgb = std::array::from_fn(|c| object.image().plane(c)[j]);
                    mix.pixel(layers.stars.image(), j, edit.pixel(&basis, j, rgb))
                });
                assert_eq!(rgb, std::array::from_fn(|c| img.plane(c)[i]));
            }
        }
    }
}
