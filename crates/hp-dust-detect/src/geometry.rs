//! Mesure fine d'une ombre ou d'un halo sur les pixels d'origine.
use crate::fit::Problem;
use crate::grid::{Edge, Map, known_median, mean, median_of, percentile, sign};
use crate::polar::{ANGLES, Patch, RINGS, direction, radius as ring_radius};
use crate::source::Source;
use crate::zone::{Refusal, Sign, Zone, in_range};
use std::f64::consts::{PI, SQRT_2};

/// Fonction de répartition de la loi normale, pour un bord flou.
pub fn normal_cdf(v: f64) -> f64 {
    0.5 * libm::erfc(-v / SQRT_2)
}

/// Couronne aux deux bords flous.
pub fn ring(distance: f64, outer: f64, inner: f64, blur: f64) -> f64 {
    normal_cdf((outer - distance) / blur) - normal_cdf((inner - distance) / blur)
}

/// Extrait en logarithme, centré sur la zone et sans pixels chauds.
struct Local {
    map: Map,
    x: f64,
    y: f64,
}

impl Local {
    fn new(source: &Source, x: f64, y: f64, radius: f64, smooth: f64) -> Option<Self> {
        // Coin pair pour ne pas décaler la matrice de Bayer.
        let start = |v: f64| ((v - radius - 3.0).trunc() as isize).div_euclid(2).max(0) as usize * 2;
        let (x0, y0) = (start(x), start(y));
        let x1 = ((x + radius + 4.0) as usize).min(source.width);
        let y1 = ((y + radius + 4.0) as usize).min(source.height);
        if x1 < x0 + 3 || y1 < y0 + 3 {
            return None;
        }
        let mut lost = 0;
        let planes: Vec<Map> = (0..source.planes())
            .map(|c| {
                let mut map = source.patch(c, [x0, y0, x1, y1]);
                for v in &mut map.v {
                    if !v.is_finite() || *v <= 0.0 {
                        *v = f64::NAN;
                        lost += 1;
                    }
                }
                map
            })
            .collect();
        let size = planes[0].v.len();
        if lost as f64 / (size * planes.len()) as f64 > 0.12 {
            return None;
        }
        let scales: Vec<f64> = planes.iter().map(|p| known_median(p.v.iter().copied())).collect();
        let signal = (0..size)
            .map(|i| median_of(planes.iter().zip(&scales).map(|(p, s)| (p.v[i] / s).ln())))
            .collect();
        let signal = Map::new(x1 - x0, y1 - y0, signal);
        // Une petite médiane élimine les pixels chauds sans réduire la résolution.
        let mut map = signal
            .rank(3, 4)
            .zip(&signal, |v, s| if s.is_finite() { v } else { f64::NAN });
        if smooth > 0.0 {
            // Sur une couronne tronquée, stabiliser les secteurs visibles sur
            // quelques pixels. Ne prendre aucune référence hors du capteur.
            let known = map.map(|v| f64::from(u8::from(v.is_finite())));
            let weight = known.gaussian(smooth, (0, 0), Edge::Zero, false);
            let total = map.map(|v| if v.is_finite() { v } else { 0.0 });
            let total = total.gaussian(smooth, (0, 0), Edge::Zero, false);
            let blurred = total.zip(&weight, |t, w| if w < 0.5 { f64::NAN } else { t / w });
            map = blurred.zip(&known, |v, k| if k > 0.0 { v } else { f64::NAN });
        }
        Some(Self {
            map,
            x: x - x0 as f64,
            y: y - y0 as f64,
        })
    }

    fn at(&self, dx: f64, dy: f64) -> f64 {
        self.map.sample(self.x + dx, self.y + dy, Some(f64::NAN))
    }
}

/// Points de mesure en rayons, et leur niveau. Les voisins d'une ligne se suivent en angle.
struct Samples {
    x: Vec<f64>,
    y: Vec<f64>,
    values: Vec<f64>,
    per_ring: usize,
}

/// Remesurer la couronne désignée, même si le petit disque initial était son creux.
fn manual_samples(local: &Local, zone: &Zone) -> Result<(Samples, f64, f64), Refusal> {
    // Médianes locales en coordonnées polaires. Ne pas prolonger le ciel
    // manquant par symétrie ni utiliser les pixels déjà corrigés.
    const CELLS: usize = 24;
    let (s, c) = zone.angle.unwrap_or(0.0).sin_cos();
    let place = |i: usize, k: usize| {
        let r = (i as f64 + 0.5) * 1.8 / 120.0;
        let (sa, ca) = (k as f64 * 2.0 * PI / 120.0).sin_cos();
        let (u, v) = (r * ca, r * sa * zone.axis_ratio.unwrap_or(1.0));
        (c * u - s * v, s * u + c * v)
    };
    let mut grid = vec![f64::NAN; CELLS * CELLS];
    for (n, cell) in grid.iter_mut().enumerate() {
        let known: Vec<f64> = (0..25)
            .map(|m| {
                let (x, y) = place(n / CELLS * 5 + m / 5, n % CELLS * 5 + m % 5);
                local.at(x * zone.radius, y * zone.radius)
            })
            .filter(|v| v.is_finite())
            .collect();
        if known.len() >= 15 {
            *cell = median_of(known);
        }
    }
    // Comparer dans chaque direction le centre, la couronne et le ciel.
    // L'interpolation entre les deux références élimine un gradient linéaire.
    let complete: Vec<usize> = (0..CELLS)
        .filter(|&k| (0..CELLS).all(|i| grid[i * CELLS + k].is_finite()))
        .collect();
    if complete.len() < 12 {
        return Err(Refusal::SkySectors {
            visible: complete.len(),
        });
    }
    let contrast: Vec<f64> = complete
        .iter()
        .map(|&k| {
            let band = |from: usize, to: usize| median_of((from..to).map(|i| grid[i * CELLS + k]));
            let (center, ring, sky) = (band(1, 4), band(7, 12), band(17, 22));
            // Centres des trois bandes en indices de cellule, 2, 9 et 19.
            ring - (center + (sky - center) * (7.0 / 17.0))
        })
        .collect();
    let level = median_of(contrast.iter().copied());
    let same = contrast
        .iter()
        .filter(|&&v| v * sign(level) > 0.25 * level.abs())
        .count();
    let agreement = same as f64 / contrast.len() as f64;
    if level.abs() < 1e-4 || agreement < 0.75 {
        return Err(Refusal::LowContrast);
    }
    let (x, y) = (0..CELLS * CELLS)
        .map(|n| place(n / CELLS * 5 + 2, n % CELLS * 5 + 2))
        .unzip();
    Ok((
        Samples {
            x,
            y,
            values: grid,
            per_ring: CELLS,
        },
        level,
        agreement,
    ))
}

/// Points communs aux propositions du détecteur, sur 78 rayons et 80 directions.
fn detected_samples(local: &Local, zone: &Zone, factor: f64) -> Result<Samples, Refusal> {
    const PER_RING: usize = 80;
    let (mut x, mut y) = (vec![], vec![]);
    for i in 0..78 {
        let r = 0.025 + (1.79 - 0.025) * i as f64 / 77.0;
        for k in 0..PER_RING {
            let (s, c) = (k as f64 * PI / 40.0).sin_cos();
            x.push(r * c);
            y.push(r * s);
        }
    }
    let values: Vec<f64> = (x.iter().zip(&y))
        .map(|(x, y)| local.at(x * zone.radius, y * zone.radius) * factor)
        .collect();
    let known = |v: &[f64]| v.iter().filter(|v| v.is_finite()).count() as f64 / v.len() as f64;
    if known(&values) < 0.94 || known(&values[..60 * PER_RING]) < 0.99 {
        return Err(Refusal::Signal);
    }
    Ok(Samples {
        x,
        y,
        values,
        per_ring: PER_RING,
    })
}

/// Résultat de l'ajustement, en rayons de la proposition.
struct Edges {
    inner: f64,
    blur: f64,
    amp: f64,
    dx: f64,
    dy: f64,
    outer: f64,
    u: f64,
    v: f64,
    scatter: f64,
}

/// Ajuster le ciel incliné, les deux bords flous et le contraste en logarithme.
fn fit_edges(samples: &Samples, locked: Option<&Zone>) -> Option<Edges> {
    // Sur un fond structuré, limiter les déformations que le bruit seul
    // pourrait expliquer. Le poids dépend des écarts entre directions voisines
    // rapportés au contraste détecté. Aucun rappel sur un anneau net.
    let noise = known_median(
        samples
            .values
            .chunks_exact(samples.per_ring)
            .flat_map(|r| r.windows(2))
            .map(|w| (w[1] - w[0]).abs()),
    );
    let points: Vec<[f64; 4]> = (samples.x.iter().zip(&samples.y).zip(&samples.values))
        .filter(|(_, v)| v.is_finite())
        .map(|((&x, &y), &v)| {
            let distance = locked.map_or(0.0, |zone| {
                // Repère du grand axe, le petit axe ramené à la même échelle.
                let (s, c) = zone.angle.unwrap_or(0.0).sin_cos();
                (c * x + s * y).hypot((c * y - s * x) / zone.axis_ratio.unwrap_or(1.0))
            });
            [x, y, v, distance]
        })
        .collect();
    let weight = ((noise - 0.25) / 0.30).clamp(0.0, 1.0) * (points.len() as f64 / 20.0).sqrt();
    let raw = |t: &[f64], [x, y, value, fixed]: [f64; 4]| {
        let (distance, outer) = if let [dx, dy, outer, u, v] = t[6..] {
            // Les composantes de l'ellipticité restent définies pour un cercle.
            let (a, b) = (x - dx, y - dy);
            (((1.0 - u) * a * a + (1.0 + u) * b * b - 2.0 * v * a * b).sqrt(), outer)
        } else {
            (fixed, 1.0)
        };
        t[2] * ring(distance, outer, t[0], t[1]) + t[3] + t[4] * x + t[5] * y - value
    };
    let error = |t: &[f64]| {
        // Coût adouci sur les pixels (étoiles), quadratique sur les écarts
        // géométriques. Le ciel et le contraste restent libres.
        let mut out: Vec<f64> = points
            .iter()
            .map(|&p| {
                let r = raw(t, p);
                r * (2.0 / (1.0 + 1f64.hypot(r / 0.14))).sqrt()
            })
            .collect();
        out.extend([0.33 * (t[0] - 0.32), 0.85 * (t[1] - 0.15)].map(|v| weight * v));
        if let [dx, dy, outer, u, v] = t[6..] {
            out.extend([dx, dy, 0.7 * (outer - 1.0), u, v].map(|v| weight * v));
        }
        out
    };
    let mut t = [0.0; 11];
    t[8] = 1.0;
    let (start, low, high) = (
        [0.34, 0.14, 1.0, 0.0, 0.0, 0.0],
        [-0.3, 0.04, 0.2, -6.0, -6.0, -6.0],
        [0.74, 0.38, 7.0, 6.0, 6.0, 6.0],
    );
    let (success, used) = if locked.is_some() {
        let problem = Problem {
            start,
            low,
            high,
            max_evaluations: 40,
            soft_l1: None,
        };
        let fit = problem.solve(|t| error(t));
        t[..6].copy_from_slice(&fit.x);
        (fit.success, 6)
    } else {
        let join =
            |a: [f64; 6], b: [f64; 5]| -> [f64; 11] { std::array::from_fn(|k| if k < 6 { a[k] } else { b[k - 6] }) };
        let problem = Problem {
            start: join(start, [0.0, 0.0, 1.0, 0.0, 0.0]),
            low: join(low, [-0.37, -0.37, 0.62, -0.24, -0.24]),
            high: join(high, [0.37, 0.37, 1.4, 0.24, 0.24]),
            max_evaluations: 40,
            soft_l1: None,
        };
        let fit = problem.solve(|t| error(t));
        t = fit.x;
        (fit.success, 11)
    };
    let scatter = median_of(points.iter().map(|&p| raw(&t[..used], p).abs()));
    let [inner, blur, amp, _, _, _, dx, dy, outer, u, v] = t;
    success.then_some(Edges {
        inner,
        blur,
        amp,
        dx,
        dy,
        outer,
        u,
        v,
        scatter,
    })
}

/// Ajuster une zone sur l'image d'entrée, jamais sur une correction précédente.
///
/// `locked` impose le centre et l'ellipse. `rescale` retrouve aussi le signe et le
/// contraste, pour un rayon choisi à la main ou une zone proche du bord.
pub fn measure(source: &Source, zone: &Zone, locked: bool, rescale: bool) -> Result<Zone, Refusal> {
    let base = zone.radius;
    let (w, h) = (source.width as f64, source.height as f64);
    let margin = zone.x.min(zone.y).min(w - zone.x).min(h - zone.y);
    let smooth = if rescale && zone.manual && margin <= 0.5 * base {
        0.03 * base
    } else {
        0.0
    };
    let local = Local::new(source, zone.x, zone.y, 1.8 * base + 4.0 * smooth, smooth).ok_or(Refusal::Signal)?;
    let mut item = zone.clone();
    let (samples, magnitude) = if rescale {
        let (mut samples, level, agreement) = manual_samples(&local, zone)?;
        samples.values.iter_mut().for_each(|v| *v /= level);
        item.sign = Sign::of(level);
        item.log_harmonics = None;
        if zone.manual {
            // Aucun score du détecteur pour une création à la main.
            item.score = agreement;
        }
        (samples, level.abs())
    } else {
        let seed = zone.seed_profile.as_ref().unwrap_or(&zone.log_profile);
        let magnitude = seed.iter().fold(0.0, |a: f64, v| a.max(v.abs()));
        if magnitude < 1e-5 {
            return Err(Refusal::LowContrast);
        }
        (
            detected_samples(&local, zone, zone.sign.factor() / magnitude)?,
            magnitude,
        )
    };
    let Edges {
        inner,
        blur,
        amp,
        dx,
        dy,
        outer,
        u,
        v,
        scatter,
    } = fit_edges(&samples, locked.then_some(zone)).ok_or(Refusal::Unstable)?;
    if locked {
        item.angle.get_or_insert(0.0);
        item.axis_ratio.get_or_insert(1.0);
    } else {
        let mut e = u.hypot(v);
        let mut angle = v.atan2(u) / 2.0;
        if e > 0.28 || dx.hypot(dy) > 0.38 {
            return Err(Refusal::Unstable);
        }
        if e < 0.02 {
            (e, angle) = (0.0, 0.0);
        }
        item.x += base * dx;
        item.y += base * dy;
        item.radius = base * outer / (1.0 - e).sqrt();
        item.axis_ratio = Some(((1.0 - e) / (1.0 + e)).sqrt());
        item.angle = Some(angle);
    }
    // Un ajustement instable, un bord mal séparé ou un contraste insuffisant
    // ne doivent pas transformer la proposition en fausse mesure précise.
    if !in_range(item.radius, zone.limits(locked)) || inner > outer - 0.20 || amp < 0.38 || scatter > 0.48 * amp {
        return Err(Refusal::Unstable);
    }
    let radii: [f64; 15] = std::array::from_fn(ring_radius);
    let shape = radii.map(|r| ring(r * outer, outer, inner, blur));
    let peak = amp * shape.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if !(peak > 0.52 && peak < 3.5) {
        return Err(Refusal::Unstable);
    }
    item.inner_radius = (inner > (0.85 * blur).max(0.08)).then_some(item.radius * inner / outer);
    // Une croix manuelle n'a pas encore de profil à conserver.
    if zone.log_profile.iter().any(|&v| v != 0.0) {
        item.seed_profile.get_or_insert(zone.log_profile);
    }
    item.seed_radius.get_or_insert(base);
    // Même signe et même gain achromatique partout. Extinction douce avant 1,45 R.
    let mut gain = shape.map(|v| 0.9 * magnitude * amp * v);
    if rescale {
        // Conserver le creux et la pente des bords des anneaux très marqués.
        let top = gain.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        gain = gain.map(|v| v * (0.04 / top).min(1.0));
    }
    item.log_profile = std::array::from_fn(|i| {
        let taper = ((1.45 - radii[i]) / 0.28).clamp(0.0, 1.0);
        item.sign.factor() * taper * gain[i].min(0.04)
    });
    Ok(item)
}

/// Recaler un profil saturé sur le contraste mesuré dans chaque canal.
pub fn edge_strength(source: &Source, zone: &mut Zone) {
    // Le même calcul vaut pour une ombre et pour un halo, son inverse.
    let s = zone.sign.factor();
    let profile = zone.log_profile.map(|v| v * s);
    let top = profile.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if top < 0.03999 || zone.radius < 60.0 {
        return;
    }
    let (x, y, radius) = (zone.x, zone.y, zone.radius);
    let start = |v: f64| ((v - 1.7 * radius).trunc() as isize).div_euclid(2).max(0) as usize * 2;
    let area = [
        start(x),
        start(y),
        ((x + 1.7 * radius) as usize).min(source.width),
        ((y + 1.7 * radius) as usize).min(source.height),
    ];
    let planes: Vec<Map> = (0..source.planes()).map(|c| source.patch(c, area)).collect();
    // Estimation indépendante du centre et des pics stellaires. Le canal
    // le moins touché limite le gain commun pour préserver les couleurs.
    let level = |low: f64, high: f64| -> Option<Vec<f64>> {
        let (mut total, mut kept) = (0, vec![]);
        for j in 0..planes[0].h {
            for i in 0..planes[0].w {
                let r = ((i + area[0]) as f64 - x).hypot((j + area[1]) as f64 - y) / radius;
                if r >= low && r < high {
                    total += 1;
                    let n = j * planes[0].w + i;
                    if planes.iter().all(|p| p.v[n].is_finite() && p.v[n] > 0.0) {
                        kept.push(n);
                    }
                }
            }
        }
        (kept.len() as f64 >= 0.85 * f64::from(total) && kept.len() >= 200)
            .then(|| planes.iter().map(|p| median_of(kept.iter().map(|&n| p.v[n]))).collect())
    };
    let (Some(inside), Some(sky)) = (level(0.5, 0.95), level(1.35, 1.6)) else {
        return;
    };
    let depth: Vec<f64> = sky.iter().zip(&inside).map(|(s0, i)| s * (i / s0).ln()).collect();
    let low = depth.iter().copied().fold(f64::INFINITY, f64::min);
    let high = depth.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let nominal = median_of(profile[5..10].iter().copied());
    if low < 0.06 || high > 1.5 * low || nominal < 0.5 * top {
        return;
    }
    let limit = hp_dust::profile_limit(true);
    let factor = (0.9 * low / nominal).min(limit / top);
    zone.log_profile = profile.map(|v| s * (v * factor).min(limit));
}

/// Prélever la couronne forte dans son repère elliptique, à pleine résolution.
pub fn sample_ellipse(source: &Source, zone: &Zone) -> Option<Patch> {
    let local = Local::new(source, zone.x, zone.y, 2.0 * zone.radius, 0.0)?;
    let (s, c) = zone.angle.unwrap_or(0.0).sin_cos();
    let ratio = zone.axis_ratio.unwrap_or(1.0);
    // Médiane de cinq directions voisines dans chaque secteur de 7,5°.
    // Une étoile sur un rayon ne doit pas relever tout le fond extérieur.
    let patch: Patch = std::array::from_fn(|i| {
        std::array::from_fn(|k| {
            let (dy, dx) = (k as f64 * PI / 24.0).sin_cos();
            median_of((0..5).map(|n| {
                let (ss, cs) = (-PI / 60.0 + n as f64 * PI / 120.0).sin_cos();
                let r = zone.radius * ring_radius(i);
                let u = r * (dx * cs - dy * ss);
                let v = r * ratio * (dy * cs + dx * ss);
                local.at(c * u - s * v, s * u + c * v)
            }))
        })
    });
    patch.iter().flatten().all(|v| v.is_finite()).then_some(patch)
}

/// Ôter la pente du ciel mesurée hors couronne, en écartant les pics stellaires.
pub fn ring_contrast(samples: &Patch) -> Patch {
    let place = |i: usize, k: usize| {
        let (c, s) = direction(k);
        [1.0, ring_radius(i) * c, ring_radius(i) * s]
    };
    let sky: Vec<([f64; 3], f64)> = (RINGS - 3..RINGS)
        .flat_map(|i| (0..ANGLES).map(move |k| (i, k)))
        .map(|(i, k)| (place(i, k), samples[i][k]))
        .collect();
    let level = |plane: &[f64; 3], b: &[f64; 3]| plane[0] + plane[1] * b[1] + plane[2] * b[2];
    let mut kept: Vec<&([f64; 3], f64)> = sky.iter().collect();
    let mut plane = [0.0; 3];
    for _ in 0..3 {
        plane = fit_plane(&kept);
        let error = |(b, v): &([f64; 3], f64)| (v - level(&plane, b)).abs();
        let limit = (3.8 * median_of(sky.iter().map(error))).max(0.0005);
        kept = sky.iter().filter(|p| error(p) <= limit).collect();
    }
    std::array::from_fn(|i| std::array::from_fn(|k| samples[i][k] - level(&plane, &place(i, k))))
}

/// Plan des moindres carrés, par les équations normales.
fn fit_plane(points: &[&([f64; 3], f64)]) -> [f64; 3] {
    let mut m = [[0.0; 4]; 3];
    for (b, v) in points {
        for i in 0..3 {
            for j in 0..3 {
                m[i][j] += b[i] * b[j];
            }
            m[i][3] += b[i] * v;
        }
    }
    for i in 0..3 {
        for j in 0..3 {
            if j != i {
                let k = m[j][i] / m[i][i];
                for n in i..4 {
                    m[j][n] -= k * m[i][n];
                }
            }
        }
    }
    std::array::from_fn(|i| m[i][3] / m[i][i])
}

/// Moyenne et deux premières harmoniques d'une couronne forte, dans le sens du défaut.
pub fn harmonics(contrast: &Patch) -> Option<[[f64; 20]; 5]> {
    let median: [f64; RINGS] = std::array::from_fn(|i| median_of(contrast[i]));
    let peak = median[3..10].iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let far = contrast[RINGS - 3..].iter().flatten().map(|v| v.abs());
    if peak < 0.05 || percentile(far, 85.0) > 0.25 * peak {
        return None;
    }
    // Ne conserver que les variations larges autour de la croix. Les deux
    // premières harmoniques décrivent une dissymétrie et un allongement.
    let mut out = [[0.0; RINGS]; 5];
    for i in 0..RINGS {
        let bounded = contrast[i].map(|v| median[i] + (v - median[i]).clamp(-0.4 * peak, 0.4 * peak));
        let smooth: [f64; ANGLES] =
            std::array::from_fn(|k| median_of([ANGLES - 1, 0, 1].map(|d| bounded[(k + d) % ANGLES])));
        out[0][i] = mean(smooth);
        for (n, row) in out[1..].iter_mut().enumerate() {
            row[i] = 2.0 / ANGLES as f64
                * (smooth.iter().enumerate())
                    .map(|(k, v)| {
                        let (s, c) = ((n / 2 + 1) as f64 * k as f64 * PI / 24.0).sin_cos();
                        v * if n % 2 == 0 { c } else { s }
                    })
                    .sum::<f64>();
        }
    }
    Some(out.map(|row| {
        let smooth = crate::grid::gaussian_line(&row, 0.55);
        // Le profil de base reste la référence commune aux familles de traces.
        std::array::from_fn(|i| smooth[i] * 0.98 * ((1.95 - ring_radius(i)) / 0.32).clamp(0.0, 1.0))
    }))
}
