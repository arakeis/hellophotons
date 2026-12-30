//! Recherche automatique des ombres et des halos.
use crate::geometry;
use crate::grid::{Disks, gaussian_line, mean, median, median_of, sign};
use crate::lost::Network;
use crate::networks::{Networks, Shape, consistent_color, continuous, radial, shape};
use crate::polar::{ANGLES, HALF, Patch, RINGS, direction, patch, radius};
use crate::source::{Maps, STEP, Source};
use crate::zone::{Refusal, Sign, Zone};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

/// Le signe est décidé zone par zone. « missing » se limite aux ombres d'un flat absent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Auto,
    Missing,
}

/// Version du détecteur. La V3 ne sert qu'à rouvrir les premières recettes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Model {
    /// Cercles de la grille, sans ajustement sur les pixels d'origine ni paires.
    V3,
    /// Anneaux ajustés sur les pixels d'origine, avec les couples ombre et halo.
    V4,
    /// Ombres trouvées par le réseau. Les anneaux de la V4 qu'il ne confirme pas sont à vérifier.
    #[default]
    V5,
}

#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub model: Model,
    pub mode: Mode,
    /// Accepter aussi les taches pleines, sans creux central.
    pub diffuse: bool,
    /// Chercher les couronnes dédoublées par un flat décalé.
    pub paired: bool,
    /// Suggérer les traces qui ont le même décalage qu'un couple sûr.
    pub companions: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            model: Model::V5,
            mode: Mode::Auto,
            diffuse: false,
            paired: true,
            companions: true,
        }
    }
}

/// Candidat dans le repère des cartes réduites.
#[derive(Clone, Copy)]
pub(crate) struct Candidate {
    pub x: f64,
    pub y: f64,
    pub radius: f64,
    pub contrast: f64,
}

pub struct Detector {
    pub(crate) networks: Networks,
    pub(crate) lost: Network,
}

impl Default for Detector {
    fn default() -> Self {
        Self {
            networks: Networks::load(),
            lost: Network::load(),
        }
    }
}

/// Position d'un centre de bloc sur l'image d'origine, et inversement.
pub(crate) fn full(v: f64) -> f64 {
    (v + 0.5) * STEP as f64 - 0.5
}

pub(crate) fn reduced(v: f64) -> f64 {
    (v + 0.5) / STEP as f64 - 0.5
}

impl Candidate {
    pub fn patch(&self, map: &crate::grid::Map) -> Patch {
        patch(map, self.x, self.y, self.radius)
    }

    pub fn channels(&self, maps: &Maps) -> Vec<Patch> {
        maps.channels.iter().map(|c| self.patch(c)).collect()
    }
}

/// Rayons essayés, en blocs de six pixels. Un écart trop grand entre deux tailles fait
/// manquer les anneaux intermédiaires : le contrôle de couleur les refuse de part et d'autre.
const SCALES: [f64; 8] = [5.0, 7.0, 10.0, 14.0, 20.0, 28.0, 34.0, 40.0];
/// Rayons des premières recettes, sans la taille de 204 px.
const SCALES_V3: [f64; 7] = [5.0, 7.0, 10.0, 14.0, 20.0, 28.0, 40.0];

/// Maximums locaux d'un contraste entre un disque ou un anneau et sa couronne de ciel.
fn proposals(maps: &Maps, scales: &[f64], threshold: f64) -> Vec<Candidate> {
    let disks = Disks::new(&maps.z);
    let mut out = vec![];
    for &scale in scales {
        let reach = (scale * 1.6_f64).ceil() as usize;
        let (core, n_core) = disks.sum(reach, |d| d / scale < 1.0);
        let (hole, n_hole) = disks.sum(reach, |d| d / scale < 0.52);
        let (far, n_far) = disks.sum(reach, |d| d / scale < 1.53);
        let (near, n_near) = disks.sum(reach, |d| d / scale <= 1.12);
        let sky = far.zip(&near, |a, b| (a - b) / (n_far - n_near) as f64);
        let ring = core.zip(&hole, |a, b| (a - b) / (n_core - n_hole) as f64);
        for inside in [core.map(|v| v / n_core as f64), ring] {
            let contrast = inside.zip(&sky, |a, b| a - b);
            let level = contrast.map(f64::abs);
            let peaks = level.maximum(2 * (scale * 0.8) as usize + 1);
            for (i, &v) in level.v.iter().enumerate() {
                if maps.distance.v[i] > scale * 2.0 + 2.0 && v > threshold && peaks.v[i] == v {
                    let (x, y) = ((i % level.w) as f64, (i / level.w) as f64);
                    out.push(Candidate {
                        x,
                        y,
                        radius: scale,
                        contrast: contrast.v[i],
                    });
                }
            }
        }
    }
    out
}

/// Une tache doit garder son contraste face au ciel mesuré plus loin.
pub(crate) fn outer_reference(maps: &Maps, c: &Candidate, near_edge: bool) -> bool {
    // Rapprocher la référence uniquement si le ciel à quatre rayons
    // manque, jamais pour inverser une mesure défavorable.
    for extent in if near_edge { &[4.0, 3.0][..] } else { &[4.0] } {
        let far = [0.7, 0.8, 0.9, 1.0].map(|v| v * extent);
        let at = |r: f64, k: usize| {
            let (co, si) = direction(k);
            (c.x + c.radius * r * co, c.y + c.radius * r * si)
        };
        let radii: Vec<f64> = [0.15, 0.35, 0.55, 1.45, 1.65, 1.85].into_iter().chain(far).collect();
        let seen = |r: f64, k: usize| {
            let (x, y) = at(r, k);
            let (mx, my) = ((maps.valid.w - 1) as f64, (maps.valid.h - 1) as f64);
            x >= 0.0
                && y >= 0.0
                && x <= mx
                && y <= my
                && maps.valid.at((x + 0.5).floor() as usize, (y + 0.5).floor() as usize) > 0.0
        };
        // Les directions opposées annulent la pente. Écarter les secteurs sans ciel.
        let usable: Vec<usize> = (0..HALF)
            .filter(|&k| radii.iter().all(|&r| seen(r, k) && seen(r, k + HALF)))
            .collect();
        if usable.len() < 10 {
            continue;
        }
        let level = |band: &[f64]| {
            median_of(
                band.iter()
                    .flat_map(|&r| usable.iter().map(move |&k| (r, k)))
                    .map(|(r, k)| {
                        let value = |k| {
                            let (x, y) = at(r, k);
                            maps.z.sample(x, y, Some(0.0))
                        };
                        (value(k) + value(k + HALF)) * 0.5
                    }),
            )
        };
        let (inside, near, far) = (level(&radii[..3]), level(&radii[3..6]), level(&radii[6..]));
        let local = (inside - near) * sign(c.contrast);
        let distant = (inside - far) * sign(c.contrast);
        return distant >= 0.45 * local && local > 0.0;
    }
    false
}

/// Profil de correction, au signe du défaut et limité au voisinage de la zone.
pub(crate) fn guarded(profile: &[f64], contrast: f64) -> [f64; 15] {
    let s = sign(contrast);
    let smooth = gaussian_line(&profile[..15], 0.85);
    // On ne corrige jamais avec le signe inverse du défaut mesuré.
    let mut h: [f64; 15] = std::array::from_fn(|i| {
        let taper = ((1.45 - radius(i)) / 0.32).clamp(0.0, 1.0);
        s * (smooth[i] * taper * s).clamp(0.0, 0.05)
    });
    // Si le contraste est nettement annulaire, ancrer une part du fond au centre.
    let central = (h[0] + h[1]) / 2.0;
    let top = h[3..9].iter().fold(1e-6, |a: f64, v| a.max(v.abs()));
    let curvature = (1.0 - central.abs() / top).clamp(0.0, 1.0);
    for (i, v) in h.iter_mut().enumerate() {
        *v -= curvature * central * (1.0 - (radius(i) / 1.3).powi(2)).max(0.0);
        *v = 0.8 * s * (*v * s).max(0.0);
    }
    h
}

/// Reprendre les médianes de la zone sans le filtre anti-étoiles de détection.
fn measure_ring(source: &Source, c: &Candidate) -> Option<Patch> {
    // Même grille de six pixels que le détecteur, avec une bordure pour
    // l'interpolation. Le pas pair conserve la phase d'une éventuelle mosaïque.
    let start = |v: f64| (v - 2.0 * c.radius - 1.0).floor() as isize;
    let end = |v: f64| (v + 2.0 * c.radius + 2.0).ceil() as usize;
    let (x0, y0, x1, y1) = (start(c.x), start(c.y), end(c.x), end(c.y));
    if x0 < 0 || y0 < 0 || x1 * STEP > source.width || y1 * STEP > source.height {
        return None;
    }
    let (x0, y0) = (x0 as usize, y0 as usize);
    let patches: Vec<Patch> = (0..source.planes())
        .map(|channel| {
            let plane = source.patch(channel, [x0, y0, x1, y1].map(|v| v * STEP));
            let (w, h) = (x1 - x0, y1 - y0);
            let levels = (0..w * h).map(|n| {
                let (x, y) = (n % w * STEP, n / w * STEP);
                let level = median_of((0..STEP * STEP).map(|m| plane.at(x + m % STEP, y + m / STEP)));
                if level > 0.0 { level.ln() } else { f64::NAN }
            });
            let map = crate::grid::Map::new(w, h, levels.collect());
            let samples = patch(&map, c.x - x0 as f64, c.y - y0 as f64, c.radius);
            samples
                .iter()
                .flatten()
                .all(|v| v.is_finite())
                .then(|| geometry::ring_contrast(&samples))
        })
        .collect::<Option<_>>()?;
    Some(std::array::from_fn(|i| {
        std::array::from_fn(|k| median(&mut patches.iter().map(|p| p[i][k]).collect::<Vec<_>>()))
    }))
}

/// Réserver la correction étendue aux couronnes fortes, continues et isolées.
pub(crate) fn strong_ring(source: &Source, maps: &Maps, item: &mut Zone, others: &[Zone]) {
    let top = item.log_profile.iter().fold(0.0, |a: f64, v| a.max(v.abs()));
    if item.guided.as_deref() == Some("diffuse") || item.score < 0.85 || top < 0.03 {
        return;
    }
    let s = item.sign.factor();
    let c = Candidate {
        x: reduced(item.x),
        y: reduced(item.y),
        radius: item.radius / STEP as f64,
        contrast: s,
    };
    let q = c.patch(&maps.z);
    let Shape {
        amp,
        color,
        err,
        ring,
        agree,
    } = shape(&q, &c.channels(maps), s);
    if amp < 0.04 || color > 0.25 || err > 0.18 || ring < 0.25 || agree < 0.85 || !continuous(&q, s) {
        return;
    }
    // Travailler dans le sens du défaut. La référence à 1,75–1,95 rayon
    // doit être nettement plus régulière que le signal à corriger.
    let Some(contrast) = measure_ring(source, &c) else {
        return;
    };
    let Some(modes) = geometry::harmonics(&contrast.map(|r| r.map(|v| v * s))) else {
        return;
    };
    let plain = item.log_harmonics.replace(modes);
    if item.overlapping(others).is_some() {
        item.log_harmonics = plain;
    }
}

/// Mesurer une proposition sur les pixels d'origine et vérifier la place disponible.
pub(crate) fn adjust(source: &Source, zone: &Zone, others: &[Zone], locked: bool) -> Result<Zone, Refusal> {
    let (w, h) = (source.width as f64, source.height as f64);
    if !(0.0..w).contains(&zone.x) || !(0.0..h).contains(&zone.y) {
        return Err(Refusal::Position);
    }
    let margins = [zone.x, zone.y, w - zone.x, h - zone.y];
    let margin = margins.iter().copied().fold(f64::INFINITY, f64::min);
    let rescale =
        locked && (zone.manual || !crate::zone::in_range(zone.radius, zone.limits(false)) || margin < zone.support());
    let mut item = geometry::measure(source, zone, locked, rescale)?;
    if let Some(other) = item.overlapping(others) {
        return Err(overlap(other));
    }
    let extent = item.support();
    item.clipped = false;
    if !(extent..w - extent).contains(&item.x) || !(extent..h - extent).contains(&item.y) {
        // Une croix manuelle impose le centre et le rayon. La mesure exige
        // déjà 12 secteurs complets, du centre jusqu'au ciel extérieur.
        let single_edge = item.manual && margins.iter().filter(|&&m| m >= item.radius).count() >= 3;
        if !rescale || (margin <= 0.5 * item.radius && !single_edge) {
            return Err(Refusal::TwoEdges);
        }
        item.clipped = true;
        if item.edge_gain {
            geometry::edge_strength(source, &mut item);
        }
    }
    if item.log_harmonics.is_some() {
        let samples = geometry::sample_ellipse(source, &item).ok_or(Refusal::Signal)?;
        let s = item.sign.factor();
        let contrast = geometry::ring_contrast(&samples).map(|r| r.map(|v| v * s));
        item.log_harmonics = Some(geometry::harmonics(&contrast).ok_or(Refusal::Unstable)?);
    }
    Ok(item)
}

pub(crate) fn overlap(other: &Zone) -> Refusal {
    Refusal::Overlap {
        point: other.label.clone().unwrap_or_else(|| other.id.to_string()),
    }
}

struct Found {
    candidate: Candidate,
    score: f64,
    profile: [f64; RINGS],
}

impl Detector {
    /// Trier les propositions avec les deux réseaux et les mesures lisibles.
    fn filter(&self, maps: &Maps, options: &Options) -> Vec<Found> {
        let scales = if options.model == Model::V3 {
            &SCALES_V3[..]
        } else {
            &SCALES
        };
        let all = proposals(maps, scales, 0.0012);
        // Seconde lecture d'une couronne peu contrastée, toujours classée après la première.
        let mut kept: Vec<(bool, f64, Candidate, [f64; RINGS])> = all
            .par_iter()
            .filter_map(|c| {
                let q = c.patch(&maps.z);
                let measured = radial(&q);
                let [_, dark, bright] = self.networks.classify(&measured);
                let p = dark.max(bright);
                let allowed =
                    (dark > bright) == (c.contrast < 0.0) && (c.contrast < 0.0 || options.mode != Mode::Missing);
                let base = p >= 0.50 && c.contrast.abs() > 0.002;
                let weak = p >= 0.01 && c.contrast.abs() < 0.006;
                if !allowed || !(base || weak) {
                    return None;
                }
                let Shape {
                    amp,
                    color,
                    err,
                    ring,
                    agree,
                } = shape(&q, &c.channels(maps), c.contrast);
                let spatial = self.networks.context(&q, sign(c.contrast));
                let standard = amp >= 0.003
                    && color < 0.30
                    && err < 0.20
                    && ring >= 0.10
                    && agree >= 0.75
                    && p >= 0.90
                    && spatial >= 0.80;
                // Rattraper une couronne peu contrastée si elle se prolonge dans les directions voisines.
                let annular =
                    spatial >= 0.95 && amp >= 0.003 && color < 0.30 && err < 0.25 && ring >= 0.10 && agree >= 0.70;
                // Un centre plein peut aussi être une étoile. Exiger deux scores forts et une forme régulière.
                let smooth =
                    spatial >= 0.97 && p >= 0.97 && amp >= 0.004 && color < 0.17 && err < 0.12 && agree >= 0.90;
                let first = base && (standard || annular || smooth);
                let faint = weak
                    && spatial >= 0.88
                    && amp >= 0.00135
                    && color < 0.40
                    && err < 0.22
                    && ring >= 0.30
                    && continuous(&q, c.contrast);
                // Ombres presque pleines. Le ciel de référence reste obligatoire.
                let full = options.diffuse
                    && c.radius >= 10.0
                    && p >= 0.97
                    && spatial >= 0.90
                    && amp >= 0.0035
                    && color < 0.30
                    && err < 0.20
                    && (-0.60..0.10).contains(&ring)
                    && agree >= 0.95;
                if !(first || faint || full) || ring < 0.5 && !outer_reference(maps, c, false) {
                    return None;
                }
                Some((!first, (p * spatial).sqrt(), *c, measured.profile))
            })
            .collect();
        kept.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)));
        let mut out: Vec<Found> = vec![];
        for (_, score, c, profile) in kept {
            let free = |f: &Found| {
                let d = f.candidate;
                (c.x - d.x).hypot(c.y - d.y) >= 1.5 * (d.radius + c.radius)
            };
            if out.iter().all(free) {
                out.push(Found {
                    candidate: c,
                    score,
                    profile,
                });
            }
        }
        // Un centre voisin moins précis ne doit pas repêcher une structure colorée.
        out.retain(|f| consistent_color(&f.candidate.channels(maps), f.candidate.contrast));
        out
    }

    /// Toutes les propositions. Celles qui restent à vérifier viennent en dernier.
    pub fn detect(&self, source: &Source, maps: &Maps, options: &Options) -> Vec<Zone> {
        let mut rings = self.rings(source, maps, options);
        if options.companions {
            crate::companions::add(maps, &mut rings);
        }
        if options.model != Model::V5 {
            return rings;
        }
        let lost = maps.lost(&self.lost, source);
        crate::lost::merge(lost.map_or(vec![], |l| l.shadows(source)), rings)
    }

    /// Recherche par anneaux des versions 3 et 4.
    fn rings(&self, source: &Source, maps: &Maps, options: &Options) -> Vec<Zone> {
        let mut zones: Vec<Zone> = self
            .filter(maps, options)
            .iter()
            .enumerate()
            .map(|(i, f)| zone(i + 1, &f.candidate, f.score, guarded(&f.profile, f.candidate.contrast)))
            .collect();
        for i in 0..zones.len() {
            let mut item = zones[i].clone();
            strong_ring(source, maps, &mut item, &zones);
            zones[i] = item;
        }
        if options.model == Model::V3 {
            return zones;
        }
        for i in 0..zones.len() {
            if let Ok(item) = adjust(source, &zones[i], &zones, false) {
                zones[i] = item;
            }
        }
        if options.paired && options.mode != Mode::Missing {
            for item in crate::paired::detect(maps) {
                merge_pair(item, &mut zones, maps);
            }
        }
        zones
    }
}

pub(crate) fn zone(id: usize, c: &Candidate, score: f64, log_profile: [f64; 15]) -> Zone {
    Zone {
        id,
        x: full(c.x),
        y: full(c.y),
        radius: c.radius * STEP as f64,
        sign: Sign::of(c.contrast),
        score,
        log_profile,
        axis_ratio: None,
        angle: None,
        inner_radius: None,
        log_harmonics: None,
        halo_offset: None,
        seed_profile: None,
        seed_radius: None,
        guided: None,
        label: None,
        manual: false,
        edge_gain: false,
        clipped: false,
        proposal: None,
        controls: None,
    }
}

/// Les deux anneaux d'une paire doivent tenir dans l'image, à l'écart des autres zones.
pub(crate) fn pair_fits(item: &Zone, zones: &[Zone], maps: &Maps) -> bool {
    let extent = item.support();
    let (w, h) = ((maps.valid.w * STEP) as f64, (maps.valid.h * STEP) as f64);
    if !crate::zone::in_range(item.radius, crate::zone::MANUAL_RADII)
        || !(extent..w - extent).contains(&item.x)
        || !(extent..h - extent).contains(&item.y)
    {
        return false;
    }
    let [x0, y0, x1, y1] = item.footprint().map(|v| v as usize / STEP);
    let clear =
        (y0..=y1.min(maps.valid.h - 1)).all(|y| (x0..=x1.min(maps.valid.w - 1)).all(|x| maps.valid.at(x, y) > 0.0));
    clear && item.overlapping(zones).is_none()
}

/// Une des deux empreintes peut déjà avoir été retenue seule. Conserver son numéro si le
/// centre et le rayon concordent. Toute autre collision interdit cette correction.
fn merge_pair(mut item: Zone, zones: &mut Vec<Zone>, maps: &Maps) {
    let [dx, dy] = item.halo_offset.expect("paire");
    let same = zones.iter().find(|z| {
        let (dx, dy) = if z.sign == Sign::Bright { (dx, dy) } else { (0.0, 0.0) };
        z.halo_offset.is_none()
            && (z.radius / item.radius - 1.0).abs() <= 0.3
            && (z.x - item.x - dx).hypot(z.y - item.y - dy) < 0.2 * item.radius
    });
    item.id = same.map_or(zones.len() + 1, |z| z.id);
    if pair_fits(&item, zones, maps) {
        let i = item.id - 1;
        if i == zones.len() {
            zones.push(item)
        } else {
            zones[i] = item
        }
    }
}

/// Contraste moyen de la couronne, pour les recherches autour d'une croix.
pub(crate) fn ring_level(profile: &[f64; RINGS]) -> f64 {
    mean(profile[4..9].iter().copied())
}

/// Moyenne des directions opposées, pour comparer deux secteurs sans pente du ciel.
pub(crate) fn opposite(q: &Patch) -> [[f64; HALF]; RINGS] {
    std::array::from_fn(|i| std::array::from_fn(|k| (q[i][k] + q[i][(k + HALF) % ANGLES]) * 0.5))
}
