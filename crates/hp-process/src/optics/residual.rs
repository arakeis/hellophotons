//! Répartition angulaire du signal stellaire résiduel. On conserve le profil
//! radial mesuré et on ne traite qu'une déformation partagée par les voisines.
use super::{Image, Job, ProcessError, median_in_place, noise};

const R: usize = 9;
const SIDE: usize = 2 * R + 1;
const N: usize = SIDE * SIDE;
const LOCAL: usize = 192;
const MIN_NEIGHBORS: usize = 8;
type Stamp = [f32; N];

fn xy(i: usize) -> (f32, f32) {
    ((i % SIDE) as f32 - R as f32, (i / SIDE) as f32 - R as f32)
}

fn index(center: usize, w: usize, n: usize) -> usize {
    center - R * (w + 1) + n / SIDE * w + n % SIDE
}

fn sky(p: &Stamp) -> (f32, f32) {
    let mut ring = [0.; N];
    let mut count = 0;
    for (i, &v) in p.iter().enumerate() {
        let (x, y) = xy(i);
        if x * x + y * y >= 64. {
            ring[count] = v;
            count += 1;
        }
    }
    let ring = &mut ring[..count];
    let level = median_in_place(ring);
    for v in ring.iter_mut() {
        *v = (*v - level).abs();
    }
    (level, (1.4826 * median_in_place(ring)).max(1e-8))
}

struct Moments {
    x: f32,
    y: f32,
    size: f32,
    e: [f32; 2],
}

impl Moments {
    fn elongation(&self) -> f32 {
        self.e[0].hypot(self.e[1])
    }
}

fn moments(p: &Stamp, floor: f32) -> Option<Moments> {
    let mut m = [0.; 6];
    for (i, &v) in p.iter().enumerate() {
        let (x, y) = xy(i);
        let f = (v - floor).max(0.) * ((56.25 - x * x - y * y) / 14.).clamp(0., 1.);
        for (sum, a) in m.iter_mut().zip([1., x, y, x * x, y * y, x * y]) {
            *sum += f * a;
        }
    }
    let [flux, sx, sy, xx, yy, xy] = m;
    if flux <= 0. {
        return None;
    }
    let (x, y) = (sx / flux, sy / flux);
    let (a, b, d) = (xx / flux - x * x, yy / flux - y * y, xy / flux - x * y);
    let size = a + b;
    (size > 0.).then_some(Moments {
        x,
        y,
        size,
        e: [(a - b) / size, 2. * d / size],
    })
}

struct Star {
    x: usize,
    y: usize,
    shape: Moments,
    radius: f32,
}

fn measure(p: &Stamp, x: usize, y: usize) -> Option<Star> {
    if p.iter().any(|&v| !(v > 0. && v < 0.995)) {
        return None;
    }
    let (bg, sigma) = sky(p);
    let peak = p[N / 2] - bg;
    if peak < 14. * sigma {
        return None;
    }
    let shape = moments(p, bg + 2. * sigma)?;
    if !(3. ..=14.).contains(&shape.size) || shape.x.hypot(shape.y) > 1.65 || shape.elongation() > 0.55 {
        return None;
    }
    let radius = clear_radius(p, &shape, peak, bg, sigma)?;
    Some(Star { x, y, shape, radius })
}

fn clear_radius(p: &Stamp, shape: &Moments, peak: f32, bg: f32, sigma: f32) -> Option<f32> {
    // Ne pas absorber une étoile double ou les ailes d'un autre pic.
    let mut radius = 7_f32;
    for i in SIDE + 1..N - SIDE - 1 {
        let (u, v) = xy(i);
        let r = u.hypot(v);
        if !(2.5..=8.).contains(&r) {
            continue;
        }
        let s = p[i] - bg;
        if s > (5. * sigma).max(0.055 * peak)
            && [1, SIDE - 1, SIDE, SIDE + 1]
                .iter()
                .all(|&j| p[i] >= p[i - j] && p[i] >= p[i + j])
        {
            return None;
        }
        // Mesurer la couronne depuis le barycentre, décalé du maximum en présence de coma.
        let distance = (u - shape.x).hypot(v - shape.y);
        if distance >= 6. && s > (0.18 * peak).max(5. * sigma) {
            radius = radius.min(distance - 0.75);
        }
    }
    if radius < 4.5 {
        return None;
    }
    Some(radius)
}

// Le double angle des moments permet de comparer des axes, même de part
// et d'autre de 180°. La cible ne contribue jamais à son propre support.
fn supported(s: &Star, neighbors: impl Iterator<Item = [f32; 2]>) -> bool {
    let mut sum = [0.; 2];
    let mut count = 0;
    for e in neighbors {
        sum[0] += e[0];
        sum[1] += e[1];
        count += 1;
    }
    let norm = sum[0].hypot(sum[1]);
    count >= MIN_NEIGHBORS
        && norm > 0.09 * count as f32
        && s.shape.e[0] * sum[0] + s.shape.e[1] * sum[1] > 0.72 * norm * s.shape.elongation()
}

// Les moments encodent le double de l'angle. Un cosinus de 0,5
// correspond donc à un écart de 30° entre les axes d'allongement.
fn aligned(s: &Star, e: [f32; 2]) -> bool {
    s.shape.e[0] * e[0] + s.shape.e[1] * e[1] > 0.5 * s.shape.elongation() * e[0].hypot(e[1])
}

fn angular_mean(p: &Stamp, x: f32, y: f32, r: f32, directions: &[(f32, f32)]) -> f32 {
    let mut total = 0.;
    for &(dx, dy) in directions {
        let (u, v) = (R as f32 + x + r * dx, R as f32 + y + r * dy);
        let (i, j) = (u.floor() as usize, v.floor() as usize);
        let (a, b) = (u - i as f32, v - j as f32);
        let n = j * SIDE + i;
        total += (1. - b) * ((1. - a) * p[n] + a * p[n + 1]) + b * ((1. - a) * p[n + SIDE] + a * p[n + SIDE + 1]);
    }
    total / directions.len() as f32
}

fn balance(p: &Stamp, shape: &Moments, radius: f32, reference: bool, directions: &[(f32, f32)]) -> Option<Stamp> {
    let (bg, sigma) = sky(p);
    let floor = bg + 2. * sigma;
    if p[N / 2] - bg < 8. * sigma {
        return None;
    }
    let before = moments(p, floor)?;
    let (x, y) = (shape.x, shape.y);
    let mut delta = [0.; N];
    let (mut add, mut remove) = (0., 0.);
    for (n, d) in delta.iter_mut().enumerate() {
        let (u, v) = xy(n);
        let r = (u - x).hypot(v - y);
        if r >= radius {
            continue;
        }
        let mean = angular_mean(p, x, y, r, directions);
        let diff = mean - p[n];
        // Conserver les fluctuations au niveau du bruit et ne jamais
        // prélever de flux sur le fond du ciel.
        let signal = (diff.abs() - sigma).max(0.) * diff.signum();
        *d = signal.max(-(p[n] - floor).max(0.)) * ((radius - r) / 1.5).min(1.);
        add += d.max(0.);
        remove += (-*d).max(0.);
    }
    if add <= 0. || remove <= 0. {
        return None;
    }
    let amount = add.min(remove) * 0.84;
    let mut result = *p;
    for (v, d) in result.iter_mut().zip(delta) {
        *v += d * (amount / if d > 0. { add } else { remove });
    }
    let after = moments(&result, floor)?;
    if (after.x - before.x).hypot(after.y - before.y) > 0.3
        || after.size > 1.07 * before.size
        || after.elongation() > before.elongation() + 0.01
        || (reference && after.elongation() > 0.9 * before.elongation())
    {
        return None;
    }
    Some(result)
}

pub(super) fn correct(source: &Image, output: &mut Image, job: &Job, expand: bool) -> Result<usize, ProcessError> {
    job.step(0.)?;
    let (w, h) = (output.width(), output.height());
    if w <= 2 * R || h <= 2 * R {
        return Ok(0);
    }
    let middle = output.channels() / 2;
    let p = output.plane(middle);
    let threshold = 8. * noise(p, w);
    let mut stars = Vec::new();
    let nx = w.div_ceil(LOCAL);
    let ny = h.div_ceil(LOCAL);
    let mut bins = vec![Vec::new(); nx * ny];
    let limit = if expand {
        (w.min(h) / 5).clamp(LOCAL, 512)
    } else {
        LOCAL
    };
    for y in R..h - R {
        if y % 64 == 0 {
            job.step(0.45 * y as f32 / h as f32)?;
        }
        for x in R..w - R {
            let i = y * w + x;
            let peak = p[i];
            if peak <= p[i - 1]
                || peak <= p[i + 1]
                || peak <= p[i - w]
                || peak <= p[i + w]
                || peak <= 0.25 * (p[i - 6] + p[i + 6] + p[i - 6 * w] + p[i + 6 * w]) + threshold
                || [w - 1, w + 1].iter().any(|&j| peak <= p[i - j] || peak <= p[i + j])
            {
                continue;
            }
            let stamp = std::array::from_fn(|n| p[index(i, w, n)]);
            if let Some(star) = measure(&stamp, x, y) {
                bins[y / LOCAL * nx + x / LOCAL].push(stars.len());
                stars.push(star);
            }
        }
    }
    let directions: [_; 16] = std::array::from_fn(|n| (std::f32::consts::TAU * n as f32 / 16.).sin_cos());
    let mut patches = Vec::new();
    for (id, s) in stars.iter().enumerate() {
        if id % 128 == 0 {
            job.step(0.45 + 0.5 * id as f32 / stars.len() as f32)?;
        }
        if s.shape.elongation() < 0.12 {
            continue;
        }
        let (col, row) = (s.x / LOCAL, s.y / LOCAL);
        let mut radius = s.radius;
        let mut neighbors = Vec::new();
        let mut collect = |inner: usize, outer: usize, neighbors: &mut Vec<[f32; 2]>| {
            let span = outer.div_ceil(LOCAL);
            for j in row.saturating_sub(span)..=(row + span).min(ny - 1) {
                for i in col.saturating_sub(span)..=(col + span).min(nx - 1) {
                    for &k in &bins[j * nx + i] {
                        if k == id {
                            continue;
                        }
                        let b = &stars[k];
                        let dx = s.x as f32 - b.x as f32;
                        let dy = s.y as f32 - b.y as f32;
                        let distance2 = dx * dx + dy * dy;
                        if distance2 > (outer * outer) as f32 || distance2 <= (inner * inner) as f32 {
                            continue;
                        }
                        if dx.abs() < (2 * R) as f32 && dy.abs() < (2 * R) as f32 {
                            radius = radius.min(0.5 * (dx + s.shape.x - b.shape.x).hypot(dy + s.shape.y - b.shape.y));
                        }
                        neighbors.push(b.shape.e);
                    }
                }
            }
        };
        collect(0, LOCAL, &mut neighbors);
        // Ne jamais invalider le verdict d'un voisinage suffisant, ni
        // extrapoler sans témoin proche ou contre l'avis des proches.
        if limit > LOCAL && (1..MIN_NEIGHBORS).contains(&neighbors.len()) && neighbors.iter().all(|&e| aligned(s, e)) {
            collect(LOCAL, limit, &mut neighbors);
            if neighbors.iter().filter(|&&e| aligned(s, e)).count() * 4 < neighbors.len() * 3 {
                continue;
            }
        }
        if radius < 4.5 || !supported(s, neighbors.into_iter()) {
            continue;
        }
        let center = s.y * w + s.x;
        // Un compagnon peut être visible dans une seule couleur. Réduire
        // le disque commun ou renoncer aux trois canaux ensemble.
        let mut blocks = Vec::with_capacity(output.channels());
        for c in 0..output.channels() {
            let input = source.plane(c);
            let block: Stamp = std::array::from_fn(|n| output.plane(c)[index(center, w, n)]);
            if (0..N).any(|n| {
                [input[index(center, w, n)], block[n]]
                    .iter()
                    .any(|&v| !(v > 0. && v < 0.995))
            }) {
                break;
            }
            if c != middle {
                let (bg, sigma) = sky(&block);
                let Some(limit) = clear_radius(&block, &s.shape, block[N / 2] - bg, bg, sigma) else {
                    break;
                };
                radius = radius.min(limit);
            }
            blocks.push(block);
        }
        if blocks.len() != output.channels() {
            continue;
        }
        let patch = blocks
            .iter()
            .enumerate()
            .map(|(c, block)| balance(block, &s.shape, radius, c == middle, &directions))
            .collect::<Option<Vec<_>>>();
        if let Some(patch) = patch {
            patches.push((center, s, radius, patch));
        }
    }
    // Décider sur une image immuable, puis écrire les disques disjoints.
    for (i, (center, s, radius, patch)) in patches.iter().enumerate() {
        if i % 128 == 0 {
            job.step(0.95 + 0.05 * i as f32 / patches.len() as f32)?;
        }
        for (c, block) in patch.iter().enumerate() {
            let p = output.plane_mut(c);
            for (n, &v) in block.iter().enumerate() {
                let (x, y) = xy(n);
                if (x - s.shape.x).hypot(y - s.shape.y) < *radius {
                    p[index(*center, w, n)] = v;
                }
            }
        }
    }
    Ok(patches.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    const W: usize = 180;
    const MID: usize = 90 * W + 90;

    fn field() -> Image {
        let mut img = Image::black(W, W, 3).unwrap();
        for c in 0..3 {
            let p = img.plane_mut(c);
            p.fill(0.007);
            for y in (18..W).step_by(36) {
                for x in (18..W).step_by(36) {
                    for i in 0..N {
                        let (u, v) = xy(i);
                        let wing = 0.28 * (-0.5 * ((u + 2.8).powi(2) / 3.2 + v * v / 2.5)).exp();
                        let core = (-0.5 * (u * u / 4.0 + v * v / 2.8)).exp();
                        p[index(y * W + x, W, i)] += (0.12 + 0.04 * c as f32) * (core + wing);
                    }
                }
            }
        }
        img
    }

    fn stamp(img: &Image, c: usize) -> Stamp {
        std::array::from_fn(|i| img.plane(c)[index(MID, W, i)])
    }

    #[test]
    fn shared_wings_get_rounder_without_moving_the_star_or_losing_flux() {
        let src = field();
        let mut out = src.clone();
        assert_eq!(correct(&src, &mut out, &Job::new(), true).unwrap(), 25);
        for c in 0..3 {
            let a = stamp(&src, c);
            let b = stamp(&out, c);
            let m = moments(&a, 0.007).unwrap();
            let n = moments(&b, 0.007).unwrap();
            assert!(n.elongation() < 0.5 * m.elongation());
            assert!((m.x - n.x).hypot(m.y - n.y) < 0.15);
            assert!(b.iter().all(|v| *v >= 0.007));
            let diff: f64 = a.iter().zip(b).map(|(&x, y)| (x - y) as f64).sum();
            assert!(diff.abs() < 1e-6);
        }
    }

    #[test]
    fn protects_companions_even_in_one_colour_and_invalid_or_clipped_pixels() {
        for (c, offset, value) in [(0, 5, 0.1), (1, 5, 0.1), (2, 2, 1.), (1, 6, f32::NAN), (0, 4, 0.)] {
            let mut src = field();
            src.plane_mut(c)[MID + offset] = value;
            let mut out = src.clone();
            correct(&src, &mut out, &Job::new(), true).unwrap();
            for channel in 0..3 {
                assert_eq!(
                    stamp(&src, channel).map(f32::to_bits),
                    stamp(&out, channel).map(f32::to_bits)
                );
            }
        }
    }

    #[test]
    fn sparse_field_requires_nearby_confirmation_and_eight_independent_neighbors() {
        const WIDTH: usize = 1200;
        const CENTER: usize = (WIDTH / 2) * (WIDTH + 1);
        let profile = stamp(&field(), 1);
        let run = |expand, near: Option<bool>, outer: usize, opposed: usize| {
            let mut src = Image::black(WIDTH, WIDTH, 1).unwrap();
            src.data_mut().fill(0.007);
            let mut place = |center, rotate| {
                for n in 0..N {
                    let k = if rotate { (n % SIDE) * SIDE + n / SIDE } else { n };
                    src.plane_mut(0)[index(center, WIDTH, n)] = profile[k];
                }
            };
            place(CENTER, false);
            if let Some(rotate) = near {
                place(CENTER + 100, rotate);
            }
            // Un anneau de rayon 220 px, hors du voisinage historique.
            for i in 0..outer {
                let angle = std::f32::consts::TAU * i as f32 / outer as f32;
                let x = (600.0 + 220.0 * angle.cos()).round() as usize;
                let y = (600.0 + 220.0 * angle.sin()).round() as usize;
                place(y * WIDTH + x, i < opposed);
            }
            let mut out = src.clone();
            correct(&src, &mut out, &Job::new(), expand).unwrap();
            std::array::from_fn::<_, N, _>(|n| out.plane(0)[index(CENTER, WIDTH, n)])
        };
        assert_eq!(run(false, Some(false), 7, 0), profile);
        assert_eq!(run(true, Some(false), 6, 0), profile);
        assert_eq!(run(true, None, 9, 0), profile);
        assert_eq!(run(true, Some(true), 9, 0), profile);
        assert_eq!(run(true, Some(false), 9, 3), profile);
        let corrected = run(true, Some(false), 7, 0);
        let before = moments(&profile, 0.007).unwrap();
        let after = moments(&corrected, 0.007).unwrap();
        assert!(after.elongation() < 0.9 * before.elongation());
        let drift: f64 = profile.iter().zip(corrected).map(|(&a, b)| f64::from(a - b)).sum();
        assert!(drift.abs() < 1e-6);
    }

    #[test]
    fn no_correction_without_local_agreement() {
        let src = field();
        let s = measure(&stamp(&src, 1), 90, 90).unwrap();
        assert!(!supported(&s, std::iter::repeat_n(s.shape.e, 7)));
        assert!(!supported(&s, std::iter::repeat_n([-0.25, 0.], 16)));
        assert!(!supported(&s, [[0.25, 0.], [-0.25, 0.]].into_iter().cycle().take(16)));
        let mut single = Image::black(W, W, 1).unwrap();
        single.data_mut().fill(0.007);
        for (i, v) in stamp(&src, 1).into_iter().enumerate() {
            single.plane_mut(0)[index(MID, W, i)] = v;
        }
        let mut out = single.clone();
        assert_eq!(correct(&single, &mut out, &Job::new(), true).unwrap(), 0);
        assert_eq!(out.data(), single.data());
    }
}
