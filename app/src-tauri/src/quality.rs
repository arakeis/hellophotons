//! Mesures sur les pixels linéaires ou étirés du projet, jamais sur une capture.
use hp_core::{
    Image, Params,
    recipe::{FrameMetrics, Quality},
    stats::median_in_place,
};
use rayon::prelude::*;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

pub type Values = BTreeMap<String, f64>;
pub const METRICS_VERSION: u32 = 1;

// Identité stable et révision du calcul. Les identifiants historiques restent lisibles.
pub fn algorithm(id: &str) -> (&str, u32) {
    match id {
        hp_process::optics::ID => ("optics.integrated", hp_process::optics::VERSION),
        "optics.integrated.v6" => ("optics.integrated", 6),
        "optics.integrated.v5" => ("optics.integrated", 5),
        "optics.integrated.v4" => ("optics.integrated", 4),
        "optics.integrated.v3" => ("optics.integrated", 3),
        "optics.integrated.v1" | "optics.integrated.v2" => ("optics.integrated", 2),
        "load" => ("load", 1),
        "identify" => ("identify", 1),
        "crop" => ("crop", 1),
        "dust.v1" => ("dust", 1),
        "gradient.integre" => ("gradient.integre", 1),
        "gradient.graxpert.v2" => ("gradient.graxpert", 2),
        crate::graxpert::GRADIENT => ("gradient.graxpert", 3),
        crate::graxpert::DENOISE => ("denoise.graxpert", 2),
        "color.balance" => ("color.balance", 1),
        "color.gaia" => ("color.gaia", 1),
        hp_process::deconvolution::LEGACY_ID => ("sharp.deconvolution", 1),
        hp_process::deconvolution::ID => ("sharp.deconvolution", 2),
        hp_process::denoise::legacy::ID => ("noise.integre", 1),
        hp_process::denoise::ID => ("noise.integre", 2),
        "stretch.ghs" => ("stretch.ghs", 1),
        "stretch.green" => ("stretch.green", 1),
        "boost.objet" => ("boost.objet", 1),
        "export" => ("export", 1),
        "gradient.graxpert"
        | "denoise.graxpert"
        | "optics.rc-astro.bxt"
        | "sharp.rc-astro.bxt"
        | "noise.rc-astro.nxt"
        | "stars.rc-astro.sxt"
        | "stars.starnet" => (id, 1),
        "" => ("skip", 1),
        _ => (id, 0),
    }
}

// Blocs fixes et ordre déterministe, indépendants du nombre de threads.
// Inclure la géométrie évite de confondre deux dispositions du même tableau.
pub fn fingerprint(img: &Image) -> String {
    let chunks: Vec<_> = img
        .data()
        .par_chunks(262144)
        .map(|p| {
            let mut bytes = Vec::with_capacity(p.len() * 4);
            for v in p {
                bytes.extend_from_slice(&v.to_le_bytes());
            }
            Sha256::digest(&bytes)
        })
        .collect();
    let mut hash = Sha256::new();
    for n in [img.width(), img.height(), img.channels()] {
        hash.update((n as u64).to_le_bytes());
    }
    for block in chunks {
        hash.update(block);
    }
    format!("sha256-tree-v1:{:x}", hash.finalize())
}

fn quantile(sorted: &[f32], q: f32) -> f32 {
    sorted[((sorted.len() - 1) as f32 * q).round() as usize]
}
fn luma(img: &Image, i: usize) -> f32 {
    if img.channels() == 1 {
        img.plane(0)[i]
    } else {
        (img.plane(0)[i] + img.plane(1)[i] + img.plane(2)[i]) / 3.
    }
}

pub fn measure(img: &Image) -> FrameMetrics {
    let (w, h) = (img.width(), img.height());
    let mut v = Values::new();
    let mut put = |k: &str, n: f64| {
        if n.is_finite() {
            v.insert(k.into(), n);
        }
    };
    put("width", w as f64);
    put("height", h as f64);
    put("channels", img.channels() as f64);
    // Échantillonnage stratifié bidimensionnel, plafonné à 16384 pixels.
    let mut channels: [Vec<f32>; 3] = Default::default();
    let mut noise: [Vec<f32>; 3] = Default::default();
    let mut cells: [Vec<f32>; 25] = Default::default();
    let mut lum = Vec::new();
    let mut fine = Vec::new();
    let mut coarse = Vec::new();
    let (mut black, mut white, mut invalid, mut saturation) = (0, 0, 0, 0.);
    let (nx, ny) = (w.min(128), h.min(128));
    for iy in 0..ny {
        let y = (2 * iy + 1) * h / (2 * ny);
        for ix in 0..nx {
            let x = (2 * ix + 1) * w / (2 * nx);
            let i = y * w + x;
            let l = luma(img, i);
            if !l.is_finite() {
                invalid += 1;
                continue;
            }
            let (mut low, mut high) = (f32::INFINITY, f32::NEG_INFINITY);
            for c in 0..img.channels() {
                let p = img.plane(c);
                let a = p[i];
                low = low.min(a);
                high = high.max(a);
                channels[c].push(a);
                if x + 1 < w && p[i + 1].is_finite() {
                    noise[c].push((a - p[i + 1]).abs());
                }
            }
            black += usize::from(low <= 0.);
            white += usize::from(high >= 1.);
            if high > 0. {
                saturation += ((high - low) / high).clamp(0., 1.) as f64;
            }
            cells[y * 5 / h * 5 + x * 5 / w].push(l);
            lum.push(l);
            for (r, buf) in [(1, &mut fine), (5, &mut coarse)] {
                if x >= r && y >= r && x + r < w && y + r < h {
                    let d = (l - 0.25
                        * (luma(img, i - r) + luma(img, i + r) + luma(img, i - w * r) + luma(img, i + w * r)))
                    .abs();
                    if d.is_finite() {
                        buf.push(d);
                    }
                }
            }
        }
    }
    let count = (nx * ny) as f64;
    put("samples", count);
    put("invalidFraction", invalid as f64 / count);
    put("blackFraction", black as f64 / count);
    put("whiteFraction", white as f64 / count);
    if !lum.is_empty() {
        put("saturation", saturation / lum.len() as f64);
        lum.sort_unstable_by(f32::total_cmp);
        put("median", quantile(&lum, 0.5) as f64);
        put("dynamicRange", (quantile(&lum, 0.99) - quantile(&lum, 0.01)) as f64);
        let mut sky: Vec<_> = cells
            .iter_mut()
            .filter(|a| !a.is_empty())
            .map(|a| median_in_place(a))
            .collect();
        sky.sort_unstable_by(f32::total_cmp);
        put("skySpread", (quantile(&sky, 0.9) - quantile(&sky, 0.1)) as f64);
        let mut medians = Vec::new();
        for c in 0..img.channels() {
            let median = median_in_place(&mut channels[c]);
            medians.push(median);
            put(&format!("median{c}"), median as f64);
            if !noise[c].is_empty() {
                put(&format!("noise{c}"), 1.0484 * median_in_place(&mut noise[c]) as f64);
            }
        }
        medians.sort_unstable_by(f32::total_cmp);
        if img.channels() == 3 {
            put("channelSpread", (medians[2] - medians[0]) as f64);
        }
        for (k, buf) in [("detail1", &mut fine), ("detail5", &mut coarse)] {
            if !buf.is_empty() {
                buf.sort_unstable_by(f32::total_cmp);
                put(k, quantile(buf, 0.9) as f64);
            }
        }
    }
    v.extend(stellar(img, &candidates(img), None, true));
    FrameMetrics {
        fingerprint: fingerprint(img),
        values: v,
    }
}

pub fn record(
    id: &str,
    params: &Params,
    before: Option<&FrameMetrics>,
    after: &FrameMetrics,
    duration: u64,
    preview: Option<u64>,
) -> Quality {
    let (name, version) = algorithm(id);
    let mut effects = Values::new();
    if let Some(b) = before {
        effects.insert(
            "areaRatio".into(),
            (after.values["width"] * after.values["height"]) / (b.values["width"] * b.values["height"]),
        );
    }
    Quality {
        algorithm: name.into(),
        algorithm_version: if id == "color.gaia" && params["gaiaSolar"].is_object() {
            2
        } else {
            version
        },
        application_version: env!("CARGO_PKG_VERSION").into(),
        metrics_version: METRICS_VERSION,
        engine_version: params["version"].as_str().map(str::to_owned),
        model_version: params["modelVersion"].as_str().map(str::to_owned),
        preview_reused: preview.is_some(),
        compute_ms: (!matches!(id, "" | "identify")).then_some(preview.unwrap_or(duration)),
        before: before.cloned(),
        after: after.clone(),
        effects,
    }
}

// Points légers pour la recette. Le laboratoire fournit ses propres positions
// mesurées une seule fois sur la référence et les réutilise à chaque essai.
pub type Point = [usize; 2];
fn candidates(img: &Image) -> Vec<Point> {
    let (w, h) = (img.width(), img.height());
    let mut points = Vec::new();
    if w < 21 || h < 21 {
        return points;
    }
    let p = img.plane(img.channels() / 2);
    let (nx, ny) = ((w / 32).clamp(1, 12), (h / 32).clamp(1, 12));
    for iy in 0..ny {
        for ix in 0..nx {
            let (cx, cy) = ((2 * ix + 1) * w / (2 * nx), (2 * iy + 1) * h / (2 * ny));
            let mut best = 0.;
            let mut point = None;
            for y in cy.saturating_sub(16).max(9)..(cy + 16).min(h - 9) {
                for x in cx.saturating_sub(16).max(9)..(cx + 16).min(w - 9) {
                    let i = y * w + x;
                    let v = p[i];
                    if v <= best || v >= 0.98 || !v.is_finite() {
                        continue;
                    }
                    if [1, w, w - 1, w + 1].iter().all(|&d| v > p[i - d] && v >= p[i + d]) {
                        best = v;
                        point = Some([x, y]);
                    }
                }
            }
            if let Some(p) = point {
                points.push(p);
            }
        }
    }
    points
}

fn aperture(img: &Image, [x, y]: Point, channel: Option<usize>) -> Option<[f64; 8]> {
    let w = img.width();
    if x < 8 || y < 8 || x >= w.saturating_sub(8) || y >= img.height().saturating_sub(8) {
        return None;
    }
    let get = |i| channel.map_or_else(|| luma(img, i), |c| img.plane(c)[i]);
    let mut sky = Vec::with_capacity(150);
    for j in y - 8..=y + 8 {
        for i in x - 8..=x + 8 {
            if i.abs_diff(x).pow(2) + j.abs_diff(y).pow(2) >= 49 {
                sky.push(get(j * w + i));
            }
        }
    }
    if sky.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let bg = median_in_place(&mut sky);
    for v in &mut sky {
        *v = (*v - bg).abs();
    }
    let sigma = (1.4826 * median_in_place(&mut sky)).max(1e-9);
    let mut m = [0.; 8];
    let mut peak = 0_f32;
    let mut ring = 0;
    for j in y - 5..=y + 5 {
        for i in x - 5..=x + 5 {
            let (u, v) = (i as f64 - x as f64, j as f64 - y as f64);
            let r = u * u + v * v;
            if r > 25. {
                continue;
            }
            let signal = get(j * w + i) - bg;
            if r >= 4. && signal < -2. * sigma {
                ring += 1;
            }
            peak = peak.max(signal);
            for (s, k) in m.iter_mut().zip([1., u, v, u * u, v * v, u * v, u * r, v * r]) {
                *s += signal as f64 * k;
            }
        }
    }
    let [f, u, v, xx, yy, xy, tx, ty] = m;
    if f <= 0. || !f.is_finite() {
        return None;
    }
    let (u, v) = (u / f, v / f);
    let (a, b, d) = (xx / f - u * u, yy / f - v * v, xy / f - u * v);
    let r = a + b;
    if r <= 0. {
        return None;
    }
    let skew = (tx / f - u * (3. * a + b + u * u + v * v) - 2. * v * d)
        .hypot(ty / f - v * (3. * b + a + u * u + v * v) - 2. * u * d)
        / r.powf(1.5);
    Some([
        f,
        u,
        v,
        (a - b).hypot(2. * d) / r,
        2.355 * (0.5 * r).sqrt(),
        skew,
        ring as f64 / 72.,
        (peak / sigma) as f64,
    ])
}

pub fn stellar(img: &Image, points: &[Point], reference: Option<&Image>, quick: bool) -> Values {
    let mut metrics: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    let mut valid = 0;
    for &pt in points {
        let Some([flux, x, y, e, width, skew, ring, snr]) = aperture(img, pt, None) else {
            continue;
        };
        if quick && (snr < 10. || x.hypot(y) > 1.5 || !(1.2..=6.).contains(&width) || e > 0.6) {
            continue;
        }
        valid += 1;
        let mut add = |name: &str, v: f64| {
            if v.is_finite() {
                metrics.entry(name.into()).or_default().push(v);
            }
        };
        add("ellipticity", e);
        add("fwhmProxyPx", width);
        add("asymmetry", skew);
        add("darkWingFraction", ring);
        add("starSnr", snr);
        if img.channels() == 3
            && let (Some(a), Some(b)) = (aperture(img, pt, Some(0)), aperture(img, pt, Some(2)))
        {
            add("redBluePx", (a[1] - b[1]).hypot(a[2] - b[2]));
        }
        if let Some(before) = reference
            && let Some(a) = aperture(before, pt, None)
        {
            add("absFluxChange", (flux / a[0] - 1.).abs());
            add("centerShiftPx", (x - a[1]).hypot(y - a[2]));
        }
    }
    let mut result = Values::new();
    result.insert("measuredStars".into(), valid as f64);
    for (name, mut values) in metrics {
        values.sort_unstable_by(f64::total_cmp);
        result.insert(name.clone(), values[values.len() / 2]);
        result.insert(format!("{name}P90"), values[values.len() * 9 / 10]);
    }
    result
}

pub fn effects(q: &mut Quality, before: &Image, after: &Image, step: u8) {
    if before.width() != after.width() || before.height() != after.height() || before.channels() != after.channels() {
        return;
    }
    if matches!(step, 4 | 5 | 6 | 8 | 9 | 11 | 12) {
        let points = candidates(before);
        for (k, v) in stellar(after, &points, Some(before), true) {
            q.effects.insert(format!("matched.{k}"), v);
        }
        if step == 8 {
            let mut residual = Vec::new();
            for [x, y] in points {
                let i = y * before.width() + x;
                let peak = |im: &Image| luma(im, i) - 0.5 * (luma(im, i - 6) + luma(im, i + 6));
                if peak(before) > 1e-6 {
                    residual.push(peak(after) / peak(before));
                }
            }
            if !residual.is_empty() {
                q.effects
                    .insert("residualPeakRatio".into(), median_in_place(&mut residual) as f64);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::{Project, Shown};
    #[test]
    fn fingerprint_includes_unsampled_pixels_and_shape() {
        let mut img = Image::black(512, 512, 1).unwrap();
        let initial = measure(&img);
        img.data_mut()[0] = 0.1;
        let next = measure(&img);
        assert_eq!(initial.values, next.values);
        assert_ne!(initial.fingerprint, next.fingerprint);
        let other = Image::from_planes(256, 1024, 1, img.data().to_vec()).unwrap();
        assert_ne!(next.fingerprint, fingerprint(&other));
    }

    #[test]
    fn measurements_are_finite_and_track_invalid_and_clipped_pixels() {
        let img = Image::from_planes(2, 2, 1, vec![0., 1.1, f32::NAN, 0.2]).unwrap();
        let m = measure(&img);
        for key in ["invalidFraction", "whiteFraction", "blackFraction"] {
            assert_eq!(m.values[key], 0.25);
        }
        assert!(m.values.values().all(|v| v.is_finite()));
        assert!(!m.values.contains_key("ellipticity"));
    }

    #[test]
    fn cached_compute_time_and_adjustment_input_survive_json() {
        let mut p = Project::open("test.fits".into(), Image::black(64, 64, 1).unwrap());
        let shown = Shown::new(Image::from_planes(64, 64, 1, vec![0.1; 4096]).unwrap(), false);
        p.current.remember_preview(
            &shown.pyramid,
            std::time::Instant::now() - std::time::Duration::from_secs(2),
        );
        p.apply(11, "optics.integrated.v2", "Test", Params::Null, shown, 0);
        p.apply(
            11,
            "optics.integrated.v2",
            "Test",
            Params::Null,
            Shown::new(Image::black(64, 64, 1).unwrap(), false),
            12,
        );
        p.skip(6).unwrap();
        let r = hp_core::Recipe::from_json(&p.recipe.to_json()).unwrap();
        assert_eq!(r, p.recipe);
        let q = |i: usize| r.entries()[i].quality.as_ref().unwrap();
        assert!(q(1).preview_reused && q(1).compute_ms.unwrap() >= 2000);
        assert!(!q(2).preview_reused);
        assert_eq!(q(2).compute_ms, Some(12));
        assert_eq!(q(1).algorithm_version, 2);
        assert_eq!(q(1).before, q(2).before);
        assert_eq!(q(3).compute_ms, None);
        assert_eq!(q(3).before.as_ref(), Some(&q(3).after));
    }
}
