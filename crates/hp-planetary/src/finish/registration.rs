use super::{Alignment, Error, Offset, progress};
use hp_core::{Image, Job};

/// Corrélation des gradients avec le vert. La suggestion est indépendante de la
/// recette et peut être refusée. Ne jamais extrapoler un pic en bord de recherche.
pub fn suggest(image: &Image, job: &Job) -> Result<Option<Alignment>, Error> {
    progress(job, 0.)?;
    let (w, h) = (image.width(), image.height());
    if image.channels() != 3 || w.min(h) < 24 {
        return Ok(None);
    }
    let gradient = |p: &[f32], i: usize| (p[i + 1] - p[i - 1], p[i + w] - p[i - w]);
    let mut points = Vec::new();
    for y in 7..h - 7 {
        for x in 7..w - 7 {
            let i = y * w + x;
            let (gx, gy) = gradient(image.plane(1), i);
            let power = gx * gx + gy * gy;
            if power > 1e-5 {
                points.push((i, gx, gy, power))
            }
        }
    }
    if points.len() < 32 {
        return Ok(None);
    }
    if points.len() > 8192 {
        points.select_nth_unstable_by(8192, |a, b| b.3.total_cmp(&a.3));
        points.truncate(8192);
    }
    let estimate = |c: usize, job: &Job| -> Result<Option<Offset>, Error> {
        let p = image.plane(c);
        let mut scores = [[0.; 13]; 13];
        let (mut best, mut bx, mut by) = (0.7, 0, 0);
        for (y, row) in scores.iter_mut().enumerate() {
            progress(job, y as f32 / 13.)?;
            for (x, score) in row.iter_mut().enumerate() {
                let (mut dot, mut g2, mut p2, mut used) = (0f64, 0f64, 0f64, 0);
                for &(i, gx, gy, power) in &points {
                    let (px, py) = gradient(p, i + y * w + x - 6 * w - 6);
                    if px.is_finite() && py.is_finite() {
                        dot += (gx * px + gy * py) as f64;
                        g2 += power as f64;
                        p2 += (px * px + py * py) as f64;
                        used += 1;
                    }
                }
                if used * 10 >= points.len() * 9 && p2 > 1e-8 {
                    *score = (dot / (g2 * p2).sqrt()) as f32;
                    if *score > best {
                        best = *score;
                        bx = x;
                        by = y
                    }
                }
            }
        }
        if bx == 0 || bx == 12 || by == 0 || by == 12 {
            return Ok(None);
        }
        let refine = |i: usize, l: f32, r: f32| {
            let curvature = 2. * best - l - r;
            (curvature > 1e-5).then_some(i as f32 - 6. + 0.5 * (r - l) / curvature)
        };
        let dx = refine(bx, scores[by][bx - 1], scores[by][bx + 1]);
        let dy = refine(by, scores[by - 1][bx], scores[by + 1][bx]);
        Ok(dx.zip(dy).map(|(dx, dy)| Offset { dx, dy }))
    };
    let red = estimate(0, &job.segment(0., 0.5))?;
    let blue = estimate(2, &job.segment(0.5, 1.))?;
    progress(job, 1.)?;
    Ok(red.zip(blue).map(|(red, blue)| Alignment { red, blue }))
}
