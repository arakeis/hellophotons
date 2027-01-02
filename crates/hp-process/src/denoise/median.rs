//! Médiane des 25 voisins espacés de `step`, et pixels qui s'en écartent trop.
use rayon::prelude::*;

const LANES: usize = 16;
type Block = [[f32; LANES]; 25];

/// Les 25 voisins de seize pixels consécutifs. Bords répétés.
fn load(src: &[f32], rows: [usize; 5], x: usize, w: usize, step: usize) -> Block {
    let mut block = [[0.0; LANES]; 25];
    for (i, lane) in block.iter_mut().enumerate() {
        let line = &src[rows[i / 5]..rows[i / 5] + w];
        let from = (x + i % 5 * step).checked_sub(2 * step);
        if let Some(from) = from.filter(|from| from + LANES <= w) {
            lane.copy_from_slice(&line[from..from + LANES]);
        } else {
            for (k, v) in lane.iter_mut().enumerate() {
                *v = line[column((x + k).min(w - 1), i % 5, w, step)];
            }
        }
    }
    block
}

fn column(x: usize, k: usize, w: usize, step: usize) -> usize {
    (x + k * step).saturating_sub(2 * step).min(w - 1)
}

fn rows(y: usize, w: usize, h: usize, step: usize) -> [usize; 5] {
    std::array::from_fn(|k| (y + k * step).saturating_sub(2 * step).min(h - 1) * w)
}

/// Médiane de 25 valeurs pour seize pixels à la fois.
/// Parmi 14 valeurs, ni la plus petite ni la plus grande ne peut être la médiane des 25 : on les
/// écarte, on ajoute une nouvelle valeur, et ainsi de suite jusqu'à trois valeurs.
fn median(mut v: Block) -> [f32; LANES] {
    #[inline(always)]
    fn sort(v: &mut Block, i: usize, j: usize) {
        let (a, b) = (v[i], v[j]);
        for k in 0..LANES {
            v[i][k] = if b[k] < a[k] { b[k] } else { a[k] };
            v[j][k] = if b[k] < a[k] { a[k] } else { b[k] };
        }
    }
    const LAST: usize = 13;
    for from in 0..11 {
        let half = (LAST + 1 - from) / 2;
        for i in 0..half {
            sort(&mut v, from + i, LAST - i);
        }
        for i in from + 1..LAST + 1 - half {
            sort(&mut v, from, i);
        }
        for i in from + half..LAST {
            sort(&mut v, i, LAST);
        }
        v[LAST] = v[14 + from];
    }
    sort(&mut v, 11, 12);
    sort(&mut v, 12, 13);
    sort(&mut v, 11, 12);
    v[12]
}

/// Médiane des voisins en chaque pixel.
pub fn neighbours(src: &[f32], w: usize, step: usize) -> Vec<f32> {
    let h = src.len() / w;
    let mut out = vec![0.0; src.len()];
    out.par_chunks_exact_mut(w).enumerate().for_each(|(y, row)| {
        let rows = rows(y, w, h, step);
        for (n, part) in row.chunks_mut(LANES).enumerate() {
            part.copy_from_slice(&median(load(src, rows, n * LANES, w, step))[..part.len()]);
        }
    });
    out
}

/// Copie `src`, sauf les pixels à plus de `limit` de la médiane de leurs voisins : ils la prennent.
pub fn replace_outliers(src: &[f32], out: &mut [f32], w: usize, step: usize, limit: f32) {
    let h = src.len() / w;
    out.par_chunks_exact_mut(w).enumerate().for_each_init(
        || vec![0u32; w],
        |close, (y, row)| {
            let rows = rows(y, w, h, step);
            let line = &src[y * w..(y + 1) * w];
            row.copy_from_slice(line);
            // Si 13 des 25 voisins sont à moins de `limit` du pixel, leur médiane l'est aussi.
            // Inutile alors de la calculer : c'est le cas presque partout.
            close.fill(0);
            // Loin des bords, les voisins se lisent par lignes entières.
            let inside = if w > 4 * step { 2 * step..w - 2 * step } else { 0..0 };
            for start in rows {
                let source = &src[start..start + w];
                for k in 0..5 {
                    for x in (0..inside.start).chain(inside.end..w) {
                        close[x] += u32::from((source[column(x, k, w, step)] - line[x]).abs() <= limit);
                    }
                    let counts = &mut close[inside.clone()];
                    for ((n, v), center) in counts
                        .iter_mut()
                        .zip(source.iter().skip(k * step))
                        .zip(&line[inside.clone()])
                    {
                        *n += u32::from((v - center).abs() <= limit);
                    }
                }
            }
            // Les autres pixels, seize par seize.
            let mut doubtful = (0..w).filter(|&x| close[x] < 13);
            loop {
                let mut batch = [0; LANES];
                let mut count = 0;
                for (slot, x) in batch.iter_mut().zip(&mut doubtful) {
                    *slot = x;
                    count += 1;
                }
                if count == 0 {
                    break;
                }
                let mut block = [[0.0; LANES]; 25];
                for (i, lane) in block.iter_mut().enumerate() {
                    for (v, &x) in lane.iter_mut().zip(&batch) {
                        *v = src[rows[i / 5] + column(x, i % 5, w, step)];
                    }
                }
                let middle = median(block);
                for (&x, m) in batch[..count].iter().zip(middle) {
                    if (row[x] - m).abs() > limit {
                        row[x] = m;
                    }
                }
                if count < LANES {
                    break;
                }
            }
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shortcut_never_changes_the_result() {
        let (w, h) = (61, 47);
        let mut rng = 7u32;
        let src: Vec<f32> = (0..w * h)
            .map(|i| {
                rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
                let peak = if i % 97 == 0 { 4.0 } else { 0.0 };
                (rng >> 8) as f32 / 16777216.0 + peak
            })
            .collect();
        for step in [1, 2, 4, 16, 40] {
            let middle = neighbours(&src, w, step);
            for (i, m) in middle.iter().enumerate() {
                let (x, y) = (i % w, i / w);
                let at = |p: usize, k: usize, n: usize| (p + k * step).saturating_sub(2 * step).min(n - 1);
                let mut v: Vec<f32> = (0..25).map(|k| src[at(y, k / 5, h) * w + at(x, k % 5, w)]).collect();
                v.sort_unstable_by(f32::total_cmp);
                assert_eq!(v[12], *m, "pas {step}, pixel {i}");
            }
            for limit in [0.05, 0.3, 0.6, 2.0] {
                let mut out = vec![0.0; src.len()];
                replace_outliers(&src, &mut out, w, step, limit);
                for ((s, m), o) in src.iter().zip(&middle).zip(&out) {
                    assert_eq!(*o, if (s - m).abs() <= limit { *s } else { *m });
                }
            }
        }
    }
}
