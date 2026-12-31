//! Copie de présentation. Le temps UTC reste indépendant de la cadence APNG.
use super::*;
use crate::planetary::tasks::rgb8;
use hp_planetary::series::Field;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Movie {
    pub(super) frames: Vec<Position>,
    pub(super) fps: u16,
    pub(super) author: String,
    pub(super) annotated: bool,
    pub(super) times_verified: bool,
    pub(super) geometry_verified: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct Position {
    pub id: usize,
    // Rotation du champ observée par rapport à la première prise.
    pub clockwise_deg: Option<f64>,
}

fn png_error(error: png::EncodingError) -> &'static str {
    match error {
        png::EncodingError::IoError(e) => write_error(e, FAILED),
        _ => FAILED,
    }
}

struct Shot<'a> {
    row: &'a Row,
    angle: f64,
}

impl Shot<'_> {
    fn render(&self, dir: &Path, half: usize, job: &Job) -> Result<Image, String> {
        let r = self.row;
        let (root, recipe, passes) = r.verified(dir)?;
        let disk = root.disk()?;
        let image = root.render(&root.image, &recipe, passes, &job.segment(0., 0.9))?;
        Field {
            x: disk.x as f64,
            y: disk.y as f64,
            clockwise_deg: self.angle,
        }
        .frame(&image, half, &job.segment(0.9, 1.))
        .map_err(|e| e.to_string())
    }
}

// Le cartouche est en dehors de la zone photographiée. Les textes complets
// ainsi que les sept décimales de seconde restent dans le bloc iTXt.
struct Caption {
    width: usize,
    side: usize,
    lines: Vec<String>,
}
impl Caption {
    fn new(g: &Group, author: &str, side: usize) -> Self {
        let width = side.max(416);
        let mut lines = vec![];
        for line in [
            format!("{} / {}", g.object, g.filter),
            format!("{} / {}", g.setup, g.camera),
            author.to_owned(),
        ] {
            for chunk in line.chars().collect::<Vec<_>>().chunks((width - 16) / 8) {
                lines.push(chunk.iter().collect());
            }
        }
        Self { width, side, lines }
    }
    fn height(&self) -> usize {
        self.side + 12 * (1 + self.lines.len()) + 12
    }
    fn draw(&self, image: &Image, date: &str) -> Result<Image, String> {
        let w = self.width;
        let h = self.height();
        let mut out = Image::from_planes(w, h, 3, vec![0.; w * h * 3]).map_err(|_| FAILED)?;
        for k in 0..3 {
            for (y, line) in image
                .plane(k.min(image.channels() - 1))
                .chunks_exact(self.side)
                .enumerate()
            {
                let at = y * w + (w - self.side) / 2;
                out.plane_mut(k)[at..at + self.side].copy_from_slice(line);
            }
        }
        let utc = format!("{} UTC", date.trim_end_matches('Z').replace('T', " "));
        for (i, line) in std::iter::once(&utc).chain(&self.lines).enumerate() {
            crate::annotation::text(&mut out, line, 8, self.side + 8 + i * 12, 1, 1.);
        }
        Ok(out)
    }
}

impl Movie {
    fn select<'a>(&self, doc: &'a Series) -> Result<(Vec<Shot<'a>>, usize), String> {
        if self.frames.is_empty() || self.frames.len() > LIMIT || !(1..=30).contains(&self.fps) {
            return Err(INVALID_SERIES.into());
        }
        let mut shots: Vec<Shot> = vec![];
        let mut seen = BTreeSet::new();
        let mut half = 0;
        for pos in &self.frames {
            let row = doc.rows.iter().find(|r| r.id == pos.id).ok_or(INVALID_SERIES)?;
            let angle = pos.clockwise_deg.unwrap_or(0.);
            if pos.clockwise_deg.is_some() != self.frames[0].clockwise_deg.is_some()
                || !(-180.0..=180.).contains(&angle)
                || (shots.is_empty() && angle != 0.)
                || (pos.clockwise_deg.is_some() && !self.geometry_verified)
            {
                return Err("invalidSeriesGeometry".into());
            }
            if !seen.insert(&row.source_sha256) {
                return Err("duplicateCapture".into());
            }
            if let Some(first) = shots.first() {
                if row.group != first.row.group {
                    return Err("differentSeries".into());
                }
                if !(0.9..=1.1).contains(&(row.radius / first.row.radius)) {
                    return Err("invalidSeriesGeometry".into());
                }
                let prev = shots.last().unwrap().row.dates.as_ref().ok_or("missingSeriesTime")?;
                let now = row.dates.as_ref().ok_or("missingSeriesTime")?;
                if prev.last >= now.first {
                    return Err("overlappingCaptures".into());
                }
            }
            half = half.max(row.half);
            shots.push(Shot { row, angle });
        }
        Ok((shots, half))
    }

    pub(super) fn preview(&self, path: &Path, id: usize, job: &Job) -> Result<Value, String> {
        let doc = load(path)?;
        let (shots, half) = self.select(&doc)?;
        let shot = shots.iter().find(|s| s.row.id == id).ok_or(INVALID_SERIES)?;
        let image = shot.render(path.parent().ok_or(INVALID_SERIES)?, half, job)?;
        Ok(json!({"id":id,"preview":STANDARD.encode(preview(&image)?)}))
    }

    pub(super) fn export(&self, path: &Path, destination: &Path, job: &Job) -> Result<Value, String> {
        if !self.times_verified {
            return Err("unconfirmedSeriesTime".into());
        }
        if !self.geometry_verified {
            return Err("invalidSeriesGeometry".into());
        }
        if !label(&self.author)
            || self.frames.len() < 2
            || !matches!(destination.extension().and_then(|v| v.to_str()), Some("png" | "apng"))
        {
            return Err(INVALID_SERIES.into());
        }
        let doc = load(path)?;
        let (shots, half) = self.select(&doc)?;
        let n = shots.len();
        let side = 2 * half;
        let caption = self
            .annotated
            .then(|| Caption::new(&shots[0].row.group, &self.author, side));
        let (width, height) = caption.as_ref().map_or((side, side), |c| (c.width, c.height()));
        let rows: Vec<_> = shots.iter().map(|s| s.row).collect();
        let provenance = json!({"version":1,"movie":self,"captures":rows,"planetaryDerotation":false});
        let mut tmp =
            tempfile::NamedTempFile::new_in(destination.parent().ok_or(FAILED)?).map_err(|e| write_error(e, FAILED))?;
        let mut encoder = png::Encoder::new(tmp.as_file_mut(), width as u32, height as u32);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Fast);
        encoder.set_animated(n as u32, 0).map_err(|_| FAILED)?;
        encoder.set_frame_delay(1, self.fps).map_err(|_| FAILED)?;
        encoder.validate_sequence(true);
        let mut writer = encoder.write_header().map_err(png_error)?;
        for (i, shot) in shots.iter().enumerate() {
            let part = job.segment(i as f32 / n as f32, (i + 1) as f32 / n as f32);
            let image = shot.render(path.parent().ok_or(INVALID_SERIES)?, half, &part.segment(0., 0.88))?;
            let utc = &shot.row.dates.as_ref().ok_or("missingSeriesTime")?.mean;
            let output = match &caption {
                Some(c) => c.draw(&image, utc)?,
                None => image,
            };
            writer.write_image_data(&rgb8(&output)).map_err(png_error)?;
            part.step(1.).map_err(|_| "cancelled")?;
        }
        // Garder le premier fcTL près de la signature pour les lecteurs qui
        // ne sondent que le début du fichier pour distinguer PNG et APNG.
        let metadata = png::text_metadata::ITXtChunk::new("HelloPhotons", provenance.to_string());
        writer.write_text_chunk(&metadata).map_err(png_error)?;
        writer.finish().map_err(png_error)?;
        tmp.as_file().sync_all().map_err(|e| write_error(e, FAILED))?;
        job.step(1.).map_err(|_| "cancelled")?;
        tmp.persist_noclobber(destination)
            .map_err(|e| write_error(e.error, FAILED))?;
        Ok(json!({"path":destination,"frames":n,"fps":self.fps}))
    }
}
