use super::*;
use measure::Star;
use std::collections::HashMap;

/// Similitude source → référence, dans les coordonnées des centres des pixels natifs.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Transform {
    pub a: f64,
    pub b: f64,
    pub tx: f64,
    pub ty: f64,
}
impl Transform {
    pub const ID: Self = Self {
        a: 1.,
        b: 0.,
        tx: 0.,
        ty: 0.,
    };
    #[inline]
    pub fn map(&self, x: f64, y: f64) -> (f64, f64) {
        (self.a * x - self.b * y + self.tx, self.b * x + self.a * y + self.ty)
    }
    pub fn inverse(self) -> Self {
        let d = self.a * self.a + self.b * self.b;
        let (a, b) = (self.a / d, -self.b / d);
        Self {
            a,
            b,
            tx: -a * self.tx + b * self.ty,
            ty: -b * self.tx - a * self.ty,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Registration {
    pub transform: Transform,
    pub gain: f32,
    pub matched: usize,
    pub checked: usize,
    pub residual: f32,
    pub zones: [Option<f32>; 5],
    pub overlap: f32,
    #[serde(default)]
    pub before: Option<f32>,
    #[serde(default)]
    pub zone_before: [Option<f32>; 5],
    #[serde(default)]
    pub zone_counts: [usize; 5],
}
impl Registration {
    pub(crate) fn reference(n: usize) -> Self {
        Self {
            transform: Transform::ID,
            gain: 1.,
            matched: n,
            checked: 0,
            residual: 0.,
            zones: [None; 5],
            overlap: 1.,
            before: None,
            zone_before: [None; 5],
            zone_counts: [0; 5],
        }
    }
}
type Pair = (Star, Star);
fn fit(pairs: &[Pair]) -> Transform {
    let (mut x, mut y, mut u, mut v) = (0., 0., 0., 0.);
    let n = pairs.len() as f64;
    for (p, q) in pairs {
        x += p.x / n;
        y += p.y / n;
        u += q.x / n;
        v += q.y / n;
    }
    let (mut a, mut b, mut d) = (0., 0., 0.);
    for (p, q) in pairs {
        let (px, py, qx, qy) = (p.x - x, p.y - y, q.x - u, q.y - v);
        a += px * qx + py * qy;
        b += py * qx - px * qy;
        d += qx * qx + qy * qy;
    }
    a /= d;
    b /= d;
    Transform {
        a,
        b,
        tx: x - a * u + b * v,
        ty: y - b * u - a * v,
    }
}
// Votes déterministes sur des paires stellaires, regroupés par similitude quantifiée.
// Ce calcul n'est pas présenté comme RANSAC ; provenance et limites :
// docs/REFERENCES-SCIENTIFIQUES.md, section Alignement, gradient et poussières.
fn coarse(first: &[Star], second: &[Star]) -> Vec<Transform> {
    let mut index: HashMap<i32, Vec<Pair>> = HashMap::new();
    for (i, p) in first.iter().take(55).enumerate() {
        for q in first.iter().take(55).skip(i + 1) {
            let d = (p.x - q.x).hypot(p.y - q.y);
            if d > 12. {
                index.entry(d.round() as i32).or_default().push((*p, *q));
            }
        }
    }
    let mut votes: HashMap<[i32; 4], (usize, Transform)> = HashMap::new();
    for (i, p) in second.iter().take(55).enumerate() {
        for q in second.iter().take(55).skip(i + 1) {
            let d = (p.x - q.x).hypot(p.y - q.y);
            if d < 12. {
                continue;
            }
            let l = d.round() as i32;
            let width = 3 + (d * 0.004) as i32;
            for k in l - width..=l + width {
                for &(x, y) in index.get(&k).into_iter().flatten() {
                    for pair in [[(x, *p), (y, *q)], [(y, *p), (x, *q)]] {
                        let t = fit(&pair);
                        if !(0.96..=1.04).contains(&t.a.hypot(t.b)) {
                            continue;
                        }
                        let key = [t.tx / 8., t.ty / 8., t.a * 250., t.b * 250.].map(|x| x.round() as i32);
                        votes.entry(key).or_insert((0, t)).0 += 1;
                    }
                }
            }
        }
    }
    let mut sorted: Vec<_> = votes.into_iter().collect();
    sorted.sort_unstable_by_key(|(k, (n, _))| (std::cmp::Reverse(*n), *k));
    sorted.into_iter().take(12).map(|(_, (_, t))| t).collect()
}
fn dist(t: Transform, p: Star, q: Star) -> f64 {
    let (x, y) = t.map(q.x, q.y);
    (p.x - x).hypot(p.y - y)
}
pub(crate) fn register(first: &[Star], second: &[Star], w: usize, h: usize) -> Result<Registration> {
    let err = || {
        UiMessage::new(
            "error.stack.align.insufficientMatches",
            "Pas assez de correspondances stellaires fiables. Vérifie la cible ou change de référence.",
        )
    };
    if first.len().min(second.len()) < 4 {
        return Err(err().into());
    }
    let mut grid: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for (i, p) in first.iter().enumerate() {
        grid.entry(((p.x / 10.) as i32, (p.y / 10.) as i32))
            .or_default()
            .push(i);
    }
    let matches = |t: Transform, stars: &[Star], lim: f64| {
        let mut taken = vec![false; first.len()];
        let mut pairs = Vec::new();
        for &q in stars {
            let (x, y) = t.map(q.x, q.y);
            let (x, y) = ((x / 10.) as i32, (y / 10.) as i32);
            let mut nearest = None;
            let mut best = lim;
            for j in y - 1..=y + 1 {
                for i in x - 1..=x + 1 {
                    for &idx in grid.get(&(i, j)).into_iter().flatten() {
                        let d = dist(t, first[idx], q);
                        if !taken[idx] && d < best {
                            best = d;
                            nearest = Some(idx);
                        }
                    }
                }
            }
            if let Some(idx) = nearest {
                taken[idx] = true;
                pairs.push((first[idx], q));
            }
        }
        pairs
    };
    let (mut train, mut test) = (vec![], vec![]);
    for (i, s) in second.iter().enumerate() {
        if second.len() >= 24 && i % 3 == 0 {
            test.push(*s)
        } else {
            train.push(*s)
        }
    }
    let mut t = coarse(first, &train)
        .into_iter()
        .chain([Transform::ID])
        .max_by_key(|t| matches(*t, &train[..train.len().min(250)], 3.).len())
        .unwrap();
    let min = 4.max(first.len().min(train.len()) / 15);
    let mut pairs = vec![];
    for lim in [7., 4., 2.8, 2., 1.6] {
        pairs = matches(t, &train, lim);
        if pairs.len() < min {
            return Err(err().into());
        }
        t = fit(&pairs);
    }
    if !(0.96..=1.04).contains(&t.a.hypot(t.b)) {
        return Err(err().into());
    }
    let control = matches(t, &test, 4.);
    if !test.is_empty() && control.len() < 3.max(test.len().min(first.len()) / 25) {
        return Err(err().into());
    }
    let mut initial: [Vec<f32>; 5] = Default::default();
    let mut original = vec![];
    let mut regions: [Vec<f32>; 5] = Default::default();
    let mut errors = vec![];
    for &(p, q) in if control.is_empty() { &pairs } else { &control } {
        let e = dist(t, p, q) as f32;
        errors.push(e);
        let (u, v) = (p.x / w as f64, p.y / h as f64);
        let k = if (u - 0.5).abs() < 0.2 && (v - 0.5).abs() < 0.2 {
            0
        } else {
            1 + usize::from(u >= 0.5) + 2 * usize::from(v >= 0.5)
        };
        let unaligned = dist(Transform::ID, p, q) as f32;
        initial[k].push(unaligned);
        original.push(unaligned);
        regions[k].push(e);
    }
    let residual = median(&mut errors);
    if residual > 1.8 {
        return Err(hp_core::UiMessage::new(
            "error.stack.align.imprecise",
            "Alignement imprécis sur les étoiles de contrôle.",
        )
        .into());
    }
    let gain = median(&mut pairs.iter().map(|(p, q)| p.flux / q.flux).collect::<Vec<_>>());
    if !gain.is_finite() || !(0.05..=20.).contains(&gain) {
        return Err(
            hp_core::UiMessage::new("error.stack.align.uncertainScale", "Échelle de signal incertaine.").into(),
        );
    }
    let mut covered = 0;
    for j in 0..20 {
        for i in 0..20 {
            let (x, y) = t.map((i as f64 + 0.5) * w as f64 / 20., (j as f64 + 0.5) * h as f64 / 20.);
            if x >= 0. && y >= 0. && x < w as f64 && y < h as f64 {
                covered += 1
            }
        }
    }
    Ok(Registration {
        transform: t,
        gain,
        matched: pairs.len(),
        checked: control.len(),
        residual,
        before: Some(median(&mut original)),
        zone_counts: std::array::from_fn(|i| regions[i].len()),
        zone_before: initial.map(|mut v| (!v.is_empty()).then(|| median(&mut v))),
        zones: regions.map(|mut v| (!v.is_empty()).then(|| median(&mut v))),
        overlap: covered as f32 / 400.,
    })
}
