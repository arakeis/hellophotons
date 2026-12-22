//! Projection FITS TAN avec matrice CD ou PC/CDELT. Les pixels publics sont indexés à partir de zéro.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Wcs {
    pub reference: [f64; 2],
    pub sky: [f64; 2],
    pub cd: [[f64; 2]; 2],
}

impl Wcs {
    pub fn from_header(cards: &[(String, String)]) -> Option<Self> {
        let find = |key| {
            cards
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.trim().trim_matches('\''))
        };
        let number = |name| {
            find(name)?
                .replace(['D', 'd'], "E")
                .parse::<f64>()
                .ok()
                .filter(|x| x.is_finite())
        };
        if find("CTYPE1")? != "RA---TAN"
            || find("CTYPE2")? != "DEC--TAN"
            || matches!(find("RADESYS"), Some(system) if !matches!(system, "ICRS" | "FK5"))
            || [find("CUNIT1"), find("CUNIT2")]
                .into_iter()
                .flatten()
                .any(|unit| !unit.trim().eq_ignore_ascii_case("deg"))
        {
            return None;
        }
        let cd = if find("CD1_1").is_some() {
            [
                [number("CD1_1")?, number("CD1_2").unwrap_or(0.0)],
                [number("CD2_1").unwrap_or(0.0), number("CD2_2")?],
            ]
        } else {
            let (dx, dy) = (number("CDELT1")?, number("CDELT2")?);
            [
                [dx * number("PC1_1").unwrap_or(1.0), dx * number("PC1_2").unwrap_or(0.0)],
                [dy * number("PC2_1").unwrap_or(0.0), dy * number("PC2_2").unwrap_or(1.0)],
            ]
        };
        let w = Self {
            reference: [number("CRPIX1")? - 1.0, number("CRPIX2")? - 1.0],
            sky: [number("CRVAL1")?.rem_euclid(360.0), number("CRVAL2")?],
            cd,
        };
        (w.sky[1].abs() <= 90.0 && w.determinant().abs() > 1e-16).then_some(w)
    }

    fn determinant(self) -> f64 {
        self.cd[0][0] * self.cd[1][1] - self.cd[0][1] * self.cd[1][0]
    }
    pub fn scale(self) -> f64 {
        self.determinant().abs().sqrt() * 3600.0
    }
    pub fn rotation(self) -> f64 {
        self.cd[0][1].atan2(self.cd[1][1]).to_degrees()
    }

    pub fn pixel_to_sky(self, x: f64, y: f64) -> [f64; 2] {
        let (x, y) = (x - self.reference[0], y - self.reference[1]);
        let xi = (self.cd[0][0] * x + self.cd[0][1] * y).to_radians();
        let eta = (self.cd[1][0] * x + self.cd[1][1] * y).to_radians();
        let (sd, cd) = self.sky[1].to_radians().sin_cos();
        let q = cd - eta * sd;
        [
            (self.sky[0] + xi.atan2(q).to_degrees()).rem_euclid(360.0),
            (sd + eta * cd).atan2(q.hypot(xi)).to_degrees(),
        ]
    }

    pub fn sky_to_pixel(self, ra: f64, dec: f64) -> Option<[f64; 2]> {
        let (sd, cd) = self.sky[1].to_radians().sin_cos();
        let (s, c) = dec.to_radians().sin_cos();
        let (sa, ca) = (ra - self.sky[0]).to_radians().sin_cos();
        let denom = s * sd + c * cd * ca;
        if denom <= 0.0 || !denom.is_finite() {
            return None;
        }
        let x = (c * sa / denom).to_degrees();
        let y = ((s * cd - c * sd * ca) / denom).to_degrees();
        let [[a, b], [c, d]] = self.cd;
        let det = self.determinant();
        Some([
            self.reference[0] + (d * x - b * y) / det,
            self.reference[1] + (a * y - c * x) / det,
        ])
    }

    /// Remappe le repère avec les trois points du nouvel espace projetés dans l'ancien.
    pub fn remap(self, origin: [f64; 2], x: [f64; 2], y: [f64; 2]) -> Self {
        let (a, b, c, d) = (x[0] - origin[0], y[0] - origin[0], x[1] - origin[1], y[1] - origin[1]);
        let det = a * d - b * c;
        let (dx, dy) = (self.reference[0] - origin[0], self.reference[1] - origin[1]);
        Self {
            reference: [(d * dx - b * dy) / det, (a * dy - c * dx) / det],
            sky: self.sky,
            cd: self.cd.map(|[p, q]| [p * a + q * c, p * b + q * d]),
        }
    }

    pub fn write_header(self, cards: &mut Vec<(String, String)>) {
        cards.retain(|(key, _)| !is_wcs_key(key));
        cards.extend(
            [
                ("CTYPE1", "'RA---TAN'".into()),
                ("CTYPE2", "'DEC--TAN'".into()),
                ("CUNIT1", "'deg'".into()),
                ("CUNIT2", "'deg'".into()),
                ("RADESYS", "'ICRS'".into()),
                ("CRPIX1", (self.reference[0] + 1.0).to_string()),
                ("CRPIX2", (self.reference[1] + 1.0).to_string()),
                ("CRVAL1", self.sky[0].to_string()),
                ("CRVAL2", self.sky[1].to_string()),
                ("CD1_1", self.cd[0][0].to_string()),
                ("CD1_2", self.cd[0][1].to_string()),
                ("CD2_1", self.cd[1][0].to_string()),
                ("CD2_2", self.cd[1][1].to_string()),
            ]
            .map(|(key, value)| (key.to_owned(), value)),
        );
    }
}

pub fn is_wcs_key(key: &str) -> bool {
    matches!(
        key,
        "WCSAXES" | "RADESYS" | "RADECSYS" | "EQUINOX" | "LONPOLE" | "LATPOLE" | "CROTA1" | "CROTA2"
    ) || [
        "CTYPE", "CUNIT", "CRPIX", "CRVAL", "CDELT", "CD1_", "CD2_", "PC1_", "PC2_", "PV1_", "PV2_", "A_", "B_", "AP_",
        "BP_",
    ]
    .iter()
    .any(|prefix| key.starts_with(prefix))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tan_roundtrip_and_crop_rotate_keep_same_sky() {
        let w = Wcs {
            reference: [320.0, 200.0],
            sky: [359.98, 50.1],
            cd: [[-0.001, 0.0002], [0.0002, 0.001]],
        };
        let [ra, dec] = w.pixel_to_sky(300.0, 252.0);
        let point = w.sky_to_pixel(ra, dec).unwrap();
        assert!((point[0] - 300.0).abs() < 1e-8 && (point[1] - 252.0).abs() < 1e-8);
        let crop = w.remap([320.0, 100.0], [320.0, 101.0], [319.0, 100.0]);
        assert_eq!(crop.pixel_to_sky(152.0, 20.0), [ra, dec]);
    }
}
