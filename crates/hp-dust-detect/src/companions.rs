//! Traces suggérées à partir d'un couple sûr.
//!
//! Quand le flat est décalé, toutes les poussières laissent une ombre et un halo séparés par
//! le même déplacement. Un couple net donne donc la forme et la place des plus pâles.
use crate::detect::{full, pair_fits, reduced};
use crate::grid::{Convolver, Edge, Map, median_of};
use crate::source::{Maps, STEP};
use crate::zone::{COMPANION, Sign, Zone};

/// Ressemblance minimale, de 0 à 1. Sur la référence calibrée avec le bon flat,
/// le motif le plus proche atteint 0,37.
const LIKENESS: f64 = 0.45;
/// Le halo d'une petite poussière est attendu à un endroit précis, avec une force voisine :
/// une ressemblance plus faible suffit. Sur 107 places prises au hasard autour des ombres de
/// NGC 6960, aucune ne remplit les deux conditions.
const TWIN_LIKENESS: f64 = 0.38;
const TWIN_LEAST: f64 = 0.5;
const STRONGER: f64 = 1.6;
/// Écart de force admis entre les canaux. Une poussière est grise.
const COLOUR: f64 = 0.5;
/// Une trace plus pâle se confond avec le bruit du fond.
const FAINTEST: f64 = 0.0015;
const STRONGEST: f64 = 0.05;

/// Ajouter les traces déduites, à la suite des zones trouvées.
pub fn add(maps: &Maps, zones: &mut Vec<Zone>) {
    let found = zones.clone();
    let pairs: Vec<&Zone> = found.iter().filter(|z| z.halo_offset.is_some()).collect();
    for pair in &pairs {
        for mut item in alike(maps, pair) {
            item.id = zones.len() + 1;
            if pair_fits(&item, zones, maps) {
                zones.push(item);
            }
        }
    }
    let Some(shift) = pairs.first().and_then(|z| z.halo_offset).or_else(|| agreed(&found)) else {
        return;
    };
    let shadows = found.iter().filter(|z| z.sign == Sign::Dark && z.halo_offset.is_none());
    for mut item in shadows.filter_map(|shadow| twin(maps, shadow, shift)) {
        item.id = zones.len() + 1;
        if pair_fits(&item, zones, maps) {
            zones.push(item);
        }
    }
}

/// Déplacement commun à au moins deux couples d'une ombre et d'un halo isolés.
fn agreed(zones: &[Zone]) -> Option<[f64; 2]> {
    let single = |sign| zones.iter().filter(move |z| z.sign == sign && z.halo_offset.is_none());
    let couples: Vec<(&Zone, &Zone, [f64; 2])> = single(Sign::Dark)
        .flat_map(|d| single(Sign::Bright).map(move |b| (d, b, [b.x - d.x, b.y - d.y])))
        .filter(|(d, b, [dx, dy])| {
            (b.radius / d.radius - 1.0).abs() <= 0.3 && dx.hypot(*dy) <= crate::zone::MANUAL_RADII.1
        })
        .collect();
    couples.iter().enumerate().find_map(|(i, (d, b, s))| {
        couples[..i]
            .iter()
            .find(|(e, c, t)| {
                let gap = (s[0] - t[0]).hypot(s[1] - t[1]);
                d.id != e.id && b.id != c.id && gap <= 0.3 * d.radius.min(e.radius)
            })
            .map(|(.., t)| [(s[0] + t[0]) / 2.0, (s[1] + t[1]) / 2.0])
    })
}

/// Les couples de même taille et de même déplacement, du plus ressemblant au moins ressemblant.
fn alike(maps: &Maps, pair: &Zone) -> Vec<Zone> {
    let search = Search::new(maps, pair);
    let size = (pair.radius / STEP as f64) as usize | 1;
    let best = search.likeness.maximum(size);
    let mut peaks: Vec<usize> = (0..best.v.len())
        .filter(|&i| search.likeness.v[i] >= LIKENESS && search.likeness.v[i] == best.v[i])
        .collect();
    peaks.sort_by(|&a, &b| search.likeness.v[b].total_cmp(&search.likeness.v[a]));
    peaks.into_iter().filter_map(|i| search.zone(pair, i)).collect()
}

/// Le halo d'une ombre isolée, cherché tout près de l'endroit attendu.
fn twin(maps: &Maps, shadow: &Zone, [dx, dy]: [f64; 2]) -> Option<Zone> {
    let expected = Zone {
        x: shadow.x + dx,
        y: shadow.y + dy,
        sign: Sign::Bright,
        log_profile: shadow.log_profile.map(|v| -v),
        ..shadow.clone()
    };
    let slack = (0.35 * shadow.radius / STEP as f64) as isize;
    let step = STEP as f64;
    let (likeness, force, item) = (-slack..=slack)
        .flat_map(|y| (-slack..=slack).map(move |x| (x as f64 * step, y as f64 * step)))
        .filter_map(|(x, y)| {
            let item = Zone {
                x: expected.x + x,
                y: expected.y + y,
                ..expected.clone()
            };
            let (likeness, force) = local(maps, &maps.z, &item)?;
            Some((likeness, force, item))
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))?;
    let grey = maps
        .channels
        .iter()
        .all(|map| local(maps, map, &item).is_some_and(|(_, own)| (own / force - 1.0).abs() <= COLOUR));
    (likeness >= TWIN_LIKENESS && (TWIN_LEAST..=STRONGER).contains(&force) && grey)
        .then(|| suggested(&item, likeness, force))
}

/// Ressemblance et force d'une petite trace, une fois retirée la courbure du ciel autour.
fn local(maps: &Maps, map: &Map, item: &Zone) -> Option<(f64, f64)> {
    let step = STEP as f64;
    let radius = item.radius / step;
    let (cx, cy) = (reduced(item.x), reduced(item.y));
    let far = 1.75 * radius;
    if cx < far || cy < far || cx + far > (map.w - 1) as f64 || cy + far > (map.h - 1) as f64 {
        return None;
    }
    let trace = hp_dust::Zone::from(item);
    let mut rows: Vec<([f64; TERMS], f64)> = vec![];
    for y in (cy - far).ceil() as usize..=(cy + far) as usize {
        for x in (cx - far).ceil() as usize..=(cx + far) as usize {
            let (dx, dy) = (x as f64 - cx, y as f64 - cy);
            if dx.hypot(dy) >= far {
                continue;
            }
            if maps.valid.at(x, y) == 0.0 {
                return None;
            }
            let (u, v) = (dx / radius, dy / radius);
            let shape = trace.profile(dx * step, dy * step);
            rows.push(([1.0, u, v, u * u, u * v, v * v, shape], map.at(x, y)));
        }
    }
    // Les étoiles et les filaments perdent leur poids d'un passage à l'autre.
    let mut weights = vec![1.0; rows.len()];
    let mut fit = [0.0; TERMS];
    let gap = |fit: &[f64; TERMS], (terms, value): &([f64; TERMS], f64)| {
        value - terms.iter().zip(fit).map(|(a, b)| a * b).sum::<f64>()
    };
    for _ in 0..4 {
        fit = least_squares(&rows, &weights, TERMS)?;
        let gaps: Vec<f64> = rows.iter().map(|r| gap(&fit, r)).collect();
        let noise = 1.4826 * median_of(gaps.iter().map(|v| v.abs())) + 1e-9;
        weights = gaps.iter().map(|v| 1.0 / (1.0 + (v / (2.0 * noise)).powi(2))).collect();
    }
    let sky = least_squares(&rows, &weights, TERMS - 1)?;
    let left = |fit: &[f64; TERMS]| -> f64 { rows.iter().zip(&weights).map(|(r, w)| w * gap(fit, r).powi(2)).sum() };
    let explained = 1.0 - left(&fit) / left(&sky).max(1e-18);
    let force = fit[TERMS - 1];
    Some((force.signum() * explained.max(0.0).sqrt(), force))
}

/// Courbure du ciel sur six termes, puis la trace.
const TERMS: usize = 7;

/// Moindres carrés pondérés sur les `n` premiers termes, les autres restant nuls.
fn least_squares(rows: &[([f64; TERMS], f64)], weights: &[f64], n: usize) -> Option<[f64; TERMS]> {
    let mut m = [[0.0; TERMS + 1]; TERMS];
    for ((terms, value), w) in rows.iter().zip(weights) {
        for i in 0..n {
            for j in 0..n {
                m[i][j] += w * terms[i] * terms[j];
            }
            m[i][TERMS] += w * terms[i] * value;
        }
    }
    for i in 0..n {
        let pivot = (i..n).max_by(|&a, &b| m[a][i].abs().total_cmp(&m[b][i].abs()))?;
        m.swap(i, pivot);
        if m[i][i].abs() < 1e-12 {
            return None;
        }
        let row = m[i];
        for (k, other) in m.iter_mut().enumerate().take(n) {
            if k != i {
                let f = other[i] / row[i];
                other.iter_mut().zip(&row).for_each(|(v, r)| *v -= f * r);
            }
        }
    }
    Some(std::array::from_fn(|i| if i < n { m[i][TERMS] / m[i][i] } else { 0.0 }))
}

/// La même trace, à la force mesurée. Elle attend l'accord de l'utilisateur.
fn suggested(model: &Zone, likeness: f64, force: f64) -> Zone {
    Zone {
        score: likeness.min(1.0),
        log_profile: model.log_profile.map(|v| (v * force).clamp(-STRONGEST, STRONGEST)),
        log_harmonics: model
            .log_harmonics
            .map(|m| m.map(|r| r.map(|v| (v * force).clamp(-2.0, 2.0)))),
        seed_profile: None,
        seed_radius: None,
        guided: Some(COMPANION.into()),
        label: None,
        ..model.clone()
    }
}

/// Comparaison d'un motif connu avec chaque endroit du ciel.
struct Search {
    /// Milieu du motif par rapport au centre de la zone, en blocs.
    middle: [f64; 2],
    likeness: Map,
    /// Force du motif dans la luminance, puis dans chaque canal.
    strength: Vec<Map>,
}

impl Search {
    fn new(maps: &Maps, model: &Zone) -> Self {
        let step = STEP as f64;
        let radius = model.radius / step;
        let middle = model.halo_offset.unwrap_or_default().map(|v| v / step / 2.0);
        let reach = (2.5 * radius + middle[0].hypot(middle[1])).ceil() as usize;
        // Garder les anneaux, sans le bruit fin ni les grandes structures du ciel.
        let band = |map: &Map| {
            let [fine, wide] = [0.06, 0.45].map(|s| map.gaussian(s * radius, (0, 0), Edge::Reflect, false));
            fine.zip(&wide, |a, b| a - b)
        };
        let sky = |map: &Map| {
            let map = band(map);
            let known = || map.v.iter().zip(&maps.valid.v).filter(|v| *v.1 > 0.0).map(|v| *v.0);
            // Borner les étoiles et les filaments, plus contrastés que les poussières pâles.
            let level = median_of(known());
            let limit = 4.0 * 1.4826 * median_of(known().map(|v| (v - level).abs()));
            map.map(|v| v.clamp(-limit, limit)).zip(&maps.valid, |a, b| a * b)
        };
        let side = 2 * reach + 1;
        let trace = hp_dust::Zone::from(model);
        // La convolution retourne le noyau : le motif est donc construit retourné.
        let pattern = band(&Map::new(
            side,
            side,
            (0..side * side)
                .map(|i| {
                    let at = |n: usize, k: usize| (reach as f64 - n as f64 + middle[k]) * step;
                    trace.profile(at(i % side, 0), at(i / side, 1))
                })
                .collect(),
        ));
        let power: f64 = pattern.v.iter().map(|v| v * v).sum();
        let top = pattern.v.iter().fold(0.0, |a: f64, v| a.max(v.abs()));
        let luminance = sky(&maps.z);
        let [energy, seen] = [
            (
                luminance.map(|v| v * v),
                pattern.map(|v| f64::from(u8::from(v.abs() > 0.02 * top))),
            ),
            (maps.valid.clone(), pattern.map(|v| v * v / power)),
        ]
        .map(|(map, kernel)| Convolver::new(&map, side).convolve(&kernel));
        let strength: Vec<Map> = std::iter::once(luminance)
            .chain(maps.channels.iter().map(sky))
            .map(|map| Convolver::new(&map, side).convolve(&pattern).map(|v| v / power))
            .collect();
        let mut likeness = strength[0].zip(&energy, |a, e| a * (power / e.max(1e-12)).sqrt());
        for (v, seen) in likeness.v.iter_mut().zip(&seen.v) {
            if *seen < 0.8 {
                *v = 0.0;
            }
        }
        Self {
            middle,
            likeness,
            strength,
        }
    }

    /// La trace trouvée à cette place, si elle a la même force dans tous les canaux.
    fn zone(&self, model: &Zone, i: usize) -> Option<Zone> {
        let force = self.strength[0].v[i];
        let top = model.log_profile.iter().fold(0.0, |a: f64, v| a.max(v.abs()));
        let grey = self.strength[1..]
            .iter()
            .all(|c| (c.v[i] / force - 1.0).abs() <= COLOUR);
        if force > STRONGER || force * top < FAINTEST || !grey {
            return None;
        }
        let place = |n: usize, k: usize| full(n as f64 - self.middle[k]);
        let item = Zone {
            x: place(i % self.likeness.w, 0),
            y: place(i / self.likeness.w, 1),
            ..model.clone()
        };
        Some(suggested(&item, self.likeness.v[i], force))
    }
}
