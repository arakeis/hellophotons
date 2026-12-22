//! Les bords abîmés par l'empilement (étape 2 · recadrer).
//!
//! Entre deux poses, le télescope bouge un peu. Une fois les poses alignées, leurs bords ne se
//! recouvrent plus : près des bords de l'image empilée, il y a moins de poses, voire aucune.
//! On y trouve des bandes vides (valeur nulle), plus bruitées, ou plus sombres.
//!
//! Méthode (maison, à partir de statistiques simples) :
//! 1. on mesure le fond et le bruit dans la partie centrale de l'image : c'est la référence ;
//! 2. on mesure les quatre lignes (ou colonnes) qui bordent le cadre ;
//! 3. une ligne est **abîmée** si elle a des pixels vides, si elle est nettement plus bruitée
//!    que le centre, ou si elle forme une marche sombre brusque avec les lignes juste à l'intérieur ;
//! 4. on « épluche » : tant qu'un côté du cadre est abîmé, on retire une ligne du côté le plus
//!    abîmé, puis on remesure. Chaque côté n'est mesuré que sur l'étendue du cadre courant :
//!    c'est ce qui coupe proprement les coins noirs d'une image tournée.
//!
//! Le bruit d'une ligne est mesuré sur les **différences entre pixels voisins** : une galaxie ou
//! un dégradé changent peu d'un pixel au suivant, le bruit, lui, change à chaque pixel.

use hp_core::Image;
use serde::{Deserialize, Serialize};

/// Un rectangle dans l'image, en pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Frame {
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
}

impl Frame {
    /// L'image entière.
    pub fn full(img: &Image) -> Self {
        Self {
            x: 0,
            y: 0,
            width: img.width(),
            height: img.height(),
        }
    }
}

/// Pourquoi une ligne est jugée abîmée.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Reason {
    /// Des pixels vides (valeur nulle) : aucune pose n'arrive là.
    Empty,
    /// Nettement plus bruitée que le centre : peu de poses.
    Noisy,
    /// Une marche sombre brusque par rapport aux lignes juste à l'intérieur.
    Dark,
}

/// Ce qu'on coupe d'un côté, et pourquoi.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SideCut {
    /// "top", "bottom", "left" ou "right".
    pub side: &'static str,
    /// Lignes (ou colonnes) coupées, marge comprise.
    pub lines: usize,
    /// La raison la plus fréquente parmi les lignes coupées.
    pub reason: Reason,
    /// Le bruit le plus fort mesuré sur ces lignes, en multiple du bruit du centre.
    pub noise_ratio: f32,
}

/// Ce que la détection a trouvé.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Edges {
    /// Le cadre propre proposé.
    pub frame: Frame,
    /// Pixels coupés de chaque côté : haut, bas, gauche, droite.
    pub top: usize,
    pub bottom: usize,
    pub left: usize,
    pub right: usize,
    /// Part de l'image coupée, en pourcentage.
    pub cut_pct: f32,
    /// Le détail de chaque côté coupé (vide si rien n'est coupé).
    pub sides: Vec<SideCut>,
}

/// Au plus un quart de chaque côté peut être jugé abîmé : au-delà, ce n'est plus un bord.
const MAX_SIDE: f32 = 0.25;
/// Une ligne est abîmée si plus de 1 % de ses pixels sont vides,
const DEAD_FRACTION: f32 = 0.01;
/// … ou si son bruit dépasse 1,5 fois celui du centre (moins de 45 % des poses),
const NOISE_RATIO: f32 = 1.5;
/// … ou si elle est nettement plus sombre que les lignes situées `INNER` lignes plus à
/// l'intérieur : de plus de 6 bruits et d'un quart du fond. On compare à des lignes voisines,
/// pas au fond de toute l'image : un ciel qui s'assombrit doucement loin d'une nébuleuse
/// n'est pas un bord abîmé ; une marche brusque, si.
const DARK_SIGMAS: f32 = 6.0;
const DARK_SHARE: f32 = 0.25;
const INNER: usize = 48;
/// Marge de sécurité ajoutée au-delà de la dernière ligne abîmée.
const MARGIN: usize = 2;
/// Nombre de points lus par ligne : au-delà, la mesure ne change plus.
const SAMPLES_PER_LINE: usize = 2048;

/// Bruit de référence d'un canal, mesuré au centre.
#[derive(Clone, Copy, Debug)]
struct Reference {
    noise: f32,
}

/// Cherche le cadre propre.
pub fn detect(img: &Image) -> Edges {
    let (w, h) = (img.width(), img.height());
    let full = Frame::full(img);
    if w < 16 || h < 16 {
        return edges(full, full);
    }
    let refs: Vec<Reference> = (0..img.channels()).map(|c| reference(img, c)).collect();
    // On « épluche » l'image : tant qu'un des quatre côtés du cadre est abîmé, on retire
    // la ligne (ou la colonne) du côté le plus abîmé. Une bande vide part d'un seul côté ;
    // les coins noirs d'une image tournée partent des quatre côtés à tour de rôle.
    let (max_x, max_y) = ((w as f32 * MAX_SIDE) as usize, (h as f32 * MAX_SIDE) as usize);
    let (mut top, mut bottom, mut left, mut right) = (0usize, 0usize, 0usize, 0usize);
    // Pour chaque côté : combien de lignes coupées pour chaque raison, et le bruit le plus fort.
    let mut why = [[0usize; 3]; 4];
    let mut noisiest = [0f32; 4];
    loop {
        let (x0, x1, y0, y1) = (left, w - right, top, h - bottom);
        // `inward` : la ligne de comparaison, `INNER` lignes plus à l'intérieur du cadre.
        let row = |y: usize, inward: usize| {
            let line = |y| Line::Row {
                y,
                from: x0,
                len: x1 - x0,
            };
            damage(img, &refs, line(y), line(inward.clamp(y0, y1 - 1)))
        };
        let col = |x: usize, inward: usize| {
            let line = |x| Line::Col {
                x,
                from: y0,
                len: y1 - y0,
            };
            damage(img, &refs, line(x), line(inward.clamp(x0, x1 - 1)))
        };
        let sides = [
            (top < max_y).then(|| row(y0, y0 + INNER)),
            (bottom < max_y).then(|| row(y1 - 1, (y1 - 1).saturating_sub(INNER))),
            (left < max_x).then(|| col(x0, x0 + INNER)),
            (right < max_x).then(|| col(x1 - 1, (x1 - 1).saturating_sub(INNER))),
        ];
        let worst = sides
            .iter()
            .enumerate()
            .filter_map(|(k, d)| d.filter(|d| d.score > 0.0).map(|d| (k, d)))
            .max_by(|a, b| a.1.score.total_cmp(&b.1.score));
        let Some((k, d)) = worst else { break };
        match k {
            0 => top += 1,
            1 => bottom += 1,
            2 => left += 1,
            _ => right += 1,
        }
        why[k][d.reason as usize] += 1;
        noisiest[k] = noisiest[k].max(d.noise_ratio);
    }
    // Une petite marge de sécurité, seulement sur les côtés coupés.
    let m = |n: usize, max: usize| if n > 0 { (n + MARGIN).min(max) } else { 0 };
    let (top, bottom, left, right) = (m(top, max_y), m(bottom, max_y), m(left, max_x), m(right, max_x));
    let f = Frame {
        x: left,
        y: top,
        width: w - left - right,
        height: h - top - bottom,
    };
    let mut e = edges(full, f);
    const REASONS: [Reason; 3] = [Reason::Empty, Reason::Noisy, Reason::Dark];
    for (k, (side, lines)) in [("top", top), ("bottom", bottom), ("left", left), ("right", right)]
        .into_iter()
        .enumerate()
    {
        if lines == 0 {
            continue;
        }
        let r = (0..3).max_by_key(|&i| why[k][i]).unwrap_or(0);
        e.sides.push(SideCut {
            side,
            lines,
            reason: REASONS[r],
            noise_ratio: noisiest[k],
        });
    }
    e
}

fn edges(full: Frame, f: Frame) -> Edges {
    let area = (full.width * full.height).max(1) as f32;
    Edges {
        frame: f,
        top: f.y,
        bottom: full.height - f.y - f.height,
        left: f.x,
        right: full.width - f.x - f.width,
        cut_pct: 100.0 * (1.0 - (f.width * f.height) as f32 / area),
        sides: Vec::new(),
    }
}

#[derive(Clone, Copy)]
enum Line {
    Row { y: usize, from: usize, len: usize },
    Col { x: usize, from: usize, len: usize },
}

/// Le verdict sur une ligne : un score (0 = saine), la raison principale, le bruit mesuré.
#[derive(Clone, Copy, Debug)]
struct Verdict {
    score: f32,
    reason: Reason,
    noise_ratio: f32,
}

/// Les points d'une ligne : (nombre de points vides, valeurs, écarts entre voisins).
fn sample(img: &Image, c: usize, line: Line, values: &mut Vec<f32>, diffs: &mut Vec<f32>) -> usize {
    let w = img.width();
    let (len, start, stride) = match line {
        Line::Row { y, from, len } => (len, y * w + from, 1),
        Line::Col { x, from, len } => (len, from * w + x, w),
    };
    let plane = img.plane(c);
    let step = (len / SAMPLES_PER_LINE).max(1);
    values.clear();
    diffs.clear();
    let mut dead = 0usize;
    let mut i = 0;
    while i + 1 < len {
        let (a, b) = (plane[start + i * stride], plane[start + (i + 1) * stride]);
        if !a.is_finite() || a <= 0.0 {
            dead += 1;
        } else {
            values.push(a);
            if b.is_finite() && b > 0.0 {
                diffs.push((b - a).abs());
            }
        }
        i += step;
    }
    dead
}

/// À quel point une ligne est abîmée. `inner` : une ligne plus à l'intérieur, pour repérer
/// une marche sombre. Le pire canal compte.
fn damage(img: &Image, refs: &[Reference], line: Line, inner: Line) -> Verdict {
    let len = match line {
        Line::Row { len, .. } | Line::Col { len, .. } => len,
    };
    let mut worst = Verdict {
        score: 0.0,
        reason: Reason::Empty,
        noise_ratio: 0.0,
    };
    if len < 8 {
        return worst;
    }
    let (mut values, mut diffs) = (Vec::new(), Vec::new());
    for (c, r) in refs.iter().enumerate() {
        let dead = sample(img, c, line, &mut values, &mut diffs);
        let n = (dead + values.len()).max(1);
        let dead = dead as f32 / n as f32;
        // Chaque raison donne sa part du score ; la plus forte donne la raison.
        let mut parts = [0f32; 3];
        let mut ratio = 0f32;
        if dead > DEAD_FRACTION {
            parts[Reason::Empty as usize] = 1.0 + dead;
        }
        if values.len() >= 8 {
            ratio = noise_from_diffs(&mut diffs) / r.noise;
            if ratio > NOISE_RATIO {
                parts[Reason::Noisy as usize] = ratio - 1.0;
            }
            let background = median(&mut values);
            sample(img, c, inner, &mut values, &mut diffs);
            if values.len() >= 8 {
                let reference = median(&mut values);
                let limit = (DARK_SIGMAS * r.noise).max(DARK_SHARE * reference);
                if background < reference - limit {
                    parts[Reason::Dark as usize] = (reference - background) / limit;
                }
            }
        }
        let score: f32 = parts.iter().sum();
        if score > worst.score {
            let k = (0..3).max_by(|&a, &b| parts[a].total_cmp(&parts[b])).unwrap_or(0);
            worst = Verdict {
                score,
                reason: [Reason::Empty, Reason::Noisy, Reason::Dark][k],
                noise_ratio: ratio,
            };
        }
        worst.noise_ratio = worst.noise_ratio.max(ratio);
    }
    worst
}

/// Bruit mesuré dans la moitié centrale, là où toutes les poses se recouvrent.
/// Mesuré sur des voisins, il ne dépend pas d'une galaxie ou d'une nébuleuse au centre.
fn reference(img: &Image, c: usize) -> Reference {
    let (w, h) = (img.width(), img.height());
    let plane = img.plane(c);
    let (x0, x1, y0, y1) = (w / 4, 3 * w / 4, h / 4, 3 * h / 4);
    // Environ 500 000 points, pris par paires de voisins.
    let step = (((x1 - x0) * (y1 - y0)) as f32 / 500_000.0).sqrt().ceil().max(1.0) as usize;
    let mut diffs = Vec::new();
    for y in (y0..y1).step_by(step) {
        for x in (x0..x1 - 1).step_by(step) {
            let (a, b) = (plane[y * w + x], plane[y * w + x + 1]);
            if a.is_finite() && a > 0.0 && b.is_finite() && b > 0.0 {
                diffs.push((b - a).abs());
            }
        }
    }
    Reference {
        // Un plancher minuscule : une image de synthèse sans bruit ne divise pas par zéro.
        noise: noise_from_diffs(&mut diffs).max(1e-7),
    }
}

/// Bruit (écart-type) estimé à partir des écarts entre pixels voisins.
/// Pour un bruit gaussien d'écart-type σ, la différence de deux pixels a un écart-type σ√2,
/// et sa médiane en valeur absolue vaut 0,6745 × σ√2. D'où σ = médiane / (0,6745 × √2).
fn noise_from_diffs(diffs: &mut [f32]) -> f32 {
    median(diffs) / (0.6745 * std::f32::consts::SQRT_2)
}

fn median(v: &mut [f32]) -> f32 {
    if v.is_empty() {
        return 0.0;
    }
    let mid = v.len() / 2;
    *v.select_nth_unstable_by(mid, f32::total_cmp).1
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un fond de 0,05 avec un bruit gaussien approché (somme de 4 tirages uniformes).
    fn sky(w: usize, h: usize, channels: usize, noise: f32) -> Image {
        let mut seed = 0x2545_F491_4F6C_DD1Du64;
        let mut rnd = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 40) as f32 / (1u64 << 24) as f32
        };
        let data = (0..w * h * channels)
            .map(|_| {
                let g = (rnd() + rnd() + rnd() + rnd() - 2.0) * 1.732; // écart-type ≈ 1
                0.05 + noise * g
            })
            .collect();
        Image::from_planes(w, h, channels, data).unwrap()
    }

    fn near(a: usize, b: usize, tol: usize) -> bool {
        a.abs_diff(b) <= tol
    }

    #[test]
    fn image_propre_rien_a_couper() {
        let img = sky(400, 300, 3, 0.002);
        let e = detect(&img);
        assert_eq!(e.frame, Frame::full(&img));
        assert_eq!(e.cut_pct, 0.0);
    }

    #[test]
    fn bandes_noires_coupees() {
        let mut img = sky(400, 300, 3, 0.002);
        for c in 0..3 {
            let p = img.plane_mut(c);
            for y in 0..300 {
                for x in 0..400 {
                    if y < 12 || !(20..393).contains(&x) {
                        p[y * 400 + x] = 0.0;
                    }
                }
            }
        }
        let e = detect(&img);
        assert!(near(e.top, 12, 3), "{e:?}");
        assert!(near(e.left, 20, 3), "{e:?}");
        assert!(near(e.right, 7, 3), "{e:?}");
        assert_eq!(e.bottom, 0, "{e:?}");
    }

    #[test]
    fn bord_plus_bruite_coupe() {
        // En bas, 30 lignes avec quatre fois moins de poses : deux fois plus de bruit.
        let mut img = sky(400, 300, 1, 0.002);
        let noisy = sky(400, 300, 1, 0.004);
        for i in 270 * 400..300 * 400 {
            img.plane_mut(0)[i] = noisy.plane(0)[i];
        }
        let e = detect(&img);
        assert!(near(e.bottom, 30, 3), "{e:?}");
        assert_eq!(e.top, 0, "{e:?}");
    }

    #[test]
    fn bord_abime_sur_un_seul_canal() {
        // Une bande plus sombre dans le bleu seulement.
        let mut img = sky(400, 300, 3, 0.002);
        let p = img.plane_mut(2);
        for y in 0..300 {
            for x in 0..15 {
                p[y * 400 + x] -= 0.03;
            }
        }
        let e = detect(&img);
        assert!(near(e.left, 15, 3), "{e:?}");
    }

    #[test]
    fn coins_noirs_d_une_image_tournee() {
        // Une image tournée de quelques degrés laisse quatre triangles noirs.
        let (w, h) = (400usize, 300usize);
        let mut img = sky(w, h, 1, 0.002);
        let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
        let (s, co) = (3f32.to_radians().sin(), 3f32.to_radians().cos());
        let p = img.plane_mut(0);
        for y in 0..h {
            for x in 0..w {
                // Coordonnées dans l'image d'origine, avant rotation.
                let (dx, dy) = (x as f32 - cx, y as f32 - cy);
                let (ox, oy) = (co * dx + s * dy + cx, -s * dx + co * dy + cy);
                if ox < 0.0 || oy < 0.0 || ox >= w as f32 || oy >= h as f32 {
                    p[y * w + x] = 0.0;
                }
            }
        }
        let e = detect(&img);
        // Le cadre trouvé ne contient plus aucun pixel noir.
        let f = e.frame;
        let p = img.plane(0);
        for y in f.y..f.y + f.height {
            for x in f.x..f.x + f.width {
                assert!(p[y * w + x] > 0.0, "pixel noir en ({x}, {y}) dans {f:?}");
            }
        }
        // Et il n'est pas exagérément petit : on garde plus de 80 % de l'image.
        assert!(e.cut_pct < 20.0, "{e:?}");
    }

    #[test]
    fn un_ciel_qui_s_assombrit_doucement_n_est_pas_coupe() {
        // Une nébuleuse à droite : le fond baisse doucement vers la gauche (de 0,12 à 0,04).
        let mut img = sky(400, 300, 3, 0.002);
        for c in 0..3 {
            let p = img.plane_mut(c);
            for y in 0..300 {
                for x in 0..400 {
                    p[y * 400 + x] += 0.08 * (x as f32 / 399.0) - 0.01;
                }
            }
        }
        assert_eq!(detect(&img).frame, Frame::full(&img));
    }

    #[test]
    fn la_raison_de_chaque_cote_est_donnee() {
        let mut img = sky(400, 300, 1, 0.002);
        let noisy = sky(400, 300, 1, 0.005);
        let p = img.plane_mut(0);
        for y in 0..300 {
            for x in 0..400 {
                if x < 10 {
                    p[y * 400 + x] = 0.0;
                } else if y >= 280 {
                    p[y * 400 + x] = noisy.plane(0)[y * 400 + x];
                }
            }
        }
        let e = detect(&img);
        let left = e.sides.iter().find(|s| s.side == "left").unwrap();
        assert_eq!(left.reason, Reason::Empty);
        let bottom = e.sides.iter().find(|s| s.side == "bottom").unwrap();
        assert_eq!(bottom.reason, Reason::Noisy);
        assert!(bottom.noise_ratio > 2.0, "{bottom:?}");
        assert!(e.sides.iter().all(|s| s.side != "top" && s.side != "right"), "{e:?}");
    }

    #[test]
    fn une_galaxie_au_centre_ne_compte_pas() {
        let mut img = sky(400, 300, 1, 0.002);
        let p = img.plane_mut(0);
        for y in 0..300 {
            for x in 0..400 {
                let d2 = ((x as f32 - 200.0).powi(2) + (y as f32 - 150.0).powi(2)) / 2000.0;
                p[y * 400 + x] += 0.5 * (-d2).exp();
            }
        }
        assert_eq!(detect(&img).frame, Frame::full(&img));
    }
}
