use super::*;
use crate::{ProgressEvent, Stage};
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Calibrations {
    pub dark: Vec<Frame>,
    pub bias: Vec<Frame>,
    pub flat: Vec<Frame>,
    pub dark_flat: Vec<Frame>,
    pub confirm_setup: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dark_gain_override: Option<DarkGainOverride>,
    /// Fiches des brutes et des flats, par identifiant et révision. Conservées
    /// dans le bilan même si une pose est écartée, sans usage dans les calculs.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub filter_spectra: BTreeMap<String, hp_analyze::filter_spectrum::Spectrum>,
}

/// Accord explicite sur un seul couple de lots, indépendant du chemin des fichiers.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DarkGainOverride {
    pub light_gain: f64,
    pub dark_gain: f64,
    pub lights: BTreeSet<String>,
    pub darks: BTreeSet<String>,
}
impl DarkGainOverride {
    pub(crate) fn matches_group(&self, lights: &[Frame]) -> bool {
        self.lights.len() == lights.len() && lights.iter().all(|f| self.lights.contains(&f.hash))
    }

    fn allows(&self, light: &Frame, darks: &[Frame]) -> bool {
        light.kind == Kind::Light
            && self.light_gain != self.dark_gain
            && light.gain == Some(self.light_gain)
            && self.lights.contains(&light.hash)
            && !darks.is_empty()
            && self.darks.len() == darks.len()
            && darks
                .iter()
                .all(|d| d.kind == Kind::Dark && d.gain == Some(self.dark_gain) && self.darks.contains(&d.hash))
    }
}
pub(crate) fn expired_gain() -> UiMessage {
    UiMessage::new(
        "error.stack.calibration.darkGainChanged",
        "Les brutes ou les darks ont changé. Vérifie à nouveau les gains.",
    )
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Master {
    pub frame: Frame,
    pub sources: Vec<String>,
    pub correction: Option<String>,
}
pub(crate) type Pool = BTreeMap<String, (Master, Arc<Image>)>;
#[derive(Default, Clone)]
pub(crate) struct Correction {
    pub subtract: Option<Arc<Image>>,
    pub divide: Option<Arc<Image>>,
}
impl Correction {
    pub fn apply(&self, im: &mut Image) -> Result<()> {
        let sub = self.subtract.as_deref().map(Image::data);
        let div = self.divide.as_deref().map(Image::data);
        let n = im.data().len();
        if sub.is_some_and(|s| s.len() != n) || div.is_some_and(|s| s.len() != n) {
            return Err(
                hp_core::UiMessage::new("error.stack.calibration.masterSize", "Taille de master incompatible").into(),
            );
        }
        if sub.is_none() && div.is_none() {
            return Ok(());
        }
        im.data_mut().par_iter_mut().enumerate().for_each(|(i, x)| {
            if let Some(s) = sub {
                *x -= s[i];
            }
            if let Some(d) = div {
                *x = if d[i] > 0.05 { *x / d[i] } else { f32::NAN };
            }
        });
        Ok(())
    }
}
/// Pour les anciens inventaires de poses flottantes, seul le fond est disponible.
fn calibration_white(target: &Frame) -> Option<f32> {
    if target.bits > 0 || target.white.is_some() {
        Some(target.scale())
    } else {
        target
            .metrics
            .as_ref()
            .map(|m| if m.background <= 1. { 1. } else { 65_535. })
    }
}

/// Ramène un master de soustraction à l'échelle des images à corriger.
/// D'autres logiciels écrivent leurs masters flottants entre 0 et 1, alors que
/// les images entières et nos propres masters gardent les unités du capteur.
fn match_scale(im: &mut Image, master: &Frame, target: &Frame) -> Result<()> {
    if master.bits > 0 && target.bits > 0 {
        if master.bits != target.bits {
            return Err(UiMessage::new(
                "error.stack.calibration.bitDepth",
                format!(
                    "{} · profondeur différente de celle des images à corriger.",
                    master.name()
                ),
            )
            .arg("frame", master.name())
            .into());
        }
        return Ok(());
    }
    let master_white = master.white_for(im.data());
    let Some(target_white) = calibration_white(target) else {
        return Ok(());
    };
    let factor = if master.bits < 0 && master.white.is_none() && master_white != 1. {
        // Un master flottant non marqué en unités de capteur est déjà
        // compatible avec les brutes du capteur. Sa profondeur reste inconnue.
        if target_white == 1. {
            return Err(UiMessage::new(
                "error.stack.calibration.unknownScale",
                format!("{} · échelle inconnue face à des images entre 0 et 1.", master.name()),
            )
            .arg("frame", master.name())
            .into());
        }
        1.
    } else {
        target_white / master_white
    };
    if factor != 1. {
        im.data_mut().par_iter_mut().for_each(|v| *v *= factor);
    }
    Ok(())
}
fn normalize_flat(im: &mut Image, bayer: bool) -> Result<()> {
    let w = im.width();
    let split = if bayer { 4 } else { 1 };
    for c in 0..im.channels() {
        let plane = im.plane_mut(c);
        let mut levels = [1.; 4];
        for (k, level) in levels[..split].iter_mut().enumerate() {
            let mut s = vec![];
            let stride = (plane.len() / 200000).max(1) | 1;
            for i in (0..plane.len()).step_by(stride) {
                if (!bayer || (i % w % 2 + 2 * (i / w % 2)) == k) && plane[i].is_finite() {
                    s.push(plane[i]);
                }
            }
            *level = median(&mut s);
            if *level <= 0. {
                return Err(hp_core::UiMessage::new(
                    "error.stack.calibration.flatUnusable",
                    "Flat inutilisable après correction du niveau noir.",
                )
                .into());
            }
        }
        plane
            .par_iter_mut()
            .enumerate()
            .for_each(|(i, v)| *v /= levels[if bayer { i % w % 2 + 2 * (i / w % 2) } else { 0 }]);
    }
    Ok(())
}

pub(crate) fn same_exposure(a: f64, b: f64) -> bool {
    a > 0. && b > 0. && (a - b).abs() <= 1e-6 * a.max(b).max(1.)
}
impl Calibrations {
    // Le plan compact conserve les points une seule fois par groupe. Deux
    // groupes peuvent néanmoins venir de copies différentes d'une bibliothèque.
    pub(crate) fn packed_spectrum(&self, frame: &Frame) -> Option<&hp_analyze::filter_spectrum::Spectrum> {
        let r = &frame
            .filter_choice
            .as_ref()?
            .snapshot
            .as_ref()?
            .definition
            .as_ref()?
            .record;
        if r.origin != hp_analyze::filter::Origin::User || r.spectrum.is_some() {
            return None;
        }
        self.filter_spectra.get(&format!("{}:{}", r.id, r.revision))
    }

    fn flat_choice(&self) -> Option<hp_analyze::filter::FilterChoice> {
        let flat = self.flat.first()?;
        let mut choice = flat.filter_choice.clone()?;
        if let Some(spectrum) = self.packed_spectrum(flat)
            && let Some(def) = choice.snapshot.as_mut().and_then(|s| s.definition.as_mut())
        {
            def.record.spectrum = Some(Box::new(spectrum.clone()));
        }
        Some(choice)
    }

    pub fn validate(&self, light: &Frame) -> Result<()> {
        if ((!self.dark.is_empty() || !self.bias.is_empty())
            && light.applied.iter().any(|role| matches!(role, Kind::Dark | Kind::Bias)))
            || (!self.flat.is_empty() && light.applied.contains(&Kind::Flat))
        {
            return Err(UiMessage::new(
                "error.stack.calibration.applied",
                format!(
                    "{} · Cette correction a déjà été appliquée dans PixInsight.",
                    light.name()
                ),
            )
            .arg("frame", light.name())
            .into());
        }
        if self
            .dark_gain_override
            .as_ref()
            .is_some_and(|a| !a.allows(light, &self.dark))
        {
            return Err(expired_gain().into());
        }
        if !self.dark.is_empty()
            && !self.bias.is_empty()
            && (self.flat.first().is_none_or(|f| f.master) || !self.dark_flat.is_empty())
        {
            return Err(hp_core::UiMessage::new(
                "error.stack.calibration.darkIncludesBias",
                "Le dark inclut déjà le bias.",
            )
            .into());
        }
        if self.flat.is_empty() && !self.dark_flat.is_empty() {
            return Err(hp_core::UiMessage::new(
                "error.stack.calibration.darkFlatNeedsFlat",
                "Un dark-flat doit être relié à un flat.",
            )
            .into());
        }
        if let Some(flat) = self.flat.first() {
            if !self.confirm_setup || flat.filter.is_empty() || !flat.same_filter(light) {
                return Err(hp_core::UiMessage::new(
                    "error.stack.calibration.confirmFlatSetup",
                    "Confirme le filtre et le montage communs aux brutes et aux flats.",
                )
                .into());
            }
            if flat.master && !self.dark_flat.is_empty() {
                return Err(hp_core::UiMessage::new(
                    "error.stack.calibration.masterFlatAlreadyCorrected",
                    "Ne pas corriger deux fois un master flat.",
                )
                .into());
            }
        }
        for (kind, items) in [
            (Kind::Dark, &self.dark),
            (Kind::Flat, &self.flat),
            (Kind::Bias, &self.bias),
            (Kind::DarkFlat, &self.dark_flat),
        ] {
            let Some(first) = items.first() else { continue };
            let reference = if kind == Kind::DarkFlat { &self.flat[0] } else { light };
            let mut seen = std::collections::HashSet::new();
            for x in items {
                let wrong_flat_focal = kind == Kind::Flat
                    && x.focal
                        .zip(light.focal)
                        .is_some_and(|(a, b)| a > 0. && b > 0. && (a - b).abs() > 0.01 * b);
                let compatible = if kind == Kind::Dark && self.dark_gain_override.is_some() {
                    reference.compatible_except_gain(x)
                } else {
                    reference.compatible(x)
                };
                if x.kind != kind
                    || !seen.insert(&x.hash)
                    || x.master && items.len() != 1
                    || !compatible
                    || !first.compatible(x)
                    || (matches!(kind, Kind::Dark | Kind::DarkFlat) && !same_exposure(reference.exposure, x.exposure))
                    || (kind == Kind::Flat
                        && (wrong_flat_focal
                            || !x.same_filter(light)
                            || (!self.dark_flat.is_empty() && !same_exposure(first.exposure, x.exposure))))
                    || (kind != Kind::Flat && !x.master && reference.bits != x.bits)
                {
                    let code = if wrong_flat_focal {
                        "error.stack.calibration.flatFocal"
                    } else {
                        "error.stack.calibration.association"
                    };
                    return Err(UiMessage::new(
                        code,
                        format!("{} · association de calibration incompatible ou en double.", x.name()),
                    )
                    .arg("frame", x.name())
                    .into());
                }
                if kind == Kind::Flat
                    && !x.master
                    && x.metrics
                        .as_ref()
                        .is_some_and(|m| m.saturation > 0.1 || m.background <= 0.)
                {
                    let code = if x.metrics.as_ref().is_some_and(|m| m.saturation > 0.1) {
                        "error.stack.calibration.flatSaturated"
                    } else {
                        "error.stack.calibration.flatNoSignal"
                    };
                    return Err(UiMessage::new(code, format!("{} · flat nul ou saturé.", x.name()))
                        .arg("frame", x.name())
                        .into());
                }
            }
        }
        Ok(())
    }
    pub(crate) fn build(&self, light: &Frame, root: &Path, pool: &mut Pool, progress: &Progress) -> Result<Correction> {
        self.validate(light)?;
        let dark = master(&self.dark, root, None, light, pool, progress, None)?;
        let bias = master(&self.bias, root, None, light, pool, progress, None)?;
        // Le niveau noir du flat suit l'échelle du flat, pas celle des brutes.
        let black = if !self.dark_flat.is_empty() {
            &self.dark_flat
        } else {
            &self.bias
        };
        let black = match self.flat.first() {
            Some(flat) if !flat.master => master(black, root, None, flat, pool, progress, None)?,
            _ => None,
        };
        let flat = master(
            &self.flat,
            root,
            black.as_ref(),
            light,
            pool,
            progress,
            self.flat_choice(),
        )?;
        Ok(Correction {
            subtract: dark.or(bias).map(|p| p.1),
            divide: flat.map(|p| p.1),
        })
    }
}
fn master(
    items: &[Frame],
    root: &Path,
    sub: Option<&(Master, Arc<Image>)>,
    target: &Frame,
    pool: &mut Pool,
    progress: &Progress,
    flat_choice: Option<hp_analyze::filter::FilterChoice>,
) -> Result<Option<(Master, Arc<Image>)>> {
    let Some(f) = items.first() else { return Ok(None) };
    let sources: Vec<_> = items.iter().map(|f| f.hash.clone()).collect();
    let correction = sub.map(|p| p.0.frame.hash.clone());
    let key = if f.kind == Kind::Flat && flat_choice.is_some() {
        signature(&("master-flat-v2", &f.filter, &flat_choice, &sources, &correction))?
    } else {
        signature(&("master-v1", f.kind, &f.filter, &sources, &correction))?
    };
    // Une ancienne calibration peut porter l'ancien motif sans tenir compte de ROWORDER.
    let key = if f.bayer.is_empty() {
        key
    } else {
        signature(&("master-cfa", key, &f.bayer))?
    };
    // Un même master peut servir à deux échelles (brutes et flats).
    let entry_key = format!("{key}-{}-{:?}", target.bits, calibration_white(target));
    if let Some(m) = pool.get(&entry_key) {
        return Ok(Some(m.clone()));
    }
    let kind = match f.kind {
        Kind::Dark => "Dark",
        Kind::Flat => "Flat",
        Kind::DarkFlat => "DarkFlat",
        Kind::Bias => "Bias",
        _ => {
            return Err(
                hp_core::UiMessage::new("error.stack.calibration.masterType", "Type de master incorrect").into(),
            );
        }
    };
    let path = root.join(format!("Master-{kind}-{key}.fits"));
    let (mut frame, mut image) = if f.master {
        (f.clone(), f.load()?)
    } else if path.exists() {
        // Un master choisi directement reste autonome. Une recette pointant
        // vers un lot de brutes de calibration doit toujours vérifier ce lot.
        for (i, item) in items.iter().enumerate() {
            progress(ProgressEvent::frame(Stage::MasterSources, i, items.len(), item))?;
            if !inventory::cache::unchanged(item)? {
                return Err(UiMessage::new(
                    "error.stack.calibration.sourceChanged",
                    format!("{} a changé. Vérifie le lot de calibration.", item.name()),
                )
                .arg("frame", item.name())
                .into());
            }
        }
        let check = fs::read_to_string(path.with_extension("sha256"))?;
        if file_hash(&path)? != check {
            return Err(UiMessage::new(
                "error.stack.calibration.masterChanged",
                format!("Master modifié : {}", path.display()),
            )
            .arg("frame", path.to_string_lossy().as_ref())
            .into());
        }
        let meta = inspect(&path, true)?;
        let im = meta.load()?;
        (meta, im)
    } else {
        fs::create_dir_all(root)?;
        let mut im = combine_masters(root, items, sub.map(|p| p.1.clone()), progress)?;
        if f.kind == Kind::Flat {
            normalize_flat(&mut im, !f.bayer.is_empty())?;
        }
        let mut cards = vec![
            ("IMAGETYP", quoted(&format!("Master {kind}"))),
            ("INSTRUME", quoted(&f.camera)),
            ("FILTER", quoted(&f.filter)),
            ("DATE-OBS", quoted(&f.date)),
            ("CREATOR", quoted("HelloPhotons")),
            ("EXPTIME", f.exposure.to_string()),
            ("NCOMBINE", items.len().to_string()),
            ("XBINNING", f.bin[0].to_string()),
            ("YBINNING", f.bin[1].to_string()),
            ("BAYERPAT", quoted(&f.bayer)),
        ];
        for (name, value) in [
            ("GAIN", f.gain),
            ("OFFSET", f.offset),
            ("CCD-TEMP", f.temp),
            ("FOCALLEN", f.focal),
        ] {
            if let Some(x) = value {
                cards.push((name, x.to_string()));
            }
        }
        // Un flat est déjà ramené à une réponse de 1. Darks et offsets
        // conservent les unités physiques des acquisitions.
        let white = if f.kind == Kind::Flat {
            1.
        } else {
            f.white_for(im.data())
        };
        save_fits_with_white(&path, &im, &cards, white)?;
        let meta = inspect(&path, true)?;
        atomic_write(&path.with_extension("sha256"), meta.hash.as_bytes(), false)?;
        (meta, im)
    };
    if !f.compatible(&frame) || frame.kind != f.kind {
        return Err(hp_core::UiMessage::new(
            "error.stack.calibration.masterMismatch",
            "Master incompatible après relecture",
        )
        .into());
    }
    if f.kind == Kind::Flat {
        frame.filter_choice = flat_choice;
        if f.master {
            normalize_flat(&mut image, !f.bayer.is_empty())?;
        }
    } else if f.master {
        match_scale(&mut image, f, target)?;
    }
    let m = Master {
        frame,
        sources,
        correction,
    };
    if !f.master && !path.with_extension("json").exists() {
        atomic_write(&path.with_extension("json"), &serde_json::to_vec(&m)?, false)?;
    }
    let entry = (m, Arc::new(image));
    pool.insert(entry_key, entry.clone());
    Ok(Some(entry))
}

// Médiane exacte par pixel. Pour les lots volumineux, les images de calibration
// corrigées passent par des fichiers anonymes lus par bandes de taille bornée.
fn combine_masters(root: &Path, items: &[Frame], sub: Option<Arc<Image>>, progress: &Progress) -> Result<Image> {
    use std::io::{Read, Seek, Write};
    let f = &items[0];
    let mut out = Image::black(f.width, f.height, f.channels)?;
    let correction = Correction {
        subtract: sub,
        divide: None,
    };
    let mut files = vec![];
    let mut resident = vec![];
    let spilled = out.bytes().saturating_mul(items.len()) > 768 * 1024 * 1024;
    for (i, item) in items.iter().enumerate() {
        progress(ProgressEvent::frame(Stage::Masters, i, items.len(), item))?;
        let mut im = item.load()?;
        if f.kind == Kind::Flat {
            correction.apply(&mut im)?;
            normalize_flat(&mut im, !f.bayer.is_empty())?;
        }
        if spilled {
            let mut file = tempfile::tempfile_in(root)?;
            for block in im.data().chunks(262144) {
                file.write_all(&block.iter().flat_map(|x| x.to_ne_bytes()).collect::<Vec<_>>())?;
            }
            file.rewind()?;
            files.push(file);
        } else {
            resident.push(im);
        }
    }
    let rows = (16_000_000 / items.len()).clamp(4096, 524288);
    for (i, chunk) in out.data_mut().chunks_mut(rows).enumerate() {
        progress(ProgressEvent::frame(
            Stage::Median,
            i * rows,
            f.width * f.height * f.channels,
            f,
        ))?;
        let mut buffers = vec![];
        for file in &mut files {
            let mut b = vec![0u8; chunk.len() * 4];
            file.read_exact(&mut b)?;
            buffers.push(
                b.as_chunks::<4>()
                    .0
                    .iter()
                    .copied()
                    .map(f32::from_ne_bytes)
                    .collect::<Vec<_>>(),
            );
        }
        chunk.par_iter_mut().enumerate().for_each_init(
            || Vec::with_capacity(items.len()),
            |values, (j, out)| {
                values.clear();
                values.extend(
                    resident
                        .iter()
                        .map(|im| im.data()[i * rows + j])
                        .chain(buffers.iter().map(|b| b[j]))
                        .filter(|x| x.is_finite()),
                );
                *out = if values.is_empty() { f32::NAN } else { median(values) };
            },
        );
    }
    Ok(out)
}
