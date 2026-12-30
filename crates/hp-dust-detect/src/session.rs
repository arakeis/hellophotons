//! Sélection en cours : points proposés, cochés, réglés, et gestes à rejouer.
//!
//! La session ne garde aucun pixel. `Canvas` tient l'image corrigée à jour à partir
//! des seuls points à montrer, sans jamais cumuler deux gains sur le même pixel.
use crate::detect::{Detector, Model, Options};
use crate::source::{Maps, Source};
use crate::tuning;
use crate::zone::{Controls, Refusal, Zone};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Ce qu'il faut pour mesurer : le détecteur, l'image d'origine et ses cartes.
#[derive(Clone, Copy)]
pub struct Engine<'a> {
    pub detector: &'a Detector,
    pub source: Source<'a>,
    pub maps: &'a Maps,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Method {
    Measured,
    /// Réglage de départ à vérifier, faute de mesure fiable.
    Manual,
    /// Nouveau dosage de la mesure existante.
    Current,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GestureStatus {
    Added,
    Recentered,
    Resized,
    Tuned,
}

/// Un geste de l'utilisateur, enregistré dans la recette pour être annulé ou rejoué.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Gesture {
    pub id: usize,
    pub status: GestureStatus,
    pub x: f64,
    pub y: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radius: Option<f64>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub edge_gain: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub method: Option<Method>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub controls: Option<Controls>,
    /// Zone remplacée. Absente quand le geste a créé la zone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous: Option<Box<Zone>>,
}

/// Mesure à doser avant de la garder.
#[derive(Clone, Debug)]
pub struct Proposal {
    pub base: Zone,
    pub method: Method,
    /// Pourquoi la mesure a échoué, quand le réglage de départ est manuel.
    pub refusal: Option<Refusal>,
}

/// Recette `dust.v1`, relue par `hp-process`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Selection {
    pub version: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paired_flats: Option<bool>,
    /// Absent des sélections plus anciennes, rouvertes sans ces suggestions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub companions: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detector: Option<Model>,
    pub width: usize,
    pub height: usize,
    pub channels: usize,
    #[serde(default)]
    pub diffuse: bool,
    pub zones: Vec<Zone>,
    #[serde(default)]
    pub marks: Vec<Gesture>,
}

impl Selection {
    fn options(&self) -> Options {
        Options {
            model: if self.version == 1 {
                Model::V3
            } else {
                self.detector.unwrap_or_default()
            },
            diffuse: self.diffuse,
            paired: self.paired_flats.unwrap_or(self.version == 3),
            companions: self.companions.unwrap_or(false),
            ..Options::default()
        }
    }

    fn fits(&self, source: &Source) -> bool {
        let zones: Vec<hp_dust::Zone> = self.zones.iter().map(Into::into).collect();
        matches!(self.version, 1..=3)
            && (self.width, self.height, self.channels) == (source.width, source.height, channels(source))
            && hp_dust::check_all(&zones, self.width, self.height, self.version).is_ok()
    }
}

/// Plans du fichier. Une mosaïque de Bayer n'en a qu'un.
fn channels(source: &Source) -> usize {
    source.data.len() / (source.width * source.height)
}

/// Même zone mesurée, au millième de pixel.
fn same(a: &Zone, b: &Zone) -> bool {
    a.sign == b.sign
        && [a.x - b.x, a.y - b.y, a.radius - b.radius]
            .iter()
            .all(|v| v.abs() < 0.001)
}

/// Reprendre un réglage enregistré sur une mesure refaite. Le bord intérieur de départ peut
/// varier d'un arrondi : sans ce recalage, le profil mesuré serait remplacé par une couronne type.
fn carried(controls: Controls, base: &Zone) -> Controls {
    let start = tuning::settings(base).inner;
    // Dix fois plus fin que le pas du curseur.
    let inner = if (controls.inner - start).abs() < 0.01 {
        start
    } else {
        controls.inner
    };
    Controls { inner, ..controls }
}

/// Repères de l'utilisateur : une à six lettres, de A à Z.
fn valid_label(name: &str) -> bool {
    (1..=6).contains(&name.len()) && name.bytes().all(|c| c.is_ascii_uppercase())
}

/// Toutes les places occupées pendant une suite de gestes, puis à la fin. Le numéro 0 évite
/// de les confondre avec les zones de la séance.
fn places(gestures: &[Gesture], kept: &[Zone]) -> Vec<Zone> {
    let before = gestures.iter().filter_map(|g| g.previous.as_deref());
    let placed = gestures
        .iter()
        .filter_map(|g| Some(tuning::placed(0, g.x, g.y, g.radius?)));
    let known = kept.iter().chain(before).map(|z| numbered(z, 0));
    known.chain(placed).collect()
}

/// Donner un numéro à une zone et à la mesure dont elle dépend.
fn numbered(zone: &Zone, id: usize) -> Zone {
    let mut zone = Zone { id, ..zone.clone() };
    if let Some(base) = &mut zone.proposal {
        base.id = id;
    }
    zone
}

/// Mesure dont repartent les réglages d'une zone.
fn base_of(zone: &Zone) -> &Zone {
    zone.proposal.as_deref().unwrap_or(zone)
}

#[derive(Clone)]
pub struct Session {
    options: Options,
    /// Le numéro d'une zone est toujours son rang, à partir de 1.
    zones: Vec<Zone>,
    automatic: usize,
    enabled: BTreeSet<usize>,
    gestures: Vec<Gesture>,
}

impl Session {
    /// Rechercher les poussières. Les propositions sont cochées, sauf les traces déduites
    /// d'un autre couple : à l'utilisateur de les vérifier.
    pub fn new(engine: &Engine, options: Options) -> Self {
        let mut zones = engine.detector.detect(&engine.source, engine.maps, &options);
        if options.companions {
            crate::companions::add(engine.maps, &mut zones);
        }
        let mut session = Self {
            options,
            automatic: zones.len(),
            enabled: BTreeSet::new(),
            zones,
            gestures: vec![],
        };
        session.tick_free(|_| true);
        session
    }

    /// Retrouver une sélection enregistrée, avec exactement les mêmes corrections.
    pub fn reopen(engine: &Engine, saved: &Selection) -> Result<Self, Refusal> {
        if !saved.fits(&engine.source) {
            return Err(Refusal::Selection);
        }
        let mut session = Self::new(engine, saved.options());
        session.replay_around(engine, &saved.marks, &saved.zones);
        session.restore(&saved.zones);
        Ok(session)
    }

    /// Les mesures enregistrées font foi. La recherche peut varier d'un arrondi ou d'une
    /// version à l'autre, jamais les pixels d'un projet existant.
    fn restore(&mut self, saved: &[Zone]) {
        let places: Vec<_> = saved
            .iter()
            .map(|z| self.zones.iter().position(|c| same(c, z)))
            .collect();
        if let Some(places) = places.into_iter().collect::<Option<Vec<_>>>() {
            self.enabled = places.iter().map(|i| i + 1).collect();
            for (i, zone) in places.into_iter().zip(saved) {
                self.zones[i] = numbered(zone, i + 1);
            }
            return;
        }
        // Une zone enregistrée ne se retrouve plus : garder la sélection telle quelle et
        // proposer le reste autour, sans annulation des gestes de l'ancienne séance.
        let found = std::mem::take(&mut self.zones);
        self.gestures.clear();
        self.zones = saved.iter().enumerate().map(|(i, z)| numbered(z, i + 1)).collect();
        for zone in &found {
            let zone = numbered(zone, self.zones.len() + 1);
            if zone.overlapping(&self.zones).is_none() {
                self.zones.push(zone);
            }
        }
        self.automatic = self.zones.len();
        self.enabled = (1..=saved.len()).collect();
    }

    /// Chercher à nouveau avec d'autres options. Les gestes sont refaits et les points
    /// retrouvés au même endroit gardent leur case.
    pub fn research(&self, engine: &Engine, options: Options) -> Self {
        let mut next = Self::new(engine, options);
        let kept: Vec<Zone> = self.active().cloned().collect();
        next.replay_around(engine, &self.gestures, &kept);
        // Décocher d'abord : une place libérée peut servir au point suivant.
        for on in [false, true] {
            for old in self.zones.iter().filter(|z| self.is_enabled(z.id) == on) {
                let near = |z: &&Zone| z.sign == old.sign && (z.x - old.x).hypot(z.y - old.y) <= 0.5 * z.radius;
                let same = next.zones.iter().find(|z| old.resembles(z));
                if let Some(id) = same.or_else(|| next.zones.iter().find(near)).map(|z| z.id) {
                    let _ = next.enable(id, on);
                }
            }
        }
        next.tick_free(|zone| !self.zones.iter().any(|old| old.resembles(zone)));
        next
    }

    /// Revenir aux propositions automatiques. Les points ajoutés restent, avec leur
    /// réglage de départ.
    pub fn restart(&self, engine: &Engine) -> Self {
        let mut next = Self::new(engine, Options::default());
        let added: Vec<Zone> = self.zones[self.automatic..].to_vec();
        for gesture in self.gestures.iter().filter(|g| g.previous.is_none()) {
            next.give_way(&places(&self.gestures, &added));
            let count = next.zones.len();
            // Un geste devenu impossible est ignoré, comme à la réouverture.
            if let (Some(_), Some(radius)) = (gesture.controls, gesture.radius) {
                let place = (gesture.x, gesture.y, radius);
                if let Ok(found) = next.propose(engine, None, place, gesture.method) {
                    let start = tuning::settings(&found.base);
                    let _ = next.keep(engine, &found.base, found.method, start, gesture.label.as_deref());
                }
            } else {
                let _ = next.redo(engine, gesture);
            }
            if next.zones.len() > count {
                let _ = next.enable(next.zones.len(), self.is_enabled(gesture.id));
            }
        }
        next.tick_free(|_| true);
        next
    }

    pub fn options(&self) -> &Options {
        &self.options
    }

    pub fn zones(&self) -> &[Zone] {
        &self.zones
    }

    pub fn zone(&self, id: usize) -> Option<&Zone> {
        self.zones.get(id.checked_sub(1)?)
    }

    /// Nombre de zones trouvées avant tout geste.
    pub fn automatic(&self) -> usize {
        self.automatic
    }

    pub fn gestures(&self) -> &[Gesture] {
        &self.gestures
    }

    pub fn is_enabled(&self, id: usize) -> bool {
        self.enabled.contains(&id)
    }

    /// Zones cochées, dans l'ordre de la liste.
    pub fn active(&self) -> impl Iterator<Item = &Zone> {
        self.zones.iter().filter(|z| self.enabled.contains(&z.id))
    }

    /// Zones à montrer pendant un réglage, sans rien garder.
    pub fn preview<'a>(&'a self, item: &'a Zone) -> impl Iterator<Item = &'a Zone> {
        self.active().filter(|z| z.id != item.id).chain([item])
    }

    /// Zones dont la place est prise. Un point décoché ne gêne aucun autre point.
    fn taken(&self) -> Vec<Zone> {
        self.active().cloned().collect()
    }

    /// Vérifier qu'aucun point coché n'occupe déjà la place de cette zone.
    pub fn check(&self, source: &Source, item: &Zone) -> Result<(), Refusal> {
        tuning::check(source, &self.taken(), item)?;
        if item.id > self.zones.len() && self.zones.len() >= source.width * source.height / (80 * 80) {
            return Err(Refusal::TooManyPoints);
        }
        Ok(())
    }

    /// Point coché qui empêche de cocher celui-ci.
    pub fn blocker(&self, id: usize) -> Option<&Zone> {
        let zone = self.zone(id).filter(|_| !self.is_enabled(id))?;
        self.active()
            .find(|z| zone.overlapping(std::slice::from_ref(z)).is_some())
    }

    /// Cocher ou décocher. Deux points cochés ne se chevauchent jamais : le même pixel
    /// recevrait deux corrections.
    pub fn enable(&mut self, id: usize, on: bool) -> Result<(), Refusal> {
        if self.zone(id).is_none() {
            return Err(Refusal::Position);
        }
        if !on {
            self.enabled.remove(&id);
        } else if let Some(other) = self.blocker(id) {
            return Err(crate::detect::overlap(other));
        } else {
            self.enabled.insert(id);
        }
        Ok(())
    }

    /// Décocher les points qui gênent ces places. Ils ont pu être cochés ou non au moment
    /// du geste : la recette ne le dit pas.
    fn give_way(&mut self, places: &[Zone]) {
        let zones = &self.zones;
        self.enabled.retain(|&id| {
            let zone = &zones[id - 1];
            places.iter().any(|p| same(p, zone)) || zone.overlapping(places).is_none()
        });
    }

    /// Cocher les propositions automatiques choisies, là où la place est libre.
    fn tick_free(&mut self, wanted: impl Fn(&Zone) -> bool) {
        for id in 1..=self.automatic {
            let zone = &self.zones[id - 1];
            if !zone.is_companion() && wanted(zone) {
                let _ = self.enable(id, true);
            }
        }
    }

    fn add(&mut self, zone: Zone, gesture: Gesture) -> usize {
        let id = zone.id;
        self.zones.push(zone);
        self.enabled.insert(id);
        self.gestures.push(gesture);
        id
    }

    fn replace(&mut self, zone: Zone, gesture: Gesture) {
        let i = zone.id - 1;
        let previous = std::mem::replace(&mut self.zones[i], zone);
        self.gestures.push(Gesture {
            previous: Some(Box::new(previous)),
            ..gesture
        });
    }

    /// Chercher une poussière sous une croix.
    pub fn point(&mut self, engine: &Engine, x: f64, y: f64) -> crate::Mark {
        let taken = self.taken();
        let hit = engine.detector.assist_among(
            &engine.source,
            engine.maps,
            &mut self.zones,
            &taken,
            (x, y),
            &self.options,
        );
        if let (crate::MarkStatus::Added, Some(id)) = (hit.status, hit.id) {
            self.enabled.insert(id);
            self.gestures.push(gesture(id, GestureStatus::Added, x, y));
        }
        hit
    }

    /// Chercher sous une croix et donner une lettre au point trouvé.
    pub fn mark(&mut self, engine: &Engine, (x, y): (f64, f64), name: Option<&str>) -> crate::Mark {
        let hit = self.point(engine, x, y);
        if hit.status == crate::MarkStatus::Added
            && let (Some(zone), Some(done)) = (self.zones.last_mut(), self.gestures.last_mut())
        {
            zone.label = name.map(Into::into);
            done.label = zone.label.clone();
        }
        hit
    }

    /// Première lettre libre pour un nouveau point : A à Z, puis AA, AB…
    pub fn free_name(&self) -> String {
        let name = |mut n: usize| {
            let mut out = vec![];
            while n > 0 {
                out.insert(0, b'A' + ((n - 1) % 26) as u8);
                n = (n - 1) / 26;
            }
            String::from_utf8(out).expect("lettres")
        };
        let used = |name: &String| self.zones.iter().any(|z| z.label.as_ref() == Some(name));
        (1..).map(name).find(|n| !used(n)).expect("liste finie de points")
    }

    /// Un point ajouté par l'utilisateur, qu'il peut donc retirer.
    pub fn is_added(&self, id: usize) -> bool {
        (self.automatic + 1..=self.zones.len()).contains(&id)
    }

    /// Retirer un point ajouté, avec tous ses gestes. Les suivants avancent d'un rang.
    pub fn remove(&mut self, id: usize) -> bool {
        if !self.is_added(id) {
            return false;
        }
        let next = |other: usize| other - usize::from(other > id);
        self.zones.remove(id - 1);
        for (i, zone) in self.zones.iter_mut().enumerate().skip(id - 1) {
            *zone = numbered(zone, i + 1);
        }
        self.enabled = self.enabled.iter().filter(|&&i| i != id).map(|&i| next(i)).collect();
        self.gestures.retain(|g| g.id != id);
        for gesture in &mut self.gestures {
            gesture.id = next(gesture.id);
            if let Some(previous) = &mut gesture.previous {
                **previous = numbered(previous, gesture.id);
            }
        }
        true
    }

    /// Mesurer un repère au centre et au rayon imposés.
    pub fn measure(
        &mut self,
        engine: &Engine,
        target: (f64, f64, f64),
        name: Option<&str>,
        edge_gain: bool,
    ) -> Result<usize, Refusal> {
        let zone = engine
            .detector
            .measure_marker(&engine.source, &self.taken(), target, edge_gain, &self.options)?;
        let mut zone = numbered(&zone, self.zones.len() + 1);
        zone.label = name.map(Into::into);
        let (x, y, radius) = target;
        let gesture = Gesture {
            radius: Some(radius),
            edge_gain,
            label: zone.label.clone(),
            ..gesture(zone.id, GestureStatus::Added, x, y)
        };
        Ok(self.add(zone, gesture))
    }

    /// Mesurer une seule fois par position et par rayon. Les curseurs réutilisent cette base.
    /// Sans `id`, la proposition concerne un nouveau point.
    pub fn propose(
        &self,
        engine: &Engine,
        id: Option<usize>,
        (x, y, radius): (f64, f64, f64),
        method: Option<Method>,
    ) -> Result<Proposal, Refusal> {
        let current = id.map(|id| self.zone(id).ok_or(Refusal::Position)).transpose()?;
        let number = id.unwrap_or(self.zones.len() + 1);
        self.check(&engine.source, &tuning::placed(number, x, y, radius))?;
        let taken = self.taken();
        let measured = if method == Some(Method::Manual) {
            Err(None)
        } else if let Some(current) = current {
            let target = (x, y, Some(radius));
            engine
                .detector
                .refit(
                    &engine.source,
                    engine.maps,
                    &taken,
                    base_of(current),
                    target,
                    &self.options,
                )
                .map_err(Some)
        } else {
            engine
                .detector
                .measure_marker(&engine.source, &taken, (x, y, radius), true, &self.options)
                .map(|zone| numbered(&zone, number))
                .map_err(Some)
        };
        let label = current.and_then(|z| z.label.clone());
        let (base, method, refusal) = match measured {
            Ok(base) => (base, Method::Measured, None),
            Err(refusal) => {
                if method == Some(Method::Measured) || current.is_some_and(|z| z.halo_offset.is_some()) {
                    return Err(Refusal::Measurement);
                }
                let base = tuning::manual(&engine.source, &taken, number, (x, y, radius))?;
                (base, Method::Manual, refusal)
            }
        };
        let label = label.or(base.label.clone());
        Ok(Proposal {
            base: Zone { label, ..base },
            method,
            refusal,
        })
    }

    /// Garder un réglage, sur une zone existante ou comme nouveau point.
    pub fn keep(
        &mut self,
        engine: &Engine,
        base: &Zone,
        method: Method,
        controls: Controls,
        name: Option<&str>,
    ) -> Result<usize, Refusal> {
        let source = &engine.source;
        let base = Zone {
            label: name.map(Into::into).or(base.label.clone()),
            ..base.clone()
        };
        let mut item = tuning::adjust(&base, &controls)?;
        self.check(source, &item)?;
        if !hp_dust::Zone::from(&item).valid_for(source.width, source.height, 3) {
            return Err(Refusal::Controls);
        }
        let id = item.id;
        let gesture = Gesture {
            radius: Some(item.radius),
            label: name.map(Into::into),
            method: Some(method),
            controls: Some(controls),
            ..gesture(id, GestureStatus::Tuned, item.x, item.y)
        };
        if controls != tuning::settings(&base) {
            item.proposal = Some(Box::new(base));
            item.controls = Some(controls);
        }
        if id <= self.zones.len() {
            self.replace(item, gesture);
        } else {
            self.add(item, gesture);
        }
        Ok(id)
    }

    /// Garder un nouveau dosage de la mesure en place. Des dosages successifs du même point
    /// ne font qu'un geste, et la case cochée ne change pas.
    pub fn settle(&mut self, engine: &Engine, id: usize, controls: Controls) -> Result<(), Refusal> {
        let zone = self.zone(id).ok_or(Refusal::Position)?;
        let proposal = Proposal {
            base: base_of(zone).clone(),
            method: Method::Current,
            refusal: None,
        };
        self.resettle(engine, proposal, controls)
    }

    /// Garder une mesure refaite ailleurs ou à un autre rayon.
    pub fn resettle(&mut self, engine: &Engine, proposal: Proposal, controls: Controls) -> Result<(), Refusal> {
        let Proposal { base, mut method, .. } = proposal;
        let id = base.id;
        let label = self.zone(id).and_then(|z| z.label.clone());
        let mut next = self.clone();
        if let Some(last) = next.gestures.last()
            && last.id == id
            && last.status == GestureStatus::Tuned
        {
            // Le nouveau geste repart de la même mesure : il décrit seul le résultat.
            if method == Method::Current {
                method = last.method.unwrap_or(method);
            }
            next.undo();
        }
        next.keep(engine, &base, method, controls, label.as_deref())?;
        next.enabled.clone_from(&self.enabled);
        *self = next;
        Ok(())
    }

    /// Déplacer une zone, ou changer son rayon, avec une nouvelle mesure.
    pub fn recenter(
        &mut self,
        engine: &Engine,
        id: usize,
        (x, y, radius): (f64, f64, Option<f64>),
    ) -> Result<(), Refusal> {
        let old = self.zone(id).ok_or(Refusal::Position)?;
        let mut item = engine.detector.refit(
            &engine.source,
            engine.maps,
            &self.taken(),
            base_of(old),
            (x, y, radius),
            &self.options,
        )?;
        item.label = old.label.clone().or(item.label);
        let status = if radius.is_some() {
            GestureStatus::Resized
        } else {
            GestureStatus::Recentered
        };
        self.replace(
            item,
            Gesture {
                radius,
                ..gesture(id, status, x, y)
            },
        );
        Ok(())
    }

    /// Annuler le dernier geste. Les cases cochées ne changent pas pour les autres zones.
    pub fn undo(&mut self) -> Option<Gesture> {
        let gesture = self.gestures.pop()?;
        if let Some(previous) = &gesture.previous {
            self.zones[gesture.id - 1] = (**previous).clone();
            // Sa place d'avant a pu être prise entre-temps.
            if self.enabled.remove(&gesture.id) {
                let _ = self.enable(gesture.id, true);
            }
        } else {
            self.enabled.remove(&gesture.id);
            self.zones.pop();
        }
        Some(gesture)
    }

    /// Refaire les gestes enregistrés. Les numéros automatiques peuvent avoir changé.
    pub fn replay(&mut self, engine: &Engine, gestures: &[Gesture]) {
        self.replay_around(engine, gestures, &[]);
    }

    /// Refaire les gestes en laissant libres leurs places et celles des zones à retrouver.
    fn replay_around(&mut self, engine: &Engine, gestures: &[Gesture], kept: &[Zone]) {
        let places = places(gestures, kept);
        for gesture in gestures {
            self.give_way(&places);
            // Un geste devenu impossible est ignoré : `restore` garantit la sélection.
            let _ = self.redo(engine, gesture);
        }
    }

    fn redo(&mut self, engine: &Engine, gesture: &Gesture) -> Result<(), Refusal> {
        let (x, y) = (gesture.x, gesture.y);
        let current = match &gesture.previous {
            None => None,
            Some(previous) => {
                let found = self.zones.iter().find(|c| {
                    c.sign == previous.sign
                        && (c.radius - previous.radius).abs() < 0.001
                        && (c.x - previous.x).hypot(c.y - previous.y) <= 0.5 * c.radius
                });
                Some(found.ok_or(Refusal::Position)?.clone())
            }
        };
        let name = gesture.label.as_deref().filter(|name| valid_label(name));
        if let Some(controls) = gesture.controls {
            let radius = gesture.radius.ok_or(Refusal::Position)?;
            let (base, method) = match (&current, gesture.method) {
                (Some(zone), Some(Method::Current)) => (base_of(zone).clone(), Method::Current),
                (zone, method) => {
                    let id = zone.as_ref().map(|z| z.id);
                    let found = self.propose(engine, id, (x, y, radius), method)?;
                    (found.base, found.method)
                }
            };
            let label = match &current {
                Some(zone) => zone.label.as_deref(),
                None => name,
            };
            self.keep(engine, &base, method, carried(controls, &base), label)?;
        } else if let Some(zone) = current {
            self.recenter(engine, zone.id, (x, y, gesture.radius))?;
        } else if let Some(radius) = gesture.radius {
            self.measure(engine, (x, y, radius), name, gesture.edge_gain)?;
        } else {
            self.mark(engine, (x, y), name);
        }
        Ok(())
    }

    /// Recette autonome, dans le repère de l'image reçue.
    pub fn selection(&self, source: &Source) -> Selection {
        let zones: Vec<Zone> = self.active().cloned().collect();
        let version = if zones.iter().any(|z| z.halo_offset.is_some()) {
            3
        } else if self.options.model == Model::V4 || zones.iter().any(|z| z.axis_ratio.is_some()) {
            2
        } else {
            1
        };
        Selection {
            version,
            paired_flats: Some(self.options.paired && self.options.model == Model::V4),
            companions: self.options.companions.then_some(true),
            detector: Some(self.options.model),
            width: source.width,
            height: source.height,
            channels: channels(source),
            diffuse: self.options.diffuse,
            zones,
            marks: self.gestures.clone(),
        }
    }
}

fn gesture(id: usize, status: GestureStatus, x: f64, y: f64) -> Gesture {
    Gesture {
        id,
        status,
        x,
        y,
        radius: None,
        edge_gain: false,
        label: None,
        method: None,
        controls: None,
        previous: None,
    }
}

/// Zones montrées sur une image, tenue à jour sans jamais cumuler deux corrections.
#[derive(Clone, Default)]
pub struct Canvas {
    shown: Vec<hp_dust::Zone>,
}

impl Canvas {
    /// Vrai si l'image montrée ne porte pas exactement ces corrections.
    pub fn differs<'a>(&self, zones: impl IntoIterator<Item = &'a Zone>) -> bool {
        let wanted: Vec<hp_dust::Zone> = zones.into_iter().map(Into::into).collect();
        wanted.len() != self.shown.len() || !wanted.iter().all(|z| self.shown.contains(z))
    }

    /// Montrer exactement ces zones dans `pixels`, une copie de l'original que seule cette
    /// toile modifie. Renvoie les rectangles à redessiner `[x0, y0, x1, y1)`.
    /// Les disques ne se chevauchent jamais : l'ordre et les autres zones sont sans effet.
    pub fn show<'a>(
        &mut self,
        pixels: &mut [f32],
        source: &Source,
        zones: impl IntoIterator<Item = &'a Zone>,
    ) -> Vec<[usize; 4]> {
        let wanted: Vec<hp_dust::Zone> = zones.into_iter().map(Into::into).collect();
        let mut changed = vec![];
        let (kept, removed): (Vec<_>, Vec<_>) = std::mem::take(&mut self.shown)
            .into_iter()
            .partition(|z| wanted.contains(z));
        for zone in &removed {
            changed.push(erase(pixels, source, zone));
        }
        for zone in wanted {
            if !kept.contains(&zone) {
                // Une zone refusée par le moteur laisse l'original en place.
                if !zone.apply_f32(pixels, source.width, source.height) {
                    continue;
                }
                changed.push(area(source, &zone));
            }
            self.shown.push(zone);
        }
        changed
    }
}

/// Remettre l'original sous une zone, sans toucher aux disques voisins.
fn erase(pixels: &mut [f32], source: &Source, zone: &hp_dust::Zone) -> [usize; 4] {
    let area = area(source, zone);
    let [x0, y0, x1, y1] = area;
    let plane = source.width * source.height;
    for (out, original) in pixels.chunks_exact_mut(plane).zip(source.data.chunks_exact(plane)) {
        for y in y0..y1 {
            for x in x0..x1 {
                if zone.covers(x as f64, y as f64) {
                    out[y * source.width + x] = original[y * source.width + x];
                }
            }
        }
    }
    area
}

fn area(source: &Source, zone: &hp_dust::Zone) -> [usize; 4] {
    let r = zone.support();
    [
        (zone.x - r) as usize,
        (zone.y - r) as usize,
        ((zone.x + r) as usize + 1).min(source.width),
        ((zone.y + r) as usize + 1).min(source.height),
    ]
}
