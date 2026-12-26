//! Grille polaire de 20 anneaux et 48 directions, jusqu'à deux rayons du centre.
use crate::grid::{Map, single};

pub const RINGS: usize = 20;
pub const ANGLES: usize = 48;
pub const HALF: usize = ANGLES / 2;
pub type Patch = [[f64; ANGLES]; RINGS];

/// Distance de l'anneau au centre, en rayons.
pub fn radius(ring: usize) -> f64 {
    0.05 + 0.1 * ring as f64
}

/// Cosinus et sinus d'une direction.
pub fn direction(k: usize) -> (f64, f64) {
    static TABLE: std::sync::LazyLock<[(f64, f64); ANGLES]> = std::sync::LazyLock::new(|| {
        std::array::from_fn(|k| {
            let (s, c) = (k as f64 * std::f64::consts::PI / HALF as f64).sin_cos();
            (c, s)
        })
    });
    TABLE[k]
}

pub fn patch(map: &Map, x: f64, y: f64, scale: f64) -> Patch {
    std::array::from_fn(|i| {
        std::array::from_fn(|k| {
            let (c, s) = direction(k);
            let r = scale * radius(i);
            single(map.sample(x + r * c, y + r * s, None))
        })
    })
}
