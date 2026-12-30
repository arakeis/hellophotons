//! Recherche guidée par une croix, mesures à la main et nouveaux réglages d'une zone.
use crate::detect::{
    Candidate, Detector, Mode, Model, Options, adjust, guarded, opposite, outer_reference, overlap, pair_fits, reduced,
    ring_level, strong_ring, zone,
};
use crate::grid::{mean, median_of, percentile, sign};
use crate::networks::{Shape, consistent_color, continuous, radial, shape};
use crate::polar::{HALF, Patch, RINGS};
use crate::source::{Maps, STEP, Source};
use crate::zone::{MANUAL_RADII, Refusal, Sign, UNCONFIRMED, Zone, in_range};
use rayon::prelude::*;
use serde::Serialize;

/// Distance maximale, en rayons, entre la croix déplacée et le centre d'une zone.
const GUIDE_SCALE: f64 = 1.17;
const RADII: [f64; 14] = [
    5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 12.0, 14.0, 17.0, 20.0, 24.0, 28.0, 34.0, 40.0,
];

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum MarkStatus {
    /// Nouvelle zone mesurée.
    Added,
    /// La croix tombe sur une zone déjà proposée.
    Matched,
    Overlap,
    /// Un halo est visible, mais seules les ombres sont recherchées.
    Bright,
    Unconfirmed,
}

/// Réponse à une croix posée sur l'image.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Mark {
    pub status: MarkStatus,
    pub id: Option<usize>,
}

/// Profil commun d'au moins trois traces automatiques de même rayon et de même signe.
struct Template {
    radius: f64,
    sign: f64,
    profile: [f64; RINGS],
}

fn templates(zones: &[Zone]) -> Vec<Template> {
    let mut groups: Vec<(f64, f64, Vec<[f64; 15]>)> = vec![];
    for z in zones
        .iter()
        .filter(|z| matches!(z.guided.as_deref(), None | Some(UNCONFIRMED)))
    {
        let radius = z.seed_radius.unwrap_or(z.radius) / STEP as f64;
        let h = z.seed_profile.unwrap_or(z.log_profile);
        let top = h.iter().fold(1e-8, |a: f64, v| a.max(v.abs()));
        let h = h.map(|v| v / top);
        match groups.iter_mut().find(|g| g.0 == radius && g.1 == z.sign.factor()) {
            Some(group) => group.2.push(h),
            None => groups.push((radius, z.sign.factor(), vec![h])),
        }
    }
    groups.retain(|g| g.2.len() >= 3);
    groups
        .into_iter()
        .map(|(radius, sign, group)| {
            let mut profile: [f64; RINGS] = std::array::from_fn(|i| {
                if i < 15 {
                    median_of(group.iter().map(|h| h[i]))
                } else {
                    0.0
                }
            });
            let level = mean(profile);
            profile.iter_mut().for_each(|v| *v -= level);
            let length = profile.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-8);
            Template {
                radius,
                sign,
                profile: profile.map(|v| v / length),
            }
        })
        .collect()
}

/// Corrélation avec la famille, sur les 24 paires de directions pour éviter un arc isolé.
fn resembles(template: &Template, q: &Patch) -> bool {
    let p = opposite(q);
    let similarity: [f64; HALF] = std::array::from_fn(|k| {
        let level = mean(p.iter().map(|ring| ring[k]));
        let length = p
            .iter()
            .map(|ring| (ring[k] - level).powi(2))
            .sum::<f64>()
            .sqrt()
            .max(1e-8);
        p.iter()
            .zip(&template.profile)
            .map(|(ring, t)| (ring[k] - level) * t)
            .sum::<f64>()
            / length
    });
    median_of(similarity) > 0.80 && percentile(similarity, 25.0) > 0.65
}

struct Reading {
    candidate: Candidate,
    p: f64,
    profile: [f64; RINGS],
}

/// Candidat retenu près d'une croix, avec la nature de la preuve.
struct Match {
    candidate: Candidate,
    profile: [f64; RINGS],
    score: f64,
    method: &'static str,
}

impl Match {
    fn zone(&self, id: usize) -> Zone {
        let profile = guarded(&self.profile, self.candidate.contrast);
        Zone {
            guided: Some(self.method.into()),
            ..zone(id, &self.candidate, self.score, profile)
        }
    }
}

/// Compter les canaux qui confirment une tache pleine sur des directions opposées.
fn diffuse_support(channels: &[Patch], contrast: f64, amp: f64) -> usize {
    let mut count = 0;
    for channel in channels {
        let p = opposite(channel);
        let band = |k: usize, from: usize, to: usize| median_of((from..to).map(|i| p[i][k]));
        let delta: [f64; HALF] = std::array::from_fn(|k| (band(k, 3, 9) - band(k, 13, 17)) * sign(contrast));
        let level = median_of(delta);
        let scatter = median_of(delta.map(|v| (v - level).abs()));
        let gap = (level - amp).abs();
        let coherent = delta.iter().filter(|&&v| v > 0.25 * amp).count() >= 20 && gap < 0.45 * amp;
        // Un canal bruité peut être indécis. Une couleur qui contredit franchement
        // l'ombre, ou un canal plat mesuré avec précision, interdit la correction.
        if !coherent && !(level >= 0.0 && gap <= 1.5 * scatter) {
            return 0;
        }
        count += usize::from(coherent);
    }
    if count >= channels.len().min(2) { count } else { 0 }
}

impl Detector {
    /// Mesurer les deux signes à 30 pixels de la croix au plus, avec priorité aux ombres sans flat.
    fn search(&self, maps: &Maps, x: f64, y: f64, families: &[Template], options: &Options) -> Option<Match> {
        let (x, y) = (reduced(x), reduced(y));
        let mut grid = vec![];
        let mut add = |x, y, radius| {
            grid.push(Candidate {
                x,
                y,
                radius,
                contrast: 0.0,
            })
        };
        // Même voisinage à chaque essai, quel que soit l'ordre des clics.
        for radius in RADII {
            let k = (radius * 0.10).min(1.25);
            for (dy, dx) in (-4..=4).flat_map(|dy| (-4..=4).map(move |dx| (f64::from(dy), f64::from(dx)))) {
                if dx.hypot(dy) <= 4.0 {
                    add(x + dx * k, y + dy * k, radius);
                }
            }
        }
        if options.diffuse {
            // Des centres fixes à l'échelle des cartes rendent les grands rayons
            // reproductibles quand la croix se déplace légèrement à faible zoom.
            for radius in [22.0, 26.0, 31.0, 37.0] {
                for (dy, dx) in (-5..=5).flat_map(|dy| (-5..=5).map(move |dx| (f64::from(dy), f64::from(dx)))) {
                    let (u, v) = (x.round_ties_even() + dx, y.round_ties_even() + dy);
                    if (u - x).hypot(v - y) <= 5.0 {
                        add(u, v, radius);
                    }
                }
            }
        }
        self.read(maps, grid, families, options)
    }

    fn read(&self, maps: &Maps, grid: Vec<Candidate>, families: &[Template], options: &Options) -> Option<Match> {
        let readings: Vec<Reading> = grid
            .into_par_iter()
            .filter(|c| maps.distance.sample(c.x, c.y, Some(0.0)) > 2.0 * c.radius + 2.0)
            .filter_map(|mut c| {
                let measured = radial(&c.patch(&maps.z));
                let [_, dark, bright] = self.networks.classify(&measured);
                c.contrast = ring_level(&measured.profile);
                let p = dark.max(bright);
                (p >= 0.03 && c.contrast.abs() >= 0.00125 && (dark > bright) == (c.contrast < 0.0)).then_some(Reading {
                    candidate: c,
                    p,
                    profile: measured.profile,
                })
            })
            .collect();
        // Sans flat, ne tester les halos pour le diagnostic qu'après un échec
        // de la recherche habituelle des ombres.
        if options.mode == Mode::Missing {
            let (dark, bright): (Vec<_>, Vec<_>) = readings.into_iter().partition(|r| r.candidate.contrast < 0.0);
            self.pick(maps, &dark, families, options)
                .or_else(|| self.pick(maps, &bright, families, options))
        } else {
            self.pick(maps, &readings, families, options)
        }
    }

    fn pick(&self, maps: &Maps, readings: &[Reading], families: &[Template], options: &Options) -> Option<Match> {
        struct Rated<'a> {
            reading: &'a Reading,
            shape: Shape,
            spatial: f64,
            score: f64,
            rank: f64,
            method: Option<&'static str>,
        }
        let mut rated: Vec<Rated> = readings
            .par_iter()
            .map(|reading| {
                let Reading { candidate: c, p, .. } = reading;
                let q = c.patch(&maps.z);
                let s = shape(&q, &c.channels(maps), c.contrast);
                let spatial = self.networks.context(&q, sign(c.contrast));
                // Avec un seul repère, exiger un anneau continu. Les clics ne suffisent jamais.
                let regular = spatial >= 0.80
                    && s.color < 0.40
                    && s.err < 0.24
                    && s.ring > 0.25
                    && s.agree >= 0.70
                    && continuous(&q, c.contrast);
                // Une famille d'au moins trois traces indépendantes fournit un profil de référence.
                let family = *p >= 0.50
                    && spatial >= 0.50
                    && s.color < 0.60
                    && s.err < 0.22
                    && s.agree >= 0.80
                    && s.ring >= 0.10
                    && families
                        .iter()
                        .filter(|t| t.radius == c.radius && t.sign == sign(c.contrast))
                        .any(|t| resembles(t, &q));
                let keep = (regular || family) && s.amp >= 0.0015 && RADII.contains(&c.radius);
                let score = (p * spatial).sqrt();
                Rated {
                    reading,
                    spatial,
                    score,
                    rank: score * s.agree / (1.0 + s.err + s.color * 0.25),
                    method: keep.then_some(if regular { "ring" } else { "family" }),
                    shape: s,
                }
            })
            .collect();
        rated.sort_by(|a, b| b.rank.total_cmp(&a.rank));
        let accept = |r: &Rated, method, gain: f64| Match {
            candidate: r.reading.candidate,
            profile: r.reading.profile.map(|v| v * gain),
            score: r.score,
            method,
        };
        for r in &rated {
            let c = &r.reading.candidate;
            let Some(method) = r.method else { continue };
            if r.shape.ring < 0.5 && !outer_reference(maps, c, false) {
                continue;
            }
            return consistent_color(&c.channels(maps), c.contrast).then(|| accept(r, method, 1.0));
        }
        if !options.diffuse {
            return None;
        }
        // Seconde lecture réservée aux croix et explicitement activée. Le centre
        // peut être plein, mais les deux réseaux et les secteurs doivent s'accorder.
        let (best, support, _) = rated
            .iter()
            .filter(|r| {
                r.reading.candidate.radius >= 10.0
                    && r.reading.p >= 0.90
                    && r.spatial >= 0.90
                    && r.shape.amp >= 0.0035
                    && r.shape.err < 0.30
                    && r.shape.ring.abs() < 0.55
                    && r.shape.agree >= 0.90
            })
            .map(|r| {
                let c = &r.reading.candidate;
                let support = diffuse_support(&c.channels(maps), c.contrast, r.shape.amp);
                (
                    r,
                    support,
                    r.score * r.shape.agree * support as f64 / (1.0 + r.shape.err),
                )
            })
            .filter(|&(_, support, _)| support > 0)
            .max_by(|a, b| a.2.total_cmp(&b.2))?;
        let c = &best.reading.candidate;
        // Un gain commun préserve les rapports de couleur. Réduire sa force si
        // l'une des couleurs ne permet pas de confirmer la tache.
        (consistent_color(&c.channels(maps), c.contrast) && outer_reference(maps, c, true))
            .then(|| accept(best, "diffuse", support as f64 / maps.channels.len() as f64))
    }

    /// Chercher une poussière sous une croix, en coordonnées de l'image. Une zone déjà
    /// proposée garde son numéro et ne reçoit qu'une correction.
    pub fn assist(
        &self,
        source: &Source,
        maps: &Maps,
        zones: &mut Vec<Zone>,
        place: (f64, f64),
        options: &Options,
    ) -> Mark {
        let others = zones.clone();
        self.assist_among(source, maps, zones, &others, place, options)
    }

    /// Même recherche, où seules les zones `others` occupent leur place. Les autres zones de
    /// la liste sont reconnues, sans empêcher d'en mesurer une différente au même endroit.
    pub(crate) fn assist_among(
        &self,
        source: &Source,
        maps: &Maps,
        zones: &mut Vec<Zone>,
        others: &[Zone],
        (x, y): (f64, f64),
        options: &Options,
    ) -> Mark {
        let mark = |status, id| Mark { status, id };
        let under = |zones: &[Zone]| {
            let hit = zones.iter().find(|z| (z.x - x).hypot(z.y - y) <= 0.5 * z.radius);
            hit.map(|z| z.id)
        };
        if let Some(id) = under(others) {
            return mark(MarkStatus::Matched, Some(id));
        }
        let Some(found) = self.search(maps, x, y, &templates(zones), options) else {
            return match under(zones) {
                Some(id) => mark(MarkStatus::Matched, Some(id)),
                None => mark(MarkStatus::Unconfirmed, None),
            };
        };
        let mut item = found.zone(zones.len() + 1);
        if let Some(known) = zones.iter().find(|z| item.resembles(z)) {
            return mark(MarkStatus::Matched, Some(known.id));
        }
        if item.overlapping(others).is_some() {
            return mark(MarkStatus::Overlap, None);
        }
        if item.sign == Sign::Bright && options.mode == Mode::Missing {
            return mark(MarkStatus::Bright, None);
        }
        strong_ring(source, maps, &mut item, others);
        if options.model != Model::V3
            && let Ok(fitted) = adjust(source, &item, others, false)
        {
            item = fitted;
        }
        let id = item.id;
        zones.push(item);
        mark(MarkStatus::Added, Some(id))
    }

    /// Mesurer au centre et au rayon imposés, sans inventer de détection initiale. `zones`
    /// contient celles dont la place est prise.
    pub fn measure_marker(
        &self,
        source: &Source,
        zones: &[Zone],
        (x, y, radius): (f64, f64, f64),
        edge_gain: bool,
        options: &Options,
    ) -> Result<Zone, Refusal> {
        let inside = (0.0..source.width as f64).contains(&x) && (0.0..source.height as f64).contains(&y);
        if !inside || !in_range(radius, MANUAL_RADII) {
            return Err(Refusal::Position);
        }
        let empty = Candidate {
            x: reduced(x),
            y: reduced(y),
            radius: radius / STEP as f64,
            contrast: -1.0,
        };
        // La liste peut être partielle : prendre un numéro qu'aucune zone ne porte.
        let next = zones.iter().map(|z| z.id).max().unwrap_or(0) + 1;
        let item = Zone {
            x,
            y,
            radius,
            guided: Some("manual".into()),
            manual: true,
            edge_gain,
            ..zone(next, &empty, 0.0, [0.0; 15])
        };
        if let Some(other) = item.overlapping(zones) {
            return Err(overlap(other));
        }
        accept_sign(adjust(source, &item, zones, true)?, options)
    }

    /// Remesurer une zone à un centre imposé, et à un nouveau rayon s'il est donné.
    pub fn refit(
        &self,
        source: &Source,
        maps: &Maps,
        zones: &[Zone],
        current: &Zone,
        (x, y, radius): (f64, f64, Option<f64>),
        options: &Options,
    ) -> Result<Zone, Refusal> {
        let moved = (x - current.x).hypot(y - current.y);
        // Refuse aussi une position qui ne serait pas un nombre.
        if moved.is_nan() || moved > GUIDE_SCALE * current.radius {
            return Err(Refusal::Position);
        }
        if current.is_lost()
            && let Some(lost) = maps.lost(&self.lost, source)
        {
            // Relire la carte au nouvel endroit : l'anneau n'a pas à être mesurable.
            let wanted = radius.unwrap_or(current.radius);
            if !in_range(wanted, current.limits(true)) || moved > 0.45 * current.radius.max(wanted) {
                return Err(Refusal::Position);
            }
            let mut item = lost.zone(source, x, y, wanted, true)?;
            item.id = current.id;
            item.score = current.score;
            return match item.overlapping(zones) {
                Some(other) => Err(overlap(other)),
                None => Ok(item),
            };
        }
        let mut item = Zone {
            x,
            y,
            ..current.clone()
        };
        if radius.is_some() || current.axis_ratio.is_some() {
            item.seed_radius.get_or_insert(current.radius);
            if let Some(radius) = radius {
                if !in_range(radius, current.limits(true)) {
                    return Err(Refusal::Position);
                }
                item.radius = radius;
            }
            if moved > 0.45 * current.radius.max(item.radius) {
                return Err(Refusal::Position);
            }
            item.guided = Some(if radius.is_some() { "resized" } else { "recentered" }.into());
            if current.halo_offset.is_some() {
                if let Some(other) = item.overlapping(zones) {
                    return Err(overlap(other));
                }
                if !pair_fits(&item, zones, maps) {
                    return Err(Refusal::TwoEdges);
                }
                return crate::paired::refit(maps, &item).ok_or(Refusal::Unstable);
            }
            return accept_sign(adjust(source, &item, zones, true)?, options);
        }
        if let Some(other) = item.overlapping(zones) {
            return Err(overlap(other));
        }
        let c = Candidate {
            x: reduced(x),
            y: reduced(y),
            radius: current.radius / STEP as f64,
            contrast: 0.0,
        };
        let found = self
            .read(maps, vec![c], &templates(zones), options)
            .ok_or(Refusal::Unstable)?;
        let mut item = Zone {
            x,
            y,
            guided: Some("recentered".into()),
            ..found.zone(current.id)
        };
        if item.sign != current.sign {
            return Err(Refusal::LowContrast);
        }
        strong_ring(source, maps, &mut item, zones);
        accept_sign(item, options)
    }
}

fn accept_sign(item: Zone, options: &Options) -> Result<Zone, Refusal> {
    if item.sign == Sign::Bright && options.mode == Mode::Missing {
        return Err(Refusal::Bright);
    }
    Ok(item)
}
