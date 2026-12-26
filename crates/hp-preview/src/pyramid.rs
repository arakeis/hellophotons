use hp_core::Image;
use rayon::prelude::*;

/// L'image en plusieurs tailles : niveau 0 = taille réelle, niveau 1 = moitié, etc.
///
/// Pour afficher l'image entière dans une fenêtre de 1 400 px, on lit un petit niveau
/// (rapide) au lieu de parcourir les 6 000 px de large de l'original.
/// Coût mémoire : environ un tiers de l'image en plus (1/4 + 1/16 + …).
#[derive(Clone)]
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

    /// Modifie l'image sur place, puis refait les seuls blocs touchés des niveaux réduits.
    /// `change` renvoie les rectangles modifiés `[x0, y0, x1, y1)`.
    pub fn edit<E>(&mut self, change: impl FnOnce(&mut Image) -> Result<Vec<[usize; 4]>, E>) -> Result<(), E> {
        for mut area in change(&mut self.levels[0])? {
            for l in 1..self.levels.len() {
                let (above, below) = self.levels.split_at_mut(l);
                let out = &mut below[0];
                let [x0, y0, x1, y1] = area;
                // Une dernière ligne ou colonne impaire n'entre dans aucun bloc.
                area = [
                    x0 / 2,
                    y0 / 2,
                    x1.div_ceil(2).min(out.width()),
                    y1.div_ceil(2).min(out.height()),
                ];
                if area[0] >= area[2] || area[1] >= area[3] {
                    break;
                }
                average(&above[l - 1], out, area);
            }
        }
        Ok(())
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
    let mut out = Image::black(w, h, src.channels()).expect("taille valide");
    average(src, &mut out, [0, 0, w, h]);
    out
}

/// Refait les pixels réduits de la zone `[x0, x1) × [y0, y1)`, donnée à l'échelle de `out`.
fn average(src: &Image, out: &mut Image, [x0, y0, x1, y1]: [usize; 4]) {
    let (w, sw) = (out.width(), src.width());
    for c in 0..src.channels() {
        let s = src.plane(c);
        let rows = &mut out.plane_mut(c)[y0 * w..y1 * w];
        rows.par_chunks_mut(w).enumerate().for_each(|(row, line)| {
            let y = y0 + row;
            let (r0, r1) = (2 * y * sw, (2 * y + 1) * sw);
            for (x, px) in line[x0..x1].iter_mut().enumerate() {
                let i = 2 * (x0 + x);
                *px = 0.25 * (s[r0 + i] + s[r0 + i + 1] + s[r1 + i] + s[r1 + i + 1]);
            }
        });
    }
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
    #[test]
    fn a_local_edit_gives_the_levels_of_a_full_rebuild() {
        let (w, h) = (101, 67);
        let img = Image::from_planes(w, h, 3, (0..3 * w * h).map(|i| (i * 37 % 101) as f32).collect()).unwrap();
        let mut p = Pyramid::build(img, 8);
        for area in [[13, 7, 30, 22], [95, 60, w, h], [0, 0, 1, 1], [100, 0, 101, 67]] {
            let change = |image: &mut Image| {
                for c in 0..3 {
                    for y in area[1]..area[3] {
                        image.plane_mut(c)[y * w + area[0]..y * w + area[2]]
                            .iter_mut()
                            .for_each(|v| *v += 0.3);
                    }
                }
                Ok::<_, ()>(vec![area])
            };
            p.edit(change).unwrap();
            let fresh = Pyramid::build(p.full().clone(), 8);
            assert!(p.levels() == fresh.levels(), "{area:?}");
        }
    }
}
