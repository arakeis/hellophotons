//! Étirement de l'application, et variante d'essai pour le point noir.
use crate::limit::{ZONE, noise_of};
use hp_core::{Context, Image, Job, ObjectKind, Process, stats::median_in_place};
use hp_process::ghs::{Ghs, GhsCurve, GhsParams, SkyBrightness, sky_reference};
use rayon::prelude::*;

pub fn automatic(img: &Image, ctx: &Context) -> GhsParams {
    let p = hp_process::Registry::new()
        .for_step(7)
        .unwrap()
        .default_params(img, ctx);
    serde_json::from_value(p).unwrap()
}

pub fn run(img: &Image, params: &GhsParams) -> Image {
    Ghs.run(img, &serde_json::to_value(params).unwrap(), &Job::new())
        .unwrap()
}

fn background(mut v: Vec<f32>) -> (f64, f64) {
    let m = median_in_place(&mut v);
    let mut d: Vec<f32> = v.iter().map(|x| (x - m).abs()).collect();
    (m as f64, 1.4826 * median_in_place(&mut d) as f64)
}

/// Niveau sous lequel le noir doit rester : ciel des zones les plus sombres moins `k` bruits de ces zones.
/// Mesuré sur des zones entières, il ne dépend pas des creux isolés, contrairement au centile des pixels.
fn floor(plane: &[f32], w: usize, h: usize, k: f32) -> f64 {
    let noise = noise_of(plane, w, h, 9);
    let (nx, ny) = (w / ZONE, h / ZONE);
    let mut v: Vec<f32> = (0..nx * ny)
        .into_par_iter()
        .filter_map(|i| {
            let (x, y) = (i % nx * ZONE, i / nx * ZONE);
            let mut z: Vec<f32> = (y..y + ZONE)
                .flat_map(|r| plane[r * w + x..r * w + x + ZONE].iter().copied())
                .collect();
            z.iter()
                .all(|v| v.is_finite() && *v != 0.0)
                .then(|| median_in_place(&mut z) - k * noise.at(x + 32, y + 32))
        })
        .collect();
    v.sort_unstable_by(f32::total_cmp);
    f64::from(v[v.len() / 100])
}

/// `given` : points noirs imposés (mode lié), la force reste recalculée.
/// `margin` : écart au fond global en multiples du bruit (2,8 dans l'application).
/// `top` : plafonds supplémentaires du noir, par canal.
/// Même réglage automatique, mais le plafond du noir vient des zones et non du centile 0,1 % des pixels.
pub fn zones(
    img: &Image,
    ctx: &Context,
    mut p: GhsParams,
    k: f32,
    margin: f64,
    given: Option<Vec<f64>>,
    top: Option<&[f64]>,
) -> GhsParams {
    let (w, h, n) = (img.width(), img.height(), img.channels());
    let stride = img.plane_len().div_ceil(500_000).max(1);
    let samples: Vec<Vec<f32>> = (0..n)
        .map(|c| img.plane(c).iter().step_by(stride).copied().collect())
        .collect();
    let bg: Vec<(f64, f64)> = samples.iter().map(|s| background(s.clone())).collect();
    let caps: Vec<f64> = (0..n)
        .map(|c| floor(img.plane(c), w, h, k).max(0.0).min(top.map_or(1.0, |t| t[c])))
        .collect();
    let sp_sigma = if ctx.object == ObjectKind::Nebula { 1.0 } else { 0.5 };
    let solve = |m: f64, s: f64, black: f64| {
        let (m, s) = ((m - black) / (1.0 - black), s / (1.0 - black));
        let sp = (m - sp_sigma * s).clamp(0.0, 1.0);
        let (mut lo, mut hi) = (0.0, 30.0);
        for _ in 0..60 {
            let mid = 0.5 * (lo + hi);
            if GhsCurve::new(mid, p.b, sp, 0.0, p.hp).apply(m) < p.target {
                lo = mid
            } else {
                hi = mid
            }
        }
        (sp, 0.5 * (lo + hi))
    };
    if p.linked {
        let gap = bg.iter().map(|b| margin * b.1).fold(f64::INFINITY, f64::min);
        let mut blacks: Vec<f64> = bg.iter().map(|b| b.0 - gap).collect();
        let shift = blacks.iter().zip(&caps).map(|(b, c)| b - c).fold(0.0, f64::max);
        blacks.iter_mut().for_each(|b| *b = (*b - shift).max(0.0));
        let blacks = given.unwrap_or(blacks);
        let lum = (0..samples[0].len())
            .map(|i| {
                let v = samples
                    .iter()
                    .zip(&blacks)
                    .map(|(s, b)| ((f64::from(s[i]) - b) / (1.0 - b)).max(0.0));
                (v.sum::<f64>() / n as f64) as f32
            })
            .collect();
        let (m, s) = background(lum);
        let (sp, stretch) = solve(m, s, 0.0);
        for (c, black) in p.channels.iter_mut().zip(blacks) {
            (c.black, c.sp, c.stretch) = (black, sp, stretch);
        }
    } else {
        for ((c, &(m, s)), cap) in p.channels.iter_mut().zip(&bg).zip(caps) {
            c.black = (m - margin * s).max(0.0).min(cap);
            (c.sp, c.stretch) = solve(m, s, c.black);
        }
    }
    p.extra.clear();
    p.sky = None;
    let limit = match ctx.object {
        ObjectKind::Cluster => 0.10,
        ObjectKind::Galaxy => 0.12,
        _ => 0.14,
    };
    p.sky = sky_reference(img, &serde_json::to_value(&p).unwrap()).map(|reference| SkyBrightness {
        reference,
        level: reference.min(limit),
    });
    p
}

/// Pied de courbe, après l'étirement. Sous le niveau des zones les plus sombres de l'image (centile `q`),
/// il ne reste presque que du grain : la courbe y ralentit et s'arrête à `floor` fois ce niveau.
/// Au-dessus, rien ne change. Les bords vides (zéro exact à l'entrée) restent noirs.
pub fn toe(source: &Image, out: &mut Image, floor: f32, q: f32) -> f32 {
    let (w, h, n) = (out.width(), out.height(), out.channels());
    let light = crate::limit::mean(out);
    let (nx, ny) = (w / ZONE, h / ZONE);
    let mut v: Vec<f32> = (0..nx * ny)
        .into_par_iter()
        .filter_map(|i| {
            let (x, y) = (i % nx * ZONE, i / nx * ZONE);
            let rows = |p: &[f32]| {
                (y..y + ZONE)
                    .flat_map(|r| p[r * w + x..r * w + x + ZONE].to_vec())
                    .collect::<Vec<f32>>()
            };
            rows(source.plane(0))
                .iter()
                .all(|v| v.is_finite() && *v != 0.0)
                .then(|| median_in_place(&mut rows(&light)))
        })
        .collect();
    v.sort_unstable_by(f32::total_cmp);
    let level = v[((v.len() - 1) as f32 * q / 100.0) as usize];
    for c in 0..n {
        out.plane_mut(c).par_iter_mut().enumerate().for_each(|(i, v)| {
            if *v < level && (0..n).any(|c| source.plane(c)[i] != 0.0) {
                *v = level * (floor + (1.0 - floor) * (*v / level).max(0.0).powf(1.0 / (1.0 - floor)));
            }
        });
    }
    level
}

/// Marge du noir choisie sur ce qui se voit : la plus petite (au moins 2,8 bruits, comme l'application)
/// pour laquelle un creux de `depth` bruits garde, une fois étiré, 60 % du niveau de sa zone.
/// La part `tolerated` des zones (en %) peut ne pas y arriver. Renvoie les réglages et la marge.
#[allow(clippy::too_many_arguments)] // Essai écarté, gardé pour rejouer les mesures.
pub fn visible(
    img: &Image,
    ctx: &Context,
    auto: &GhsParams,
    depth: f32,
    tolerated: f32,
    floor: f32,
    q: f32,
    top: Option<&[f64]>,
) -> (GhsParams, f32) {
    let (w, h, n) = (img.width(), img.height(), img.channels());
    let noise = noise_of(&crate::limit::mean(img), w, h, 9);
    let (nx, ny) = (w / ZONE, h / ZONE);
    // Une ligne de niveaux, une ligne de creux : une image minuscule à étirer à chaque essai.
    let zones: Vec<(Vec<f32>, f32)> = (0..nx * ny)
        .into_par_iter()
        .filter_map(|i| {
            let (x, y) = (i % nx * ZONE, i / nx * ZONE);
            let level = |c: usize| {
                let mut z: Vec<f32> = (y..y + ZONE)
                    .flat_map(|r| img.plane(c)[r * w + x..r * w + x + ZONE].to_vec())
                    .collect();
                z.iter()
                    .all(|v| v.is_finite() && *v != 0.0)
                    .then(|| median_in_place(&mut z))
            };
            (0..n)
                .map(level)
                .collect::<Option<Vec<f32>>>()
                .map(|l| (l, noise.at(x + 32, y + 32)))
        })
        .collect();
    let m = zones.len();
    let data = (0..n)
        .flat_map(|c| {
            zones
                .iter()
                .map(move |z| z.0[c])
                .chain(zones.iter().map(move |z| z.0[c] - depth * z.1))
                .collect::<Vec<_>>()
        })
        .collect();
    let tiny = Image::from_planes(m, 2, n, data).unwrap();
    let passes = |k: f32| {
        let p = self::zones(img, ctx, auto.clone(), k, k.into(), None, top);
        let light = crate::limit::mean(&run(&tiny, &p));
        let mut sorted = light[..m].to_vec();
        sorted.sort_unstable_by(f32::total_cmp);
        let dark = sorted[((m - 1) as f32 * q / 100.0) as usize];
        let soft = |v: f32| {
            if floor > 0.0 && v < dark {
                dark * (floor + (1.0 - floor) * (v / dark).powf(1.0 / (1.0 - floor)))
            } else {
                v
            }
        };
        let bad = (0..m).filter(|i| soft(light[m + i]) < 0.6 * soft(light[*i])).count();
        (p, bad as f32 <= tolerated / 100.0 * m as f32)
    };
    let (mut lo, mut hi) = (2.8, 8.0);
    let first = passes(lo);
    if first.1 {
        return (first.0, lo);
    }
    let mut best = passes(hi).0;
    for _ in 0..5 {
        let k = 0.5 * (lo + hi);
        let (p, ok) = passes(k);
        if ok { (hi, best) = (k, p) } else { lo = k }
    }
    (best, hi)
}

/// Plafond du noir de l'application : centile 0,1 % des pixels de chaque canal.
pub fn caps(img: &Image) -> Vec<f64> {
    let stride = img.plane_len().div_ceil(500_000).max(1);
    (0..img.channels())
        .map(|c| {
            let mut v: Vec<f32> = img
                .plane(c)
                .iter()
                .step_by(stride)
                .copied()
                .filter(|v| v.is_finite())
                .collect();
            v.sort_unstable_by(f32::total_cmp);
            f64::from(v[v.len() / 1000].next_down().max(0.0))
        })
        .collect()
}
