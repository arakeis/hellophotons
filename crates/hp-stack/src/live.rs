//! Vues montrées pendant le calcul. Elles n'entrent dans aucun résultat : si
//! l'une d'elles échoue, l'empilement continue sans elle.
use super::*;
use measure::Star;
use preview::{Levels, encode_at, stretch, tone};
use rayon::prelude::*;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Look {
    /// Une brute calibrée, avec ses étoiles.
    Pose,
    /// Moyenne provisoire des poses déjà alignées, sans rejet.
    Stack,
    /// La même zone dans le résultat.
    Result,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub look: Look,
    /// Rang de la brute, ou nombre de poses réunies.
    pub poses: usize,
    pub image: String,
    pub size: [usize; 2],
    /// Étoiles les plus brillantes de la vue, entre 0 et 1.
    pub stars: Vec<[f32; 2]>,
    /// Grain d'une pose courante divisé par celui de cette vue.
    pub grain: Option<f32>,
}
pub type Show<'a> = dyn Fn(View) + Sync + 'a;

/// Zone de l'image réduite par moyenne de blocs de `k` pixels de côté.
#[derive(Clone, Copy, Debug)]
struct Window {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
    k: usize,
}
/// Centre du capteur, assez peu réduit pour que le grain reste visible.
fn center(f: &Frame) -> Window {
    let mosaic = !f.bayer.is_empty();
    let mut k = f.width.min(f.height).div_ceil(1600).max(1);
    if mosaic {
        k = k.next_multiple_of(2);
    }
    let (w, h) = ((f.width / k).clamp(1, 1100), (f.height / k).clamp(1, 800));
    let middle = |full: usize, part: usize| (full.saturating_sub(part * k) / 2) & !1;
    Window {
        x: middle(f.width, w),
        y: middle(f.height, h),
        w,
        h,
        k,
    }
}
fn shrink(im: &Image, bayer: &str, r: Window) -> Result<Image> {
    let mosaic = bayer.as_bytes();
    if !mosaic.is_empty() && (mosaic.len() != 4 || im.channels() != 1) {
        return Err(hp_core::UiMessage::new("error.stack.project.invalidBayer", "Motif de Bayer invalide.").into());
    }
    let channels = if mosaic.is_empty() { im.channels() } else { 3 };
    let (width, height) = (im.width(), im.height());
    let mut out = Image::black(r.w, r.h, channels)?;
    for c in 0..channels {
        let source = im.plane(if mosaic.is_empty() { c } else { 0 });
        out.plane_mut(c).par_chunks_mut(r.w).enumerate().for_each(|(j, row)| {
            for (i, p) in row.iter_mut().enumerate() {
                let (mut sum, mut n) = (0., 0.);
                for y in r.y + j * r.k..(r.y + (j + 1) * r.k).min(height) {
                    for x in r.x + i * r.k..(r.x + (i + 1) * r.k).min(width) {
                        let v = source[y * width + x];
                        if v.is_finite() && (mosaic.is_empty() || mosaic[2 * (y % 2) + x % 2] == b"RGB"[c]) {
                            sum += v;
                            n += 1.;
                        }
                    }
                }
                *p = if n > 0. { sum / n } else { f32::NAN };
            }
        });
    }
    Ok(out)
}
/// Petite vue d'une image entière, pour la reconnaître dans une pile.
pub fn tile(f: &Frame) -> Result<String> {
    if let Some(tile) = inventory::cache::tile(f) {
        return Ok(tile);
    }
    encode_at(&small(f)?, 86)
}
pub(crate) fn tile_from_image(f: &Frame, im: &Image) -> Result<String> {
    encode_at(&vignette_from_image(f, im, 180, None)?, 86)
}
pub(crate) fn small(f: &Frame) -> Result<Image> {
    vignette(f, 180, None)
}

/// Une cible doit rester reconnaissable. Pour comparer une brute à un dark
/// présumé, garder le même noir et la même échelle sur les deux vues.
pub fn portrait(f: &Frame, sky: Option<f32>) -> Result<String> {
    encode_at(&vignette(f, 640, sky)?, 90)
}
fn vignette(f: &Frame, size: usize, sky: Option<f32>) -> Result<Image> {
    vignette_from_image(f, &f.load()?, size, sky)
}
fn vignette_from_image(f: &Frame, im: &Image, size: usize, sky: Option<f32>) -> Result<Image> {
    let mut k = f.width.max(f.height).div_ceil(size).max(1);
    if !f.bayer.is_empty() {
        k = k.next_multiple_of(2);
    }
    let whole = Window {
        x: 0,
        y: 0,
        w: (f.width / k).max(1),
        h: (f.height / k).max(1),
        k,
    };
    let mut small = shrink(im, &f.bayer, whole)?;
    if let Some(level) = sky.filter(|v| v.is_finite() && *v > 0.) {
        for value in small.data_mut() {
            *value = ((*value / level * 4.).asinh() / 4.).clamp(0., 1.);
        }
        return Ok(small);
    }
    if matches!(f.kind, Kind::Flat) {
        // Un flat est clair partout : garder visibles ses coins assombris.
        for c in 0..small.channels() {
            let mut v = sample(small.plane(c));
            v.sort_by(f32::total_cmp);
            let top = v.get(v.len() * 99 / 100).copied().unwrap_or(1.).max(1e-10);
            small.plane_mut(c).iter_mut().for_each(|p| {
                *p = if p.is_finite() {
                    (*p / top * 0.85).clamp(0., 1.)
                } else {
                    0.
                }
            });
        }
        return Ok(small);
    }
    tone(&small, &stretch(&small), usize::MAX)
}
/// Canal où le grain se mesure.
fn green(im: &Image) -> &[f32] {
    im.plane(usize::from(im.channels() == 3))
}
/// Dispersion entre pixels voisins. À prendre sur la différence de deux images
/// du même champ : les étoiles faibles et les nébuleuses s'y annulent.
fn roughness(v: &[f32], width: usize) -> f32 {
    const LAG: usize = 5;
    let mut gaps: Vec<_> = (0..v.len())
        .step_by((v.len() / 120_000).max(1) | 1)
        .filter(|i| i % width + LAG < width)
        .map(|i| (v[i] - v[i + LAG]).abs())
        .filter(|d| d.is_finite())
        .collect();
    median(&mut gaps)
}

pub(crate) struct Live<'a> {
    show: &'a Show<'a>,
    window: Window,
    last: Option<Instant>,
    levels: Option<Levels>,
    sum: Vec<f32>,
    norm: Vec<f32>,
    /// Une moitié des poses, pour la comparer à l'autre.
    half: Half,
    /// Poids total de chaque moitié.
    shares: [f32; 2],
    /// Dernière pose alignée visible dans la fenêtre, et son poids.
    previous: Option<(Vec<f32>, f32)>,
    /// Grain de chaque pose, mesuré avec sa voisine. Le poids suit l'inverse du
    /// bruit au carré : il partage l'écart entre une pose voilée et une nette.
    singles: Vec<f32>,
    poses: usize,
    gain: Option<f32>,
}
#[derive(Default)]
struct Half {
    sum: Vec<f32>,
    norm: Vec<f32>,
}
impl<'a> Live<'a> {
    pub fn new(show: &'a Show<'a>, first: &Frame) -> Self {
        Self {
            show,
            window: center(first),
            last: None,
            levels: None,
            sum: vec![],
            norm: vec![],
            half: Half::default(),
            shares: [0.; 2],
            previous: None,
            singles: vec![],
            poses: 0,
            gain: None,
        }
    }
    /// Ne pas ralentir le calcul : une vue à la fois, espacées d'un délai fixe.
    fn due(&self, millis: u64) -> bool {
        self.last.is_none_or(|t| t.elapsed() >= Duration::from_millis(millis))
    }
    fn send(
        &mut self,
        look: Look,
        poses: usize,
        im: &Image,
        levels: &Levels,
        stars: Vec<[f32; 2]>,
        grain: Option<f32>,
    ) {
        if let Ok(image) = tone(im, levels, usize::MAX).and_then(|im| encode_at(&im, 80)) {
            (self.show)(View {
                look,
                poses,
                image,
                size: [im.width(), im.height()],
                stars,
                grain,
            });
        }
        self.last = Some(Instant::now());
    }
    /// Brute calibrée, avant dématriçage.
    pub fn pose(&mut self, im: &Image, f: &Frame, index: usize, stars: &[Star]) {
        if !self.due(700) {
            return;
        }
        let r = self.window;
        let Ok(small) = shrink(im, &f.bayer, r) else { return };
        let mut near: Vec<_> = stars
            .iter()
            .map(|s| {
                let x = (s.x - r.x as f64) / (r.w * r.k) as f64;
                let y = (s.y - r.y as f64) / (r.h * r.k) as f64;
                (s.flux, [x as f32, y as f32])
            })
            .filter(|(_, p)| p.iter().all(|v| (0.0..1.0).contains(v)))
            .collect();
        near.sort_by(|a, b| b.0.total_cmp(&a.0));
        near.truncate(70);
        let levels = stretch(&small);
        let marks = near.into_iter().map(|s| s.1).collect();
        self.send(Look::Pose, index + 1, &small, &levels, marks, None);
    }
    /// La même zone, dans le repère du champ final.
    fn placed(&self, b: Bounds) -> Window {
        let r = self.window;
        let at = |p: usize, start: i32| (p as i32 - start).max(0) as usize * b.scale;
        Window {
            x: at(r.x, b.x),
            y: at(r.y, b.y),
            k: r.k * b.scale,
            ..r
        }
    }
    pub fn add(&mut self, aligned: &Image, b: Bounds, weight: f32, end: bool) {
        if let Ok(im) = shrink(aligned, "", self.placed(b)) {
            self.merge(im, weight, end);
        }
    }
    /// Pose alignée lors d'un calcul précédent : ne relire que la zone montrée.
    pub fn resume(&mut self, path: &Path, b: Bounds, weight: f32, end: bool) {
        if let Ok(im) = self.reread(path, b) {
            self.merge(im, weight, end);
        }
    }
    fn reread(&self, path: &Path, b: Bounds) -> Result<Image> {
        use std::io::{Read, Seek, SeekFrom};
        let r = self.placed(b);
        let rows = (r.h * r.k).min(b.height.saturating_sub(r.y));
        let mut file = fs::File::open(path)?;
        let mut bytes = vec![0u8; rows * b.width * 4];
        let mut values = Vec::with_capacity(rows * b.width * b.channels);
        for c in 0..b.channels {
            file.seek(SeekFrom::Start(((c * b.height + r.y) * b.width * 4) as u64))?;
            file.read_exact(&mut bytes)?;
            values.extend(bytes.as_chunks::<4>().0.iter().copied().map(f32::from_le_bytes));
        }
        shrink(
            &Image::from_planes(b.width, rows, b.channels, values)?,
            "",
            Window { y: 0, ..r },
        )
    }
    fn merge(&mut self, mut im: Image, weight: f32, end: bool) {
        if weight.is_nan() || weight <= 0. {
            return;
        }
        self.poses += 1;
        let plane = green(&im).to_vec();
        if self.sum.is_empty() {
            self.sum = vec![0.; im.data().len()];
            self.norm = self.sum.clone();
            self.half.sum = vec![0.; plane.len()];
            self.half.norm = self.half.sum.clone();
        }
        // Garder deux moitiés de poids voisins.
        let side = usize::from(self.shares[0] > self.shares[1]);
        self.shares[side] += weight;
        if side == 0 {
            for ((sum, norm), v) in self.half.sum.iter_mut().zip(&mut self.half.norm).zip(&plane) {
                if v.is_finite() {
                    *sum += v * weight;
                    *norm += weight;
                }
            }
        }
        // Une pose décalée peut manquer à cette zone : elle n'y mesure rien.
        if plane.iter().filter(|v| v.is_finite()).count() * 10 >= plane.len() {
            self.gauge(stretch(&im), plane, im.width(), weight);
        }
        self.sum
            .par_iter_mut()
            .zip(&mut self.norm)
            .zip(im.data_mut())
            .for_each(|((sum, norm), v)| {
                if v.is_finite() {
                    *sum += *v * weight;
                    *norm += weight;
                }
                *v = if *norm > 0. { *sum / *norm } else { f32::NAN };
            });
        if self.poses == 1 || end || self.due(1500) {
            self.gain = self.measure(im.width());
            self.reveal(Look::Stack, &im);
        }
    }
    fn gauge(&mut self, own: Levels, plane: Vec<f32>, width: usize, weight: f32) {
        match &mut self.levels {
            // Une pose voilée n'éteint pas l'aperçu : la plus nette fixe le contraste.
            Some(levels) => levels.1 = levels.1.min(own.1),
            None => self.levels = Some(own),
        }
        if let Some((other, before)) = &self.previous {
            let gaps: Vec<_> = plane.iter().zip(other).map(|(a, b)| a - b).collect();
            let unit = roughness(&gaps, width) / (1. / weight + 1. / before).sqrt();
            if unit > 0. {
                if self.singles.is_empty() {
                    self.singles.push(unit / before.sqrt());
                }
                self.singles.push(unit / weight.sqrt());
            }
        }
        self.previous = Some((plane, weight));
    }
    /// Grain d'une pose courante divisé par celui de la moyenne. L'écart entre
    /// deux moitiés de poids A et B vaut (A + B) / √(A·B) fois ce dernier.
    fn measure(&self, width: usize) -> Option<f32> {
        let [a, b] = self.shares;
        if self.singles.is_empty() || a * b <= 0. {
            return None;
        }
        let start = self.half.sum.len() * usize::from(self.sum.len() > self.half.sum.len());
        let gaps: Vec<_> = (0..self.half.sum.len())
            .map(|i| {
                let (sum, norm) = (self.half.sum[i], self.half.norm[i]);
                sum / norm - (self.sum[start + i] - sum) / (self.norm[start + i] - norm)
            })
            .collect();
        let grain = roughness(&gaps, width) * (a * b).sqrt() / (a + b);
        Some(median(&mut self.singles.clone()) / grain).filter(|g| g.is_finite())
    }
    pub fn result(&mut self, im: &Image, b: Bounds) {
        if let Ok(im) = shrink(im, "", self.placed(b)) {
            self.reveal(Look::Result, &im);
        }
    }
    /// Le contraste vient des poses, pas de la pile : seul le grain change.
    fn reveal(&mut self, look: Look, im: &Image) {
        let (sky, own) = stretch(im);
        let levels = (sky, self.levels.as_ref().map_or(own, |l| l.1));
        self.send(look, self.poses, im, &levels, vec![], self.gain);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Grain affiché après une suite de poses, chacune avec son bruit et son poids.
    fn shown(poses: &[(f32, f32)], absent: Option<usize>) -> (f32, f32) {
        let seen = std::sync::Mutex::new(0.);
        let show = |v: View| *seen.lock().unwrap() = v.grain.unwrap_or(0.);
        let window = Window {
            x: 0,
            y: 0,
            w: 220,
            h: 160,
            k: 1,
        };
        let mut live = Live {
            show: &show,
            window,
            last: None,
            levels: None,
            sum: vec![],
            norm: vec![],
            half: Half::default(),
            shares: [0.; 2],
            previous: None,
            singles: vec![],
            poses: 0,
            gain: None,
        };
        for (i, &(noise, weight)) in poses.iter().enumerate() {
            let mut im = Image::black(220, 160, 1).unwrap();
            let mut g = crate::tests::gauss(90 + i as u64);
            for (k, v) in im.data_mut().iter_mut().enumerate() {
                // Une structure forte, commune à toutes les poses.
                *v = ((k * 7919) % 97) as f32 + noise * g();
            }
            if absent == Some(i) {
                im.data_mut().fill(f32::NAN);
            }
            live.merge(im, weight, i + 1 == poses.len());
        }
        let level = live.levels.unwrap().1;
        (seen.into_inner().unwrap(), level)
    }
    #[test]
    fn grain_ignores_the_sky_and_veiled_poses() {
        let near = |got: f32, want: f32| assert!((got / want - 1.).abs() < 0.08, "{got} {want}");
        near(shown(&[(1., 1.); 16], None).0, 4.);
        // Une pose sur trois est voilée : le gain reste celui d'une pose courante.
        let veiled: Vec<_> = (0..18)
            .map(|i| if i % 3 == 0 { (3., 1. / 9.) } else { (1., 1.) })
            .collect();
        near(shown(&veiled, None).0, (12f32 + 6. / 9.).sqrt());
        // Deux moitiés de largeurs différentes, à bruit égal.
        let widths: Vec<_> = (0..20).map(|i| (1., if i < 10 { 0.5 } else { 0.25 })).collect();
        near(shown(&widths, None).0, 7.5 / (10f32 * 0.25 + 10. * 0.0625).sqrt());
    }
    #[test]
    fn a_pose_outside_the_window_changes_neither_contrast_nor_grain() {
        for i in [0, 2, 5] {
            let (grain, level) = shown(&[(1., 1.); 10], Some(i));
            assert!((2.7..3.3).contains(&grain) && level > 1e-3, "{i} : {grain} {level}");
        }
    }
}
