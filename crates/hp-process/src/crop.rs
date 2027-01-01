//! Étape 2 · recadrer : couper les bords abîmés par l'empilement, tourner, retourner.
//!
//! Le cadre proposé vient de [`hp_analyze::edges::detect`]. L'utilisateur peut le changer
//! (poignées sur l'image, format imposé) : le traitement reçoit le cadre final dans ses réglages.
//! Le recadrage, la rotation par quarts de tour et le miroir recopient des pixels :
//! aucune valeur n'est recalculée, l'image reste exacte.
//!
//! Parallèle PHP : `imagecrop()`, puis `imagerotate()` par 90° et `imageflip()` de GD.

use hp_core::UiMessage;
use std::sync::Mutex;

use hp_analyze::{Edges, Frame, Reason, SideCut, edges};
use hp_core::{Advice, Context, Image, Job, Level, Params, Process, ProcessError};
use serde::{Deserialize, Serialize};

/// Au-delà de 0,5 % de l'image abîmée, l'étape est recommandée.
const RECOMMEND_PCT: f32 = 0.5;

/// Les réglages du recadrage.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CropParams {
    /// Le cadre gardé, en pixels de l'image de départ.
    pub frame: Frame,
    /// Le cadre trouvé automatiquement (pour « Revenir au cadre automatique »).
    pub auto: Frame,
    /// Format imposé : "free", "3:2", "4:3", "16:9" ou "1:1". L'interface calcule le cadre.
    pub ratio: String,
    /// Rotation après recadrage, dans le sens des aiguilles d'une montre : 0, 90, 180 ou 270.
    pub rotate: u16,
    /// Miroir gauche-droite, après la rotation.
    pub mirror: bool,
    /// Pour l'affichage : ce qui est coupé de chaque côté et pourquoi (ignoré par le calcul).
    #[serde(default, skip_deserializing)]
    pub sides: Vec<SideCut>,
}

impl CropParams {
    pub fn from_params(p: &Params) -> Result<Self, ProcessError> {
        serde_json::from_value(p.clone()).map_err(|e| ProcessError::BadParams(e.to_string().into()))
    }
}

/// Le traitement de l'étape 2.
#[derive(Default)]
pub struct Crop {
    /// La détection prend quelques dizaines de millisecondes : on la garde pour la même image.
    cache: Mutex<Option<(Key, Edges)>>,
}

/// Ce qui identifie une image pour le cache : son adresse, sa taille et quelques valeurs.
#[derive(Clone, Copy, PartialEq)]
struct Key {
    ptr: usize,
    width: usize,
    height: usize,
    probe: [u32; 4],
}

impl Key {
    fn of(img: &Image) -> Self {
        let d = img.data();
        let at = |k: usize| d.get(k * d.len() / 4).map_or(0, |v| v.to_bits());
        Self {
            ptr: d.as_ptr() as usize,
            width: img.width(),
            height: img.height(),
            probe: [at(0), at(1), at(2), at(3)],
        }
    }
}

impl Crop {
    /// Les bords abîmés de cette image (calculés une seule fois par image).
    pub fn edges(&self, img: &Image) -> Edges {
        let key = Key::of(img);
        let mut cache = self.cache.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((k, e)) = cache.as_ref()
            && *k == key
        {
            return e.clone();
        }
        let e = edges::detect(img);
        *cache = Some((key, e.clone()));
        e
    }
}

/// « en haut et à gauche » : les côtés où l'on coupe le plus.
fn sides(e: &Edges) -> Vec<UiMessage> {
    let all = [
        (e.top, UiMessage::new("advice.crop.side.top", "en haut")),
        (e.bottom, UiMessage::new("advice.crop.side.bottom", "en bas")),
        (e.left, UiMessage::new("advice.crop.side.left", "à gauche")),
        (e.right, UiMessage::new("advice.crop.side.right", "à droite")),
    ];
    let max = all.iter().map(|(lines, _)| *lines).max().unwrap_or(0);
    let mut main: Vec<_> = all
        .into_iter()
        .filter(|(lines, _)| *lines > 0 && 2 * *lines >= max)
        .collect();
    main.sort_by_key(|(lines, _)| std::cmp::Reverse(*lines));
    main.into_iter().map(|(_, label)| label).collect()
}

fn sides_fr(sides: &[UiMessage]) -> String {
    let names = sides.iter().map(ToString::to_string).collect::<Vec<_>>();
    match names.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} et {last}", rest.join(", ")),
    }
}

fn reason(e: &Edges) -> Option<UiMessage> {
    let main = e.sides.iter().max_by_key(|s| s.lines)?;
    Some(match main.reason {
        Reason::Empty => UiMessage::new("advice.crop.reason.empty", "bords vides"),
        Reason::Noisy => UiMessage::new(
            "advice.crop.reason.noisy",
            format!(
                "bruit {} fois celui du centre",
                format!("{:.1}", main.noise_ratio).replace('.', ",")
            ),
        )
        .arg("ratio", (f64::from(main.noise_ratio) * 10.0).round() / 10.0),
        Reason::Dark => UiMessage::new("advice.crop.reason.dark", "marche sombre"),
    })
}

/// « 3 % » ou « 0,4 % », à la française.
fn pct(v: f32) -> String {
    if v >= 10.0 || (v - v.round()).abs() < 0.05 {
        format!("{} %", v.round())
    } else {
        format!("{:.1} %", v).replace('.', ",")
    }
}

impl Process for Crop {
    fn id(&self) -> &'static str {
        "crop"
    }

    fn done_label(&self) -> &'static str {
        "Image recadrée"
    }

    fn history_label(&self, img: &Image, params: &Params) -> String {
        let Ok(p) = CropParams::from_params(params) else {
            return self.done_label().into();
        };
        let (w, h) = if p.rotate % 180 == 90 {
            (p.frame.height, p.frame.width)
        } else {
            (p.frame.width, p.frame.height)
        };
        let cut = 100.0 * (1.0 - (p.frame.width * p.frame.height) as f32 / (img.width() * img.height()) as f32);
        let mut s = format!("Image recadrée : {} × {} px", thousands(w), thousands(h));
        if cut >= 0.05 {
            s += &format!(" ({} coupés)", pct(cut));
        }
        if p.rotate != 0 {
            s += &format!(", tournée de {}°", p.rotate);
        }
        if p.mirror {
            s += ", retournée";
        }
        s
    }

    fn advise(&self, img: &Image, _ctx: &Context) -> Advice {
        let e = self.edges(img);
        let sides = sides(&e);
        let legacy_sides = sides_fr(&sides);
        let percent = if e.cut_pct >= 10.0 || (e.cut_pct - e.cut_pct.round()).abs() < 0.05 {
            e.cut_pct.round()
        } else {
            (e.cut_pct * 10.0).round() / 10.0
        };
        if e.cut_pct > RECOMMEND_PCT {
            let reason = reason(&e);
            Advice::localized(
                Level::Recommended,
                UiMessage::new("advice.crop.detected.title", "Bords abîmés détectés"),
                UiMessage::new(
                    "advice.crop.detected.sentence",
                    format!(
                        "Surtout {legacy_sides} · {} de l'image · {}.",
                        pct(e.cut_pct),
                        reason.as_ref().map(ToString::to_string).unwrap_or_default()
                    ),
                )
                .arg("sides", serde_json::json!(sides))
                .arg("percent", percent)
                .arg(
                    "reason",
                    reason.map_or(serde_json::Value::String(String::new()), |message| {
                        serde_json::json!(message)
                    }),
                ),
            )
        } else if e.cut_pct > 0.0 {
            Advice::localized(
                Level::Available,
                UiMessage::new("advice.crop.minor.title", "Bords presque propres"),
                UiMessage::new(
                    "advice.crop.minor.sentence",
                    format!(
                        "Un liseré {legacy_sides} ({} de l'image). Tu peux le couper ou passer.",
                        pct(e.cut_pct)
                    ),
                )
                .arg("sides", serde_json::json!(sides))
                .arg("percent", percent),
            )
        } else {
            Advice::localized(
                Level::Available,
                hp_core::UiMessage::new("advice.crop.clean.title", "Aucun bord abîmé"),
                hp_core::UiMessage::new(
                    "advice.crop.clean.sentence",
                    "Tu peux passer cette étape, ou recadrer à la main dans les options avancées.",
                ),
            )
        }
    }

    fn default_params(&self, img: &Image, _ctx: &Context) -> Params {
        let e = self.edges(img);
        serde_json::to_value(CropParams {
            frame: e.frame,
            auto: e.frame,
            ratio: "free".into(),
            rotate: 0,
            mirror: false,
            sides: e.sides.clone(),
        })
        .expect("des réglages se convertissent toujours en JSON")
    }

    fn run(&self, img: &Image, params: &Params, job: &Job) -> Result<Image, ProcessError> {
        let p = CropParams::from_params(params)?;
        let f = p.frame;
        if f.width == 0 || f.height == 0 || f.x + f.width > img.width() || f.y + f.height > img.height() {
            return Err(ProcessError::BadParams(
                UiMessage::new(
                    "error.crop.bounds",
                    format!("le cadre {f:?} sort de l'image ({} × {})", img.width(), img.height()),
                )
                .arg("width", img.width())
                .arg("height", img.height())
                .detail(format!("{f:?}")),
            ));
        }
        if !matches!(p.rotate, 0 | 90 | 180 | 270) {
            return Err(ProcessError::BadParams(
                UiMessage::new(
                    "error.crop.rotation",
                    format!("rotation de {}° : 0, 90, 180 ou 270 seulement", p.rotate),
                )
                .arg("degrees", p.rotate),
            ));
        }
        job.step(0.0)?;
        let out = transform(img, f, p.rotate, p.mirror);
        job.step(1.0)?;
        Ok(out)
    }
}

/// « 6052 » → « 6 052 ».
fn thousands(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push('\u{202f}');
        }
        out.push(ch);
    }
    out
}

/// Recadre, tourne puis retourne. Pour chaque pixel de l'image finale, on cherche d'où il vient
/// dans le cadre : c'est plus simple que l'inverse, et chaque pixel n'est écrit qu'une fois.
pub fn transform(img: &Image, f: Frame, rotate: u16, mirror: bool) -> Image {
    let (fw, fh) = (f.width, f.height);
    let (ow, oh) = if rotate % 180 == 90 { (fh, fw) } else { (fw, fh) };
    let w = img.width();
    let mut data = Vec::with_capacity(ow * oh * img.channels());
    for c in 0..img.channels() {
        let plane = img.plane(c);
        for y in 0..oh {
            for x in 0..ow {
                // Le miroir s'applique en dernier : on le défait en premier.
                let x = if mirror { ow - 1 - x } else { x };
                // Position (u, v) dans le cadre avant rotation.
                let (u, v) = match rotate {
                    90 => (y, fh - 1 - x),
                    180 => (fw - 1 - x, fh - 1 - y),
                    270 => (fw - 1 - y, x),
                    _ => (x, y),
                };
                data.push(plane[(f.y + v) * w + f.x + u]);
            }
        }
    }
    Image::from_planes(ow, oh, img.channels(), data).expect("dimensions cohérentes")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Une petite image où chaque pixel vaut son numéro : on voit où il a été déplacé.
    fn numbered(w: usize, h: usize) -> Image {
        Image::from_planes(w, h, 1, (0..w * h).map(|i| i as f32 + 1.0).collect()).unwrap()
    }

    fn full(img: &Image) -> Frame {
        Frame::full(img)
    }

    #[test]
    fn recadrage_exact() {
        let img = numbered(5, 4);
        let out = transform(
            &img,
            Frame {
                x: 1,
                y: 1,
                width: 3,
                height: 2,
            },
            0,
            false,
        );
        assert_eq!((out.width(), out.height()), (3, 2));
        assert_eq!(out.plane(0), &[7.0, 8.0, 9.0, 12.0, 13.0, 14.0]);
    }

    #[test]
    fn quart_de_tour_dans_le_sens_des_aiguilles() {
        // 1 2 3        4 1
        // 4 5 6   →    5 2
        //              6 3
        let img = numbered(3, 2);
        let out = transform(&img, full(&img), 90, false);
        assert_eq!((out.width(), out.height()), (2, 3));
        assert_eq!(out.plane(0), &[4.0, 1.0, 5.0, 2.0, 6.0, 3.0]);
    }

    #[test]
    fn quatre_quarts_de_tour_et_deux_miroirs_redonnent_l_image() {
        let img = numbered(7, 4);
        let mut out = img.clone();
        for _ in 0..4 {
            out = transform(&out, full(&out), 90, false);
        }
        assert_eq!(out.plane(0), img.plane(0));
        let twice = transform(&transform(&img, full(&img), 0, true), full(&img), 0, true);
        assert_eq!(twice.plane(0), img.plane(0));
        let half = transform(&img, full(&img), 180, false);
        assert_eq!(transform(&half, full(&half), 180, false).plane(0), img.plane(0));
        let a = transform(&img, full(&img), 270, false);
        assert_eq!(transform(&a, full(&a), 90, false).plane(0), img.plane(0));
    }

    #[test]
    fn miroir_gauche_droite() {
        let img = numbered(3, 1);
        assert_eq!(transform(&img, full(&img), 0, true).plane(0), &[3.0, 2.0, 1.0]);
    }

    #[test]
    fn cadre_hors_de_l_image_refuse() {
        let img = numbered(10, 10);
        let p = serde_json::json!({
            "frame": { "x": 5, "y": 0, "width": 6, "height": 10 },
            "auto": { "x": 0, "y": 0, "width": 10, "height": 10 },
            "ratio": "free", "rotate": 0, "mirror": false
        });
        assert!(matches!(
            Crop::default().run(&img, &p, &Job::new()),
            Err(ProcessError::BadParams(_))
        ));
    }

    #[test]
    fn conseil_et_reglages_suivent_les_bords() {
        let (w, h) = (300usize, 200usize);
        // Un ciel bruité, avec une bande vide de 20 colonnes à gauche.
        let mut seed = 7u64;
        let data = (0..w * h)
            .map(|i| {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                if i % w < 20 {
                    0.0
                } else {
                    0.05 + 0.002 * ((seed >> 40) as f32 / (1u64 << 24) as f32 - 0.5)
                }
            })
            .collect();
        let img = Image::from_planes(w, h, 1, data).unwrap();
        let crop = Crop::default();
        let a = crop.advise(&img, &Context::default());
        assert_eq!(a.level, Level::Recommended);
        assert!(a.sentence.starts_with("Surtout à gauche"), "{}", a.sentence);
        assert!(a.sentence.ends_with("bords vides."), "{}", a.sentence);
        let p = CropParams::from_params(&crop.default_params(&img, &Context::default())).unwrap();
        assert!((20..=23).contains(&p.frame.x), "{p:?}");
        let out = crop
            .run(&img, &crop.default_params(&img, &Context::default()), &Job::new())
            .unwrap();
        assert!(out.plane(0).iter().all(|v| *v > 0.0));
        assert!(
            crop.history_label(&img, &serde_json::to_value(&p).unwrap())
                .starts_with("Image recadrée : ")
        );
    }

    #[test]
    fn image_propre_seulement_disponible() {
        let img = Image::from_planes(100, 80, 1, vec![0.05; 8000]).unwrap();
        assert_eq!(
            Crop::default().advise(&img, &Context::default()).level,
            Level::Available
        );
    }

    #[test]
    fn milliers_et_pourcentages() {
        assert_eq!(thousands(6052), "6\u{202f}052");
        assert_eq!(thousands(980), "980");
        assert_eq!(pct(3.02), "3 %");
        assert_eq!(pct(0.42), "0,4 %");
    }
}
