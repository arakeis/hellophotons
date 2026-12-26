//! Grandes couronnes dédoublées par un flat décalé, sur les cartes logarithmiques.
use crate::detect::{full, reduced};
use crate::fit::Problem;
use crate::geometry::ring;
use crate::grid::{Convolver, Edge, Map, median_of, single};
use crate::polar::radius as ring_radius;
use crate::source::{Maps, STEP};
use crate::zone::{Sign, Zone};
use rayon::prelude::*;

/// Position d'une ombre, position de son halo et rayon commun, en blocs.
struct Seed {
    score: f64,
    radius: f64,
    dark: [f64; 2],
    bright: [f64; 2],
}

fn peaks(response: &Map, mask: &[bool], radius: f64) -> Vec<(usize, usize)> {
    let maxima = response.maximum((0.7 * radius) as usize);
    let mut found: Vec<usize> = (0..response.v.len())
        .filter(|&i| mask[i] && response.v[i] == maxima.v[i] && response.v[i] > 2.6)
        .collect();
    // Borner aussi le nombre de comparaisons dans les champs très structurés.
    found.sort_by(|&a, &b| response.v[b].total_cmp(&response.v[a]));
    found.truncate(64);
    found.into_iter().map(|i| (i % response.w, i / response.w)).collect()
}

fn seeds(maps: &Maps) -> Vec<Seed> {
    const RADII: [f64; 6] = [22.0, 27.0, 33.0, 40.0, 49.0, 56.0];
    let z = &maps.z;
    let short = z.w.min(z.h) as f64;
    let reach = |radius: f64| (1.6 * radius) as usize;
    let Some(largest) = RADII.iter().rev().find(|&&r| short >= 3.0 * r) else {
        return vec![];
    };
    let convolver = Convolver::new(z, 2 * reach(*largest) + 1);
    let mut out = vec![];
    for radius in RADII.into_iter().take_while(|r| short >= 3.0 * r) {
        // Un filtre annulaire à somme nulle élimine une pente du ciel.
        let n = reach(radius);
        let side = 2 * n + 1;
        let shape = (0..side * side)
            .map(|i| {
                let (x, y) = ((i % side) as f64 - n as f64, (i / side) as f64 - n as f64);
                ring(x.hypot(y) / radius, 1.0, 0.36, 0.107)
            })
            .collect();
        let shape = Map::new(side, side, shape);
        let blurred = shape.gaussian(0.22 * radius, (0, 0), Edge::Reflect, false);
        let kernel = shape.zip(&blurred, |a, b| a - b);
        let gain: f64 = kernel.v.iter().zip(&shape.v).map(|(a, b)| a * b).sum();
        let response = convolver.convolve(&kernel.map(|v| v / gain));
        let mask: Vec<bool> = (response.v.iter().zip(&maps.distance.v))
            .map(|(r, &d)| d > 1.5 * radius && r.abs() > 0.006)
            .collect();
        if !mask.contains(&true) {
            continue;
        }
        // Rapporter le pic à la texture locale avant d'apparier les deux signes.
        let fine = z.gaussian(0.075 * radius, (0, 0), Edge::Reflect, true);
        let wide = z.gaussian(0.245 * radius, (0, 0), Edge::Reflect, true);
        let power = fine
            .zip(&wide, |a, b| single((a - b).powi(2)))
            .uniform((2.4 * radius).round_ties_even() as usize);
        let score = response.zip(&power, |r, p| r / p.max(1e-8).sqrt());
        let halos = peaks(&score, &mask, radius);
        for (x, y) in peaks(&score.map(|v| -v), &mask, radius) {
            for &(hx, hy) in &halos {
                let gap = (hx as f64 - x as f64).hypot(hy as f64 - y as f64) / radius;
                if gap > 0.3 && gap < 1.3 {
                    out.push(Seed {
                        score: score.at(hx, hy) - score.at(x, y),
                        radius,
                        dark: [x as f64, y as f64],
                        bright: [hx as f64, hy as f64],
                    });
                }
            }
        }
    }
    out.sort_by(|a, b| b.score.total_cmp(&a.score).then(b.radius.total_cmp(&a.radius)));
    out.truncate(16);
    out
}

/// Paire ajustée, en blocs.
struct Pair {
    dark: [f64; 2],
    shift: [f64; 2],
    outer: f64,
    inner: f64,
    blur: f64,
    depth: f64,
    score: f64,
}

/// Ajuster les deux bords de chaque anneau sur les gradients du ciel.
///
/// Un seul profil de transmission est estimé. Dans le logarithme de l'image, l'empreinte
/// d'un flat déplacé est la différence de ses deux translations.
fn fit(maps: &Maps, seed: &Seed, locked: bool) -> Option<Pair> {
    const SIDE: usize = 39;
    const SMOOTHING: f64 = 0.055;
    let Seed {
        radius,
        dark: [x, y],
        bright: [hx, hy],
        ..
    } = *seed;
    let (ox, oy) = ((x + hx) / 2.0, (y + hy) / 2.0);
    let axis = |i: usize| -1.6 + 3.2 * i as f64 / (SIDE - 1) as f64;
    let points: Vec<(f64, f64)> = (0..SIDE * SIDE)
        .map(|i| (axis(i % SIDE), axis(i / SIDE)))
        .filter(|(u, v)| u.hypot(*v) < 1.55)
        .collect();
    let (left, top) = ((ox - 2.0 * radius).trunc(), (oy - 2.0 * radius).trunc());
    let (right, bottom) = ((ox + 2.0 * radius + 1.0).trunc(), (oy + 2.0 * radius + 1.0).trunc());
    if left < 0.0 || top < 0.0 || bottom > maps.z.h as f64 || right > maps.z.w as f64 {
        return None;
    }
    // Pour chaque canal, la pente horizontale puis verticale en chaque point.
    let data: Vec<[Vec<f64>; 2]> = maps
        .channels
        .iter()
        .map(|channel| {
            let part = channel.crop(left as usize, top as usize, right as usize, bottom as usize);
            [(0, 1), (1, 0)].map(|order| {
                let slope = part.gaussian(SMOOTHING * radius, order, Edge::Reflect, true);
                (points.iter())
                    .map(|(u, v)| {
                        let (px, py) = (u * radius + ox - left, v * radius + oy - top);
                        single(single(slope.sample(px, py, Some(0.0))) * radius)
                    })
                    .collect()
            })
        })
        .collect();
    let observed: Vec<f64> = (0..2)
        .flat_map(|axis| (0..points.len()).map(move |i| (axis, i)))
        .map(|(axis, i)| median_of(data.iter().map(|d| d[axis][i])))
        .collect();
    // Dérivée d'un disque évidé aux bords flous. Les distances sont en rayons.
    let model = |t: &[f64; 8]| -> Vec<f64> {
        let [cx, cy, bx, by, outer, inner, blur, depth] = *t;
        let sigma = SMOOTHING.hypot(blur);
        let edge = |dx: f64, dy: f64| {
            let d = dx.hypot(dy).max(1e-6);
            let bell = |r: f64| (-0.5 * ((d - r) / sigma).powi(2)).exp();
            let slope = (bell(inner) - bell(outer)) * depth / ((2.0 * std::f64::consts::PI).sqrt() * sigma * d);
            [dx * slope, dy * slope]
        };
        let mut out = vec![0.0; 2 * points.len()];
        for (i, (u, v)) in points.iter().enumerate() {
            let (halo, shadow) = (edge(u - bx, v - by), edge(u - cx, v - cy));
            out[i] = halo[0] - shadow[0];
            out[points.len() + i] = halo[1] - shadow[1];
        }
        out
    };
    let place = [x - ox, y - oy, hx - ox, hy - oy].map(|v| v / radius);
    let join = |shift: f64, tail: [f64; 4]| -> [f64; 8] {
        std::array::from_fn(|k| if k < 4 { place[k] + shift } else { tail[k - 4] })
    };
    let start = join(0.0, [1.0, 0.36, 0.105, 0.017]);
    let low = join(-0.19, [0.76, 0.19, 0.05, 0.004]);
    let high = join(0.19, [1.24, 0.60, 0.21, 0.05]);
    let residual = |t: &[f64; 8]| -> Vec<f64> { model(t).iter().zip(&observed).map(|(m, o)| m - o).collect() };
    let (max_evaluations, soft_l1) = (24, Some(0.008));
    let (t, success) = if locked {
        // En édition, imposer la croix, le rayon et le déplacement du flat.
        let tail = |t: &[f64; 8]| -> [f64; 3] { std::array::from_fn(|k| t[k + 5]) };
        let whole =
            |free: &[f64; 3]| -> [f64; 8] { std::array::from_fn(|k| if k < 5 { start[k] } else { free[k - 5] }) };
        let problem = Problem {
            start: tail(&start),
            low: tail(&low),
            high: tail(&high),
            max_evaluations,
            soft_l1,
        };
        let fit = problem.solve(|free| residual(&whole(free)));
        (whole(&fit.x), fit.success)
    } else {
        let fit = Problem {
            start,
            low,
            high,
            max_evaluations,
            soft_l1,
        }
        .solve(residual);
        (fit.x, fit.success)
    };
    let [cx, cy, bx, by, outer, inner, blur, depth] = t;
    let gap = (cx - bx).hypot(cy - by) / outer;
    let ratio = inner / outer;
    if !success || !(0.25..=1.35).contains(&gap) || !(ratio > 0.2 && ratio < 0.65) || depth < 0.006 {
        return None;
    }
    // Les deux moitiés doivent porter le motif. Une ombre seule ou un
    // filament présent dans une seule bande ne justifie pas un second gain.
    let n = points.len();
    let prediction = model(&t);
    let length: Vec<f64> = (0..n).map(|i| prediction[i].hypot(prediction[n + i])).collect();
    let top = length.iter().copied().fold(0.0, f64::max);
    let edge: Vec<usize> = (0..n).filter(|&i| length[i] > 0.24 * top).collect();
    let (mut kept, mut total) = ([0.0; 2], [0.0; 2]);
    for &i in &edge {
        let (u, v) = points[i];
        let side = (u - (cx + bx) / 2.0) * (bx - cx) + (v - (cy + by) / 2.0) * (by - cy);
        let half = usize::from(side < 0.0);
        let gap = (observed[i] - prediction[i]).hypot(observed[n + i] - prediction[n + i]);
        total[half] += 1.0;
        kept[half] += f64::from(u8::from(gap < length[i]));
    }
    if total.iter().any(|&v| v < 24.0) {
        return None;
    }
    let score = (kept[0] / total[0]).min(kept[1] / total[1]);
    let agreeing = data.iter().all(|d| {
        let aligned: Vec<f64> = edge
            .iter()
            .map(|&i| (d[0][i] * prediction[i] + d[1][i] * prediction[n + i]) / length[i].powi(2))
            .collect();
        let positive = aligned.iter().filter(|&&v| v > 0.0).count() as f64 / aligned.len() as f64;
        positive >= 0.80 && (median_of(aligned) - 1.0).abs() <= 0.35
    });
    (score >= 0.72 && agreeing).then_some(Pair {
        dark: [cx * radius + ox, cy * radius + oy],
        shift: [(bx - cx) * radius, (by - cy) * radius],
        outer: outer * radius,
        inner: inner * radius,
        blur: blur * radius,
        depth,
        score,
    })
}

fn zone(pair: &Pair) -> Zone {
    let step = STEP as f64;
    let candidate = crate::detect::Candidate {
        x: pair.dark[0],
        y: pair.dark[1],
        radius: pair.outer,
        contrast: Sign::Dark.factor(),
    };
    let profile = std::array::from_fn(|i| {
        let r = ring_radius(i);
        let taper = ((1.45 - r) / 0.2).clamp(0.0, 1.0);
        -0.90 * pair.depth * ring(r * pair.outer, pair.outer, pair.inner, pair.blur) * taper
    });
    Zone {
        inner_radius: Some(pair.inner * step),
        axis_ratio: Some(1.0),
        angle: Some(0.0),
        halo_offset: Some(pair.shift.map(|v| v * step)),
        ..crate::detect::zone(0, &candidate, pair.score, profile)
    }
}

pub fn detect(maps: &Maps) -> Vec<Zone> {
    seeds(maps)
        .par_iter()
        .filter_map(|s| fit(maps, s, false))
        .map(|p| zone(&p))
        .collect()
}

/// Remesurer le contraste d'une paire dont l'utilisateur a fixé la position et le rayon.
pub fn refit(maps: &Maps, item: &Zone) -> Option<Zone> {
    let step = STEP as f64;
    let [dx, dy] = item.halo_offset?;
    let dark = [reduced(item.x), reduced(item.y)];
    let bright = [dark[0] + dx / step, dark[1] + dy / step];
    debug_assert!((full(dark[0]) - item.x).abs() < 1e-6);
    let updated = zone(&fit(
        maps,
        &Seed {
            score: 0.0,
            radius: item.radius / step,
            dark,
            bright,
        },
        true,
    )?);
    Some(Zone {
        inner_radius: updated.inner_radius,
        score: updated.score,
        log_profile: updated.log_profile,
        ..item.clone()
    })
}
