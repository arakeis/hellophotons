use crate::{DisplayStretch, Pyramid};
use rayon::prelude::*;

/// Une zone de l'image (en pixels de l'image en taille réelle) à dessiner sur `out_w × out_h` pixels d'écran.
#[derive(Clone, Copy, Debug)]
pub struct Region {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub out_w: usize,
    pub out_h: usize,
}

/// Dessine une zone de l'image en pixels RGBA 8 bits (4 octets par pixel, prêts pour la carte graphique).
///
/// On choisit le niveau de la pyramide le plus adapté, puis on prend pour chaque pixel d'écran
/// le pixel d'image le plus proche. Les zones hors de l'image sont transparentes.
pub fn render(pyr: &Pyramid, stretch: &DisplayStretch, r: Region) -> Vec<u8> {
    render_with(pyr, stretch, r, |_, _, _, value| value)
}

/// Transforme la valeur linéaire avant l’éclaircissement d’écran, aux coordonnées
/// du pixel échantillonné dans l’image de pleine taille.
pub fn render_with(
    pyr: &Pyramid,
    stretch: &DisplayStretch,
    r: Region,
    transform: impl Fn(usize, f64, f64, f32) -> f32 + Sync,
) -> Vec<u8> {
    let mono = pyr.full().channels() == 1;
    render_rgb_with(pyr, stretch, r, |x, y, rgb| {
        if mono {
            [transform(0, x, y, rgb[0]); 3]
        } else {
            std::array::from_fn(|c| transform(c, x, y, rgb[c]))
        }
    })
}

/// Transforme les trois valeurs d’un même pixel avant l’affichage.
pub fn render_rgb_with(
    pyr: &Pyramid,
    stretch: &DisplayStretch,
    r: Region,
    transform: impl Fn(f64, f64, [f32; 3]) -> [f32; 3] + Sync,
) -> Vec<u8> {
    render_pixels(pyr, r, |x, y, rgb| {
        let rgb = transform(x, y, rgb);
        std::array::from_fn(|c| stretch.apply(c, rgb[c]))
    })
}

/// Transforme les couleurs après la courbe, sur les valeurs affichées ramenées entre 0 et 1.
/// Sert à montrer un traitement qui suit l’étirement alors que celui-ci n’est qu’un aperçu.
/// Les valeurs sont arrondies à 8 bits, le résultat appliqué reste calculé en flottant.
pub fn render_stretched_with(
    pyr: &Pyramid,
    stretch: &DisplayStretch,
    r: Region,
    transform: impl Fn([f32; 3]) -> [f32; 3] + Sync,
) -> Vec<u8> {
    render_pixels(pyr, r, |_, _, rgb| {
        let shown = std::array::from_fn(|c| f32::from(stretch.apply(c, rgb[c])) / 255.0);
        transform(shown).map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8)
    })
}

/// Échantillonne la zone et demande la couleur affichée de chaque pixel.
pub fn render_pixels(pyr: &Pyramid, r: Region, color: impl Fn(f64, f64, [f32; 3]) -> [u8; 3] + Sync) -> Vec<u8> {
    let step = (r.w / r.out_w as f64).max(r.h / r.out_h as f64);
    let lvl = pyr.level_for(step);
    let img = &pyr.levels()[lvl];
    let k = (1u64 << lvl) as f64; // taille d'un pixel du niveau, en pixels de l'original
    let (iw, ih) = (img.width(), img.height());
    let planes: Vec<&[f32]> = (0..img.channels()).map(|c| img.plane(c)).collect();
    let mono = planes.len() == 1;

    // Pour chaque colonne d'écran, la colonne d'image correspondante (calculée une seule fois).
    let cols: Vec<Option<usize>> = (0..r.out_w)
        .map(|ox| {
            let x = (r.x + (ox as f64 + 0.5) * r.w / r.out_w as f64) / k;
            (x >= 0.0 && (x as usize) < iw).then_some(x as usize)
        })
        .collect();

    let mut out = vec![0u8; r.out_w * r.out_h * 4];
    out.par_chunks_mut(r.out_w * 4).enumerate().for_each(|(oy, row)| {
        let y = (r.y + (oy as f64 + 0.5) * r.h / r.out_h as f64) / k;
        if y < 0.0 || y as usize >= ih {
            return;
        }
        let base = y as usize * iw;
        for (px, col) in row.as_chunks_mut::<4>().0.iter_mut().zip(&cols) {
            let Some(x) = col else { continue };
            let i = base + x;
            let rgb = if mono {
                [planes[0][i]; 3]
            } else {
                [planes[0][i], planes[1][i], planes[2][i]]
            };
            let [red, green, blue] = color((*x as f64 + 0.5) * k, (y.floor() + 0.5) * k, rgb);
            *px = [red, green, blue, 255];
        }
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ChannelStats;
    use hp_core::Image;

    fn gray_ramp() -> Pyramid {
        let data: Vec<f32> = (0..64).map(|i| i as f32 / 63.0).collect();
        Pyramid::build(Image::from_planes(8, 8, 1, data).unwrap(), 2)
    }

    #[test]
    fn whole_image_fits_output() {
        let p = gray_ramp();
        let s = DisplayStretch::auto(&ChannelStats::measure(p.full(), 1), 0.25);
        let px = render(
            &p,
            &s,
            Region {
                x: 0.0,
                y: 0.0,
                w: 8.0,
                h: 8.0,
                out_w: 4,
                out_h: 4,
            },
        );
        assert_eq!(px.len(), 4 * 4 * 4);
        assert!(px.chunks(4).all(|p| p[3] == 255));
        // Plus clair en bas à droite qu'en haut à gauche.
        assert!(px[px.len() - 4] > px[0]);
    }

    #[test]
    fn transform_after_curve_sees_displayed_values() {
        let p = gray_ramp();
        let s = DisplayStretch::auto(&ChannelStats::measure(p.full(), 1), 0.25);
        let whole = Region {
            x: 0.0,
            y: 0.0,
            w: 8.0,
            h: 8.0,
            out_w: 8,
            out_h: 8,
        };
        let plain = render(&p, &s, whole);
        assert_eq!(render_stretched_with(&p, &s, whole, |rgb| rgb), plain);
        let halved = render_stretched_with(&p, &s, whole, |[r, g, b]| [r, g / 2.0, b]);
        for (before, after) in plain.chunks(4).zip(halved.chunks(4)) {
            assert_eq!((before[0], before[2], before[3]), (after[0], after[2], after[3]));
            assert!((f32::from(before[1]) / 2.0 - f32::from(after[1])).abs() <= 0.5);
        }
    }

    #[test]
    fn outside_is_transparent() {
        let p = gray_ramp();
        let s = DisplayStretch::auto(&ChannelStats::measure(p.full(), 1), 0.25);
        let px = render(
            &p,
            &s,
            Region {
                x: -8.0,
                y: 0.0,
                w: 16.0,
                h: 8.0,
                out_w: 2,
                out_h: 1,
            },
        );
        assert_eq!(px[3], 0); // moitié gauche : hors image
        assert_eq!(px[7], 255);
    }
}
