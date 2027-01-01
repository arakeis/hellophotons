//! Recherche des poussières avec le moteur de HelloPhotons, dans ce processus.
use crate::ReadResult;
use hp_core::stats::median_in_place;
use hp_dust_detect::{Detector, Maps, Options, Pattern, Source, Zone};
use hp_io::{Format, ImageFile};
use serde_json::{Value, json};
use std::sync::LazyLock;

/// Nombre de propositions renvoyées au client, les premières de la recherche.
const SHOWN: usize = 100;
static DETECTOR: LazyLock<Detector> = LazyLock::new(Detector::default);

/// Zones d'une seule recherche. Un numéro ne vaut que pour elle.
pub struct Found {
    width: usize,
    height: usize,
    channels: usize,
    pattern: Option<Pattern>,
    diffuse: bool,
    zones: Vec<Zone>,
}

pub fn search(format: Format, file: &ImageFile, diffuse: bool) -> ReadResult<Found> {
    if format == Format::Tiff {
        return Err("ByeByeDonut attend un FITS ou un XISF linéaire.");
    }
    let image = &file.image;
    let (width, height, channels) = (image.width(), image.height(), image.channels());
    let pattern = hp_analyze::bayer_pattern(channels, height, &file.header, &file.properties)?;
    let source = Source::new(image.data(), width, height, pattern)
        .ok_or("Image mono, RVB ou Bayer d'au moins 180 pixels de côté attendue.")?;
    // Chaque photosite est contrôlé à part, sans masquer un canal vide.
    let phases = if pattern.is_some() { 4 } else { 1 };
    for plane in image.data().chunks_exact(width * height) {
        for phase in 0..phases {
            let mine = |i: &usize| phases == 1 || (i / width % 2) * 2 + i % width % 2 == phase;
            let mut sky: Vec<f32> = (0..plane.len())
                .filter(mine)
                .map(|i| plane[i])
                .filter(|v| v.is_finite())
                .collect();
            if sky.is_empty() || median_in_place(&mut sky) <= 0.0 {
                return Err("Image incompatible. Vérifie que le fond de ciel est positif avant étirement.");
            }
        }
    }
    let options = Options {
        diffuse,
        ..Options::default()
    };
    Ok(Found {
        width,
        height,
        channels,
        pattern,
        diffuse,
        zones: DETECTOR.detect(&source, &Maps::new(&source), &options),
    })
}

impl Found {
    pub fn report(&self) -> Value {
        let zones: Vec<Value> = self
            .zones
            .iter()
            .take(SHOWN)
            .map(|z| {
                let mut zone = json!({
                    "id": z.id, "sign": z.sign, "score": z.score, "x": z.x, "y": z.y,
                    "outerRadiusPx": z.radius, "innerRadiusPx": z.inner_radius,
                    "axisRatio": z.axis_ratio, "angleRad": z.angle, "fitted": z.axis_ratio.is_some(),
                    // Proposition décochée d'office dans l'application.
                    "toCheck": z.is_suggestion(),
                });
                if let Some(offset) = z.halo_offset {
                    zone["haloOffsetPx"] = json!(offset);
                }
                zone
            })
            .collect();
        json!({
            "model": "v5", "width": self.width, "height": self.height,
            "bayer": self.pattern.map(|p| String::from_utf8_lossy(&p).into_owned()),
            "diffuse": self.diffuse, "total": self.zones.len(), "zones": zones,
        })
    }

    /// Recette `dust.v1` des zones choisies, rejouée comme dans l'application.
    pub fn recipe(&self, ids: &[u32]) -> ReadResult<Value> {
        let zones = ids
            .iter()
            .map(|id| self.zones.iter().take(SHOWN).find(|z| z.id == *id as usize))
            .collect::<Option<Vec<_>>>()
            .ok_or("Zone introuvable. Relance detect_dust avec la même option diffuse.")?;
        let version = if zones.iter().any(|z| z.halo_offset.is_some()) {
            3
        } else {
            2
        };
        Ok(json!({
            "version": version, "width": self.width, "height": self.height, "channels": self.channels, "zones": zones,
        }))
    }
}
