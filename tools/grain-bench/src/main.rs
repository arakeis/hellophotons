//! grain-bench prepare IMAGE DOSSIER nebula|galaxy|cluster 0|1   étapes 2 à 5, mises de côté
//! grain-bench export DOSSIER                                     entrée de l'étape 6 en FITS
//! grain-bench measure DOSSIER ESSAI...                           une ligne JSON par essai
//! À l'étirement : @fixe garde les réglages du premier essai, @zones:k cale le plafond du noir sur les zones sombres, @noir:k aussi la marge globale,
//! @pied:plancher:centile:k adoucit la courbe sous les zones les plus sombres,
//! @vu:creux:tolérance:plancher:plafond:centile choisit la marge du noir d’après les creux visibles.
//! Règle retenue : @vu:2:100:0.6:1:5 (tolérance 100 = marge fixe de 2,8 ; la marge adaptative est écartée).
//! @avant[:plancher:centile] prend toute la courbe (noir, symétrie, force, ciel) sur l'image d'avant l'étape 6,
//! @mele:part[:plancher:centile] la prend sur l'image nettoyée à laquelle on rend cette part du grain retiré,
//! @fixe:plancher:centile ajoute le pied de courbe à @fixe, @noirfixe garde seulement le noir du premier essai (diagnostic).
//! @temoin:i règle la courbe sur la version 1 à cette intensité, plafonnée au réglage proposé (application).
//! @source garde le noir mesuré avant l'étape 6.
//! Essais : nouveau[:i] (application), actuel (version 1), aucun, unique[:i], local[:i], proche[:i], fichier:CHEMIN.fits, et +limite[:profondeur:fenêtre:traits:canaux] ou +plancher[:...] à la suite.
mod limit;
mod local;
mod measure;
mod stretch;
use hp_core::{Context, Image, Job, Params};
use serde_json::{Value, json};
use std::{fs, path::Path, time::Instant};

fn load(dir: &Path) -> (Image, Context) {
    let meta: Value = serde_json::from_slice(&fs::read(dir.join("meta.json")).unwrap()).unwrap();
    let d: Vec<usize> = serde_json::from_value(meta["dims"].clone()).unwrap();
    let data = fs::read(dir.join("5.f32")).unwrap();
    let data = data.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect();
    let ctx = Context {
        object: serde_json::from_value(meta["object"].clone()).unwrap(),
        stretched: false,
        narrowband: meta["narrowband"].as_bool().unwrap(),
    };
    (Image::from_planes(d[0], d[1], d[2], data).unwrap(), ctx)
}

fn step(n: u8, img: &Image, ctx: &Context) -> Option<Image> {
    let registry = hp_process::Registry::new();
    let p = registry.for_step(n).unwrap();
    let params: Params = p.default_params(img, ctx);
    p.run(img, &params, &Job::new())
        .inspect_err(|e| eprintln!("étape {n} passée : {e}"))
        .ok()
}

fn rule(text: &str) -> limit::Rule {
    let v: Vec<f32> = text.split(':').skip(1).map(|v| v.parse().unwrap()).collect();
    let g = |i: usize, d: f32| v.get(i).copied().unwrap_or(d);
    limit::Rule {
        depth: g(0, 2.0),
        window: g(1, 9.0) as usize,
        lines: g(2, 1.0) > 0.0,
        channels: g(3, 1.0) > 0.0,
        chance: g(4, 1.0),
    }
}

fn reduce(name: &str, img: &Image, ctx: &Context) -> (Image, f32) {
    let mut parts = name.split('+');
    let mut out = match parts.next().unwrap() {
        // La version 1 au réglage proposé : c'est aussi l'image témoin de l'étirement.
        "actuel" => hp_process::denoise::legacy::witness(img, ctx, 100, &Job::new()).unwrap(),
        // La version intégrée à l'application, nouveau[:intensité de 0 à 100].
        kind if kind.starts_with("nouveau") => {
            let p = hp_process::Registry::new().for_step(6).unwrap();
            let mut params = p.default_params(img, ctx);
            if let Some((_, i)) = kind.split_once(':') {
                params["intensity"] = json!(i.parse::<u8>().unwrap());
            }
            p.run(img, &params, &Job::new()).unwrap()
        }
        "aucun" => img.clone(),
        // unique[:i] refait l'étape 6 actuelle (contrôle), local[:i] avec un bruit par zone, proche[:i] aussi une protection couche par couche,
        // ecart[:i] comme local, étoiles écartées avant chaque lissage.
        kind if ["local", "unique", "proche", "ecart"]
            .iter()
            .any(|k| kind.starts_with(k)) =>
        {
            let p = hp_process::Registry::new()
                .for_step(6)
                .unwrap()
                .default_params(img, ctx);
            let p = hp_process::denoise::Settings::parse(&p).unwrap();
            let i = kind
                .split_once(':')
                .map_or(p.intensity as f32 / 100.0, |(_, v)| v.parse().unwrap());
            local::denoise(
                img,
                i,
                p.protection as f32 / 100.0,
                !kind.starts_with("unique"),
                kind.starts_with("proche"),
                kind.starts_with("ecart"),
            )
        }
        file => {
            hp_io::read_linear_fits(Path::new(file.strip_prefix("fichier:").unwrap()))
                .unwrap()
                .image
        }
    };
    let start = Instant::now();
    for part in parts {
        // plancher : même règle, mais le niveau attendu vient de l'image d'avant l'étape 6.
        out = limit::apply(&out, if part.starts_with("plancher") { img } else { &out }, rule(part));
    }
    (out, start.elapsed().as_secs_f32())
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a[0].as_str() {
        "prepare" => {
            let dir = Path::new(&a[2]);
            fs::create_dir_all(dir).unwrap();
            let ctx = Context {
                object: serde_json::from_value(a[3].clone().into()).unwrap(),
                stretched: false,
                narrowband: a[4] == "1",
            };
            let mut img = hp_io::read_image(Path::new(&a[1])).unwrap().image;
            for n in 2..=5 {
                img = step(n, &img, &ctx).unwrap_or(img);
            }
            let bytes: Vec<u8> = img.data().iter().flat_map(|v| v.to_le_bytes()).collect();
            fs::write(dir.join("5.f32"), bytes).unwrap();
            let meta = json!({"dims": [img.width(), img.height(), img.channels()], "object": a[3], "narrowband": ctx.narrowband});
            fs::write(dir.join("meta.json"), meta.to_string()).unwrap();
        }
        "export" => {
            let dir = Path::new(&a[1]);
            let mut out = std::io::BufWriter::new(fs::File::create(dir.join("5.fits")).unwrap());
            hp_io::write_fits(&mut out, &load(dir).0, &[]).unwrap();
        }
        // Images finales enregistrées par l'application.
        "final" => {
            for path in &a[1..] {
                let img = hp_io::read_image(Path::new(path)).unwrap().image;
                let mut line = measure::stretched(&img);
                line["image"] = json!(path);
                println!("{line}");
            }
        }
        "measure" => {
            let dir = Path::new(&a[1]);
            let (img, ctx) = load(dir);
            let (w, h) = (img.width(), img.height());
            let source = limit::mean(&img);
            let details = measure::Details::draw(w, h, &limit::noise_of(&source, w, h, 5), 4.0);
            let carved = details.carve(&img);
            let at = measure::isolated(hp_analyze::stars::detect(&img, &Job::new()).unwrap(), &img);
            let mut reference: Option<Vec<[f32; 3]>> = None;
            let mut fixed = None;
            let mut last: Option<(String, Image, f32)> = None;
            for name in &a[2..] {
                let (noise, curve) = name.split_once('@').unwrap_or((name, ""));
                let begin = Instant::now();
                let (out, seconds) = match last.take() {
                    Some((n, out, s)) if n == noise => (out, s),
                    _ => reduce(noise, &img, &ctx),
                };
                if let Ok(target) = std::env::var("LINEAIRE") {
                    let bytes: Vec<u8> = out.plane(1).iter().flat_map(|v| v.to_le_bytes()).collect();
                    fs::write(
                        format!(
                            "{target}/{}-{}.g",
                            dir.file_name().unwrap().to_str().unwrap(),
                            noise.replace([':', '+', '/'], "_")
                        ),
                        bytes,
                    )
                    .unwrap();
                }
                let total = begin.elapsed().as_secs_f32();
                let l = limit::mean(&out);
                let stars = measure::stars(&l, w, &at);
                let base = reference.get_or_insert_with(|| stars.clone());
                let ratio = |k: usize| measure::median_of(stars.iter().zip(base.iter()).map(|(s, b)| s[k] / b[k]));
                let auto = stretch::automatic(&out, &ctx);
                let fixed = fixed.get_or_insert_with(|| auto.clone());
                // pied:plancher:centile:k, avec k = 0 pour garder le noir de l'application.
                let toe: Option<Vec<f32>> = curve
                    .strip_prefix("pied:")
                    .map(|t| t.split(':').map(|v| v.parse().unwrap()).collect());
                // vu:creux:zones tolérées (%):plancher du pied
                let seen: Option<Vec<f32>> = curve
                    .strip_prefix("vu:")
                    .map(|t| t.split(':').map(|v| v.parse().unwrap()).collect());
                let toe = toe.or_else(|| {
                    seen.as_ref()
                        .filter(|s| s[2] > 0.0)
                        .map(|s| vec![s[2], s.get(4).copied().unwrap_or(1.0)])
                });
                let toe = toe.or_else(|| {
                    let mixed = curve.strip_prefix("mele:").and_then(|t| t.split_once(':')).map(|t| t.1);
                    curve
                        .strip_prefix("avant:")
                        .or(curve.strip_prefix("fixe:"))
                        .or(mixed)
                        .map(|t| t.split(':').map(|v| v.parse().unwrap()).collect())
                });
                let mut margin = None;
                let params = match curve.split_once(':') {
                    Some(("vu", _)) => {
                        let s = seen.as_ref().unwrap();
                        // 4e valeur : 1 = plafond de l'application sur l'image nettoyée, 2 = sur l'image d'avant l'étape 6.
                        let top = match s.get(3).copied().unwrap_or(0.0) as u8 {
                            1 => Some(stretch::caps(&out)),
                            2 => Some(stretch::caps(&img)),
                            _ => None,
                        };
                        let (p, k) = stretch::visible(
                            &out,
                            &ctx,
                            &auto,
                            s[0],
                            s[1],
                            s[2],
                            s.get(4).copied().unwrap_or(1.0),
                            top.as_deref(),
                        );
                        margin = Some(k);
                        p
                    }
                    Some(("pied", _)) => match toe.as_ref().unwrap()[2] {
                        0.0 => auto,
                        k => stretch::zones(&out, &ctx, auto, k, k.into(), None, None),
                    },
                    None if curve == "fixe" => fixed.clone(),
                    Some(("temoin", i)) => stretch::automatic(
                        &hp_process::denoise::legacy::witness(&img, &ctx, i.parse().unwrap(), &Job::new()).unwrap(),
                        &ctx,
                    ),
                    Some(("fixe", _)) => fixed.clone(),
                    Some(("mele", t)) => {
                        let part: f32 = t.split(':').next().unwrap().parse().unwrap();
                        let data = out
                            .data()
                            .iter()
                            .zip(img.data())
                            .map(|(c, s)| c + part * (s - c))
                            .collect();
                        stretch::automatic(&Image::from_planes(w, h, img.channels(), data).unwrap(), &ctx)
                    }
                    None if curve == "avant" => stretch::automatic(&img, &ctx),
                    Some(("avant", _)) => stretch::automatic(&img, &ctx),
                    None if curve == "noirfixe" => {
                        let blacks = fixed.channels.iter().map(|c| c.black).collect();
                        stretch::zones(&out, &ctx, auto, 4.0, 2.8, Some(blacks), None)
                    }
                    None if curve == "source" => {
                        let blacks = stretch::automatic(&img, &ctx)
                            .channels
                            .iter()
                            .map(|c| c.black)
                            .collect();
                        stretch::zones(&out, &ctx, auto, 4.0, 2.8, Some(blacks), None)
                    }
                    Some(("zones", k)) => stretch::zones(&out, &ctx, auto, k.parse().unwrap(), 2.8, None, None),
                    Some(("noir", k)) => {
                        stretch::zones(&out, &ctx, auto, k.parse().unwrap(), k.parse().unwrap(), None, None)
                    }
                    _ => auto,
                };
                let mut final_image = stretch::run(&out, &params);
                let level = toe.map(|t| stretch::toe(&out, &mut final_image, t[0], t[1]));
                let mut line = measure::stretched(&final_image);
                line["image"] = json!(dir.file_name().unwrap().to_str());
                line["essai"] = json!(name);
                line["noirs"] = json!(params.channels.iter().map(|c| c.black).collect::<Vec<_>>());
                line["forme"] = json!([
                    params.channels[0].sp,
                    params.channels[0].stretch,
                    params.sky.as_ref().map(|s| (s.reference, s.level))
                ]);
                line["marge"] = json!(margin);
                line["pied"] = json!(level);
                line["secondes"] = json!(seconds);
                line["duree"] = json!(total);
                line["etoiles"] = json!({"n": at.len(), "flux": ratio(0), "largeur": ratio(1), "grain": ratio(2)});
                if curve.is_empty() && !name.starts_with("fichier:") && std::env::var("SANS_DETAILS").is_err() {
                    line["details"] = details.kept(&l, &limit::mean(&reduce(name, &carved, &ctx).0));
                }
                if let Ok(target) = std::env::var("SORTIE") {
                    let bytes: Vec<u8> = final_image.data().iter().flat_map(|v| v.to_le_bytes()).collect();
                    let n = name.replace(['/', ':', '+'], "_");
                    fs::write(
                        format!("{target}/{}-{n}.f32", dir.file_name().unwrap().to_str().unwrap()),
                        bytes,
                    )
                    .unwrap();
                }
                println!("{line}");
                last = Some((noise.to_string(), out, seconds));
            }
        }
        other => panic!("commande inconnue : {other}"),
    }
}
