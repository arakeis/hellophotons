use crate::wcs::Wcs;
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct Label {
    pub name: &'static str,
    pub kind: &'static str,
    pub x: f64,
    pub y: f64,
    pub magnitude: Option<f64>,
    /// Dimensions des axes en minutes d’arc et angle du grand axe, du nord vers l’est.
    pub axes: Option<[f64; 3]>,
    pub sky: [f64; 2],
}

pub fn labels(wcs: Wcs, width: usize, height: usize) -> Vec<Label> {
    let source = include_str!("../data/openngc.tsv");
    let stars = include_str!("../data/hyg-bright-names.tsv");
    let mut objects: Vec<_> = source
        .lines()
        .chain(stars.lines())
        .filter_map(|line| {
            let mut fields = line.split('\t');
            let name = fields.next()?;
            let kind = match fields.next()? {
                "G" | "GPair" | "GTrpl" | "GGroup" => "galaxie",
                "OCl" | "GCl" => "amas",
                "*" | "**" => "étoile",
                _ => "nébuleuse",
            };
            let ra = fields.next()?.parse().ok()?;
            let dec = fields.next()?.parse().ok()?;
            let [x, y] = wcs.sky_to_pixel(ra, dec)?;
            if x < 0.0 || x >= width as f64 || y < 0.0 || y >= height as f64 {
                return None;
            }
            let magnitude = fields.next()?.parse::<f64>().ok().filter(|v| v.is_finite());
            let major = fields
                .next()
                .and_then(|v| v.parse::<f64>().ok())
                .filter(|v| v.is_finite() && *v > 0.0);
            let minor = fields
                .next()
                .and_then(|v| v.parse::<f64>().ok())
                .filter(|v| v.is_finite() && *v > 0.0);
            let angle = fields
                .next()
                .and_then(|v| v.parse::<f64>().ok())
                .filter(|v| v.is_finite());
            Some(Label {
                name,
                kind,
                x,
                y,
                magnitude,
                axes: major.map(|major| [major, minor.unwrap_or(major).min(major), angle.unwrap_or(0.0)]),
                sky: [ra, dec],
            })
        })
        .collect();
    objects.sort_by(|a, b| {
        b.name
            .starts_with("M ")
            .cmp(&a.name.starts_with("M "))
            .then_with(|| a.magnitude.unwrap_or(15.0).total_cmp(&b.magnitude.unwrap_or(15.0)))
    });
    objects
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn named_bright_stars_are_projected_and_keep_their_magnitude() {
        let wcs = Wcs {
            reference: [50.0, 50.0],
            sky: [279.23473, 38.78369],
            cd: [[-0.01, 0.0], [0.0, 0.01]],
        };
        let field = labels(wcs, 100, 100);
        let vega = field.iter().find(|label| label.name == "Vega").unwrap();
        assert_eq!(vega.kind, "étoile");
        assert!((vega.x - 50.0).abs() < 0.02 && (vega.y - 50.0).abs() < 0.02);
        assert!(vega.magnitude.unwrap() < 0.1);
    }
}
