//! Courbe monotone et réglages perceptuels des couleurs.

use std::{f32::consts::TAU, sync::OnceLock};

const TABLE: usize = 4096;
type Rgb = [f32; 3];

pub(crate) fn table(f: impl Fn(f32) -> f32) -> Vec<f32> {
    (0..=TABLE).map(|i| f(i as f32 / TABLE as f32)).collect()
}

pub(crate) fn lookup(table: &[f32], x: f32) -> f32 {
    let pos = x.clamp(0.0, 1.0) * TABLE as f32;
    let i = (pos as usize).min(TABLE - 1);
    table[i] + (pos - i as f32) * (table[i + 1] - table[i])
}

pub(crate) fn curve(points: &[[f32; 2]]) -> Vec<f32> {
    let secants: Vec<_> = points
        .windows(2)
        .map(|p| (p[1][1] - p[0][1]) / (p[1][0] - p[0][0]))
        .collect();
    let mut slopes = Vec::with_capacity(points.len());
    slopes.push(secants[0]);
    slopes.extend(secants.windows(2).map(|s| (s[0] + s[1]) * 0.5));
    slopes.push(*secants.last().expect("deux points au minimum"));
    // Limitation de Fritsch et Carlson pour conserver la monotonie (1980) :
    // https://doi.org/10.1137/0717021 ; voir docs/fiches/08-sublimer-objet.md.
    for (i, &secant) in secants.iter().enumerate() {
        if secant == 0.0 {
            slopes[i] = 0.0;
            slopes[i + 1] = 0.0;
        } else {
            let norm = (slopes[i] / secant).hypot(slopes[i + 1] / secant);
            if norm > 3.0 {
                slopes[i] *= 3.0 / norm;
                slopes[i + 1] *= 3.0 / norm;
            }
        }
    }
    table(|x| {
        let i = points
            .partition_point(|p| p[0] < x)
            .saturating_sub(1)
            .min(points.len() - 2);
        let [x0, y0] = points[i];
        let [x1, y1] = points[i + 1];
        let dx = x1 - x0;
        let t = (x - x0) / dx;
        let t2 = t * t;
        let t3 = t2 * t;
        ((2.0 * t3 - 3.0 * t2 + 1.0) * y0
            + (t3 - 2.0 * t2 + t) * dx * slopes[i]
            + (-2.0 * t3 + 3.0 * t2) * y1
            + (t3 - t2) * dx * slopes[i + 1])
            .clamp(y0, y1)
    })
}

// Matrices Oklab de Björn Ottosson : https://bottosson.github.io/posts/oklab/ .
// Adaptations et réglages : docs/REFERENCES-SCIENTIFIQUES.md.
pub(crate) fn to_lab(rgb: Rgb) -> [f32; 3] {
    static DECODE: OnceLock<Vec<f32>> = OnceLock::new();
    let decode = DECODE.get_or_init(|| {
        table(|x| {
            if x <= 0.04045 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }
        })
    });
    let [r, g, b] = rgb.map(|v| lookup(decode, v));
    // Matrices publiées par Björn Ottosson pour les primaires sRGB, point blanc D65.
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

fn linear_rgb([light, a, b]: [f32; 3]) -> Rgb {
    let cube = |v: f32| v * v * v;
    let l = cube(light + 0.396_337_78 * a + 0.215_803_76 * b);
    let m = cube(light - 0.105_561_346 * a - 0.063_854_17 * b);
    let s = cube(light - 0.089_484_18 * a - 1.291_485_5 * b);
    [
        4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
        -1.268_438 * l + 2.609_757_4 * m - 0.341_319_4 * s,
        -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
    ]
}

pub(crate) fn from_lab([light, a, b]: [f32; 3]) -> Rgb {
    static ENCODE: OnceLock<Vec<f32>> = OnceLock::new();
    let encode = ENCODE.get_or_init(|| {
        table(|x| {
            if x <= 0.0031308 {
                12.92 * x
            } else {
                1.055 * x.powf(1.0 / 2.4) - 0.055
            }
        })
    });
    let inside = |rgb: Rgb| rgb.into_iter().all(|v| (-0.000001..=1.000001).contains(&v));
    let mut rgb = linear_rgb([light, a, b]);
    if !inside(rgb) {
        // On ramène la chroma dans le gamut à luminosité et teinte constantes.
        let (mut low, mut high) = (0.0, 1.0);
        rgb = linear_rgb([light, 0.0, 0.0]);
        for _ in 0..10 {
            let k = (low + high) * 0.5;
            let test = linear_rgb([light, a * k, b * k]);
            if inside(test) {
                low = k;
                rgb = test;
            } else {
                high = k;
            }
        }
    }
    rgb.map(|v| lookup(encode, v))
}

pub(crate) fn hue_neighbors(a: f32, b: f32) -> (usize, usize, f32) {
    const ANGLES: [f32; 6] = [25.0, 100.0, 145.0, 200.0, 265.0, 325.0];
    let angle = ((b.atan2(a) * 360.0 / TAU) - ANGLES[0]).rem_euclid(360.0) + ANGLES[0];
    let i = ANGLES.partition_point(|&v| v <= angle) - 1;
    let next = (i + 1) % ANGLES.len();
    let end = if next == 0 { ANGLES[0] + 360.0 } else { ANGLES[next] };
    let t = (angle - ANGLES[i]) / (end - ANGLES[i]);
    let t = t * t * (3.0 - 2.0 * t);
    (i, next, t)
}

pub(crate) fn hue_boost(a: f32, b: f32, level: impl Fn(usize) -> f32) -> f32 {
    let (i, next, t) = hue_neighbors(a, b);
    level(i) * (1.0 - t) + level(next) * t
}
