//! Étape 7 · Étirement hyperbolique généralisé (GHS, *Generalized Hyperbolic Stretch*).
//!
//! **Salle blanche** : codé à partir de la documentation GHS, « Transformation equations » :
//! https://www.ghsastro.co.uk/doc/tools/GeneralizedHyperbolicStretch/GeneralizedHyperbolicStretch.html
//! Idée proposée par Dave Payne, script développé avec Mike Cranfield :
//! https://ghsastro.co.uk/information/ . Le réglage automatique est une adaptation
//! HelloPhotons inspirée du tutoriel. Aucun code du script GHS, de Siril ou de PixInsight
//! n'a été lu.
//!
//! **L'idée** : une image linéaire a presque tous ses pixels tassés tout à gauche de l'histogramme.
//! On applique une courbe qui monte très vite autour d'un **point de symétrie (SP)**, placé juste
//! sous le fond de ciel : les tons sombres sont écartés les uns des autres, les tons clairs sont
//! à peine touchés.
//!
//! Les cinq réglages publiés :
//! - **D** (force) : plus D est grand, plus la courbe est raide en SP. On le règle par `stretch`,
//!   avec `D = e^stretch − 1` (comme dans la documentation : un curseur confortable pour de très grands D) ;
//! - **b** (concentration) : la forme de la courbe (logarithmique, intégrale, exponentielle,
//!   hyperbolique). Plus b est grand, plus l'étirement est concentré autour de SP ;
//! - **SP** (point de symétrie) : là où l'étirement est le plus fort ;
//! - **LP** (protection des ombres) : sous LP, la courbe devient une droite ;
//! - **HP** (protection des zones claires) : au-dessus de HP, la courbe devient une droite.

use hp_core::UiMessage;
use hp_core::stats::{ChannelStats, median_in_place};
use hp_core::{Advice, CURVE_SAMPLES, Context, Image, Job, Level, ObjectKind, Params, Process, ProcessError};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicUsize, Ordering};

/// Au-delà de ce niveau de fond, on considère que l'image est déjà étirée.
const STRETCHED_BACKGROUND: f32 = 0.12;

/// Force maximale cherchée au premier passage. Au-delà, on préfère un second passage.
const MAX_STRETCH: f64 = 12.0;

/// La courbe GHS complète, prête à appliquer (calculs en `f64`, comme le recommande la documentation).
#[derive(Clone, Debug)]
pub struct GhsCurve {
    d: f64,
    b: f64,
    sp: f64,
    lp: f64,
    hp: f64,
    /// Valeurs pré-calculées pour les segments droits et la normalisation.
    t1_0: f64,
    range: f64,
    grad_lp: f64,
    t2_lp: f64,
    grad_hp: f64,
    t3_hp: f64,
}

impl GhsCurve {
    /// `stretch` : force (D = e^stretch − 1). LP et HP sont ramenés de part et d'autre de SP si besoin.
    pub fn new(stretch: f64, b: f64, sp: f64, lp: f64, hp: f64) -> Self {
        let d = stretch.max(0.0).exp() - 1.0;
        let sp = sp.clamp(0.0, 1.0);
        let lp = lp.clamp(0.0, sp);
        let hp = hp.clamp(sp, 1.0);
        let mut c = Self {
            d,
            b,
            sp,
            lp,
            hp,
            t1_0: 0.0,
            range: 1.0,
            grad_lp: 0.0,
            t2_lp: 0.0,
            grad_hp: 0.0,
            t3_hp: 0.0,
        };
        if c.is_identity() {
            return c;
        }
        // Segment droit des ombres : tangente à T2 en LP. Segment droit des zones claires : tangente à T3 en HP.
        c.grad_lp = c.base_d(sp - lp);
        c.t2_lp = -c.base(sp - lp);
        c.grad_hp = c.base_d(hp - sp);
        c.t3_hp = c.base(hp - sp);
        // Normalisation : la courbe finale va de 0 (en x = 0) à 1 (en x = 1).
        c.t1_0 = c.t1(0.0);
        c.range = c.t4(1.0) - c.t1_0;
        c
    }

    /// D = 0 : la courbe ne change rien.
    pub fn is_identity(&self) -> bool {
        self.d <= 1e-12
    }

    /// La transformation de base T(x), pour x ≥ 0. Sa pente est la plus forte en x = 0.
    fn base(&self, x: f64) -> f64 {
        let (d, b) = (self.d, self.b);
        if (b + 1.0).abs() < 1e-9 {
            (d * x).ln_1p() // logarithmique (b = −1)
        } else if b < 0.0 {
            (1.0 - (1.0 - b * d * x).powf((b + 1.0) / b)) / (d * (b + 1.0)) // intégrale
        } else if b.abs() < 1e-9 {
            1.0 - (-d * x).exp() // exponentielle (b = 0)
        } else {
            1.0 - (1.0 + b * d * x).powf(-1.0 / b) // hyperbolique (b > 0 ; harmonique pour b = 1)
        }
    }

    /// La pente T'(x) de la transformation de base.
    fn base_d(&self, x: f64) -> f64 {
        let (d, b) = (self.d, self.b);
        if (b + 1.0).abs() < 1e-9 {
            d / (1.0 + d * x)
        } else if b < 0.0 {
            (1.0 - b * d * x).powf(1.0 / b)
        } else if b.abs() < 1e-9 {
            d * (-d * x).exp()
        } else {
            d * (1.0 + b * d * x).powf(-(1.0 + b) / b)
        }
    }

    /// Les quatre morceaux de la courbe, avant normalisation.
    fn t1(&self, x: f64) -> f64 {
        self.grad_lp * (x - self.lp) + self.t2_lp
    }
    fn t2(&self, x: f64) -> f64 {
        -self.base(self.sp - x)
    }
    fn t3(&self, x: f64) -> f64 {
        self.base(x - self.sp)
    }
    fn t4(&self, x: f64) -> f64 {
        self.grad_hp * (x - self.hp) + self.t3_hp
    }

    /// Applique la courbe à une valeur entre 0 et 1.
    pub fn apply(&self, x: f64) -> f64 {
        if self.is_identity() {
            return x;
        }
        let t = if x < self.lp {
            self.t1(x)
        } else if x < self.sp {
            self.t2(x)
        } else if x < self.hp {
            self.t3(x)
        } else {
            self.t4(x)
        };
        ((t - self.t1_0) / self.range).clamp(0.0, 1.0)
    }
}

/// Réglages d'un canal : point noir, point de symétrie et force.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChannelSettings {
    /// Point noir : tout ce qui est en dessous devient noir. L'image est ensuite ramenée entre 0 et 1.
    pub black: f64,
    pub sp: f64,
    pub stretch: f64,
}

/// Un passage supplémentaire, appliqué à tous les canaux après le premier.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pass {
    pub stretch: f64,
    pub b: f64,
    pub sp: f64,
}

/// Niveau mesuré dans les zones de ciel après GHS, et luminosité souhaitée (0 à 1).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SkyBrightness {
    pub reference: f64,
    pub level: f64,
}

impl SkyBrightness {
    fn table(self) -> Vec<f32> {
        // Courbe monotone commune aux couleurs : aucun nouveau seuil noir.
        // Les ancrages hauts rendent les niveaux >= 0,75 strictement inchangés.
        crate::color_boost::curve(&[
            [0.0, 0.0],
            [self.reference as f32, self.level as f32],
            [0.5, 0.5],
            [0.65, 0.65],
            [0.75, 0.75],
            [1.0, 1.0],
        ])
    }
}

/// Tous les réglages de l'étirement, tels qu'ils sont enregistrés dans la recette.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GhsParams {
    /// Courbe douce du ciel après GHS. Absente des anciennes recettes : rendu inchangé.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sky: Option<SkyBrightness>,
    /// Faux : chaque couleur a ses propres réglages (bi-bande). Vrai : la même courbe pour tous.
    pub linked: bool,
    pub b: f64,
    pub lp: f64,
    pub hp: f64,
    /// Un réglage par canal ; courbe commune en mode lié, points noirs parfois distincts.
    pub channels: Vec<ChannelSettings>,
    /// Passages supplémentaires (rarement nécessaires).
    #[serde(default)]
    pub extra: Vec<Pass>,
    /// Fond de ciel visé après l'étirement (pour mémoire, et pour la console).
    #[serde(default)]
    pub target: f64,
}

impl GhsParams {
    /// La fonction complète d'un canal : point noir, premier passage, passages supplémentaires.
    pub fn channel_fn(&self, c: usize) -> impl Fn(f64) -> f64 + Sync + use<> {
        let s = self.channels[c.min(self.channels.len() - 1)];
        let first = GhsCurve::new(s.stretch, self.b, s.sp, self.lp, self.hp);
        let extra: Vec<GhsCurve> = self
            .extra
            .iter()
            .map(|p| GhsCurve::new(p.stretch, p.b, p.sp, 0.0, 1.0))
            .collect();
        let black = s.black.clamp(0.0, 0.99);
        let sky = self
            .sky
            .filter(|s| (s.reference - s.level).abs() > 1e-9)
            .map(SkyBrightness::table);
        move |x: f64| {
            let x = ((x - black) / (1.0 - black)).clamp(0.0, 1.0);
            let value = extra.iter().fold(first.apply(x), |v, p| p.apply(v));
            sky.as_ref()
                .map_or(value, |table| crate::color_boost::lookup(table, value as f32) as f64)
        }
    }

    pub fn from_params(p: &Params, channels: usize) -> Result<Self, ProcessError> {
        let g: Self = serde_json::from_value(p.clone()).map_err(|e| ProcessError::BadParams(e.to_string().into()))?;
        if g.channels.is_empty() || (g.channels.len() != channels && g.channels.len() != 1) {
            return Err(ProcessError::BadParams(
                UiMessage::new(
                    "error.stretch.channelCount",
                    format!(
                        "Réglages de canal reçus {} · canaux de l’image {channels}",
                        g.channels.len()
                    ),
                )
                .arg("settings", g.channels.len())
                .arg("channels", channels),
            ));
        }
        let ok = |v: f64, lo: f64, hi: f64| v.is_finite() && (lo..=hi).contains(&v);
        let channels_ok = g
            .channels
            .iter()
            .all(|c| ok(c.black, 0.0, 0.99) && ok(c.sp, 0.0, 1.0) && ok(c.stretch, 0.0, 30.0));
        if !(channels_ok
            && g.extra
                .iter()
                .all(|p| ok(p.stretch, 0.0, 30.0) && ok(p.b, -5.0, 20.0) && ok(p.sp, 0.0, 1.0))
            && ok(g.b, -5.0, 20.0)
            && ok(g.lp, 0.0, 1.0)
            && ok(g.hp, 0.0, 1.0)
            && g.sky
                .is_none_or(|s| ok(s.reference, 0.005, 0.4) && ok(s.level, 0.005, 0.30)))
        {
            return Err(ProcessError::BadParams(hp_core::UiMessage::new(
                "error.stretch.invalidGhs",
                "réglage GHS hors limites",
            )));
        }
        Ok(g)
    }
}

/// Réglages de départ selon le type d'objet.
struct Style {
    /// Cible de la médiane mesurée après point noir, avant ajustement de luminosité du ciel.
    target: f64,
    b: f64,
    hp: f64,
    /// SP = médiane − `sp_sigma` × dispersion estimée.
    sp_sigma: f64,
}

fn style(kind: ObjectKind) -> Style {
    match kind {
        // Galaxie : étirement concentré (b élevé) et cœur protégé (HP).
        ObjectKind::Galaxy => Style {
            target: 0.18,
            b: 10.0,
            hp: 0.9,
            sp_sigma: 0.5,
        },
        // Nébuleuse : on va chercher les zones faibles, un peu plus près du fond.
        ObjectKind::Nebula => Style {
            target: 0.22,
            b: 6.0,
            hp: 1.0,
            sp_sigma: 1.0,
        },
        // Amas : étirement plus doux, étoiles fines.
        ObjectKind::Cluster => Style {
            target: 0.15,
            b: 12.0,
            hp: 0.95,
            sp_sigma: 0.5,
        },
        ObjectKind::Unknown => Style {
            target: 0.20,
            b: 8.0,
            hp: 1.0,
            sp_sigma: 0.5,
        },
    }
}

/// Fond (médiane) et bruit (écart absolu médian ramené à un écart-type) d'un échantillon.
fn background(mut v: Vec<f32>) -> (f64, f64) {
    let m = median_in_place(&mut v);
    let mut dev: Vec<f32> = v.iter().map(|x| (x - m).abs()).collect();
    (m as f64, 1.4826 * median_in_place(&mut dev) as f64)
}

/// Prend environ 500 000 pixels d'un canal, régulièrement répartis.
fn sample(plane: &[f32]) -> Vec<f32> {
    let stride = plane.len().div_ceil(500_000).max(1);
    plane.iter().step_by(stride).copied().collect()
}

/// Cherche la force qui amène `x` (le fond, après point noir) à `target`, par dichotomie.
/// La courbe monte toujours : le fond après étirement vaut exactement `courbe(fond avant)`.
fn solve_stretch(x: f64, target: f64, b: f64, sp: f64, lp: f64, hp: f64, max: f64) -> f64 {
    let at = |s: f64| GhsCurve::new(s, b, sp, lp, hp).apply(x);
    if at(max) < target {
        return max;
    }
    let (mut lo, mut hi) = (0.0, max);
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if at(mid) < target { lo = mid } else { hi = mid }
    }
    0.5 * (lo + hi)
}

/// Automatisation HelloPhotons inspirée du tutoriel https://siril.org/fr/tutorials/ghs/ .
/// Cibles par objet, dichotomie sur la médiane mesurée, SP décalé selon le bruit,
/// point noir plafonné au centile 0,1 % et seconde passe éventuelle sont nos choix.
/// Ce calcul ne recherche ni une pente droite de l'histogramme ni l'absence de second pic.
/// Voir docs/REFERENCES-SCIENTIFIQUES.md et docs/lots/LOT-03.md.
pub fn auto_params(img: &Image, ctx: &Context, linked: bool) -> GhsParams {
    let st = style(ctx.object);
    let n = img.channels();
    // Mesures par canal : fond et bruit, et point noir juste sous le fond (2,8 fois le bruit).
    let samples: Vec<Vec<f32>> = (0..n).map(|c| sample(img.plane(c))).collect();
    let bg: Vec<(f64, f64)> = samples.iter().map(|s| background(s.clone())).collect();
    let black_of = |(m, s): (f64, f64)| (m - 2.8 * s).clamp(0.0, 0.99);

    // La médiane peut appartenir à l'objet : limiter la coupe automatique à 0,1 %
    // des valeurs finies. En mode lié, un décalage commun conserve la neutralisation.
    let caps: Vec<f64> = samples
        .iter()
        .zip(&bg)
        .map(|(values, &(_, noise))| {
            // Si le fond est uniforme, placer le noir sur la médiane effacerait
            // tout le plateau. Sinon rester strictement sous le centile, ex æquo inclus.
            if noise == 0. {
                return 0.;
            }
            let mut values: Vec<_> = values.iter().copied().filter(|v| v.is_finite()).collect();
            values.sort_unstable_by(f32::total_cmp);
            values
                .get(values.len() / 1000)
                .copied()
                .unwrap_or(0.0)
                .next_down()
                .max(0.0) as f64
        })
        .collect();
    let settings = |m: f64, s: f64, black: f64| {
        let scale = 1.0 - black;
        let (m, s) = ((m - black) / scale, s / scale);
        let sp = (m - st.sp_sigma * s).clamp(0.0, 1.0);
        // Une courbe qui fixe 0 ne peut pas amener un ciel noir à la cible.
        // Utiliser le même repère pour les deux passes, sinon un canal vide
        // imposerait un second étirement maximal à tous les autres.
        let anchor = m.clamp(hp_core::stats::MIN_AUTO_BACKGROUND as f64, 1.0);
        let stretch = solve_stretch(anchor, st.target, st.b, sp, 0.0, st.hp, MAX_STRETCH);
        (ChannelSettings { black, sp, stretch }, anchor)
    };

    let (channels, after): (Vec<ChannelSettings>, Vec<f64>) = if linked {
        // Même courbe pour tous les canaux. Mais un point noir par canal, choisi pour que les
        // trois fonds arrivent au même niveau : le fond du ciel devient gris neutre au lieu de
        // garder la dominante de la caméra ou de la pollution lumineuse (neutralisation du fond).
        // Écart gardé sous le fond : 2,8 fois le bruit du canal le moins bruité (aucun canal
        // n'est coupé plus que les autres).
        let k = bg.iter().map(|&(_, s)| 2.8 * s).fold(f64::INFINITY, f64::min);
        let mut blacks: Vec<f64> = bg.iter().map(|&(m, _)| (m - k).clamp(0.0, 0.99)).collect();
        let shift = blacks
            .iter()
            .zip(&caps)
            .map(|(b, cap)| (b - cap).max(0.0))
            .fold(0.0, f64::max);
        blacks.iter_mut().for_each(|b| *b = (*b - shift).max(0.0));
        let lum: Vec<f32> = (0..samples[0].len())
            .map(|i| {
                let sum: f64 = samples
                    .iter()
                    .zip(&blacks)
                    .map(|(s, &bl)| ((s[i] as f64 - bl) / (1.0 - bl)).max(0.0))
                    .sum();
                (sum / n as f64) as f32
            })
            .collect();
        let (m, s) = background(lum);
        let (set, m) = settings(m, s, 0.0);
        let after = GhsCurve::new(set.stretch, st.b, set.sp, 0.0, st.hp).apply(m);
        let channels = blacks.iter().map(|&black| ChannelSettings { black, ..set }).collect();
        (channels, vec![after; n])
    } else {
        bg.iter()
            .zip(&caps)
            .map(|(&(m, s), &cap)| {
                let (set, m) = settings(m, s, black_of((m, s)).min(cap));
                (set, GhsCurve::new(set.stretch, st.b, set.sp, 0.0, st.hp).apply(m))
            })
            .unzip()
    };

    // Second passage si le fond reste nettement sous la cible (rare) : b plus faible, même cible.
    let mut extra = Vec::new();
    let reached = after.iter().copied().fold(f64::INFINITY, f64::min);
    if reached < 0.8 * st.target {
        let b = 2.0;
        let sp = reached * 0.8;
        extra.push(Pass {
            stretch: solve_stretch(reached, st.target, b, sp, 0.0, 1.0, MAX_STRETCH),
            b,
            sp,
        });
    }
    let mut result = GhsParams {
        sky: None,
        linked,
        b: st.b,
        lp: 0.0,
        hp: st.hp,
        channels,
        extra,
        target: st.target,
    };
    result.sky = measure_sky(img, &result).map(|reference| SkyBrightness {
        reference,
        level: reference.min(match ctx.object {
            ObjectKind::Cluster => 0.10,
            ObjectKind::Galaxy => 0.12,
            _ => 0.14,
        }),
    });
    result
}

/// Zones valides, peu texturées, entre les 20e et 40e centiles de luminosité.
/// Écarter les cases les plus sombres limite l'influence des bordures de mosaïque.
/// Il s'agit d'une estimation : une nébuleuse couvrant tout le champ reste ambiguë.
fn measure_sky(img: &Image, params: &GhsParams) -> Option<f64> {
    let mut boxes = hp_analyze::sky::sample(img, None, &[], &[], &Job::new()).ok()?;
    boxes.retain(|b| b.accepted);
    if boxes.len() < 12 {
        return None;
    }
    let light = |b: &hp_analyze::sky::SkySample| b.levels.iter().sum::<f32>() / b.levels.len() as f32;
    boxes.sort_by(|a, b| light(a).total_cmp(&light(b)));
    let functions: Vec<_> = (0..img.channels()).map(|c| params.channel_fn(c)).collect();
    let levels: Vec<f32> = boxes[boxes.len() / 5..(boxes.len() * 2 / 5).max(boxes.len() / 5 + 1)]
        .iter()
        .map(|b| {
            b.levels
                .iter()
                .enumerate()
                .map(|(c, &v)| functions[c](v as f64))
                .sum::<f64>() as f32
                / img.channels() as f32
        })
        .collect();
    let reference = background(levels).0;
    (0.005..=0.4).contains(&reference).then_some(reference)
}

/// Référence de la courbe du ciel, mesurée sans appliquer cette courbe elle-même.
pub fn sky_reference(img: &Image, params: &Params) -> Option<f64> {
    let mut settings = GhsParams::from_params(params, img.channels()).ok()?;
    if let Some(sky) = settings.sky {
        return Some(sky.reference);
    }
    settings.sky = None;
    measure_sky(img, &settings)
}

pub struct Ghs;

impl Process for Ghs {
    fn id(&self) -> &'static str {
        "stretch.ghs"
    }

    fn done_label(&self) -> &'static str {
        "Image étirée (GHS)"
    }

    fn advise(&self, img: &Image, ctx: &Context) -> Advice {
        if ctx.stretched {
            return Advice::localized(
                Level::Available,
                hp_core::UiMessage::new("advice.stretch.applied.title", "Étirement appliqué"),
                hp_core::UiMessage::new(
                    "advice.stretch.applied.sentence",
                    "L’image est étirée et prête pour les étapes de finition.",
                ),
            );
        }
        let stats = ChannelStats::measure(img, 16);
        let bg = stats.iter().map(|s| s.median).fold(0.0, f32::max);
        if bg > STRETCHED_BACKGROUND {
            Advice::localized(
                Level::Available,
                hp_core::UiMessage::new("advice.stretch.alreadyBright.title", "Image déjà éclaircie"),
                hp_core::UiMessage::new(
                    "advice.stretch.alreadyBright.sentence",
                    "Le fond est déjà visible. Tu peux appliquer l’étirement proposé ou passer l’étape.",
                ),
            )
        } else {
            let sentence = match ctx.object {
                ObjectKind::Galaxy => UiMessage::new(
                    "advice.stretch.linear.galaxy",
                    "En réalité, ton image est presque noire : jusqu'ici, tu voyais une prévisualisation éclaircie. L'étirement va vraiment l'éclaircir. Sur une galaxie, surveille le cœur : il ne doit pas devenir tout blanc.",
                ),
                ObjectKind::Nebula => UiMessage::new(
                    "advice.stretch.linear.nebula",
                    "En réalité, ton image est presque noire : jusqu'ici, tu voyais une prévisualisation éclaircie. L'étirement va vraiment l'éclaircir. Sur une nébuleuse, cherche les zones faibles autour des parties brillantes.",
                ),
                ObjectKind::Cluster => UiMessage::new(
                    "advice.stretch.linear.cluster",
                    "En réalité, ton image est presque noire : jusqu'ici, tu voyais une prévisualisation éclaircie. L'étirement va vraiment l'éclaircir. Sur un amas, les étoiles doivent rester fines et colorées.",
                ),
                ObjectKind::Unknown => UiMessage::new(
                    "advice.stretch.linear.generic",
                    "En réalité, ton image est presque noire : jusqu'ici, tu voyais une prévisualisation éclaircie. L'étirement va vraiment l'éclaircir.",
                ),
            };
            Advice::localized(
                Level::Recommended,
                UiMessage::new("advice.stretch.linear.title", "Image encore linéaire"),
                sentence,
            )
        }
    }

    fn default_params(&self, img: &Image, ctx: &Context) -> Params {
        let linked = !ctx.narrowband || img.channels() == 1;
        serde_json::to_value(auto_params(img, ctx, linked)).unwrap_or_default()
    }

    fn run(&self, img: &Image, params: &Params, job: &Job) -> Result<Image, ProcessError> {
        let g = GhsParams::from_params(params, img.channels())?;
        job.step(0.0)?;
        let mut out = img.clone();
        let w = img.width();
        let rows = img.height() * img.channels();
        let done = AtomicUsize::new(0);
        // Calcul en parallèle, par bandes de 64 lignes. Chaque bande signale sa progression.
        for c in 0..img.channels() {
            let f = g.channel_fn(c);
            out.plane_mut(c).par_chunks_mut(w * 64).try_for_each(|band| {
                for v in band.iter_mut() {
                    *v = f(*v as f64) as f32;
                }
                let lines = band.len() / w;
                let n = done.fetch_add(lines, Ordering::Relaxed) + lines;
                job.step(n as f32 / rows as f32)
            })?;
        }
        Ok(out)
    }

    fn curves(&self, img: &Image, params: &Params) -> Result<Option<Vec<Vec<f32>>>, ProcessError> {
        let g = GhsParams::from_params(params, img.channels())?;
        let last = (CURVE_SAMPLES - 1) as f64;
        Ok(Some(
            (0..img.channels())
                .map(|c| {
                    let f = g.channel_fn(c);
                    (0..CURVE_SAMPLES)
                        .into_par_iter()
                        .map(|i| f(i as f64 / last) as f32)
                        .collect()
                })
                .collect(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn every(c: &GhsCurve) -> Vec<f64> {
        (0..=1000).map(|i| c.apply(i as f64 / 1000.0)).collect()
    }

    #[test]
    fn la_courbe_va_de_0_a_1_et_monte_toujours() {
        for b in [-1.0, -2.0, -0.5, 0.0, 1.0, 3.0, 10.0] {
            let c = GhsCurve::new(5.0, b, 0.02, 0.0, 1.0);
            let v = every(&c);
            assert!(v[0].abs() < 1e-9, "b={b} : {}", v[0]);
            assert!((v[1000] - 1.0).abs() < 1e-9, "b={b} : {}", v[1000]);
            assert!(v.windows(2).all(|w| w[1] >= w[0] - 1e-12), "b={b} : la courbe descend");
        }
    }

    #[test]
    fn la_pente_est_la_plus_forte_en_sp() {
        let c = GhsCurve::new(6.0, 4.0, 0.3, 0.0, 1.0);
        let slope = |x: f64| (c.apply(x + 1e-5) - c.apply(x - 1e-5)) / 2e-5;
        let at_sp = slope(0.3);
        for x in [0.05, 0.2, 0.28, 0.32, 0.4, 0.8] {
            assert!(slope(x) < at_sp, "pente en {x} ≥ pente en SP");
        }
    }

    #[test]
    fn symetrie_autour_de_sp() {
        // T2(x) = −T(SP − x) : la courbe est symétrique (rotation de 180°) autour de SP.
        let c = GhsCurve::new(4.0, 2.0, 0.5, 0.0, 1.0);
        let mid = c.apply(0.5);
        for d in [0.05, 0.1, 0.3] {
            let (up, down) = (c.apply(0.5 + d) - mid, mid - c.apply(0.5 - d));
            assert!((up - down).abs() < 1e-9, "écart {d} : {up} ≠ {down}");
        }
    }

    #[test]
    fn lp_et_hp_donnent_des_droites() {
        let c = GhsCurve::new(5.0, 3.0, 0.3, 0.1, 0.7);
        // Trois points alignés sous LP, et au-dessus de HP.
        for (a, m, z) in [(0.0, 0.05, 0.1), (0.7, 0.85, 1.0)] {
            let (ya, ym, yz) = (c.apply(a), c.apply(m), c.apply(z - 1e-12));
            assert!(((ya + yz) / 2.0 - ym).abs() < 1e-6, "pas une droite entre {a} et {z}");
        }
        // Raccord sans saut en LP et en HP.
        for x in [0.1, 0.7] {
            assert!((c.apply(x - 1e-9) - c.apply(x + 1e-9)).abs() < 1e-6);
        }
    }

    #[test]
    fn formes_de_base() {
        // b = 0 : exponentielle ; b = −1 : logarithme ; b = 1 : harmonique. Comparées aux formules écrites à la main.
        let d: f64 = 3.0;
        let s = (d + 1.0).ln();
        let x = 0.4;
        let exp = GhsCurve::new(s, 0.0, 0.0, 0.0, 1.0);
        assert!((exp.apply(x) - (1.0 - (-d * x).exp()) / (1.0 - (-d).exp())).abs() < 1e-12);
        let log = GhsCurve::new(s, -1.0, 0.0, 0.0, 1.0);
        assert!((log.apply(x) - (1.0 + d * x).ln() / (1.0 + d).ln()).abs() < 1e-12);
        let harm = GhsCurve::new(s, 1.0, 0.0, 0.0, 1.0);
        let h = |x: f64| 1.0 - 1.0 / (1.0 + d * x);
        assert!((harm.apply(x) - h(x) / h(1.0)).abs() < 1e-12);
        // D = 0 : rien ne change.
        assert_eq!(GhsCurve::new(0.0, 5.0, 0.1, 0.0, 1.0).apply(0.37), 0.37);
    }

    fn galaxy(w: usize, h: usize) -> Image {
        genfits::generate(w, h)
    }

    /// Fond de l'image (médiane de la luminance).
    fn lum_background(img: &Image) -> f64 {
        let n = img.channels();
        let lum: Vec<f32> = (0..img.width() * img.height())
            .map(|i| (0..n).map(|c| img.plane(c)[i]).sum::<f32>() / n as f32)
            .collect();
        background(lum).0
    }

    #[test]
    fn very_dark_sky_keeps_a_gradient_instead_of_two_levels() {
        for sky in [-0.01, 0., 1e-8, 0.02, 1.1] {
            let mut image = Image::black(100, 100, 1).unwrap();
            image.data_mut().fill(sky);
            image.data_mut()[..7].copy_from_slice(&[0., 1e-5, 1e-4, 1e-3, 0.01, 0.1, 0.5]);
            for linked in [true, false] {
                let p = auto_params(&image, &Context::default(), linked);
                let out = Ghs
                    .run(&image, &serde_json::to_value(&p).unwrap(), &Job::new())
                    .unwrap();
                let levels = &out.data()[..7];
                assert_eq!(levels[0], 0.);
                assert!(levels.windows(2).all(|pair| pair[0] < pair[1]), "{sky} {levels:?}");
                assert!(levels[3] < 0.9, "{sky} {levels:?}");
                if sky > 0. {
                    assert!(out.data()[7] > 0.);
                }
            }
        }
    }

    #[test]
    fn empty_channel_does_not_whiten_the_other_channels() {
        let mut image = Image::black(100, 100, 3).unwrap();
        image.plane_mut(1).fill(0.02);
        image.plane_mut(2).fill(0.04);
        let p = auto_params(&image, &Context::default(), false);
        assert!(p.extra.is_empty());
        for c in 1..3 {
            assert!((p.channel_fn(c)(image.plane(c)[0] as f64) - p.target).abs() < 1e-6);
        }
    }

    #[test]
    fn reglage_automatique_amene_le_fond_vers_la_cible() {
        let img = galaxy(600, 400);
        for kind in [
            ObjectKind::Galaxy,
            ObjectKind::Nebula,
            ObjectKind::Cluster,
            ObjectKind::Unknown,
        ] {
            let ctx = Context {
                object: kind,
                ..Context::default()
            };
            let p = Ghs.default_params(&img, &ctx);
            let g: GhsParams = serde_json::from_value(p.clone()).unwrap();
            assert!(g.linked && g.extra.is_empty(), "{kind:?} : {g:?}");
            let out = Ghs.run(&img, &p, &Job::new()).unwrap();
            let bg = measure_sky(&img, &g).unwrap_or_else(|| lum_background(&out));
            assert!(
                (bg - g.sky.map_or(g.target, |s| s.level)).abs() < 0.03,
                "{kind:?} : fond à {bg}, cible {}",
                g.target
            );
        }
    }

    #[test]
    fn histogramme_apres_etirement() {
        // Contrôle a posteriori sur ces synthèses : sommet, pente et second pic.
        // Ces mesures ne pilotent pas auto_params et ne garantissent pas la forme sur tout champ.
        for (name, img) in [
            ("galaxie", galaxy(900, 600)),
            (
                "bi-bande",
                genfits::generate_variant(900, 600, genfits::Variant::BiBand),
            ),
            ("mono", genfits::generate_variant(900, 600, genfits::Variant::Mono)),
        ] {
            let ctx = Context {
                narrowband: name == "bi-bande",
                ..Context::default()
            };
            let out = Ghs.run(&img, &Ghs.default_params(&img, &ctx), &Job::new()).unwrap();
            let n = out.channels();
            let lum = (0..out.width() * out.height()).map(|i| (0..n).map(|c| out.plane(c)[i]).sum::<f32>() / n as f32);
            let s = hp_analyze::shape(&hp_analyze::histogram(lum, 256));
            eprintln!("{name} : {s:?}");
            assert!((0.07..=0.26).contains(&s.peak), "{name} : {s:?}");
            assert!(!s.second_peak, "{name} : {s:?}");
            assert!(s.straightness > 0.85, "{name} : {s:?}");
        }
    }

    #[test]
    fn sp_juste_a_gauche_du_sommet_et_point_noir_sous_le_fond() {
        let img = galaxy(600, 400);
        let g = auto_params(&img, &Context::default(), true);
        let (m, s) = background(sample(img.plane(1)));
        let c = g.channels[0];
        assert!(c.black < m - 2.0 * s, "point noir {} trop haut (fond {m})", c.black);
        let m_after = (m - c.black) / (1.0 - c.black);
        assert!(
            c.sp < m_after && c.sp > 0.0,
            "SP {} pas à gauche du sommet {m_after}",
            c.sp
        );
    }

    /// Image de test avec une dominante bleue sur le fond (pollution lumineuse, capteur).
    fn galaxy_with_cast(w: usize, h: usize) -> Image {
        let mut img = galaxy(w, h);
        for (c, offset) in [(0, 0.0), (1, 0.004), (2, 0.012)] {
            img.plane_mut(c).iter_mut().for_each(|v| *v = (*v + offset).min(1.0));
        }
        img
    }

    #[test]
    fn canaux_lies_le_fond_devient_neutre() {
        let img = galaxy_with_cast(400, 300);
        let p = Ghs.default_params(&img, &Context::default());
        let out = Ghs.run(&img, &p, &Job::new()).unwrap();
        let fonds: Vec<f64> = (0..3).map(|c| background(out.plane(c).to_vec()).0).collect();
        let ecart = fonds.iter().cloned().fold(f64::MIN, f64::max) - fonds.iter().cloned().fold(f64::MAX, f64::min);
        assert!(ecart < 0.01, "fonds après étirement : {fonds:?}");
    }

    #[test]
    fn canaux_lies_meme_courbe_au_dessus_du_fond() {
        // Même courbe pour tous les canaux : un pixel plus rouge que bleu (au-dessus de son
        // fond) le reste après l'étirement.
        let img = galaxy_with_cast(300, 200);
        let g: GhsParams = serde_json::from_value(Ghs.default_params(&img, &Context::default())).unwrap();
        let (c0, c2) = (g.channels[0], g.channels[2]);
        assert_eq!((c0.sp, c0.stretch), (c2.sp, c2.stretch));
        let out = Ghs.run(&img, &serde_json::to_value(&g).unwrap(), &Job::new()).unwrap();
        let (r, b) = (img.plane(0), img.plane(2));
        let (r2, b2) = (out.plane(0), out.plane(2));
        let lin = |v: f32, bl: f64| ((v as f64 - bl) / (1.0 - bl)).clamp(0.0, 1.0);
        let same = (0..r.len())
            .filter(|&i| {
                let (x, y) = (lin(r[i], c0.black), lin(b[i], c2.black));
                (x - y).abs() < 1e-6 || (x > y) == (r2[i] >= b2[i])
            })
            .count();
        assert_eq!(same, r.len());
    }

    #[test]
    fn bi_bande_canaux_separes() {
        let img = genfits::generate_variant(400, 300, genfits::Variant::BiBand);
        let ctx = Context {
            narrowband: true,
            ..Context::default()
        };
        let mut g: GhsParams = serde_json::from_value(Ghs.default_params(&img, &ctx)).unwrap();
        let measured = measure_sky(&img, &g).unwrap();
        assert!((measured - g.sky.unwrap().level).abs() < 0.01);
        g.sky = None;
        assert!(!g.linked);
        assert_eq!(g.channels.len(), 3);
        let out = Ghs.run(&img, &serde_json::to_value(&g).unwrap(), &Job::new()).unwrap();
        // Chaque canal amené près de la cible.
        for c in 0..3 {
            let (m, _) = background(out.plane(c).to_vec());
            assert!(
                (m - g.sky.map_or(g.target, |s| s.level)).abs() < 0.04,
                "canal {c} : {m}"
            );
        }
    }

    #[test]
    fn mono_et_reglages_invalides() {
        let img = genfits::generate_variant(200, 100, genfits::Variant::Mono);
        let p = Ghs.default_params(&img, &Context::default());
        assert!(Ghs.run(&img, &p, &Job::new()).is_ok());
        let mut bad: GhsParams = serde_json::from_value(p).unwrap();
        bad.b = 99.0;
        assert!(
            Ghs.run(&img, &serde_json::to_value(&bad).unwrap(), &Job::new())
                .is_err()
        );
        assert!(
            Ghs.run(&img, &serde_json::json!({ "target": 0.25 }), &Job::new())
                .is_err()
        );
    }

    #[test]
    fn la_courbe_d_apercu_suit_le_calcul() {
        let img = galaxy(200, 100);
        let p = Ghs.default_params(&img, &Context::default());
        let curves = Ghs.curves(&img, &p).unwrap().unwrap();
        assert_eq!(curves.len(), 3);
        assert_eq!(curves[0].len(), CURVE_SAMPLES);
        let out = Ghs.run(&img, &p, &Job::new()).unwrap();
        let x = img.plane(1)[1234];
        let i = (x * (CURVE_SAMPLES - 1) as f32).round() as usize;
        assert!((curves[1][i] - out.plane(1)[1234]).abs() < 0.02);
    }

    #[test]
    fn sky_curve_preserves_order_black_and_highlights() {
        for reference in [0.005, 0.05, 0.14, 0.22, 0.4] {
            for level in [0.005, 0.10, 0.14, 0.30] {
                let table = SkyBrightness { reference, level }.table();
                assert_eq!(table[0], 0.0);
                assert_eq!(*table.last().unwrap(), 1.0);
                assert!(table[1..].iter().all(|v| *v > 0.0));
                assert!(table.windows(2).all(|p| p[1] >= p[0]));
                assert!((crate::color_boost::lookup(&table, reference as f32) - level as f32).abs() < 0.0002);
                for value in [0.75, 0.82, 0.95, 1.0] {
                    assert!((crate::color_boost::lookup(&table, value) - value).abs() < 1e-6);
                }
            }
        }
        let table = SkyBrightness {
            reference: 0.22,
            level: 0.14,
        }
        .table();
        let at = |v| crate::color_boost::lookup(&table, v);
        assert!(at(0.23) - at(0.22) > 0.006, "Le filament faible perd trop de contraste");
    }

    #[test]
    fn legacy_recipes_are_exact_and_sky_does_not_add_clipping() {
        let img = galaxy(240, 160);
        let mut settings = auto_params(&img, &Context::default(), true);
        settings.sky = None;
        let legacy = serde_json::to_value(&settings).unwrap();
        assert!(legacy.get("sky").is_none());
        let decoded = GhsParams::from_params(&legacy, img.channels()).unwrap();
        let f = decoded.channel_fn(0);
        let c = settings.channels[0];
        let curve = GhsCurve::new(c.stretch, settings.b, c.sp, settings.lp, settings.hp);
        for value in [0.0, 0.003, 0.01, 0.1, 0.8, 1.0] {
            assert_eq!(
                f(value),
                curve.apply(((value - c.black) / (1.0 - c.black)).clamp(0.0, 1.0))
            );
        }
        let before = Ghs.run(&img, &legacy, &Job::new()).unwrap();
        settings.sky = Some(SkyBrightness {
            reference: 0.20,
            level: 0.10,
        });
        let params = serde_json::to_value(&settings).unwrap();
        let out = Ghs.run(&img, &params, &Job::new()).unwrap();
        let curves = Ghs.curves(&img, &params).unwrap().unwrap();
        let index = 1234;
        for (c, curve) in curves.iter().enumerate().take(img.channels()) {
            assert_eq!(
                before.plane(c).iter().filter(|v| **v == 0.0).count(),
                out.plane(c).iter().filter(|v| **v == 0.0).count()
            );
            let value = img.plane(c)[index];
            let lut = (value * (CURVE_SAMPLES - 1) as f32).round() as usize;
            assert!((curve[lut] - out.plane(c)[index]).abs() < 0.02);
        }
        assert_eq!(GhsParams::from_params(&params, img.channels()).unwrap(), settings);
        for bad in [
            serde_json::json!({"reference":0.0,"level":0.14}),
            serde_json::json!({"reference":0.2,"level":0.0}),
            serde_json::json!({"reference":0.5,"level":0.1}),
        ] {
            let mut params = params.clone();
            params["sky"] = bad;
            assert!(Ghs.run(&img, &params, &Job::new()).is_err());
        }
    }

    #[test]
    fn sky_measurement_excludes_borders_stars_and_large_nebula() {
        let (w, h) = (400, 300);
        let values = (0..w * h)
            .map(|i| {
                let (x, y) = (i % w, i / w);
                if x < 4 || y < 4 || x >= w - 4 || y >= h - 4 {
                    return 0.0;
                }
                if i % 59 == 0 {
                    return 0.8;
                }
                let base = if x < w * 2 / 5 { 0.10 } else { 0.24 };
                base + ((i * 37 % 31) as f32 - 15.0) * 0.0001
            })
            .collect();
        let image = Image::from_planes(w, h, 1, values).unwrap();
        let settings = GhsParams {
            sky: None,
            linked: true,
            b: 0.0,
            lp: 0.0,
            hp: 1.0,
            channels: vec![ChannelSettings {
                black: 0.0,
                sp: 0.0,
                stretch: 0.0,
            }],
            extra: vec![],
            target: 0.2,
        };
        let sky = measure_sky(&image, &settings).unwrap();
        assert!((sky - 0.10).abs() < 0.003, "Fond mesuré {sky}");
        assert!(
            lum_background(&image) > 0.23,
            "La médiane globale doit bien viser l'objet dans ce test"
        );
        let params = auto_params(&image, &Context::default(), false);
        assert_eq!(
            params.channels[0].black, 0.0,
            "Les bordures invalides ne doivent pas relever le noir"
        );
    }

    #[test]
    fn annulation() {
        let img = galaxy(100, 100);
        let p = Ghs.default_params(&img, &Context::default());
        let job = Job::new();
        job.cancel();
        assert!(matches!(Ghs.run(&img, &p, &job), Err(ProcessError::Cancelled)));
    }

    #[test]
    fn la_phrase_s_adapte_au_type_d_objet() {
        let img = galaxy(64, 64);
        let ctx = Context {
            object: ObjectKind::Galaxy,
            ..Context::default()
        };
        assert!(Ghs.advise(&img, &ctx).sentence.contains("galaxie"));
        let none = Ghs.advise(&img, &Context::default()).sentence;
        assert!(!none.contains("galaxie") && !none.contains("nébuleuse"));
    }

    #[test]
    fn image_deja_etiree() {
        let img = galaxy(300, 200);
        let ctx = Context::default();
        assert_eq!(Ghs.advise(&img, &ctx).level, Level::Recommended);
        let out = Ghs.run(&img, &Ghs.default_params(&img, &ctx), &Job::new()).unwrap();
        assert_eq!(Ghs.advise(&out, &ctx).level, Level::Available);
    }
}
