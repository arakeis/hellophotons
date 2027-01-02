//! Première version du débruitage (`noise.integre`), figée au pixel près.
//! Elle rejoue les anciennes recettes et prépare l'image témoin de l'étirement automatique.
//! Un seul niveau de bruit par couche pour toute l'image, sans limite des creux.
use super::{SCALES, Settings, extract, positions};
use crate::local_contrast::{blur, luminance};
use hp_analyze::{
    Frame,
    noise::{self, References},
};
use hp_core::{Context, Image, Job, Params, ProcessError, stats::median_in_place};
use rayon::prelude::*;

pub const ID: &str = "noise.integre";

// Deux pixels de chaque côté à chaque lissage. Ce support vaut pour l'aperçu et les tuiles.
const MARGIN: usize = 2 * ((1 << SCALES) - 1);
const TILE: usize = 384;
const GREEN_WEIGHT: f32 = 0.7152;

pub fn run(img: &Image, params: &Params, job: &Job) -> Result<Image, ProcessError> {
    let settings = Settings::parse(params)?;
    apply(img, &Basis::prepare(img, job)?, settings, job)
}

/// L'image sur laquelle l'étirement automatique mesure sa courbe après le débruitage intégré :
/// celle d'avant le débruitage, passée dans cette première version à la même `intensity`,
/// sans dépasser le réglage proposé. Mieux nettoyer ou pousser le curseur ne durcit donc plus l'image,
/// et un débruitage léger garde la courbe douce qui convient au grain restant.
pub fn witness(img: &Image, ctx: &Context, intensity: u8, job: &Job) -> Result<Image, ProcessError> {
    let basis = Basis::prepare(img, job)?;
    let mut settings = Settings::suggested(ctx, basis.references.reliable);
    settings.intensity = settings.intensity.min(intensity);
    apply(img, &basis, settings, job)
}

pub struct Basis {
    pub references: References,
    sigma: [[f32; SCALES]; 3],
}

impl Basis {
    pub fn prepare(img: &Image, job: &Job) -> Result<Self, ProcessError> {
        let references = noise::references(img, job)?;
        let mut samples = Vec::new();
        for &frame in &references.frames {
            let halo = expanded(img, frame);
            let mut metrics = [[0.0; SCALES]; 3];
            let work = components(img, halo);
            for (c, data) in work.into_iter().enumerate() {
                bands(data, halo.width, halo.height, |scale, fine, coarse| {
                    let mut details: Vec<_> = positions(frame, halo).map(|i| (fine[i] - coarse[i]).abs()).collect();
                    metrics[c][scale] = 1.4826 * median_in_place(&mut details);
                });
                job.step(0.20)?;
            }
            samples.push(metrics);
        }
        let floor = if references.reliable { 1e-8 } else { 1e-7 };
        let sigma = std::array::from_fn(|c| {
            std::array::from_fn(|scale| {
                let mut values: Vec<_> = samples.iter().map(|sample| sample[c][scale]).collect();
                median_in_place(&mut values).max(floor)
            })
        });
        Ok(Self { references, sigma })
    }
}

fn expanded(img: &Image, frame: Frame) -> Frame {
    let x = frame.x.saturating_sub(MARGIN);
    let y = frame.y.saturating_sub(MARGIN);
    Frame {
        x,
        y,
        width: (frame.x + frame.width + MARGIN).min(img.width()) - x,
        height: (frame.y + frame.height + MARGIN).min(img.height()) - y,
    }
}

fn components(img: &Image, halo: Frame) -> Vec<Vec<f32>> {
    let planes: Vec<_> = (0..img.channels()).map(|c| img.plane(c)).collect();
    let mut out = vec![Vec::with_capacity(halo.width * halo.height); planes.len()];
    for i in positions(halo, Frame::full(img)) {
        let finite = |v: f32| if v.is_finite() { v } else { 0.0 };
        let r = finite(planes[0][i]);
        if planes.len() == 1 {
            out[0].push(r);
        } else {
            let g = finite(planes[1][i]);
            let b = finite(planes[2][i]);
            let l = luminance([r, g, b]);
            out[0].push(l);
            out[1].push(r - l);
            out[2].push(b - l);
        }
    }
    out
}

fn bands(mut fine: Vec<f32>, width: usize, height: usize, mut band: impl FnMut(usize, &[f32], &[f32])) {
    let mut scratch = vec![0.0; fine.len()];
    let mut coarse = vec![0.0; fine.len()];
    for scale in 0..SCALES {
        blur(&fine, &mut scratch, &mut coarse, width, height, 1 << scale);
        band(scale, &fine, &coarse);
        std::mem::swap(&mut fine, &mut coarse);
    }
}

pub fn region(img: &Image, basis: &Basis, settings: Settings, frame: Frame) -> Image {
    let mut output = extract(img, frame);
    if settings.intensity == 0 {
        return output;
    }
    let halo = expanded(img, frame);
    let strength = settings.intensity as f32 / 100.0;
    let protect = settings.protection as f32 / 100.0;
    let mut guide = vec![0.0; output.plane_len()];
    let mut structure = vec![0.0; output.plane_len()];
    let mut deltas = vec![vec![0.0; output.plane_len()]; img.channels()];
    for (c, data) in components(img, halo).into_iter().enumerate() {
        bands(data, halo.width, halo.height, |scale, fine, coarse| {
            let sigma = basis.sigma[c][scale];
            let scale_weight = [1.0, 0.95, 0.80, 0.60, 0.45][scale];
            let threshold = sigma * if c == 0 { 2.8 } else { 3.6 };
            for (p, i) in positions(frame, halo).enumerate() {
                let detail = fine[i] - coarse[i];
                let significance = detail.abs() / sigma;
                if c == 0 && scale >= 1 {
                    let coherent = ((significance - 2.5) / 4.0).clamp(0.0, 1.0);
                    guide[p] = f32::max(guide[p], coherent);
                    if scale <= 2 {
                        structure[p] = f32::max(structure[p], ((detail / sigma - 5.0) / 7.0).clamp(0.0, 1.0));
                    }
                }
                // Le seuillage doux s'efface progressivement quand le coefficient est significatif.
                let taper = (1.0 - (significance - 2.5) / (4.0 - 2.0 * protect)).clamp(0.0, 1.0);
                deltas[c][p] -= detail.signum() * detail.abs().min(threshold) * taper * scale_weight;
            }
        });
    }
    let rgb = img.channels() == 3;
    for i in 0..output.plane_len() {
        if (0..img.channels()).any(|c| !output.plane(c)[i].is_finite() || output.plane(c)[i] >= 0.985) {
            continue;
        }
        let mix = strength * (1.0 - protect * guide[i] * 0.86) * (1.0 - 0.98 * structure[i]);
        let l = deltas[0][i] * mix;
        if rgb {
            let r = deltas[1][i] * mix;
            let b = deltas[2][i] * mix;
            output.plane_mut(0)[i] += l + r;
            output.plane_mut(1)[i] += l - (0.2126 * r + 0.0722 * b) / GREEN_WEIGHT;
            output.plane_mut(2)[i] += l + b;
        } else {
            output.plane_mut(0)[i] += l;
        }
    }
    output
}

pub fn apply(img: &Image, basis: &Basis, settings: Settings, job: &Job) -> Result<Image, ProcessError> {
    let mut out = img.clone();
    if settings.intensity != 0 {
        let columns: Vec<usize> = (0..img.width()).step_by(TILE).collect();
        for y in (0..img.height()).step_by(TILE) {
            job.step(0.20 + 0.79 * y as f32 / img.height() as f32)?;
            // Les tuiles d'une rangée sont indépendantes : même calcul, plusieurs à la fois.
            let tiles: Vec<(Frame, Image)> = columns
                .par_iter()
                .map(|&x| {
                    let frame = Frame {
                        x,
                        y,
                        width: TILE.min(img.width() - x),
                        height: TILE.min(img.height() - y),
                    };
                    (frame, region(img, basis, settings, frame))
                })
                .collect();
            for (frame, tile) in tiles {
                for c in 0..img.channels() {
                    for (dy, row) in tile.plane(c).chunks_exact(frame.width).enumerate() {
                        let start = (y + dy) * img.width() + frame.x;
                        out.plane_mut(c)[start..start + frame.width].copy_from_slice(row);
                    }
                }
            }
        }
    }
    job.step(1.0)?;
    Ok(out)
}
