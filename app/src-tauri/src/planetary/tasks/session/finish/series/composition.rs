//! Combinaison scientifique des piles brutes, distincte du film de présentation.
use super::*;
use hp_planetary::series::projection::{Geometry, combine, project};

const GEOMETRY: &str = "invalidSeriesGeometry";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Exposure {
    id: usize,
    // Lier la mesure d'orientation à la capture datée, même après réouverture.
    project_sha256: String,
    mean_utc: String,
    geometry: Geometry,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Composition {
    // Pour une trichromie, les trois entrées sont dans l'ordre R,V,B, pas l'ordre des dates.
    frames: Vec<Exposure>,
    reference_id: usize,
    rgb: bool,
    times_verified: bool,
    geometry_verified: bool,
    resolution_verified: bool,
    // Source des angles et des éphémérides consultées à l'heure moyenne.
    calibration: String,
    // Transits, ombres ou évolution rapide rendent le modèle rigide inadéquat.
    stable_disk: bool,
}

/// Proposer seulement les mesures disponibles dans les archives. Le rayon
/// du disque détecté est une estimation à vérifier, surtout pour les anneaux.
pub(super) fn measure(path: &Path, ids: &[usize], job: &Job) -> Result<Value, String> {
    let doc = load(path)?;
    if ids.is_empty() || ids.len() > LIMIT {
        return Err(INVALID_SERIES.into());
    }
    let mut measurements = Vec::new();
    let mut seen = BTreeSet::new();
    for (i, id) in ids.iter().enumerate() {
        job.step(i as f32 / ids.len() as f32).map_err(|_| "cancelled")?;
        let row = doc.rows.iter().find(|r| r.id == *id).ok_or(INVALID_SERIES)?;
        if !seen.insert(&row.source_sha256) {
            return Err("duplicateCapture".into());
        }
        let date = row.dates.as_ref().ok_or("missingSeriesTime")?;
        let (root, _, _) = row.verified(path.parent().ok_or(INVALID_SERIES)?)?;
        let disk = root.disk()?;
        measurements.push(json!({"id":id, "projectSha256":row.project_sha256, "meanUtc":date.mean,
            "geometry":{"x":disk.x,"y":disk.y,"equatorialPx":disk.radius}}));
    }
    job.step(1.).map_err(|_| "cancelled")?;
    Ok(Value::Array(measurements))
}

impl Composition {
    pub(super) fn run(&self, path: &Path, destination: Option<&Path>, job: &Job) -> Result<Value, String> {
        let doc = load(path)?;
        let dir = path.parent().ok_or(INVALID_SERIES)?;
        let n = self.frames.len();
        if !(1..=LIMIT).contains(&n) || (self.rgb && n != 3) {
            return Err(INVALID_SERIES.into());
        }
        if !self.times_verified {
            return Err("unconfirmedSeriesTime".into());
        }
        if !self.geometry_verified || !self.resolution_verified || !label(&self.calibration) {
            return Err(GEOMETRY.into());
        }
        let target = self
            .frames
            .iter()
            .find(|f| f.id == self.reference_id)
            .ok_or(INVALID_SERIES)?;
        let derotate = target.geometry.jupiter.is_some();
        if derotate && n < 2 {
            return Err(INVALID_SERIES.into());
        }
        if derotate && !self.stable_disk {
            return Err("movingFeatures".into());
        }
        let mut sources = BTreeSet::new();
        let mut filters = BTreeSet::new();
        let mut rows: Vec<&Row> = Vec::new();
        let mut times = vec![];
        let mut half = 0;
        for f in &self.frames {
            let r = doc.rows.iter().find(|r| r.id == f.id).ok_or(INVALID_SERIES)?;
            let d = r.dates.as_ref().ok_or("missingSeriesTime")?;
            if d.mean != f.mean_utc || r.project_sha256 != f.project_sha256 {
                return Err(CHANGED.into());
            }
            if !sources.insert(&r.source_sha256) {
                return Err("duplicateCapture".into());
            }
            if derotate != f.geometry.jupiter.is_some() || (derotate && !r.group.object.eq_ignore_ascii_case("Jupiter"))
            {
                return Err(GEOMETRY.into());
            }
            if let Some(first) = rows.first() {
                let g = &r.group;
                if g.object != first.group.object
                    || g.setup != first.group.setup
                    || g.camera != first.group.camera
                    || g.channels != first.group.channels
                    || (!self.rgb && g.filter != first.group.filter)
                {
                    return Err("differentSeries".into());
                }
            }
            if self.rgb && (r.group.channels != 1 || !filters.insert(r.group.filter.to_lowercase())) {
                return Err("filterConflict".into());
            }
            if !(0.9..=1.1).contains(&(f.geometry.equatorial_px / r.radius as f64)) {
                return Err(GEOMETRY.into());
            }
            half = half.max(r.half);
            times.push(d);
            rows.push(r);
        }
        times.sort_by_key(|d| &d.first);
        if times.windows(2).any(|p| p[0].last >= p[1].first) {
            return Err("overlappingCaptures".into());
        }
        // Plafond sur les vues projetées, un seul projet natif décodé à la fois.
        if n * 4 * half * half * rows[0].group.channels * 4 > 256 << 20 {
            return Err("sizeOverflow".into());
        }
        let mut images = Vec::new();
        for (i, (r, f)) in rows.iter().zip(&self.frames).enumerate() {
            let step = |i: usize| 0.9 * i as f32 / n as f32;
            job.step(step(i)).map_err(|_| "cancelled")?;
            let (root, _, _) = r.verified(dir)?;
            let disk = root.disk()?;
            if (disk.x as f64 - f.geometry.x).hypot(disk.y as f64 - f.geometry.y) > 0.1 * r.radius as f64 {
                return Err(GEOMETRY.into());
            }
            images.push(
                project(
                    &root.image,
                    f.geometry,
                    target.geometry,
                    half,
                    &job.segment(step(i), step(i + 1)),
                )
                .map_err(|e| e.to_string())?,
            );
        }
        let image = if n == 1 {
            images.pop().ok_or(INVALID_SERIES)?
        } else {
            combine(&images, self.rgb, &job.segment(0.9, 0.98)).map_err(|e| e.to_string())?
        };
        let valid = image.plane(0).iter().filter(|v| v.is_finite()).count();
        let proof = json!({"version":1,"recipe":self,"captures":rows,"validPixels":valid,"planetaryDerotation":derotate,"rawStacks":true,"northUp":true});
        let mut result = json!({"proof":proof,"preview":STANDARD.encode(preview(&image)?)});
        if let Some(dest) = destination {
            // Recette UTF-8 incluse dans le FITS pour une sortie atomique reproductible.
            let encoded = STANDARD.encode(serde_json::to_vec(&proof).map_err(|_| FAILED)?);
            let mut keys = vec![
                (
                    "HPREFUTC".into(),
                    format!("'{}'", target.mean_utc.trim_end_matches('Z')),
                ),
                ("TIMESYS".into(), "'UTC'".into()),
                ("HPGLOBE".into(), if derotate { "T" } else { "F" }.into()),
                ("HPRGB".into(), if self.rgb { "T" } else { "F" }.into()),
                ("HPNREC".into(), encoded.len().div_ceil(64).to_string()),
            ];
            for (i, chunk) in encoded.as_bytes().chunks(64).enumerate() {
                keys.push((
                    format!("HP{i:06}"),
                    format!("'{}'", std::str::from_utf8(chunk).map_err(|_| FAILED)?),
                ));
            }
            let bytes = Root::fits_with(&image, keys)?;
            job.step(0.99).map_err(|_| "cancelled")?;
            result["path"] = publish(dest, "fits", bytes)?["path"].clone();
        }
        Ok(result)
    }
}
