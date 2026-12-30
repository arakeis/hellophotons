use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use integrate::{calibrated, develop, interpolate};
use rayon::prelude::*;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pair {
    pub before: String,
    pub after: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Comparison {
    pub before: String,
    pub after: String,
    pub witness: usize,
    pub watch: usize,
    pub stars: Vec<Pair>,
    pub background: Pair,
    pub dispersion: [f32; 2],
    pub trail: Option<Pair>,
    pub mask: Option<String>,
}
fn encode(im: &Image) -> Result<String> {
    encode_at(im, 92)
}
pub(crate) fn encode_at(im: &Image, quality: u8) -> Result<String> {
    let mut buf = vec![];
    hp_io::write_jpeg(&mut buf, im, quality)?;
    Ok(format!("data:image/jpeg;base64,{}", STANDARD.encode(buf)))
}
/// Fond du ciel par canal et échelle commune.
pub(crate) type Levels = (Vec<f32>, f32);
pub(crate) fn stretch(im: &Image) -> Levels {
    let mut bases = vec![];
    let mut scale = 1e-10f32;
    for c in 0..im.channels() {
        let mut v = sample(im.plane(c));
        v.sort_by(f32::total_cmp);
        if v.is_empty() {
            bases.push(0.);
            continue;
        }
        let sky = v[v.len() / 3];
        let hi = v[v.len() * 998 / 1000];
        let d = sky - v[v.len() / 20];
        scale = scale.max((hi - sky) / 50.).max(d * 1.6).max(sky.abs() * 0.0001);
        bases.push(sky)
    }
    (bases, scale)
}
fn render(im: &Image, levels: &Levels, max: usize) -> Result<String> {
    encode(&tone(im, levels, max)?)
}
pub(crate) fn tone(im: &Image, levels: &Levels, max: usize) -> Result<Image> {
    let factor = (im.width().max(im.height()) as f64 / max as f64).max(1.);
    let (w, h) = (
        (im.width() as f64 / factor).round().max(1.) as usize,
        (im.height() as f64 / factor).round().max(1.) as usize,
    );
    let mut out = Image::black(w, h, im.channels())?;
    for c in 0..im.channels() {
        out.plane_mut(c).par_chunks_mut(w).enumerate().for_each(|(y, row)| {
            for (x, p) in row.iter_mut().enumerate() {
                let value = interpolate(im, c, (x as f64 + 0.5) * factor - 0.5, (y as f64 + 0.5) * factor - 0.5);
                *p = if value.is_finite() {
                    (0.60 + (value - levels.0[c]) / levels.1).max(0.).asinh() / 4.2
                } else {
                    0.
                }
            }
        });
    }
    Ok(out)
}
pub fn thumbnail(f: &Frame) -> Result<String> {
    let im = develop(f.load()?, &f.bayer)?;
    render(&im, &stretch(&im), 1000)
}
fn pair(a: &Image, b: &Image, max: usize) -> Result<Pair> {
    let levels = stretch(a);
    Ok(Pair {
        before: render(a, &levels, max)?,
        after: render(b, &levels, max)?,
    })
}
/// La vue du champ et la loupe utilisent toutes deux les niveaux de la brute.
#[derive(Serialize)]
pub struct CalibrationView {
    #[serde(flatten)]
    pub field: Pair,
    pub detail: Option<Detail>,
}
#[derive(Serialize)]
pub struct Detail {
    #[serde(flatten)]
    pub images: Pair,
    pub x: usize,
    pub y: usize,
    pub channel: usize,
    pub raw: f32,
    pub corrected: f32,
}

pub fn calibration_preview(
    f: &Frame,
    cal: &Calibrations,
    folder: &Path,
    progress: &Progress,
) -> Result<CalibrationView> {
    let mut pool = calibration::Pool::new();
    let correction = cal.build(f, &folder.join("Masters HelloPhotons"), &mut pool, progress)?;
    let raw = f.load()?;
    let mut im = raw.clone();
    correction.apply(&mut im)?;
    // Chercher une correction locale forte, loin des bords et des étoiles saturées.
    // Les valeurs annoncées sont celles du capteur, avant dématriçage.
    let (w, h) = (raw.width(), raw.height());
    let sky = f.metrics.as_ref().map(|m| m.background).unwrap_or(f32::INFINITY);
    let point = raw
        .data()
        .iter()
        .zip(im.data())
        .enumerate()
        .filter_map(|(i, (&a, &b))| {
            let (x, y) = (i % w, i / w % h);
            let delta = (a - b).abs();
            (x >= 360
                && x + 360 < w
                && y >= 224
                && y + 224 < h
                && b >= 0.
                && b <= sky * 1.25
                && delta.is_finite()
                && delta > 0.)
                .then_some((delta, x, y, i / (w * h), a, b))
        })
        .max_by(|a, b| a.0.total_cmp(&b.0));
    let before = develop(raw, &f.bayer)?;
    let after = develop(im, &f.bayer)?;
    let levels = stretch(&before);
    let view = |src: &Image, x: usize, y: usize| render(&crop(src, x as f64, y as f64, 720, 448)?, &levels, 720);
    let detail = if let Some((_, x, y, channel, raw, corrected)) = point {
        let images = Pair {
            before: view(&before, x, y)?,
            after: view(&after, x, y)?,
        };
        (images.before != images.after).then_some(Detail {
            images,
            x,
            y,
            channel,
            raw,
            corrected,
        })
    } else {
        None
    };
    Ok(CalibrationView {
        field: Pair {
            before: render(&before, &levels, 1000)?,
            after: render(&after, &levels, 1000)?,
        },
        detail,
    })
}

/// Extraits natifs sans annotation, le long de la détection dans le repère du capteur.
pub fn trail_preview(f: &Frame) -> Result<Vec<String>> {
    let [x, y, u, v] = f.metrics.as_ref().and_then(|m| m.trail).ok_or(hp_core::UiMessage::new(
        "error.stack.preview.trailMissing",
        "Traînée absente",
    ))?;
    let im = develop(f.load()?, &f.bayer)?;
    let levels = stretch(&im);
    [0.2, 0.5, 0.8]
        .into_iter()
        .map(|t: f32| {
            let part = crop(&im, (x + (u - x) * t) as f64, (y + (v - y) * t) as f64, 700, 408)?;
            encode_at(&tone(&part, &levels, 700)?, 98)
        })
        .collect()
}
pub fn alignment_preview(
    plan: &Plan,
    prep: &Preparation,
    index: usize,
    zone: usize,
    progress: &Progress,
) -> Result<Pair> {
    let mut pool = calibration::Pool::new();
    for group in &plan.groups {
        group.validate_gain_scope()?;
    }
    let load = |i: usize, pool: &mut calibration::Pool| -> Result<Image> {
        let (f, cal) = plan
            .groups
            .iter()
            .flat_map(|g| g.lights.iter().map(|f| (f, &g.calibration)))
            .nth(i)
            .ok_or(hp_core::UiMessage::new(
                "error.stack.preview.frameMissing",
                "Brute absente",
            ))?;
        let correction = cal.build(f, &plan.folder.join("Masters HelloPhotons"), pool, progress)?;
        calibrated(f, &correction)
    };
    let a = load(prep.reference, &mut pool)?;
    let b = load(index, &mut pool)?;
    let t = prep
        .frames
        .get(index)
        .ok_or(hp_core::UiMessage::new(
            "error.stack.preview.alignmentMissing",
            "Alignement absent",
        ))?
        .registration
        .transform
        .inverse();
    let (w, h) = (a.width().min(440), a.height().min(300));
    let (cx, cy) = zone_xy(zone);
    let (x0, y0) = (
        ((a.width() - w) as f64 * cx).round(),
        ((a.height() - h) as f64 * cy).round(),
    );
    let display = |im: &Image| {
        let mut values = sample(im.plane(0));
        values.sort_by(f32::total_cmp);
        if values.is_empty() {
            return (0., 1.);
        }
        let m = values[values.len() / 2];
        (m, (values[values.len() * 998 / 1000] - m).max(1e-9))
    };
    let la = display(&a);
    let lb = display(&b);
    let light = |im: &Image, x: f64, y: f64, l: (f32, f32)| {
        ((interpolate(im, 0, x, y) - l.0).max(0.) * 14. / l.1).asinh() / 3.3
    };
    let overlay = |after: bool| -> Result<String> {
        let mut out = Image::black(w, h, 3)?;
        for y in 0..h {
            for x in 0..w {
                let (u, v) = (x0 + x as f64, y0 + y as f64);
                let (p, q) = if after { t.map(u, v) } else { (u, v) };
                let blue = light(&a, u, v, la);
                let orange = light(&b, p, q, lb);
                for (c, mix) in [0.14, 0.63, 0.92].into_iter().enumerate() {
                    out.plane_mut(c)[y * w + x] = 0.025 + blue * mix + orange * (1. - mix);
                }
            }
        }
        encode(&out)
    };
    Ok(Pair {
        before: overlay(false)?,
        after: overlay(true)?,
    })
}
fn zone_xy(i: usize) -> (f64, f64) {
    match i {
        1 => (0.08, 0.08),
        2 => (0.92, 0.08),
        3 => (0.08, 0.92),
        4 => (0.92, 0.92),
        _ => (0.5, 0.5),
    }
}
fn crop(im: &Image, cx: f64, cy: f64, w: usize, h: usize) -> Result<Image> {
    let (w, h) = (w.min(im.width()), h.min(im.height()));
    let x = (cx as usize).saturating_sub(w / 2).min(im.width() - w);
    let y = (cy as usize).saturating_sub(h / 2).min(im.height() - h);
    let mut out = Image::black(w, h, im.channels())?;
    for c in 0..im.channels() {
        for j in 0..h {
            let k = (y + j) * im.width() + x;
            out.plane_mut(c)[j * w..j * w + w].copy_from_slice(&im.plane(c)[k..k + w]);
        }
    }
    Ok(out)
}
fn dispersion(im: &Image) -> f32 {
    let mut v = sample(im.plane(if im.channels() == 3 { 1 } else { 0 }));
    let m = median(&mut v);
    v.iter_mut().for_each(|x| *x = (*x - m).abs());
    median(&mut v)
}
pub(crate) fn comparison<'a>(
    result: &Image,
    mask: &[u8],
    read: impl Fn(usize) -> Result<std::borrow::Cow<'a, Image>>,
    prep: &Preparation,
    witness: usize,
    watch: usize,
) -> Result<Comparison> {
    let b = prep.bounds;
    let one = read(witness)?;
    let main = pair(&one, result, 1500)?;
    let mut stars = vec![];
    for i in 0..5 {
        let (x, y) = zone_xy(i);
        let (x, y) = (x * b.width as f64, y * b.height as f64);
        stars.push(pair(&crop(&one, x, y, 312, 200)?, &crop(result, x, y, 312, 200)?, 312)?);
    }
    let mut sky = None;
    let mut best = f32::INFINITY;
    for y in 1..6 {
        for x in 1..6 {
            let (u, v) = ((x * b.width / 6) as f64, (y * b.height / 6) as f64);
            let region = crop(result, u, v, 160, 120)?;
            let d = dispersion(&region);
            let src = crop(&one, u, v, 160, 120)?;
            if d < best && src.data().iter().all(|n| n.is_finite()) {
                best = d;
                sky = Some((src, region))
            }
        }
    }
    let (a, c) = sky.unwrap_or((crop(&one, 0., 0., 160, 120)?, crop(result, 0., 0., 160, 120)?));
    let background = pair(&a, &c, 160)?;
    let dispersion = [dispersion(&a), dispersion(&c)];
    let (mut trail, mut rejected) = (None, None);
    if let Some([x, y, u, v]) = prep.frames[watch].metrics.trail {
        let (p, q) = prep.frames[watch]
            .registration
            .transform
            .map(((x + u) / 2.) as f64, ((y + v) / 2.) as f64);
        let (p, q) = ((p - b.x as f64) * b.scale as f64, (q - b.y as f64) * b.scale as f64);
        let extract = |im: &Image| crop(im, p, q, 540, 280);
        trail = Some(pair(&extract(read(watch)?.as_ref())?, &extract(result)?, 540)?);
        rejected = Some(encode(&extract(&Image::from_planes(
            b.width,
            b.height,
            1,
            mask.iter().map(|v| *v as f32).collect(),
        )?)?)?);
    }
    Ok(Comparison {
        before: main.before,
        after: main.after,
        witness,
        watch,
        stars,
        background,
        dispersion,
        trail,
        mask: rejected,
    })
}
