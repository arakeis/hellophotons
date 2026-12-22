//! Correction des pixels défectueux. Un défaut du capteur reste à la même place
//! d'une pose à l'autre, alors qu'une étoile éclaire aussi les pixels voisins.
use super::*;
use rayon::prelude::*;

/// Poses examinées par groupe, réparties sur toute la séquence.
const EXAMINED: usize = 15;
/// Écart minimal au voisinage, en multiples du bruit de la pose.
const CONTRAST: f32 = 8.;
/// Part de l'écart tolérée sur le deuxième plus fort des quatre pixels contigus.
const SPREAD: f32 = 0.2;
/// Déplacement du ciel, en pixels, au-delà duquel une étoile ne peut plus
/// éclairer seule le même pixel. Sur un capteur couleur, une étoile d'une seule
/// teinte trompe la recherche jusqu'à `RED` fois sa largeur.
const MOTION: f64 = 2.5;
const RED: f64 = 1.8;

/// Positions examinées, de la première à la dernière pose.
pub(crate) fn examined(count: usize) -> Vec<usize> {
    let n = count.min(EXAMINED);
    (0..n).map(|i| i * (count - 1) / (n - 1).max(1)).collect()
}

/// Médiane des voisins de même couleur. Un pixel de Bayer sur deux porte la
/// même couleur dans chaque direction.
fn around(v: &[f32], w: usize, h: usize, i: usize, step: usize, skip: impl Fn(usize) -> bool) -> f32 {
    let (x, y) = ((i % w) as isize, (i / w) as isize);
    let mut near = [0f32; 8];
    let mut n = 0;
    for dy in [-1isize, 0, 1] {
        for dx in [-1isize, 0, 1] {
            let (a, b) = (x + dx * step as isize, y + dy * step as isize);
            if (dx, dy) == (0, 0) || a < 0 || b < 0 || a >= w as isize || b >= h as isize {
                continue;
            }
            let k = b as usize * w + a as usize;
            if v[k].is_finite() && !skip(k) {
                near[n] = v[k];
                n += 1;
            }
        }
    }
    if n == 0 { f32::NAN } else { median(&mut near[..n]) }
}

/// Part du pic qu'une étoile centrée laisse sur les pixels voisins de même
/// couleur. Nulle si elle est trop fine pour servir de critère. `width` est la
/// largeur à mi-hauteur mesurée, élargie de 0,25 px² par la moyenne 2 × 2.
fn halo(width: f32, step: usize) -> f32 {
    let true_width = width.powi(2) - if step == 2 { 1.39 } else { 0. };
    let part = (-2.7726 * (step * step) as f32 / true_width.max(1e-3)).exp();
    if part < 0.25 { 0. } else { part }
}

/// Pixel isolé sur une pose.
struct Isolated {
    index: usize,
    /// Même une étoile rouge aurait éclairé davantage ses voisins.
    bare: bool,
    /// Aucun voisin de même couleur n'est plus fort. Une étoile n'y parvient que
    /// centrée à moins de deux pixels.
    peak: bool,
}
/// Pixels isolés d'un plan calibré, avant dématriçage.
fn isolated(v: &[f32], w: usize, h: usize, step: usize, quantum: f32, halo: f32) -> Vec<Isolated> {
    let mut diffs: Vec<_> = (0..v.len())
        .step_by((v.len() / 200_000).max(1) | 1)
        .filter(|i| i % w + step < w)
        .map(|i| (v[i] - v[i + step]).abs())
        .filter(|d| d.is_finite())
        .collect();
    let noise = (median(&mut diffs) * 1.04836).max(0.3 * quantum);
    (0..v.len())
        .into_par_iter()
        .filter_map(|i| {
            let level = around(v, w, h, i, step, |_| false);
            let d = v[i] - level;
            if !d.is_finite() || d.abs() <= (CONTRAST * noise).max(1e-5 * level.abs()) {
                return None;
            }
            let (x, y) = (i % w, i / w);
            // Excès des quatre voisins à la distance donnée, du plus fort au plus
            // faible. Le deuxième décide : deux défauts contigus restent ainsi
            // corrigeables, une étoile fine non.
            let excess = |r: usize, base: &dyn Fn(usize) -> f32| {
                let places = [
                    (x >= r).then(|| i - r),
                    (x + r < w).then(|| i + r),
                    (y >= r).then(|| i - r * w),
                    (y + r < h).then(|| i + r * w),
                ];
                let mut near = places.map(|k| {
                    let e = k.map_or(0., |k| (v[k] - base(k)) * d.signum());
                    if e.is_finite() { e } else { 0. }
                });
                near.sort_by(|a, b| b.total_cmp(a));
                near
            };
            if excess(1, &|k| around(v, w, h, k, step, |j| j == i))[1] >= SPREAD * d.abs() {
                return None;
            }
            let near = excess(step, &|_| level);
            let limit = 0.3 * halo * d.abs();
            // Un voisin plus fort révèle le flanc d'une étoile, pas un défaut.
            let peak = near[0] <= d.abs();
            Some(Isolated {
                index: i,
                bare: limit > 3. * noise && peak && near[1] < limit,
                peak,
            })
        })
        .collect()
}

/// Le ciel vu par un même pixel bouge-t-il assez entre les poses qui le
/// signalent ? Une étoile fine ou rouge, isolée sur un capteur couleur, reste au
/// même endroit du ciel. Un défaut reste au même endroit du capteur.
fn follows_sensor(seen: &[(f64, f64)], motion: f64) -> bool {
    // Plus grand nombre de poses qu'une même étoile peut expliquer. Une étoile
    // peut éclairer le pixel par un flanc, puis par l'autre : essayer aussi les
    // positions intermédiaires.
    let mut cluster = 0;
    for (i, a) in seen.iter().enumerate() {
        for b in &seen[i..] {
            let (x, y) = ((a.0 + b.0) / 2., (a.1 + b.1) / 2.);
            let near = seen.iter().filter(|p| (p.0 - x).hypot(p.1 - y) < motion).count();
            cluster = cluster.max(near);
        }
    }
    seen.len() - cluster >= (seen.len() / 4).max(1)
}

/// Défauts présents sur au moins la moitié des poses examinées, par canal.
/// `poses` donne la position de chaque pose sur le ciel de référence et `width`
/// la plus petite largeur d'étoile. Un défaut se reconnaît à sa place fixe sur le
/// capteur, ou à l'absence de halo si les étoiles sont assez larges. Sans l'un ni
/// l'autre, la recherche est impossible (`None`) : le doute profite aux étoiles.
/// `quantum` est le pas de numérisation des fichiers entiers, 0 sinon.
pub(crate) fn defects(
    poses: &[Transform],
    bayer: bool,
    quantum: f32,
    star: f32,
    (width, height): (usize, usize),
    mut load: impl FnMut(usize) -> Result<Image>,
) -> Result<Option<Vec<Vec<usize>>>> {
    let chosen = examined(poses.len());
    let motion = if bayer { MOTION.max(RED * star as f64) } else { MOTION };
    // Une rotation déplace les coins sans déplacer le centre.
    let moves = [(0, 0), (width, 0), (0, height), (width, height)]
        .iter()
        .any(|&(x, y)| {
            let seen: Vec<_> = chosen.iter().map(|&k| poses[k].map(x as f64, y as f64)).collect();
            follows_sensor(&seen, MOTION)
        });
    let step = 1 + usize::from(bayer);
    let halo = halo(star, step);
    if poses.len() < 2 || (!moves && halo == 0.) {
        return Ok(None);
    }
    // Un bit par pose examinée, puis les seules poses où le pixel domine ses
    // voisins, et le nombre de poses sans halo.
    let mut votes: Vec<Vec<(u16, u16, u8)>> = vec![];
    for (n, &k) in chosen.iter().enumerate() {
        let im = load(k)?;
        votes.resize_with(im.channels(), || vec![(0, 0, 0); im.plane_len()]);
        for (c, v) in votes.iter_mut().enumerate() {
            for p in isolated(im.plane(c), im.width(), im.height(), step, quantum, halo) {
                let vote = &mut v[p.index];
                vote.0 |= 1 << n;
                vote.1 |= u16::from(p.peak) << n;
                vote.2 += u8::from(p.bare);
            }
        }
    }
    let needed = chosen.len().div_ceil(2).max(2) as u32;
    let confirmed = |i: usize, (bits, peaks, bare): (u16, u16, u8)| {
        let seen = |bits: u16| -> Vec<_> {
            chosen
                .iter()
                .enumerate()
                .filter(|(n, _)| bits & (1 << n) != 0)
                .map(|(_, &k)| poses[k].map((i % width) as f64, (i / width) as f64))
                .collect()
        };
        u32::from(bare) >= needed
            || follows_sensor(&seen(bits), motion)
            || peaks.count_ones() >= needed && follows_sensor(&seen(peaks), MOTION)
    };
    let found = votes
        .iter()
        .map(|v| {
            (0..v.len())
                .filter(|&i| v[i].0.count_ones() >= needed && confirmed(i, v[i]))
                .collect()
        })
        .collect();
    Ok(Some(found))
}

/// Réunit deux listes de défauts, canal par canal.
pub(crate) fn union(a: &[Vec<usize>], b: &[Vec<usize>]) -> Vec<Vec<usize>> {
    (0..a.len().max(b.len()))
        .map(|c| {
            let mut list: Vec<_> = a.get(c).into_iter().chain(b.get(c)).flatten().copied().collect();
            list.sort_unstable();
            list.dedup();
            list
        })
        .collect()
}

/// Remplace chaque défaut par la médiane de ses voisins sains de même couleur.
pub(crate) fn repair(im: &mut Image, defects: &[Vec<usize>], bayer: bool) {
    let (w, h) = (im.width(), im.height());
    for (c, list) in defects.iter().enumerate() {
        let plane = im.plane(c);
        let values: Vec<_> = list
            .par_iter()
            .map(|&i| {
                around(plane, w, h, i, 1 + usize::from(bayer), |k| {
                    list.binary_search(&k).is_ok()
                })
            })
            .collect();
        let plane = im.plane_mut(c);
        for (&i, v) in list.iter().zip(values) {
            // Entouré de défauts, le pixel est laissé aux autres poses.
            plane[i] = v;
        }
    }
}
