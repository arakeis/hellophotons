use hp_core::Image;
use rayon::prelude::*;

/// L'image en plusieurs tailles : niveau 0 = taille réelle, niveau 1 = moitié, etc.
///
/// Pour afficher l'image entière dans une fenêtre de 1 400 px, on lit un petit niveau
/// (rapide) au lieu de parcourir les 6 000 px de large de l'original.
/// Coût mémoire : environ un tiers de l'image en plus (1/4 + 1/16 + …).
pub struct Pyramid {
    levels: Vec<Image>,
}

impl Pyramid {
    /// Construit les niveaux jusqu'à ce que le plus grand côté soit ≤ `min_side`.
    pub fn build(img: Image, min_side: usize) -> Self {
        let mut levels = vec![img];
        while let Some(last) = levels.last() {
            if last.width().max(last.height()) <= min_side || last.width() < 2 || last.height() < 2 {
                break;
            }
            let next = half(last);
            levels.push(next);
        }
        Self { levels }
    }

    pub fn levels(&self) -> &[Image] {
        &self.levels
    }

    /// L'image en taille réelle.
    pub fn full(&self) -> &Image {
        &self.levels[0]
    }

    /// Le plus petit niveau dont la résolution suffit pour `step` pixels d'image par pixel d'écran.
    /// Exemple : `step = 4.0` (image réduite 4 fois) → niveau 2 (1/4).
    pub fn level_for(&self, step: f64) -> usize {
        let l = step.max(1.0).log2().floor() as usize;
        l.min(self.levels.len() - 1)
    }

    /// Mémoire totale utilisée par tous les niveaux, en octets.
    pub fn bytes(&self) -> usize {
        self.levels.iter().map(Image::bytes).sum()
    }
}

/// Réduit de moitié : chaque pixel du résultat est la moyenne d'un carré de 2 × 2 pixels.
fn half(src: &Image) -> Image {
    let (w, h) = (src.width() / 2, src.height() / 2);
    let sw = src.width();
    let mut out = Image::black(w, h, src.channels()).expect("taille valide");
    for c in 0..src.channels() {
        let s = src.plane(c);
        out.plane_mut(c).par_chunks_mut(w).enumerate().for_each(|(y, row)| {
            let (r0, r1) = (2 * y * sw, (2 * y + 1) * sw);
            for (x, px) in row.iter_mut().enumerate() {
                let i = 2 * x;
                *px = 0.25 * (s[r0 + i] + s[r0 + i + 1] + s[r1 + i] + s[r1 + i + 1]);
            }
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_halve_until_small() {
        let p = Pyramid::build(Image::black(1000, 600, 3).unwrap(), 200);
        let sizes: Vec<_> = p.levels().iter().map(|l| (l.width(), l.height())).collect();
        assert_eq!(sizes, vec![(1000, 600), (500, 300), (250, 150), (125, 75)]);
        assert_eq!(p.level_for(1.0), 0);
        assert_eq!(p.level_for(3.9), 1);
        assert_eq!(p.level_for(100.0), 3);
    }

    #[test]
    fn half_averages_blocks() {
        let img = Image::from_planes(2, 2, 1, vec![0.0, 1.0, 1.0, 0.0]).unwrap();
        let p = Pyramid::build(img, 1);
        assert_eq!(p.levels()[1].data(), &[0.5]);
    }
}
