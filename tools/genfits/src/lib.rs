//! Génère une image de test **linéaire**, comme à la sortie d'un empilement :
//! un fond de ciel avec un gradient, une galaxie spirale, des étoiles et du bruit.
//!
//! Toujours la même image (graine fixe) : on peut comparer les mesures d'une machine à l'autre.

use hp_core::Image;
use rayon::prelude::*;
use std::f32::consts::TAU;

/// Couleur d'un élément de l'image, en coefficients rouge, vert, bleu.
type Rgb = [f32; 3];

#[derive(Clone, Copy)]
struct Star {
    x: f32,
    y: f32,
    flux: f32,
    color: Rgb,
}

/// Les sortes d'images de test.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Variant {
    /// Caméra couleur classique : une galaxie spirale (l'image par défaut).
    Osc,
    /// Caméra couleur avec filtre bi-bande : une nébuleuse, Hα dans le rouge, OIII dans le vert et le bleu.
    BiBand,
    /// Caméra monochrome : une seule couche.
    Mono,
}

impl Variant {
    pub fn from_name(s: &str) -> Option<Self> {
        match s {
            "osc" => Some(Self::Osc),
            "bibande" | "biband" => Some(Self::BiBand),
            "mono" => Some(Self::Mono),
            _ => None,
        }
    }
}

/// Construit une image de test de la sorte demandée.
pub fn generate_variant(w: usize, h: usize, v: Variant) -> Image {
    match v {
        Variant::Osc => generate(w, h),
        Variant::Mono => {
            // La luminance de l'image couleur : même scène, une seule couche.
            let c = generate(w, h);
            let lum: Vec<f32> = (0..w * h)
                .map(|i| (c.plane(0)[i] + c.plane(1)[i] + c.plane(2)[i]) / 3.0)
                .collect();
            Image::from_planes(w, h, 1, lum).expect("taille valide")
        }
        Variant::BiBand => bi_band(w, h),
    }
}

/// Nébuleuse vue à travers un filtre bi-bande.
///
/// Le rouge reçoit l'hydrogène alpha (Hα) : de grands filaments. Le vert et le bleu reçoivent
/// surtout l'oxygène III (OIII) : une bulle centrale, plus un peu d'Hα qui déborde dans le vert.
/// Les étoiles sont faibles, car le filtre ne laisse passer que deux raies.
fn bi_band(w: usize, h: usize) -> Image {
    let stars = make_stars(w, h, (w * h / 12000).max(30));
    let (wf, hf) = (w as f32, h as f32);
    let mut img = Image::black(w, h, 3).expect("taille valide");
    for c in 0..3 {
        img.plane_mut(c).par_chunks_mut(w).enumerate().for_each(|(y, row)| {
            for (x, px) in row.iter_mut().enumerate() {
                let (u, v) = (x as f32 / wf, y as f32 / hf);
                // Filaments d'Hα : des vagues qui traversent toute l'image.
                let ha = 0.12 * (0.5 + 0.5 * (9.0 * u + 4.0 * (5.0 * v).sin()).sin()).powf(3.0);
                // Bulle d'OIII : un anneau centré, décalé vers la droite.
                let r = ((u - 0.62).powi(2) + (v - 0.45).powi(2)).sqrt();
                let o3 = 0.10 * (-((r - 0.18) / 0.06).powi(2)).exp();
                let signal = match c {
                    0 => ha,
                    1 => o3 + 0.15 * ha,
                    _ => o3,
                };
                let noise = 0.004 * gauss(hash(c as u64 + 7, x as u64, y as u64));
                *px = (0.02 + signal + noise).clamp(0.0, 1.0);
            }
        });
        let plane = img.plane_mut(c);
        for s in &stars {
            let faint = Star {
                flux: s.flux * 0.15,
                ..*s
            };
            splat_star(plane, w, h, &faint, c);
        }
    }
    img
}

/// Construit l'image, canal par canal, ligne par ligne en parallèle.
pub fn generate(w: usize, h: usize) -> Image {
    let stars = make_stars(w, h, (w * h / 6000).max(50));
    let (wf, hf) = (w as f32, h as f32);
    let scale = wf.min(hf);
    let mut img = Image::black(w, h, 3).expect("taille valide");
    for c in 0..3 {
        img.plane_mut(c).par_chunks_mut(w).enumerate().for_each(|(y, row)| {
            for (x, px) in row.iter_mut().enumerate() {
                let (xf, yf) = (x as f32, y as f32);
                let sky = sky(c, xf / wf, yf / hf);
                let gal = galaxy(c, xf - 0.47 * wf, yf - 0.52 * hf, scale);
                let comp = companion(c, xf - 0.62 * wf, yf - 0.33 * hf, scale);
                let noise = 0.004 * gauss(hash(c as u64, x as u64, y as u64));
                *px = (sky + gal + comp + noise).clamp(0.0, 1.0);
            }
        });
        // Les étoiles : chaque étoile est une petite tache gaussienne.
        let plane = img.plane_mut(c);
        for s in &stars {
            splat_star(plane, w, h, s, c);
        }
    }
    img
}

/// Fond de ciel : un niveau de base et un gradient de pollution lumineuse (plus clair en bas à gauche).
fn sky(c: usize, u: f32, v: f32) -> f32 {
    const TINT: Rgb = [1.15, 1.0, 0.8]; // pollution lumineuse orangée
    0.03 + TINT[c] * 0.018 * ((1.0 - u) * 0.6 + v * 0.4)
}

/// Galaxie spirale : un cœur brillant, un disque, et deux bras en spirale logarithmique.
fn galaxy(c: usize, dx: f32, dy: f32, scale: f32) -> f32 {
    const CORE: Rgb = [1.0, 0.88, 0.65];
    const ARMS: Rgb = [0.75, 0.88, 1.1];
    // On tourne et on aplatit pour obtenir une galaxie vue un peu de biais.
    let (s, co) = (-0.3f32).sin_cos();
    let (rx, ry) = (dx * co - dy * s, (dx * s + dy * co) / 0.78);
    let r = (rx * rx + ry * ry).sqrt() / scale;
    let theta = ry.atan2(rx);
    let core = 0.55 * (-r / 0.012).exp();
    let arm = 0.5 + 0.5 * (2.0 * (theta - 3.2 * (r + 1e-3).ln())).cos();
    let disk = 0.06 * (-r / 0.07).exp() * (0.25 + arm.powf(3.0));
    CORE[c] * core + ARMS[c] * disk
}

/// Petite galaxie compagne, ronde et jaune.
fn companion(c: usize, dx: f32, dy: f32, scale: f32) -> f32 {
    const COL: Rgb = [1.0, 0.85, 0.55];
    let r = (dx * dx + dy * dy).sqrt() / scale;
    COL[c] * (0.25 * (-r / 0.008).exp() + 0.03 * (-r / 0.03).exp())
}

fn make_stars(w: usize, h: usize, n: usize) -> Vec<Star> {
    (0..n as u64)
        .map(|i| {
            let u = |k: u64| (hash(99, i, k) >> 40) as f32 / (1u64 << 24) as f32;
            // Beaucoup d'étoiles faibles, peu de brillantes (loi de puissance).
            let flux = (0.02 * u(2).max(1e-3).powf(-1.4)).min(6.0);
            let t = u(3); // de « froide » (orangée) à « chaude » (bleutée)
            Star {
                x: u(0) * w as f32,
                y: u(1) * h as f32,
                flux,
                color: [1.15 - 0.35 * t, 1.0, 0.75 + 0.45 * t],
            }
        })
        .collect()
}

fn splat_star(plane: &mut [f32], w: usize, h: usize, s: &Star, c: usize) {
    let sigma = 1.3 + 0.25 * s.flux.sqrt();
    let rad = (sigma * 4.0).ceil() as isize;
    let (cx, cy) = (s.x as isize, s.y as isize);
    let amp = s.flux * s.color[c] / (TAU * sigma * sigma);
    for y in (cy - rad).max(0)..(cy + rad + 1).min(h as isize) {
        for x in (cx - rad).max(0)..(cx + rad + 1).min(w as isize) {
            let (dx, dy) = (x as f32 - s.x, y as f32 - s.y);
            let v = amp * (-(dx * dx + dy * dy) / (2.0 * sigma * sigma)).exp();
            let p = &mut plane[y as usize * w + x as usize];
            *p = (*p + v).min(1.0);
        }
    }
}

/// Nombre pseudo-aléatoire reproductible à partir de trois entiers (mélange « SplitMix64 »).
fn hash(a: u64, b: u64, c: u64) -> u64 {
    let mut z = a.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ b.wrapping_mul(0xBF58_476D_1CE4_E5B9) ^ c.rotate_left(29);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Transforme un nombre aléatoire en valeur de loi normale (méthode de Box-Muller).
fn gauss(h: u64) -> f32 {
    let u1 = ((h >> 40) as f32 + 1.0) / (1u64 << 24) as f32;
    let u2 = (h & 0xFF_FFFF) as f32 / (1u64 << 24) as f32;
    (-2.0 * u1.ln()).sqrt() * (TAU * u2).cos()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_is_linear_and_in_range() {
        let img = generate(300, 200);
        let p = img.plane(1);
        assert!(p.iter().all(|v| (0.0..=1.0).contains(v)));
        // Image linéaire : la médiane (le fond de ciel) est très sombre.
        let mut s = p.to_vec();
        s.sort_by(f32::total_cmp);
        let median = s[s.len() / 2];
        assert!(median > 0.02 && median < 0.08, "médiane {median}");
    }

    #[test]
    fn same_seed_same_image() {
        assert_eq!(generate(64, 48), generate(64, 48));
    }
}
