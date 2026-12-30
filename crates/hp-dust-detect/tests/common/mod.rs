//! Ciel de synthèse partagé par les tests.
pub const W: usize = 1000;
pub const H: usize = 900;

/// Recherche par anneaux seule, celle des projets enregistrés avant la V5.
#[allow(dead_code)]
pub fn classic() -> hp_dust_detect::Options {
    hp_dust_detect::Options {
        model: hp_dust_detect::Model::V4,
        ..Default::default()
    }
}

/// Couronne aux bords adoucis, 1 au plus fort.
fn ring(x: usize, y: usize, cx: f64, cy: f64, radius: f64) -> f64 {
    let d = (x as f64 - cx).hypot(y as f64 - cy) / radius;
    let step = |edge: f64| 1.0 / (1.0 + ((d - edge) / 0.06).exp());
    step(1.0) - step(0.36)
}

/// Ciel incliné et légèrement granuleux, avant et après passage des poussières.
pub fn scene(traces: &[(f64, f64, f64, f64)]) -> (Vec<f32>, Vec<f32>) {
    let (mut clean, mut dusty) = (vec![], vec![]);
    let mut seed = 7u32;
    for color in [1.3, 1.0, 0.75] {
        for y in 0..H {
            for x in 0..W {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let grain = 1.0 + 0.004 * (f64::from(seed >> 8) / 16_777_216.0 - 0.5);
                let sky = 0.08 * color * (x as f64 * 6e-5 - y as f64 * 4e-5).exp() * grain;
                let log: f64 = traces
                    .iter()
                    .map(|&(cx, cy, r, depth)| depth * ring(x, y, cx, cy, r))
                    .sum();
                clean.push(sky as f32);
                dusty.push((sky * log.exp()) as f32);
            }
        }
    }
    (clean, dusty)
}
