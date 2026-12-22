use super::{Result, Trace, median};
use crate::quality::{self, Point, Values};
use hp_core::Image;
use hp_preview::{ChannelStats, DisplayStretch};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Direction {
    Lower,
    Higher,
    Review,
}
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub absolute: f64,
    pub relative: f64,
    pub direction: Direction,
}
pub type Rules = BTreeMap<String, Rule>;

pub fn defaults() -> Rules {
    use Direction::*;
    let mut rules = Rules::new();
    for (name, absolute, relative, direction) in [
        ("width", 0., 0., Review),
        ("height", 0., 0., Review),
        ("channels", 0., 0., Review),
        ("invalidFraction", 0., 0., Lower),
        ("blackFraction", 0.0002, 0.01, Lower),
        ("whiteFraction", 0.0002, 0.01, Lower),
        ("ellipticity", 0.002, 0.03, Lower),
        ("redBluePx", 0.005, 0.03, Lower),
        ("asymmetry", 0.005, 0.05, Lower),
        ("absFluxChange", 0.001, 0.05, Lower),
        ("darkWingFraction", 0.005, 0.05, Lower),
        ("fwhmProxyPx", 0.03, 0.03, Review),
        ("measuredStars", 0., 0.02, Review),
        ("3.skySpread", 0.000001, 0.03, Lower),
        ("4.channelSpread", 0.000001, 0.03, Lower),
        ("6.noise0", 0.000001, 0.05, Lower),
        ("6.noise1", 0.000001, 0.05, Lower),
        ("6.noise2", 0.000001, 0.05, Lower),
        ("6.detail5", 0.000001, 0.05, Higher),
        ("residualPeakRatio", 0.01, 0.05, Review),
        ("recompositionRmse", 1e-6, 0., Lower),
        ("timeMs", 20., 0.25, Review),
        ("*", 0.000001, 0.03, Review),
    ] {
        rules.insert(
            name.into(),
            Rule {
                absolute,
                relative,
                direction,
            },
        );
    }
    rules
}

pub fn metrics(img: &Image, before: &Image, points: &[Point], step: u8) -> Values {
    let mut values = Values::new();
    let same = (img.width(), img.height(), img.channels()) == (before.width(), before.height(), before.channels());
    if same && step != 2 {
        for (k, v) in quality::stellar(before, points, None, false) {
            values.insert(format!("before.stars.{k}"), v);
        }
    }
    let reference = if same && matches!(step, 5 | 6 | 11) {
        Some(before)
    } else {
        None
    };
    for zone in 0..=9 {
        let selected: Vec<_> = points
            .iter()
            .copied()
            .filter(|&[x, y]| zone == 9 || (x * 3 / img.width() + 3 * (y * 3 / img.height())) == zone)
            .collect();
        let prefix = if zone == 9 {
            "stars".to_string()
        } else {
            format!("zone{zone}")
        };
        values.insert(format!("{prefix}.positions"), selected.len() as f64);
        if selected.is_empty() {
            continue;
        }
        for (k, v) in quality::stellar(img, &selected, reference, false) {
            values.insert(format!("{prefix}.{k}"), v);
        }
    }
    values
}

fn classify(rule: Rule, a: f64, b: f64) -> &'static str {
    if (b - a).abs() <= rule.absolute + rule.relative * a.abs() {
        return "stable";
    }
    match rule.direction {
        Direction::Review => "à examiner",
        Direction::Lower if b < a => "amélioration",
        Direction::Higher if b > a => "amélioration",
        _ => "régression",
    }
}

pub fn compare(old: &Trace, new: &Trace, step: u8, rules: &Rules) -> Value {
    let mut changes = Vec::new();
    let mut status = "stable";
    let mut consider = |key: &str, a: Option<f64>, b: Option<f64>| {
        let metric = key.rsplit('.').next().unwrap();
        let rule = rules
            .get(&format!("{step}.{key}"))
            .or_else(|| rules.get(&format!("{step}.{metric}")))
            .or_else(|| rules.get(key))
            .or_else(|| rules.get(metric))
            .unwrap_or(&rules["*"]);
        let verdict = match (a, b) {
            (Some(a), Some(b)) => classify(*rule, a, b),
            _ => "à examiner",
        };
        if verdict == "stable" {
            return;
        }
        if verdict == "régression" || status == "stable" || (verdict == "à examiner" && status != "régression") {
            status = verdict;
        }
        changes.push(json!({"metric":key,"baseline":a,"current":b,"status":verdict}));
    };
    for (k, &a) in &old.metrics {
        if k.starts_with("before.") {
            continue;
        }
        consider(k, Some(a), new.metrics.get(k).copied());
    }
    for (k, &b) in &new.metrics {
        if !k.starts_with("before.") && !old.metrics.contains_key(k) {
            consider(k, None, Some(b));
        }
    }
    if old.runs.len() >= 3 && new.runs.len() >= 3 {
        consider("timeMs", Some(median(&old.runs)), Some(median(&new.runs)));
    }
    let pixels = old.output != new.output;
    let input = old.input != new.input;
    let artifact = old.artifacts != new.artifacts;
    if input
        || old.unstable
        || new.unstable
        || old.dimensions != new.dimensions
        || ((artifact || pixels) && status == "stable")
    {
        status = "à examiner";
    }
    json!({"status":status,"inputChanged":input,"pixelsChanged":pixels,"filesChanged":artifact,"changes":changes,
        "algorithmVersion":[old.version,new.version],"baselineMedianMs":median(&old.runs),"unstable":old.unstable || new.unstable})
}

// Les trois zones de 128 px au plus grand écart quadratique sont affichées
// avec la même courbe d'écran. La mesure porte sur les flottants d'origine.
pub fn regions(a: &Image, b: &Image, dir: &Path, index: usize, linear: bool) -> Result<Vec<Value>> {
    if (a.width(), a.height(), a.channels()) != (b.width(), b.height(), b.channels()) {
        return Ok(vec![]);
    }
    let (w, h) = (a.width(), a.height());
    let mut tiles = vec![];
    for top in (0..h).step_by(128) {
        for left in (0..w).step_by(128) {
            let (tw, th) = ((w - left).min(128), (h - top).min(128));
            let mut sum = 0.;
            for c in 0..a.channels() {
                for y in top..top + th {
                    let i = y * w + left;
                    for (&u, &v) in a.plane(c)[i..i + tw].iter().zip(&b.plane(c)[i..i + tw]) {
                        if u.to_bits() != v.to_bits() {
                            sum += if u.is_finite() && v.is_finite() {
                                (u as f64 - v as f64).powi(2)
                            } else {
                                1.
                            };
                        }
                    }
                }
            }
            if sum > 0. {
                tiles.push(((sum / (tw * th * a.channels()) as f64).sqrt(), left, top, tw, th));
            }
        }
    }
    tiles.sort_by(|a, b| b.0.total_cmp(&a.0));
    let lut = if linear {
        DisplayStretch::auto(&ChannelStats::measure(a, 16), 0.25)
    } else {
        DisplayStretch::identity(a.channels())
    };
    let mut output = vec![];
    for (n, (rmse, x, y, tw, th)) in tiles.into_iter().take(3).enumerate() {
        let mut pair = Image::black(2 * tw, th, a.channels())?;
        for (side, img) in [a, b].into_iter().enumerate() {
            for c in 0..img.channels() {
                for j in 0..th {
                    for i in 0..tw {
                        pair.plane_mut(c)[j * 2 * tw + side * tw + i] =
                            lut.apply(c, img.plane(c)[(y + j) * w + x + i]) as f32 / 255.;
                    }
                }
            }
        }
        let name = format!("zone-{index}-{n}.png");
        hp_io::write_png(std::io::BufWriter::new(std::fs::File::create(dir.join(&name))?), &pair)?;
        output.push(json!({"x":x,"y":y,"width":tw,"height":th,"rmse":rmse,"file":name}));
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn thresholds_have_a_dead_band_and_a_direction() {
        let r = defaults();
        assert_eq!(classify(r["ellipticity"], 0.04, 0.041), "stable");
        assert_eq!(classify(r["ellipticity"], 0.04, 0.055), "régression");
        assert_eq!(classify(r["ellipticity"], 0.04, 0.022), "amélioration");
        assert_eq!(classify(r["fwhmProxyPx"], 3., 2.), "à examiner");
    }
}
