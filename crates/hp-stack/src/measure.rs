use super::*;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Metrics {
    /// Seulement pour les images sans type. Un ancien inventaire ne vaut pas mesure.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bright_structure: Option<bool>,
    pub stars: usize,
    pub width: f32,
    pub round: f32,
    pub background: f32,
    pub noise: f32,
    pub gradient: f32,
    pub saturation: f32,
    pub invalid: f32,
    pub trail: Option<[f32; 4]>,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct Star {
    pub x: f64,
    pub y: f64,
    pub flux: f32,
}

pub(crate) fn luminance(im: &Image) -> (Vec<f32>, usize, usize, usize) {
    let (w, h) = (im.width(), im.height());
    let step = if w.min(h) >= 400 { 2 } else { 1 };
    let (nx, ny) = (w / step, h / step);
    let pix = |i: usize| {
        if im.channels() == 1 {
            im.data()[i]
        } else {
            (im.plane(0)[i] + 2. * im.plane(1)[i] + im.plane(2)[i]) * 0.25
        }
    };
    let mut l = Vec::with_capacity(nx * ny);
    for y in 0..ny {
        for x in 0..nx {
            let i = step * (y * w + x);
            l.push(if step == 2 {
                (pix(i) + pix(i + 1) + pix(i + w) + pix(i + w + 1)) * 0.25
            } else {
                pix(i)
            });
        }
    }
    (l, nx, ny, step)
}

pub(crate) fn analyse(im: &Image, f: &Frame, detect: bool) -> (Metrics, Vec<Star>) {
    let (v, w, h, step) = luminance(im);
    let mut samples = sample(&v);
    let mut m = Metrics::default();
    if samples.is_empty() {
        m.invalid = 1.;
        return (m, vec![]);
    }
    m.background = median(&mut samples);
    m.invalid = v.iter().filter(|x| !x.is_finite()).count() as f32 / v.len() as f32;
    // La moyenne d'un bloc Bayer peut masquer la saturation d'une couleur.
    let raw = if f.kind == Kind::Flat {
        sample(im.data())
    } else {
        samples
    };
    let ceiling = if f.bits < 0 && m.background > 2. {
        65535.
    } else {
        f.scale()
    };
    m.saturation = raw.iter().filter(|x| **x >= ceiling * 0.9997).count() as f32 / raw.len().max(1) as f32;
    let mut diff = vec![];
    let mut boxes = vec![];
    for y in (0..h).step_by((h / 12).max(1)) {
        for x in (0..w).step_by((w / 16).max(1)) {
            let mut local = Vec::new();
            for j in (y..(y + h / 12).min(h)).step_by(4) {
                for i in (x..(x + w / 16).min(w.saturating_sub(1))).step_by(4) {
                    let k = j * w + i;
                    if v[k].is_finite() && v[k + 1].is_finite() {
                        local.push(v[k]);
                        diff.push((v[k] - v[k + 1]).abs());
                    }
                }
            }
            if !local.is_empty() {
                boxes.push(median(&mut local));
            }
        }
    }
    if !boxes.is_empty() {
        boxes.sort_by(f32::total_cmp);
        m.gradient = boxes[boxes.len() * 95 / 100] - boxes[boxes.len() / 20];
    }
    m.noise = (median(&mut diff) * 1.04836).max(1e-12);
    if !detect || w.min(h) < 15 {
        return (m, vec![]);
    }
    if f.kind == Kind::Unknown {
        // Plancher de la maquette sur 16 bits (60 ADU), même fraction
        // sur 8 bits. Ne pas présumer de la dynamique des FITS flottants.
        let floor = match f.bits {
            8 | 16 => f.scale() * (60. / 65535.),
            _ => 0.,
        };
        m.bright_structure = Some(bright_structure(&v, w, h, m.background + (8. * m.noise).max(floor)));
    }
    let mut stars = vec![];
    let mut widths = vec![];
    let mut rounds = vec![];
    let threshold = m.background + 6. * m.noise;
    for y in 6..h - 6 {
        for x in 6..w - 6 {
            let i = y * w + x;
            let center = v[i];
            if !center.is_finite() || center <= threshold {
                continue;
            }
            if (y - 3..=y + 3)
                .any(|j| (x - 3..=x + 3).any(|k| v[j * w + k] > center || (j * w + k < i && v[j * w + k] == center)))
            {
                continue;
            }
            let mut border = [0.; 40];
            let mut k = 0;
            for j in y - 5..=y + 5 {
                for u in x - 5..=x + 5 {
                    if j.abs_diff(y) == 5 || u.abs_diff(x) == 5 {
                        border[k] = v[j * w + u];
                        k += 1;
                    }
                }
            }
            let bg = median(&mut border);
            let peak = center - bg;
            if !bg.is_finite() || peak < 6. * m.noise {
                continue;
            }
            let (mut sum, mut sx, mut sy, mut xx, mut xy, mut yy) = (0., 0., 0., 0., 0., 0.);
            for j in y - 3..=y + 3 {
                for u in x - 3..=x + 3 {
                    let q = (v[j * w + u] - bg - 0.035 * peak).max(0.);
                    let (a, b) = (u as f32 - x as f32, j as f32 - y as f32);
                    sum += q;
                    sx += a * q;
                    sy += b * q;
                    xx += a * a * q;
                    yy += b * b * q;
                    xy += a * b * q;
                }
            }
            if sum < 1.6 * peak || sum > 26. * peak || !sum.is_finite() {
                continue;
            }
            sx /= sum;
            sy /= sum;
            if sx.hypot(sy) > 1.5 {
                continue;
            }
            xx = xx / sum - sx * sx;
            yy = yy / sum - sy * sy;
            xy = xy / sum - sx * sy;
            let d = (xx - yy).hypot(2. * xy);
            let t = xx + yy;
            if t <= d || t < 0.24 {
                continue;
            }
            let s = step as f32;
            widths.push(2.355 * (t / 2.).sqrt() * s);
            rounds.push(((t - d) / (t + d)).sqrt());
            stars.push(Star {
                x: ((x as f32 + sx + 0.5) * s - 0.5) as f64,
                y: ((y as f32 + sy + 0.5) * s - 0.5) as f64,
                flux: sum,
            });
        }
    }
    stars.sort_by(|a, b| b.flux.total_cmp(&a.flux));
    m.stars = stars.len();
    m.width = median(&mut widths);
    m.round = median(&mut rounds);
    stars.truncate(1800);
    if w.min(h) > 200 {
        m.trail = trail(&v, w, h, step, m.noise)
    }
    (m, stars)
}

// Les pixels chauds peuvent donner des milliers de maxima sur un vrai dark.
// Au centre (hors lueur des bords), le seuil après médiane 3×3 équivaut
// à cinq voisins sur neuf au-dessus du seuil. Chercher une plage connexe.
fn bright_structure(pixels: &[f32], w: usize, h: usize, limit: f32) -> bool {
    let mut mask = vec![false; pixels.len()];
    let (dx, dy) = ((w / 20).max(1), (h / 20).max(1));
    for y in dy..h - dy {
        for x in dx..w - dx {
            let i = y * w + x;
            if pixels[i - w..=i - w + 1].iter().all(|v| *v <= limit)
                && pixels[i - 1..=i + 1].iter().all(|v| *v <= limit)
            {
                continue;
            }
            mask[i] = [i - w, i, i + w]
                .iter()
                .flat_map(|&j| &pixels[j - 1..=j + 1])
                .filter(|&&v| v > limit)
                .count()
                >= 5;
        }
    }
    let mut todo = Vec::new();
    for i in 0..mask.len() {
        if !mask[i] {
            continue;
        }
        todo.push(i);
        mask[i] = false;
        let mut size = 0;
        while let Some(j) = todo.pop() {
            size += 1;
            if size >= 9 {
                return true;
            }
            for k in [j - 1, j + 1, j - w, j + w] {
                if mask[k] {
                    mask[k] = false;
                    todo.push(k);
                }
            }
        }
    }
    false
}

#[test]
fn isolated_hot_pixels_are_not_a_field() {
    let mut v = vec![15.; 128 * 128];
    for i in (0..v.len()).step_by(17) {
        v[i] = 900.;
    }
    assert!(!bright_structure(&v, 128, 128, 47.));
    for y in 40..45 {
        v[y * 128 + 50..y * 128 + 55].fill(200.);
    }
    assert!(bright_structure(&v, 128, 128, 47.));
}

// Recherche de lignes par votes sur les pixels qui dépassent les deux bandes
// latérales. Un segment doit être soutenu sur sa longueur, pas seulement au cœur d'une étoile.
fn trail(v: &[f32], w: usize, h: usize, step: usize, noise: f32) -> Option<[f32; 4]> {
    let mut best = 0.0f32;
    let mut found = None;
    for flip in [false, true] {
        let (nx, ny) = if flip { (h, w) } else { (w, h) };
        let px = |x: usize, y: usize| if flip { v[x * w + y] } else { v[y * w + x] };
        let mut points = vec![];
        for x in (0..nx).step_by(4) {
            for y in (7..ny - 7).step_by(2) {
                let z = px(x, y);
                if z.is_finite()
                    && z - px(x, y - 7) > noise * 2.5
                    && z - px(x, y + 7) > noise * 2.5
                    && z >= px(x, y - 2)
                    && z >= px(x, y + 2)
                {
                    points.push((x as f32, y as f32));
                }
            }
        }
        if points.len() > 40000 {
            continue;
        }
        let mut bins = vec![0u32; (ny + 2 * nx) / 4 + 4];
        for k in -100..=100 {
            let slope = k as f32 / 100.;
            bins.fill(0);
            for &(x, y) in &points {
                bins[((y + nx as f32 - slope * x) * 0.25) as usize] += 1;
            }
            let (idx, &votes) = bins.iter().enumerate().max_by_key(|(_, n)| *n)?;
            if votes < 25 {
                continue;
            }
            let intercept = (idx * 4 + 2) as f32 - nx as f32;
            let mut n = 0;
            let mut hit = 0;
            let mut first = 0;
            let mut last = 0;
            for x in (0..nx).step_by(2) {
                let y = (intercept + slope * x as f32).round() as isize;
                if y < 10 || y + 10 >= ny as isize {
                    continue;
                }
                let y = y as usize;
                if n == 0 {
                    first = x;
                }
                last = x;
                n += 1;
                let core = (y - 2..=y + 2).map(|j| px(x, j)).sum::<f32>() * 0.2;
                if core - (px(x, y - 9) + px(x, y + 9)) * 0.5 > noise * 1.6 {
                    hit += 1
                }
            }
            let score = hit as f32 / (n.max(1) as f32).sqrt();
            if n >= 90 && hit * 4 > n && score > best.max(6.) {
                let a = first as f32;
                let b = last as f32;
                let c = intercept + a * slope;
                let d = intercept + b * slope;
                found = Some((if flip { [c, a, d, b] } else { [a, c, b, d] }).map(|p| p * step as f32));
                best = score;
            }
        }
    }
    found
}
