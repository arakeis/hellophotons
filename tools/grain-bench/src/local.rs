//! Prototype : l'étape 6 avec un niveau de bruit par zone au lieu d'un seul pour toute l'image.
//! Mêmes couches, seuils et protections que `hp_process::denoise`.
//! Le rapport de bruit vient de la couche la plus fine, où les vrais détails pèsent le moins.
use crate::limit::Noise;
use hp_core::{Image, Job, stats::median_in_place};
use rayon::prelude::*;

const WEIGHTS: [f32; 5] = [1.0, 0.95, 0.80, 0.60, 0.45];
const KERNEL: [f32; 5] = [0.0625, 0.25, 0.375, 0.25, 0.0625];

pub fn blur(src: &[f32], w: usize, h: usize, step: usize) -> Vec<f32> {
    let at = |p: usize, k: usize, n: usize| {
        (p as isize + (k as isize - 2) * step as isize).clamp(0, n as isize - 1) as usize
    };
    let mut tmp = vec![0.0; src.len()];
    tmp.par_chunks_exact_mut(w).enumerate().for_each(|(y, row)| {
        for (x, o) in row.iter_mut().enumerate() {
            *o = (0..5).map(|k| KERNEL[k] * src[y * w + at(x, k, w)]).sum();
        }
    });
    let mut out = vec![0.0; src.len()];
    out.par_chunks_exact_mut(w).enumerate().for_each(|(y, row)| {
        for (k, weight) in KERNEL.iter().enumerate() {
            let yy = at(y, k, h);
            row.iter_mut()
                .zip(&tmp[yy * w..(yy + 1) * w])
                .for_each(|(o, v)| *o += weight * v);
        }
    });
    out
}

/// Médiane de 25 valeurs pour 16 pixels à la fois, par éliminations successives du plus petit et du plus grand.
fn median25(v: &mut [[f32; 16]; 25]) -> [f32; 16] {
    #[inline(always)]
    fn sort(v: &mut [[f32; 16]], i: usize, j: usize) {
        let (a, b) = (v[i], v[j]);
        for k in 0..16 {
            v[i][k] = if b[k] < a[k] { b[k] } else { a[k] };
            v[j][k] = if b[k] < a[k] { a[k] } else { b[k] };
        }
    }
    // Parmi 14 valeurs, ni la plus petite ni la plus grande ne peut être la médiane des 25.
    // On les écarte, on ajoute une nouvelle valeur, et ainsi de suite jusqu'à trois valeurs.
    const LAST: usize = 13;
    for from in 0..11 {
        let half = (LAST + 1 - from) / 2;
        for i in 0..half {
            sort(v, from + i, LAST - i);
        }
        for i in from + 1..LAST + 1 - half {
            sort(v, from, i);
        }
        for i in from + half..LAST {
            sort(v, i, LAST);
        }
        v[LAST] = v[14 + from];
    }
    sort(v, 11, 12);
    sort(v, 12, 13);
    sort(v, 11, 12);
    v[12]
}

/// Remplace ce qui s'écarte de plus de 5 bruits de la médiane des voisins (25 points espacés de `step`).
fn without_peaks(src: &[f32], w: usize, h: usize, step: usize, frames: &[hp_analyze::Frame]) -> Vec<f32> {
    let at = |p: usize, k: usize, n: usize| {
        (p as isize + (k as isize - 2) * step as isize).clamp(0, n as isize - 1) as usize
    };
    let mut middle = vec![0.0f32; src.len()];
    middle.par_chunks_exact_mut(w).enumerate().for_each(|(y, row)| {
        let rows: [usize; 5] = std::array::from_fn(|k| at(y, k, h) * w);
        for (b, out) in row.chunks_mut(16).enumerate() {
            let x = b * 16;
            let mut v = [[0.0f32; 16]; 25];
            for (i, lane) in v.iter_mut().enumerate() {
                let line = &src[rows[i / 5]..rows[i / 5] + w];
                let from = x as isize + (i as isize % 5 - 2) * step as isize;
                if from >= 0 && from as usize + 16 <= w {
                    lane.copy_from_slice(&line[from as usize..from as usize + 16]);
                } else {
                    for (k, o) in lane.iter_mut().enumerate() {
                        *o = line[at((x + k).min(w - 1), i % 5, w)];
                    }
                }
            }
            let m = median25(&mut v);
            out.copy_from_slice(&m[..out.len()]);
        }
    });
    let mut levels: Vec<f32> = frames
        .iter()
        .map(|f| {
            let mut v: Vec<f32> = (f.y..f.y + f.height)
                .flat_map(|y| {
                    (y * w + f.x..y * w + f.x + f.width)
                        .map(|i| (src[i] - middle[i]).abs())
                        .collect::<Vec<_>>()
                })
                .collect();
            1.4826 * median_in_place(&mut v)
        })
        .collect();
    let limit = 5.0 * median_in_place(&mut levels).max(1e-8);
    middle.par_iter_mut().zip(src).for_each(|(m, s)| {
        if (s - *m).abs() <= limit {
            *m = *s;
        }
    });
    middle
}

/// `near` : une couche n'est protégée que par les détails de sa taille et de la taille au-dessus.
/// Sinon (application), une étoile vue dans les grandes couches protège aussi le grain fin autour d'elle.
/// `apart` : les pixels d'étoile sont remplacés par la médiane de leurs voisins avant chaque lissage.
/// Ils ne débordent donc plus dans les grandes couches (principe de la transformée médiane-ondelettes,
/// Starck, Murtagh et Bertero, Handbook of Mathematical Methods in Imaging, 2011).
/// `zones` faux : un seul niveau de bruit, comme l'application (sert de contrôle).
pub fn denoise(img: &Image, intensity: f32, protect: f32, zones: bool, near: bool, apart: bool) -> Image {
    let (w, h, n) = (img.width(), img.height(), img.channels());
    let frames = hp_analyze::noise::references(img, &Job::new()).unwrap().frames;
    let finite = |v: f32| if v.is_finite() { v } else { 0.0 };
    let light: Vec<f32> = (0..w * h)
        .into_par_iter()
        .map(|i| match n {
            1 => finite(img.plane(0)[i]),
            _ => 0.2126 * finite(img.plane(0)[i]) + 0.7152 * finite(img.plane(1)[i]) + 0.0722 * finite(img.plane(2)[i]),
        })
        .collect();
    let (mut guide, mut structure) = (vec![0.0f32; w * h], vec![0.0f32; w * h]);
    let mut by_scale: Vec<Vec<f32>> = Vec::new();
    let mut deltas = Vec::new();
    // En mode `near`, un premier passage sur la luminance relève les protections de chaque couche.
    for (c, first) in (if near { vec![(0, true)] } else { vec![] })
        .into_iter()
        .chain((0..n).map(|c| (c, false)))
    {
        let mut fine: Vec<f32> = match c {
            0 => light.clone(),
            _ => img
                .plane(if c == 1 { 0 } else { 2 })
                .par_iter()
                .zip(&light)
                .map(|(v, l)| finite(*v) - l)
                .collect(),
        };
        let mut delta = vec![0.0f32; w * h];
        let mut ratio: Option<(Noise, f32)> = None;
        for scale in 0..5 {
            let coarse = if apart {
                blur(&without_peaks(&fine, w, h, 1 << scale, &frames), w, h, 1 << scale)
            } else {
                blur(&fine, w, h, 1 << scale)
            };
            let detail: Vec<f32> = fine.par_iter().zip(&coarse).map(|(f, c)| f - c).collect();
            let mut levels: Vec<f32> = frames
                .iter()
                .map(|f| {
                    let mut v: Vec<f32> = (f.y..f.y + f.height)
                        .flat_map(|y| detail[y * w + f.x..y * w + f.x + f.width].iter().map(|v| v.abs()))
                        .collect();
                    1.4826 * median_in_place(&mut v)
                })
                .collect();
            let sigma = median_in_place(&mut levels).max(1e-8);
            let (map, base) = ratio.get_or_insert_with(|| (Noise::measure(&detail, w, h), sigma));
            let limit = if c == 0 { 2.8 } else { 3.6 };
            if first {
                let level = |i: usize| {
                    let s = if zones {
                        (sigma * map.at(i % w, i / w) / *base).max(1e-8)
                    } else {
                        sigma
                    };
                    ((detail[i].abs() / s - 2.5) / 4.0).clamp(0.0, 1.0)
                };
                by_scale.push((0..w * h).into_par_iter().map(level).collect());
                fine = coarse;
                continue;
            }
            let own = near.then(|| (&by_scale[scale.max(1)], &by_scale[(scale + 1).min(4)]));
            delta
                .par_chunks_exact_mut(w)
                .zip(guide.par_chunks_exact_mut(w))
                .zip(structure.par_chunks_exact_mut(w))
                .enumerate()
                .for_each(|(y, ((delta, guide), structure))| {
                    for x in 0..w {
                        let d = detail[y * w + x];
                        let s = if zones {
                            (sigma * map.at(x, y) / *base).max(1e-8)
                        } else {
                            sigma
                        };
                        let k = d.abs() / s;
                        if c == 0 && scale >= 1 {
                            guide[x] = guide[x].max(((k - 2.5) / 4.0).clamp(0.0, 1.0));
                            if scale <= 2 {
                                structure[x] = structure[x].max(((d / s - 5.0) / 7.0).clamp(0.0, 1.0));
                            }
                        }
                        let taper = (1.0 - (k - 2.5) / (4.0 - 2.0 * protect)).clamp(0.0, 1.0);
                        let keep = own.map_or(1.0, |(a, b)| 1.0 - protect * 0.86 * a[y * w + x].max(b[y * w + x]));
                        delta[x] -= keep * d.signum() * d.abs().min(limit * s) * taper * WEIGHTS[scale];
                    }
                });
            fine = coarse;
        }
        if !first {
            deltas.push(delta);
        }
    }
    let mut out = img.clone();
    for i in 0..w * h {
        if (0..n).any(|c| !img.plane(c)[i].is_finite() || img.plane(c)[i] >= 0.985) {
            continue;
        }
        let mix = intensity * (if near { 1.0 } else { 1.0 - protect * guide[i] * 0.86 }) * (1.0 - 0.98 * structure[i]);
        let l = deltas[0][i] * mix;
        if n == 1 {
            out.plane_mut(0)[i] += l;
        } else {
            let (r, b) = (deltas[1][i] * mix, deltas[2][i] * mix);
            out.plane_mut(0)[i] += l + r;
            out.plane_mut(1)[i] += l - (0.2126 * r + 0.0722 * b) / 0.7152;
            out.plane_mut(2)[i] += l + b;
        }
    }
    out
}
