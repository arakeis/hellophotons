//! L'état d'un projet ouvert : l'image courante, la précédente (pour le comparateur), la recette.
//!
//! Ce module ne dépend pas de Tauri : on peut le tester seul.
//! Parallèle PHP : un objet métier « Projet », que le contrôleur (les commandes) manipule.

use crate::locks::RecoverMutex;
use hp_core::UiMessage;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use hp_analyze::{Analysis, ImageType};
use hp_core::recipe::now_secs;
use hp_core::{Action, Advice, Context, Entry, Image, Job, Level, ObjectKind, Params, Process, ProcessError, Recipe};
use hp_io::ExportFormat;
use hp_preview::{ChannelStats, DisplayStretch, Pyramid};
use hp_process::Registry;
use hp_process::boost::{Bands, BoostParams, Palette};
use hp_process::color::{ColorAnalysis, ColorParams, Filter};
use hp_process::denoise::{Basis, Settings};
use hp_process::gradient::GradientAnalysis;
use hp_process::green::{self, Green};
use hp_process::steps::{DUST, OPTICS, STEPS, Step, by_number};
use serde::{Deserialize, Serialize};

use crate::{quality, rc_astro::Cli, recipe_sd};
use hp_core::recipe::FrameMetrics;
type PreviewTimes = Arc<Mutex<Vec<(std::sync::Weak<Pyramid>, u64)>>>;

#[path = "project_file.rs"]
pub mod file;

#[path = "recipe_validation.rs"]
mod recipe_validation;

/// Luminosité du fond de ciel à l'écran pour une image encore linéaire.
pub(crate) const DISPLAY_TARGET: f32 = 0.25;

type IntegratedNoiseCache = Arc<Mutex<Option<(Settings, Arc<Pyramid>)>>>;
type IntegratedColorCache = Arc<Mutex<Option<(ColorParams, ColorAnalysis, Arc<Pyramid>)>>>;
type StarPreviewsCache = Arc<Mutex<Vec<(String, String, Arc<Shown>)>>>;
type OpticsCache = Arc<Mutex<OpticsPreviews>>;
#[derive(Default)]
pub struct OpticsPreviews {
    pub native: Option<(Arc<Pyramid>, hp_process::optics::Report)>,
    entries: Vec<(
        Cli,
        Option<crate::rc_astro::Sharpen>,
        crate::rc_astro::BlurOptions,
        Arc<Pyramid>,
    )>,
}
impl OpticsPreviews {
    pub fn get(
        &self,
        cli: &Cli,
        sharp: Option<crate::rc_astro::Sharpen>,
        options: crate::rc_astro::BlurOptions,
    ) -> Option<Arc<Pyramid>> {
        self.entries
            .iter()
            .find(|(saved, s, o, _)| saved == cli && *s == sharp && *o == options)
            .map(|(_, _, _, p)| p.clone())
    }
    pub fn insert(
        &mut self,
        cli: Cli,
        sharp: Option<crate::rc_astro::Sharpen>,
        options: crate::rc_astro::BlurOptions,
        p: Arc<Pyramid>,
    ) {
        self.entries
            .retain(|(c, s, o, _)| c != &cli || *s != sharp || *o != options);
        if self.entries.len() >= 2 {
            self.entries.remove(0);
        }
        self.entries.push((cli, sharp, options, p));
    }
}
type GraXpertGradientCache = Arc<Mutex<Option<crate::graxpert::GradientPreview>>>;
type GaiaCache = Arc<Mutex<Option<(hp_analyze::wcs::Wcs, ColorParams, ColorAnalysis, Arc<Shown>)>>>;
type RcNoiseCache = Arc<Mutex<NoisePreviews>>;

/// Un dernier aperçu par moteur externe, partagé avec sa source uniquement.
#[derive(Default)]
pub struct NoisePreviews {
    entries: Vec<(Cli, u8, Arc<Pyramid>)>,
}

impl NoisePreviews {
    pub fn get(&self, cli: &Cli, intensity: u8) -> Option<Arc<Pyramid>> {
        self.entries
            .iter()
            .find(|(saved, value, _)| saved == cli && *value == intensity.min(100))
            .map(|(_, _, image)| image.clone())
    }

    pub fn insert(&mut self, cli: Cli, intensity: u8, image: Arc<Pyramid>) {
        let rc = |cli: &Cli| {
            cli.path
                .file_stem()
                .is_some_and(|name| name.eq_ignore_ascii_case("rc-astro"))
        };
        self.entries.retain(|(saved, _, _)| rc(saved) != rc(&cli));
        self.entries.push((cli, intensity.min(100), image));
    }
}

/// Réglages automatiques de l'étirement déjà mesurés sur l'image témoin : avec une courbe commune,
/// puis avec une courbe par couleur.
/// Le type d'objet et le filtre changent les réglages proposés : ils servent de clé.
type WitnessCache = Arc<Mutex<Option<((ObjectKind, bool), [Params; 2])>>>;

/// De quoi proposer un étirement, sans garder le projet verrouillé pendant le calcul.
pub struct StretchBasis {
    source: Arc<Shown>,
    /// L'image d'avant le débruitage intégré et son intensité, si `source` en est le résultat.
    before: Option<(Arc<Shown>, u8)>,
    ctx: Context,
}

impl StretchBasis {
    /// Après le débruitage intégré, la courbe se mesure sur une image témoin et pas sur l'image
    /// nettoyée : sinon, moins il reste de grain, plus le noir remonte et plus l'image durcit.
    pub fn automatic(&self, linked: Option<bool>, job: &Job) -> Result<Params, ProcessError> {
        let linked = linked.unwrap_or(!self.ctx.narrowband) || self.source.image().channels() == 1;
        let measure = |image: &Image, linked| {
            serde_json::to_value(hp_process::ghs::auto_params(image, &self.ctx, linked)).unwrap_or_default()
        };
        let Some((before, intensity)) = &self.before else {
            return Ok(measure(self.source.image(), linked));
        };
        let key = (self.ctx.object, self.ctx.narrowband);
        let mut cache = self.source.witness.acquire();
        if let Some((saved_key, saved)) = &*cache
            && *saved_key == key
        {
            return Ok(saved[usize::from(!linked)].clone());
        }
        let witness = hp_process::denoise::legacy::witness(before.image(), &self.ctx, *intensity, job)?;
        let (common, separate) = rayon::join(|| measure(&witness, true), || measure(&witness, false));
        let saved = [common, separate];
        let params = saved[usize::from(!linked)].clone();
        *cache = Some((key, saved));
        Ok(params)
    }

    pub fn uses_witness(&self) -> bool {
        self.before.is_some()
    }

    /// Mesure l'image témoin à l'avance, s'il en faut une.
    pub fn prepare(&self, job: &Job) -> Result<(), ProcessError> {
        if self.uses_witness() {
            self.automatic(None, job)?;
        }
        Ok(())
    }
}

/// Une image prête à l'affichage : sa pyramide de tailles et son étirement d'écran.
pub struct Shown {
    measurements: Arc<OnceLock<FrameMetrics>>,
    recovery_hash: Arc<OnceLock<String>>,
    preview_times: PreviewTimes,
    /// Partagée : on peut changer l'étirement d'écran sans recopier l'image.
    pub pyramid: Arc<Pyramid>,
    /// Étirement d'écran : éclaircit une image linéaire pour qu'on la voie (l'image n'est pas modifiée).
    pub stretch: DisplayStretch,
    /// Affichage de l'image réelle, sans éclaircissement.
    pub raw: DisplayStretch,
    linked: Arc<OnceLock<DisplayStretch>>,
    noise: Arc<OnceLock<Result<Basis, UiMessage>>>,
    pub rc_noise: RcNoiseCache,
    pub optics: OpticsCache,
    pub gaia: GaiaCache,
    pub graxpert_gradient: GraXpertGradientCache,
    pub(crate) graxpert_display_cache: crate::graxpert::display::Cache,
    psf: Arc<OnceLock<Option<hp_analyze::psf::Psf>>>,
    sharp_patch: Arc<Mutex<Option<hp_process::deconvolution::Restoration>>>,
    pub integrated_noise: IntegratedNoiseCache,
    witness: WitnessCache,
    pub integrated_color: IntegratedColorCache,
    pub star_previews: StarPreviewsCache,
}

impl Shown {
    /// Une image linéaire est éclaircie à l'écran ; une image étirée s'affiche telle quelle.
    pub fn new(img: Image, stretched: bool) -> Self {
        let stretch = if stretched {
            DisplayStretch::identity(img.channels())
        } else {
            DisplayStretch::auto(&ChannelStats::measure(&img, 16), DISPLAY_TARGET)
        };
        Self::with_pyramid(Arc::new(Pyramid::build(img, 1024)), stretch)
    }

    pub fn with_pyramid(pyramid: Arc<Pyramid>, stretch: DisplayStretch) -> Self {
        Self {
            measurements: Arc::default(),
            recovery_hash: Arc::default(),
            preview_times: Arc::default(),
            raw: DisplayStretch::identity(pyramid.full().channels()),
            linked: Arc::new(OnceLock::new()),
            noise: Arc::default(),
            rc_noise: Arc::default(),
            optics: Arc::default(),
            gaia: Arc::default(),
            graxpert_display_cache: Default::default(),
            graxpert_gradient: Arc::default(),
            psf: Arc::default(),
            sharp_patch: Arc::default(),
            integrated_noise: Arc::default(),
            witness: Arc::default(),
            integrated_color: Arc::default(),
            star_previews: Arc::default(),
            pyramid,
            stretch,
        }
    }

    /// La même image, affichée telle quelle (sans éclaircissement d'écran).
    fn as_is(&self) -> Self {
        Self {
            pyramid: self.pyramid.clone(),
            stretch: self.raw.clone(),
            raw: self.raw.clone(),
            measurements: self.measurements.clone(),
            recovery_hash: self.recovery_hash.clone(),
            preview_times: self.preview_times.clone(),
            linked: Arc::default(),
            noise: self.noise.clone(),
            rc_noise: self.rc_noise.clone(),
            optics: self.optics.clone(),
            gaia: self.gaia.clone(),
            graxpert_display_cache: Default::default(),
            graxpert_gradient: self.graxpert_gradient.clone(),
            psf: self.psf.clone(),
            sharp_patch: self.sharp_patch.clone(),
            integrated_noise: self.integrated_noise.clone(),
            witness: self.witness.clone(),
            integrated_color: self.integrated_color.clone(),
            star_previews: self.star_previews.clone(),
        }
    }

    pub fn metrics(&self) -> &FrameMetrics {
        self.measurements.get_or_init(|| quality::measure(self.image()))
    }

    // Les images auxiliaires n'ont pas toujours de mesures. Calculer uniquement
    // leur empreinte, une fois, sans lancer l'analyse des étoiles.
    fn recovery_hash(&self) -> &str {
        let fingerprint = match self.measurements.get() {
            Some(metrics) => &metrics.fingerprint,
            None => self.recovery_hash.get_or_init(|| quality::fingerprint(self.image())),
        };
        fingerprint.strip_prefix("sha256-tree-v1:").expect("empreinte locale")
    }

    pub fn remember_preview(&self, pyramid: &Arc<Pyramid>, started: std::time::Instant) {
        let duration = started.elapsed().as_millis() as u64;
        let mut times = self.preview_times.acquire();
        times.retain(|(p, _)| p.strong_count() > 0);
        let key = Arc::downgrade(pyramid);
        if !times.iter().any(|(p, _)| p.ptr_eq(&key)) {
            times.push((key, duration));
        }
    }

    fn preview_time(&self, pyramid: &Arc<Pyramid>) -> Option<u64> {
        let key = Arc::downgrade(pyramid);
        self.preview_times
            .acquire()
            .iter()
            .find(|(p, _)| p.ptr_eq(&key))
            .map(|(_, ms)| *ms)
    }

    pub fn linked_stretch(&self) -> &DisplayStretch {
        self.linked.get_or_init(|| self.stretch.linked_to_green())
    }

    /// La soustraction GraXpert ramène les fonds RVB au même niveau.
    /// Les anciennes courbes séparées coloreraient ce fond neutre.
    pub fn graxpert_display(&self, division: bool) -> &DisplayStretch {
        if division { &self.stretch } else { self.linked_stretch() }
    }

    /// L’avant reste celui du gradient. Après étalonnage, les anciennes courbes
    /// rouge et bleue réintroduiraient une dominante dans un fond déjà neutralisé.
    pub fn color_display(&self, after: bool, raw: bool) -> &DisplayStretch {
        if raw {
            &self.raw
        } else if after {
            self.linked_stretch()
        } else {
            &self.stretch
        }
    }

    pub fn noise_basis(&self) -> Result<&Basis, UiMessage> {
        self.noise
            .get_or_init(|| Basis::prepare(self.image(), &Job::new()).map_err(UiMessage::from))
            .as_ref()
            .map_err(Clone::clone)
    }

    pub fn psf(&self, job: &Job) -> Result<Option<hp_analyze::psf::Psf>, ProcessError> {
        if let Some(psf) = self.psf.get() {
            return Ok(*psf);
        }
        let measured = hp_analyze::psf::measure(self.image(), job)?;
        let _ = self.psf.set(measured);
        Ok(measured)
    }

    /// La loupe ne garde que sa dernière zone, sur cette source linéaire.
    pub fn sharp_preview(
        &self,
        frame: hp_analyze::Frame,
        settings: hp_process::deconvolution::Settings,
    ) -> Result<Image, ProcessError> {
        if settings.strength == 0 {
            return Ok(hp_process::denoise::extract(self.image(), frame));
        }
        let mut cache = self.sharp_patch.acquire();
        let patch = match cache.as_ref() {
            Some(patch) if patch.matches(frame, settings.protect_stars) => patch,
            _ => {
                let job = Job::new();
                cache.insert(hp_process::deconvolution::Restoration::prepare(
                    self.image(),
                    frame,
                    self.psf(&job)?,
                    settings.protect_stars,
                    &job,
                )?)
            }
        };
        Ok(patch.blend(self.image(), settings.strength))
    }

    pub fn image(&self) -> &Image {
        self.pyramid.full()
    }
}

#[derive(Clone)]
struct BeforeStretch {
    image: Arc<Shown>,
    recipe_len: usize,
    geometry: SkyGeometry,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
struct SkyGeometry {
    wcs: Option<hp_analyze::wcs::Wcs>,
    crop_source_wcs: Option<hp_analyze::wcs::Wcs>,
}

#[derive(Clone)]
struct NoiseCheckpoint {
    before: Arc<Shown>,
    after: Arc<Shown>,
    index: usize,
    context: Context,
    identity: Option<Identity>,
}

/// Un projet ouvert.
#[derive(Clone)]
pub struct Project {
    pub name: String,
    pub recipe: Recipe,
    pub ctx: Context,
    /// L'image courante, affichée à droite du comparateur.
    pub current: Arc<Shown>,
    /// L'image avant la dernière action, affichée à gauche du comparateur.
    pub previous: Option<Arc<Shown>>,
    /// Après un recadrage sans rotation : où se trouve l'image courante dans l'image d'avant
    /// (coin haut-gauche du cadre). Le comparateur décale l'image d'avant d'autant.
    pub previous_offset: Option<(usize, usize)>,
    /// Mots-clés FITS du fichier ouvert, recopiés à l'enregistrement.
    pub header: Vec<(String, String)>,
    pub wcs: Option<hp_analyze::wcs::Wcs>,
    crop_source_wcs: Option<hp_analyze::wcs::Wcs>,
    pub optics_cli: Option<Cli>,
    pub star_engine_available: bool,
    pub star_layers: Option<crate::star_layers::Layers>,
    pub finish_preview: Option<Arc<Pyramid>>,
    /// Ce que la pré-analyse a trouvé à l'ouverture.
    pub analysis: Option<Analysis>,
    pub filter_proposal: Option<hp_analyze::filter::FilterChoice>,
    /// L'identification validée par l'utilisateur (étape 1 faite).
    pub identity: Option<Identity>,
    /// Aperçu en direct d'un étirement (étape, courbe) : la courbe remplace l'éclaircissement d'écran,
    /// sans recalculer l'image. Elle s'applique à l'image de départ de l'étape (voir `source`).
    pub preview: Option<(u8, DisplayStretch)>,
    before_stretch: Option<BeforeStretch>,
    noise_checkpoint: Option<NoiseCheckpoint>,
    pub stretch_reference: Arc<OnceLock<DisplayStretch>>,
    pub stretch_draft: Option<(Params, DisplayStretch)>,
    pub gradient: Option<Arc<GradientAnalysis>>,
    pub color: Option<ColorAnalysis>,
    green_original: Option<Arc<Shown>>,
    pub green_suggested: bool,
    green_intensity: u8,
}

/// L'identification validée : ce que l'appli a proposé, corrigé au besoin par l'utilisateur.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Identity {
    /// Nom de l'objet tel que l'utilisateur le garde (« M 51 », « Mon ciel du jardin »…).
    pub object: String,
    pub object_kind: ObjectKind,
    pub image_type: ImageType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter_choice: Option<hp_analyze::filter::FilterChoice>,
}

impl Identity {
    /// La proposition de l'appli, d'après la pré-analyse.
    pub fn proposed(a: &Analysis) -> Self {
        Self {
            object: a
                .object
                .as_ref()
                .map(|o| o.designation.clone())
                .or_else(|| a.header.object.clone())
                .unwrap_or_default(),
            object_kind: a.object_kind,
            image_type: a.image_type.kind,
            filter_choice: Some(hp_analyze::filter::FilterChoice {
                raw: a.header.filter.clone().unwrap_or_default(),
                // Le nom éditable a une limite FITS, la valeur source reste intégrale.
                name: a
                    .header
                    .filter
                    .as_deref()
                    .unwrap_or_default()
                    .chars()
                    .take(66)
                    .collect(),
                kind: hp_analyze::filter::classify(a.header.filter.as_deref()),
                confirmed: false,
                record: None,
                snapshot: None,
            }),
        }
    }

    fn label(&self) -> String {
        let kind = match self.object_kind {
            ObjectKind::Galaxy => "galaxie",
            ObjectKind::Nebula => "nébuleuse",
            ObjectKind::Cluster => "amas",
            ObjectKind::Unknown => "type d'objet non précisé",
        };
        let object = if self.object.is_empty() {
            "objet sans nom"
        } else {
            &self.object
        };
        format!(
            "Identification validée : {object} · {kind} · {}",
            self.image_type.label()
        )
    }
}

/// Une étape telle que l'interface l'affiche.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StepView {
    pub bxt_available: bool,
    #[serde(flatten)]
    pub step: Step,
    /// `"done"`, `"skipped"` ou `"todo"`.
    pub state: &'static str,
    #[serde(serialize_with = "crate::native_message::serialize_advice")]
    pub advice: Advice,
    /// Les réglages peuvent encore être ajustés, éventuellement en recalculant la suite.
    pub adjustable: bool,
    pub preview_sd: Option<Arc<hp_core::recipe::SdPreview>>,
    pub available_after_previous: bool,
    pub frame: Option<file::FrameView>,
}

/// Une ligne de l'historique.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryLine {
    pub step: u8,
    pub action: Action,
    pub process: String,
    pub label: String,
    pub at: u64,
    pub duration_ms: u64,
    pub params: Params,
}

impl From<&Entry> for HistoryLine {
    fn from(entry: &Entry) -> Self {
        Self {
            step: entry.step,
            action: entry.action,
            process: entry.process.clone(),
            label: entry.label.clone(),
            at: entry.at,
            duration_ms: entry.duration_ms,
            params: entry.params.clone(),
        }
    }
}

/// Tout ce que l'interface doit savoir du projet après chaque action.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectView {
    pub name: String,
    pub width: usize,
    pub height: usize,
    pub channels: usize,
    pub stretched: bool,
    pub can_restart_stretch: bool,
    pub last_color: bool,
    pub color_filter_changed: bool,
    pub last_boost: bool,
    pub has_star_layers: bool,
    pub sky: Option<SkyView>,
    pub noise_replays_later: bool,
    pub can_compare: bool,
    pub stretch_result_custom: Option<bool>,
    pub green_intensity: Option<u8>,
    pub green_suggested: bool,
    #[serde(serialize_with = "crate::native_message::serialize_analysis")]
    pub analysis: Option<Analysis>,
    /// Ce que l'appli propose, d'après la pré-analyse.
    pub proposed: Option<Identity>,
    pub identity: Option<Identity>,
    pub steps: Vec<StepView>,
    /// De la plus ancienne à la plus récente (l'interface affiche la plus récente en haut).
    pub history: Vec<HistoryLine>,
    pub restorable: Vec<usize>,
    pub future_history: Vec<HistoryLine>,
    pub can_redo: bool,
    pub can_undo: bool,
    pub revision: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkyView {
    center: [f64; 2],
    scale: f64,
    rotation: f64,
}

impl Project {
    /// Un projet tout juste ouvert : l'étape 1 est faite.
    pub fn open(name: String, img: Image) -> Self {
        let t = std::time::Instant::now();
        let mut p = Self::open_shown(name, Arc::new(Shown::new(img, false)));
        let elapsed = t.elapsed().as_millis() as u64;
        p.record_load(elapsed);
        p.recipe.last_mut().expect("chargement").preview_sd = recipe_sd::shown(&p.current, true);
        p
    }

    pub fn record_load(&mut self, elapsed: u64) {
        if let Some(entry) = self.recipe.last_mut().filter(|e| e.process == "load") {
            entry.duration_ms = elapsed;
            entry.quality = Some(quality::record(
                "load",
                &entry.params,
                None,
                self.current.metrics(),
                elapsed,
                None,
            ));
        }
    }

    fn open_shown(name: String, shown: Arc<Shown>) -> Self {
        let img = shown.image();
        let (w, h, c) = (img.width(), img.height(), img.channels());
        let mut recipe = Recipe::new(&name);
        recipe.push(Entry {
            step: 1,
            action: Action::Applied,
            quality: None,
            preview_sd: None,
            process: "load".into(),
            label: format!("Image ouverte : {w} × {h}, {}", if c == 3 { "couleur" } else { "mono" }),
            params: serde_json::json!({ "file": name }),
            at: now_secs(),
            duration_ms: 0,
        });
        Self {
            name,
            recipe,
            ctx: Context::default(),
            current: shown,
            previous: None,
            previous_offset: None,
            header: Vec::new(),
            wcs: None,
            crop_source_wcs: None,
            optics_cli: None,
            star_engine_available: false,
            star_layers: None,
            finish_preview: None,
            analysis: None,
            filter_proposal: None,
            identity: None,
            preview: None,
            before_stretch: None,
            noise_checkpoint: None,
            stretch_reference: Arc::new(OnceLock::new()),
            stretch_draft: None,
            gradient: None,
            color: None,
            green_original: None,
            green_intensity: 0,
            green_suggested: false,
        }
    }

    pub fn set_wcs(&mut self, wcs: hp_analyze::wcs::Wcs) {
        self.wcs = Some(wcs);
        wcs.write_header(&mut self.header);
        if let Some(analysis) = self.analysis.as_mut() {
            let scale = wcs.scale();
            analysis.scale_arcsec = Some(scale);
            analysis.field_deg = Some((
                scale * self.current.image().width() as f64 / 3600.0,
                scale * self.current.image().height() as f64 / 3600.0,
            ));
            if analysis.object.is_none() {
                let image = self.current.image();
                let center = [(image.width() - 1) as f64 / 2.0, (image.height() - 1) as f64 / 2.0];
                if let Some(entry) = hp_analyze::field_catalog::labels(wcs, image.width(), image.height())
                    .iter()
                    .filter(|label| label.kind != "étoile")
                    .filter_map(|label| {
                        hp_analyze::lookup(label.name)
                            .map(|object| ((label.x - center[0]).hypot(label.y - center[1]), object))
                    })
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .map(|(_, object)| object)
                {
                    analysis.object = Some(hp_analyze::ObjectMatch::from(entry));
                    analysis.object_from_sky = true;
                    analysis.object_kind = entry.nature.kind();
                }
            }
        }
    }

    /// Valide l'identification (étape 1) : le type d'objet adapte ensuite les conseils des étapes.
    pub fn confirm(&mut self, identity: Identity) {
        self.stretch_reference = Arc::new(OnceLock::new());
        self.ctx.object = identity.object_kind;
        self.ctx.narrowband = identity.image_type == ImageType::BiBand;
        self.recipe.push(Entry {
            step: 1,
            action: Action::Applied,
            preview_sd: None,
            quality: Some(quality::record(
                "identify",
                &Params::Null,
                Some(self.current.metrics()),
                self.current.metrics(),
                0,
                None,
            )),
            process: "identify".into(),
            label: identity.label(),
            params: serde_json::to_value(&identity).unwrap_or_default(),
            at: now_secs(),
            duration_ms: 0,
        });
        self.identity = Some(identity);
    }

    /// Corrige uniquement l'identification du filtre sur l'image de l'étape 4.
    /// Les images, le cadre et les traitements déjà enregistrés restent intacts.
    pub fn change_color_filter(&mut self, mut choice: hp_analyze::filter::FilterChoice) -> Result<(), UiMessage> {
        self.can_run(4)?;
        if !choice.valid_snapshot() || choice.name.chars().count() > 66 || choice.name.chars().any(char::is_control) {
            return Err(UiMessage::new(
                "error.filter.name",
                "Utilise au plus 66 caractères, sans caractère de contrôle.",
            ));
        }
        let mut identity = self
            .identity
            .clone()
            .ok_or(UiMessage::new("error.step.order", "Valide d’abord l’identification."))?;
        choice.raw = identity
            .filter_choice
            .as_ref()
            .map(|c| c.raw.clone())
            .or_else(|| self.analysis.as_ref().and_then(|a| a.header.filter.clone()))
            .unwrap_or_default();
        choice.confirmed = true;
        if identity.filter_choice.as_ref() == Some(&choice) {
            return Ok(());
        }
        identity.image_type = Self::proposed_type(identity.image_type, &choice);
        let name = choice.name.clone();
        identity.filter_choice = Some(choice);
        self.confirm(identity);
        let entry = self.recipe.last_mut().expect("identification du filtre");
        entry.params["filterOnly"] = serde_json::json!(true);
        entry.label = if name.is_empty() {
            "Filtre précisé pour ce projet".into()
        } else {
            format!("Filtre précisé : {name}")
        };
        self.color = None;
        Ok(())
    }

    pub fn color_filter_changed(&self) -> bool {
        self.recipe
            .entries()
            .iter()
            .rev()
            .find(|e| e.step == 4 || e.process == "identify")
            .is_some_and(|e| e.process == "identify" && e.params["filterOnly"] == true)
    }

    /// Le conseil d'une étape sur l'image courante.
    fn advise(&self, step: &Step, registry: &Registry) -> Advice {
        // Une étape consultée dans l'historique conserve son conseil. Seules
        // les étapes encore à faire doivent être écartées de la navigation.
        if self.recipe.last_action(step.number).is_none()
            && matches!(step.number, 2..=5)
            && self.check_order(step.number).is_err()
        {
            return Advice::localized(
                Level::Unavailable,
                UiMessage::new("advice.step.order.title", "Étape antérieure"),
                UiMessage::new(
                    "error.step.order",
                    "Retrouve l’image de départ de cette étape dans l’historique.",
                ),
            );
        }
        match (step.number, registry.for_step(step.number)) {
            (1, _) if self.identity.is_none() => Advice::localized(
                Level::Recommended,
                hp_core::UiMessage::new("advice.identify.review.title", "Identification à vérifier"),
                hp_core::UiMessage::new(
                    "advice.identify.review.sentence",
                    "Regarde ce que l'appli a trouvé, corrige si besoin, puis valide.",
                ),
            ),
            (1, _) => Advice::localized(
                Level::Available,
                hp_core::UiMessage::new("advice.identify.confirmed.title", "Identification validée"),
                hp_core::UiMessage::new(
                    "advice.identify.confirmed.sentence",
                    "Tu peux encore la modifier, ou ouvrir une autre image.",
                ),
            ),
            // L'export n'est pas un traitement : il ne modifie pas l'image et peut se refaire.
            (10, _) if self.ctx.stretched => Advice::localized(
                Level::Recommended,
                hp_core::UiMessage::new("advice.export.ready.title", "Image prête à exporter"),
                hp_core::UiMessage::new(
                    "advice.export.ready.sentence",
                    "Choisis les formats, puis un dossier et un nom.",
                ),
            ),
            (10, _) => Advice::localized(
                Level::Available,
                hp_core::UiMessage::new("advice.export.linear.title", "Image encore linéaire"),
                hp_core::UiMessage::new(
                    "advice.export.linear.sentence",
                    "En PNG ou JPEG, elle paraîtra presque noire. En FITS, XISF ou TIFF, un autre logiciel pourra l'étirer.",
                ),
            ),
            (12, _) if !self.dust_available() => Advice::localized(
                Level::Unavailable,
                hp_core::UiMessage::new("advice.dust.afterCrop.title", "Après le recadrage"),
                hp_core::UiMessage::new(
                    "advice.dust.afterCrop.sentence",
                    "Examine les poussières sur l’image linéaire avant la correction optique et le gradient.",
                ),
            ),
            (11, _) if self.optics_available() => Advice::localized(
                Level::Available,
                hp_core::UiMessage::new("advice.optics.compare.title", "Correction optique"),
                hp_core::UiMessage::new(
                    "advice.optics.compare.sentence",
                    "Compare la forme des étoiles au centre et dans les coins avant d’appliquer.",
                ),
            ),
            (11, _) => Advice::localized(
                Level::Unavailable,
                hp_core::UiMessage::new("advice.optics.afterCrop.title", "Correction à faire après le recadrage"),
                hp_core::UiMessage::new(
                    "advice.optics.afterCrop.sentence",
                    "Cette correction s’applique sur l’image linéaire avant les traitements suivants.",
                ),
            ),
            (4, _) if self.image_type() == Some(ImageType::Mono) => Advice::localized(
                Level::Unavailable,
                hp_core::UiMessage::new("advice.colour.monochrome.title", "Image monochrome"),
                hp_core::UiMessage::new(
                    "advice.colour.monochrome.sentence",
                    "Elle n’a pas de couleurs à équilibrer.",
                ),
            ),
            (6, _) if self.noise_replays_later() => Advice::localized(
                Level::Available,
                hp_core::UiMessage::new("advice.noise.adjustable.title", "Réduction du bruit ajustable"),
                hp_core::UiMessage::new(
                    "advice.noise.adjustable.sentence",
                    "La loupe montre l’image linéaire. À l’application, les traitements suivants seront recalculés avec leurs réglages.",
                ),
            ),
            (6, _) if self.ctx.stretched => Advice::localized(
                Level::Unavailable,
                hp_core::UiMessage::new("advice.noise.linear.title", "Image déjà étirée"),
                hp_core::UiMessage::new(
                    "advice.noise.linear.sentence",
                    "Cette étape se fait sur l’image linéaire.",
                ),
            ),
            (6, Some(_)) if !self.can_adjust(6) => Advice::localized(
                Level::Available,
                hp_core::UiMessage::new("advice.noise.measure.title", "Mesurer le grain"),
                hp_core::UiMessage::new(
                    "advice.noise.measure.sentence",
                    "Compare la zone du ciel avant et après à 100 %.",
                ),
            ),
            (8, _) if self.star_layers.is_some() => Advice::localized(
                Level::Available,
                hp_core::UiMessage::new("advice.stars.separated.title", "Étoiles séparées"),
                hp_core::UiMessage::new(
                    "advice.stars.separated.sentence",
                    "Tu peux examiner chaque calque et doser les étoiles à l’export.",
                ),
            ),
            (8, _)
                if self.ctx.stretched
                    && self.star_engine_available
                    && self.recipe.last_action(9) != Some(Action::Applied) =>
            {
                Advice::localized(
                    Level::Available,
                    hp_core::UiMessage::new("advice.stars.optional.title", "Séparation facultative"),
                    hp_core::UiMessage::new(
                        "advice.stars.optional.sentence",
                        "Choisis le moteur externe installé ou poursuis vers la finition.",
                    ),
                )
            }
            (8, _) => Advice::localized(
                Level::Unavailable,
                hp_core::UiMessage::new("advice.stars.unavailable.title", "Séparation indisponible"),
                hp_core::UiMessage::new(
                    "advice.stars.unavailable.sentence",
                    "Cette étape requiert un moteur externe et se fait après l’étirement, avant la finition.",
                ),
            ),
            (7, _) if self.can_adjust(7) => Advice::localized(
                Level::Available,
                hp_core::UiMessage::new("advice.stretch.adjustable.title", "Étirement appliqué"),
                hp_core::UiMessage::new(
                    "advice.stretch.adjustable.sentence",
                    "Les options avancées permettent de reprendre le réglage à partir de l’image avant étirement.",
                ),
            ),
            (n, Some(_)) if self.can_adjust(n) => Advice::localized(
                Level::Available,
                hp_core::UiMessage::new("advice.step.done.title", "Étape faite"),
                hp_core::UiMessage::new(
                    "advice.step.done.sentence",
                    "Tu peux encore ajuster les réglages en repartant de l’image d’avant.",
                ),
            ),
            (_, Some(p)) => p.advise(self.current.image(), &self.ctx),
            (_, None) => Advice::localized(
                Level::Unavailable,
                hp_core::UiMessage::new("advice.step.unavailable.title", "Pas encore disponible"),
                hp_core::UiMessage::new(
                    "advice.step.unavailable.sentence",
                    "Ce traitement arrive dans une prochaine version de l'appli.",
                ),
            ),
        }
    }

    pub fn optics_step(&self, registry: &Registry) -> Option<StepView> {
        Some(self.step_view(&OPTICS, registry))
    }

    pub fn stars_step(&self, registry: &Registry) -> StepView {
        self.step_view(by_number(8).expect("étape de séparation"), registry)
    }

    fn step_view(&self, s: &Step, registry: &Registry) -> StepView {
        StepView {
            step: *s,
            bxt_available: self.optics_cli.is_some(),
            state: match self.recipe.last_action(s.number) {
                // L'étape 1 n'est faite qu'une fois l'identification validée.
                _ if s.number == 1 && self.identity.is_none() => "todo",
                Some(Action::Applied) => "done",
                Some(Action::Skipped) => "skipped",
                None => "todo",
            },
            advice: self.advise(s, registry),
            adjustable: self.can_adjust(s.number),
            preview_sd: self
                .recipe
                .entries()
                .iter()
                .rev()
                .filter(|entry| entry.step == s.number)
                .find_map(|entry| entry.preview_sd.clone()),
            available_after_previous: match s.number {
                12 => self.identity.is_some() && !self.ctx.stretched,
                8 => self.star_engine_available && self.recipe.last_action(9) != Some(Action::Applied),
                _ => false,
            },
            frame: None,
        }
    }

    pub fn view(&self, registry: &Registry) -> ProjectView {
        let img = self.current.image();
        let steps = STEPS
            .iter()
            .chain([&DUST, &OPTICS])
            .map(|s| self.step_view(s, registry))
            .collect();
        let history = self.recipe.entries().iter().map(HistoryLine::from).collect();
        ProjectView {
            name: self.name.clone(),
            width: img.width(),
            height: img.height(),
            channels: img.channels(),
            stretched: self.ctx.stretched,
            can_restart_stretch: self.before_stretch.is_some(),
            last_color: self.color.is_some(),
            color_filter_changed: self.color_filter_changed(),
            last_boost: self.last_image_step() == Some(9),
            has_star_layers: self.star_layers.is_some(),
            sky: self.wcs.map(|wcs| SkyView {
                center: wcs.pixel_to_sky((img.width() - 1) as f64 / 2.0, (img.height() - 1) as f64 / 2.0),
                scale: wcs.scale(),
                rotation: wcs.rotation(),
            }),
            noise_replays_later: self.noise_replays_later(),
            can_compare: self.can_compare(),
            stretch_result_custom: self.stretch_result_custom(),
            green_intensity: self.green_source().map(|_| self.green_intensity),
            green_suggested: self.green_source().is_some()
                && self.green_suggested
                && self.green_intensity == 0
                && self.can_suggest_green(),
            analysis: self.analysis.clone(),
            proposed: self.analysis.as_ref().map(|analysis| {
                let mut identity = Identity::proposed(analysis);
                if let Some(choice) = &self.filter_proposal {
                    identity.image_type = Self::proposed_type(identity.image_type, choice);
                    identity.filter_choice = Some(choice.clone());
                }
                identity
            }),
            identity: self.identity.clone(),
            steps,
            history,
            restorable: Vec::new(),
            future_history: Vec::new(),
            can_redo: false,
            can_undo: false,
            revision: 0,
        }
    }

    /// Si le dernier changement d’image est un étirement, indique sa provenance.
    pub fn stretch_result_custom(&self) -> Option<bool> {
        self.last_image_step()
            .filter(|&step| step == 7)
            .and_then(|_| self.recipe.entries().iter().rev().find(|e| e.process == "stretch.ghs"))
            .map(|e| e.params["custom"].as_bool().unwrap_or(false))
    }

    /// Le comparateur superpose l'image d'avant et la courante : il faut la même taille,
    /// ou un recadrage sans rotation (l'image d'avant est alors décalée).
    fn can_compare(&self) -> bool {
        self.previous.as_ref().is_some_and(|prev| {
            let (a, b) = (prev.image(), self.current.image());
            self.previous_offset.is_some() || (a.width(), a.height()) == (b.width(), b.height())
        })
    }

    /// Repart de l'image d'avant quand cette étape est le dernier traitement
    /// appliqué. L'identification et l'export ne remplacent pas cette image.
    pub fn can_adjust(&self, step: u8) -> bool {
        self.has_recorded_settings(step) && self.can_run(step).is_ok()
    }

    // Un profil appliqué reste consultable après réouverture, même si
    // l'identification actuelle ne permet plus de relancer le traitement.
    fn has_recorded_settings(&self, step: u8) -> bool {
        self.can_adjust_last(step) || (step == 6 && self.noise_replays_later())
    }

    fn can_adjust_last(&self, step: u8) -> bool {
        self.previous.is_some()
            && self.recipe.last_action(step) == Some(Action::Applied)
            && self.last_image_step() == Some(step)
    }

    /// La navigation peut omettre des étapes. En revanche, revenir en arrière
    /// exige leur image de départ, même si la commande vient directement de l'IPC.
    pub fn can_run(&self, step: u8) -> Result<(), UiMessage> {
        if step == 4 && !self.color_available() {
            return Err(UiMessage::new(
                "error.colour.linearRequired",
                "L’équilibrage nécessite une image couleur linéaire.",
            ));
        }
        self.check_order(step)
    }

    fn check_order(&self, step: u8) -> Result<(), UiMessage> {
        let last = self.last_image_step();
        let out_of_order = || {
            UiMessage::new(
                "error.step.order",
                "Retrouve l’image de départ de cette étape dans l’historique.",
            )
        };
        if matches!(step, 1 | 10) {
            return Ok(());
        }
        if let Some(layers) = &self.star_layers {
            if !matches!(step, 8 | 9) {
                return Err(out_of_order());
            }
            layers.validate_for(self.current.image())?;
        }
        if step == 6 && self.noise_replays_later() {
            return Ok(());
        }
        match step {
            3 if self.ctx.stretched => Err(UiMessage::new(
                "error.gradient.removeLinear",
                "Le gradient se retire sur l’image linéaire.",
            )),
            5 if self.ctx.stretched => Err(UiMessage::new(
                "error.sharp.linearRequired",
                "La déconvolution utilise l’image linéaire.",
            )),
            6 if self.ctx.stretched => Err(UiMessage::new(
                "error.noise.beforeRequired",
                "Le débruitage nécessite l’image linéaire avant cette étape.",
            )),
            2..=6 => {
                // Les étapes 12 et 11 se placent entre le recadrage et le gradient.
                let earlier = last.is_none_or(|n| if matches!(n, 11 | 12) { step > 2 } else { n < step });
                if !self.ctx.stretched && (earlier || self.can_adjust_last(step)) {
                    Ok(())
                } else {
                    Err(out_of_order())
                }
            }
            7 if !self.ctx.stretched || self.can_adjust_last(7) => Ok(()),
            7 => Err(out_of_order()),
            8 if self.ctx.stretched
                && self.recipe.last_action(9) != Some(Action::Applied)
                && (self.star_layers.is_none() || self.can_adjust_last(8)) =>
            {
                Ok(())
            }
            8 => Err(UiMessage::new(
                "error.stars.order",
                "Sépare les étoiles après l’étirement et avant la finition.",
            )),
            9 if self.ctx.stretched => Ok(()),
            9 => Err(UiMessage::new(
                "error.finish.stretchFirst",
                "Étire l’image avant de sublimer l’objet.",
            )),
            11 if self.optics_available() => Ok(()),
            11 => Err(UiMessage::new(
                "error.optics.order",
                "La correction optique se fait après le recadrage et avant le retrait du gradient.",
            )),
            12 if self.dust_available() => Ok(()),
            12 => Err(UiMessage::new(
                "error.dust.reviewAfterCrop",
                "Reviens au recadrage pour examiner les poussières.",
            )),
            _ => Err(UiMessage::new("error.step.unknown", "étape inconnue")),
        }
    }

    fn noise_checkpoint(&self) -> Option<&NoiseCheckpoint> {
        self.noise_checkpoint.as_ref().filter(|checkpoint| {
            self.recipe
                .entries()
                .get(checkpoint.index)
                .is_some_and(|entry| entry.step == 6 && entry.action == Action::Applied)
                && self.recipe.last_action(6) == Some(Action::Applied)
                && self.recipe.entries()[checkpoint.index + 1..].iter().all(|entry| {
                    entry.action == Action::Skipped
                        || matches!(
                            (entry.step, entry.process.as_str()),
                            (1 | 10, _) | (7, "stretch.ghs" | "stretch.green") | (9, "boost.objet")
                        )
                })
        })
    }

    pub fn noise_replays_later(&self) -> bool {
        self.noise_checkpoint().is_some() && self.last_image_step() != Some(6)
    }

    pub fn noise_result(&self) -> Option<Arc<Shown>> {
        self.noise_checkpoint().map(|checkpoint| checkpoint.after.clone())
    }

    /// Le rejeu est une seule action annulable. Son résultat intermédiaire
    /// existe déjà dans le point de reprise, sans ajouter une action fictive.
    fn replayed_noise_index(&self) -> Option<usize> {
        let checkpoint = self.noise_checkpoint()?;
        (self.last_image_step() != Some(6)).then_some(checkpoint.index + 1)
    }

    fn replayed_noise_snapshot(&self) -> Option<Self> {
        let index = self.replayed_noise_index()?;
        let checkpoint = self.noise_checkpoint()?;
        let mut p = self.clone();
        p.recipe.truncate(index);
        p.current = checkpoint.after.clone();
        p.previous = Some(checkpoint.before.clone());
        p.previous_offset = None;
        p.identity = checkpoint.identity.clone();
        p.ctx = checkpoint.context.clone();
        p.before_stretch = None;
        p.stretch_reference = Arc::default();
        p.stretch_draft = None;
        p.green_original = None;
        p.green_intensity = 0;
        p.green_suggested = false;
        p.star_layers = None;
        p.finish_preview = None;
        p.preview = None;
        Some(p)
    }

    pub fn rewind_noise_for_replay(&mut self) -> Result<Vec<Entry>, ProcessError> {
        let checkpoint = self.noise_checkpoint().cloned().ok_or_else(|| {
            ProcessError::Failed(UiMessage::new(
                "error.noise.beforeUnavailable",
                "Image avant la réduction du bruit indisponible.",
            ))
        })?;
        let later = self.recipe.entries()[checkpoint.index + 1..].to_vec();
        self.recipe.truncate(checkpoint.index);
        self.current = checkpoint.before;
        self.ctx = checkpoint.context;
        self.identity = checkpoint.identity;
        self.previous = None;
        self.previous_offset = None;
        self.before_stretch = None;
        self.noise_checkpoint = None;
        Ok(later)
    }

    pub fn use_saved_identity(&mut self, entry: &Entry) -> Result<(), ProcessError> {
        let identity: Identity = serde_json::from_value(entry.params.clone())
            .map_err(|error| ProcessError::BadParams(error.to_string().into()))?;
        self.ctx.object = identity.object_kind;
        self.ctx.narrowband = identity.image_type == ImageType::BiBand;
        self.stretch_reference = Arc::new(OnceLock::new());
        self.identity = Some(identity);
        Ok(())
    }

    pub fn dust_available(&self) -> bool {
        self.identity.is_some()
            && !self.ctx.stretched
            && self.recipe.last_action(2).is_some()
            && (matches!(self.last_image_step(), None | Some(2)) || self.can_adjust_last(DUST.number))
    }

    pub fn optics_available(&self) -> bool {
        self.identity.is_some()
            && !self.ctx.stretched
            && self.recipe.last_action(2).is_some()
            && matches!(self.last_image_step(), None | Some(2 | 11 | 12))
    }

    fn last_image_step(&self) -> Option<u8> {
        self.recipe
            .entries()
            .iter()
            .rev()
            .find(|e| {
                ((2..=9).contains(&e.step) || e.step == OPTICS.number || e.step == DUST.number)
                    && (e.action == Action::Applied || e.step == 7)
            })
            .map(|e| e.step)
    }

    /// L'image de départ d'une étape : l'image d'avant si on ajuste la dernière étape faite,
    /// sinon l'image courante.
    pub fn source(&self, step: u8) -> Arc<Shown> {
        if step == 6
            && let Some(checkpoint) = self.noise_checkpoint()
        {
            return checkpoint.before.clone();
        }
        match (&self.previous, self.can_adjust_last(step)) {
            (Some(prev), true) => prev.clone(),
            _ => self.current.clone(),
        }
    }

    /// Réglages par défaut d'une étape. Si l'étape vient d'être faite : les réglages appliqués.
    /// `linked` (étirement) : force le choix « même courbe pour toutes les couleurs » ou non,
    /// et recalcule les réglages automatiques.
    pub fn default_params(&self, step: u8, linked: Option<bool>, registry: &Registry) -> Result<Params, UiMessage> {
        if step == 4 && self.color_filter_changed() {
            let mut params = self.suggested_params(step, linked, registry)?;
            if let Some(neutralize) = self
                .recipe
                .entries()
                .iter()
                .rev()
                .find(|e| e.step == 4 && e.action == Action::Applied)
                .and_then(|e| e.params.get("neutralize"))
                .filter(|v| v.is_boolean())
            {
                params["neutralize"] = neutralize.clone();
            }
            return Ok(params);
        }
        let p = registry
            .for_step(step)
            .ok_or(UiMessage::new("error.step.unavailable", "étape pas encore disponible"))?;
        if linked.is_none() && self.has_recorded_settings(step) {
            let last = self
                .recipe
                .entries()
                .iter()
                .rev()
                .find(|entry| {
                    entry.step == step
                        && (entry.process == p.id()
                            || (step == 6
                                && matches!(
                                    entry.process.as_str(),
                                    hp_process::denoise::legacy::ID
                                        | "noise.rc-astro.nxt"
                                        | "denoise.graxpert"
                                        | crate::graxpert::DENOISE
                                ))
                            || (step == 5
                                && matches!(
                                    entry.process.as_str(),
                                    hp_process::deconvolution::LEGACY_ID | "sharp.rc-astro.bxt"
                                ))
                            || (step == 3
                                && matches!(
                                    entry.process.as_str(),
                                    "gradient.graxpert" | "gradient.graxpert.v2" | crate::graxpert::GRADIENT
                                ))
                            || (step == 4 && entry.process == "color.gaia"))
                })
                .ok_or(UiMessage::new(
                    "error.step.appliedSettingsMissing",
                    "réglages appliqués introuvables",
                ))?;
            recipe_validation::validate(last, self.current.image().channels())?;
            if step == 9 {
                let mut saved = BoostParams::parse(&last.params).map_err(UiMessage::from)?;
                let palette_reset = !saved.palette.supports(self.boost_bands());
                if palette_reset {
                    saved.palette = Palette::Natural;
                }
                let params = serde_json::to_value(saved).map_err(|e| e.to_string())?;
                let mut params = serde_json::to_value(self.boost_settings(&params)?).map_err(|e| e.to_string())?;
                if palette_reset {
                    params["paletteReset"] = serde_json::json!(true);
                }
                return Ok(params);
            }
            if step == 4 {
                return serde_json::to_value(self.color_settings(&last.params).map_err(UiMessage::from)?)
                    .map_err(UiMessage::unknown);
            }
            return Ok(last.params.clone());
        }
        self.suggested_params(step, linked, registry)
    }

    pub fn suggested_params(&self, step: u8, linked: Option<bool>, registry: &Registry) -> Result<Params, UiMessage> {
        let p = registry
            .for_step(step)
            .ok_or(UiMessage::new("error.step.unavailable", "étape pas encore disponible"))?;
        if step == 6 {
            return Ok(crate::noise_preview::defaults(&self.ctx));
        }
        if step == 4 {
            return serde_json::to_value(self.color_settings(&Params::Null).map_err(UiMessage::from)?)
                .map_err(UiMessage::unknown);
        }
        if step == 9 {
            return serde_json::to_value(self.boost_settings(&Params::Null)?).map_err(UiMessage::unknown);
        }
        if step == 7 {
            return self
                .stretch_basis(self.source(step))
                .automatic(linked, &Job::new())
                .map_err(UiMessage::from);
        }
        Ok(p.default_params(self.source(step).image(), &self.ctx))
    }

    /// `source` : l'image linéaire à étirer.
    pub fn stretch_basis(&self, source: Arc<Shown>) -> StretchBasis {
        let before = self
            .noise_checkpoint
            .as_ref()
            .filter(|checkpoint| Arc::ptr_eq(&checkpoint.after.pyramid, &source.pyramid))
            .and_then(|checkpoint| {
                let entry = self.recipe.entries().get(checkpoint.index)?;
                let settings = Settings::parse(&entry.params).ok()?;
                (entry.process == hp_process::denoise::ID).then(|| (checkpoint.before.clone(), settings.intensity))
            });
        StretchBasis {
            source,
            before,
            ctx: self.ctx.clone(),
        }
    }

    /// Passe une étape : une ligne dans l'historique, l'image ne change pas.
    pub fn skip(&mut self, step: u8) -> Result<(), UiMessage> {
        let s = by_number(step).ok_or(UiMessage::new("error.step.unknown", "étape inconnue"))?;
        if step == DUST.number && (!self.dust_available() || self.recipe.last_action(step).is_some()) {
            return Err(UiMessage::new(
                "error.dust.cannotSkip",
                "La vérification des poussières ne peut pas être passée ici.",
            ));
        }
        if !s.skippable || self.recipe.last_action(step).is_some() {
            return Err(UiMessage::new(
                "error.step.cannotSkip",
                format!("l'étape « {} » ne peut pas être passée", s.name),
            ));
        }
        self.check_order(step)?;
        if step == 7 {
            self.accept_existing_stretch();
        }
        self.recipe.push(Entry {
            step,
            action: Action::Skipped,
            preview_sd: None,
            quality: Some(quality::record(
                "",
                &Params::Null,
                Some(self.current.metrics()),
                self.current.metrics(),
                0,
                None,
            )),
            process: String::new(),
            label: format!("{} : étape passée", s.name),
            params: Params::Null,
            at: now_secs(),
            duration_ms: 0,
        });
        Ok(())
    }

    /// « Passer » déclare l'image déjà étirée ailleurs. Les pixels restent
    /// intacts, sans fabriquer de guide linéaire ni de réglage GHS.
    pub(crate) fn accept_existing_stretch(&mut self) {
        self.current = Arc::new(self.current.as_is());
        self.ctx.stretched = true;
        self.previous = None;
        self.previous_offset = None;
        self.preview = None;
        self.finish_preview = None;
        self.stretch_draft = None;
    }

    pub fn set_layers(&mut self, layers: crate::star_layers::Layers) {
        if let Some(q) = self
            .recipe
            .last_mut()
            .filter(|e| e.step == 8)
            .and_then(|e| e.quality.as_mut())
        {
            let a = layers.original.image().data();
            let b = layers.object.image().data();
            let s = layers.stars.image().data();
            let stride = a.len().div_ceil(16384);
            let mut error = 0.;
            let mut count = 0;
            for i in (0..a.len()).step_by(stride) {
                let delta = b[i] + s[i] - a[i];
                if delta.is_finite() {
                    error += (delta as f64).powi(2);
                    count += 1;
                }
            }
            if count > 0 {
                q.effects
                    .insert("recompositionRmse".into(), (error / count as f64).sqrt());
            }
        }
        self.star_layers = Some(layers);
    }

    /// Note un export dans l'historique (étape 10). L'image ne change pas.
    pub fn record_finish(&mut self, settings: Params) {
        if let Some(mut entry) = self.recipe.entries().last().filter(|e| e.step == 10).cloned() {
            if let (Some(dst), Some(src)) = (entry.params.as_object_mut(), settings.as_object()) {
                dst.extend(src.clone());
            }
            self.recipe.truncate(self.recipe.entries().len() - 1);
            self.recipe.push(entry);
        }
    }

    pub fn linear_guide(&self) -> Option<Arc<Shown>> {
        self.before_stretch
            .as_ref()
            .filter(|b| !self.cropped_since(b.recipe_len))
            .map(|b| b.image.clone())
    }

    fn cropped_since(&self, index: usize) -> bool {
        self.recipe.entries()[index..]
            .iter()
            .any(|e| e.step == 2 && e.action == Action::Applied)
    }

    #[cfg(test)]
    pub fn exported(&mut self, formats: &[ExportFormat], files: &[String], duration_ms: u64) {
        let shown = self.current.clone();
        self.export_measured(formats, files, duration_ms, shown.image());
    }

    pub fn export_measured(&mut self, formats: &[ExportFormat], files: &[String], duration_ms: u64, painted: &Image) {
        let after = quality::measure(painted);
        let names: Vec<_> = formats.iter().map(|f| f.label()).collect();
        let mut report = quality::record(
            "export",
            &Params::Null,
            Some(self.current.metrics()),
            &after,
            duration_ms,
            None,
        );
        for f in formats {
            let bits = match f {
                ExportFormat::Jpeg | ExportFormat::Png => 8.,
                ExportFormat::Tiff16 => 16.,
                ExportFormat::Fits | ExportFormat::Xisf => 32.,
            };
            report.effects.insert(format!("bitsPerChannel.{}", f.extension()), bits);
        }
        self.recipe.push(Entry {
            step: 10,
            action: Action::Applied,
            quality: Some(report),
            preview_sd: recipe_sd::export(painted),
            process: "export".into(),
            label: format!("Image exportée : {}", names.join(", ")),
            params: serde_json::json!({ "formats": formats, "files": files }),
            at: now_secs(),
            duration_ms,
        });
    }

    fn proposed_type(estimate: ImageType, filter: &hp_analyze::filter::FilterChoice) -> ImageType {
        if estimate == ImageType::Mono {
            return estimate;
        }
        if filter.kind == hp_analyze::filter::FilterKind::DualBand {
            ImageType::BiBand
        } else if filter.confirmed {
            ImageType::Osc
        } else {
            estimate
        }
    }

    fn image_type(&self) -> Option<ImageType> {
        self.identity.as_ref().map(|id| id.image_type).or_else(|| {
            let estimate = self.analysis.as_ref()?.image_type.kind;
            Some(
                self.filter_proposal
                    .as_ref()
                    .map_or(estimate, |c| Self::proposed_type(estimate, c)),
            )
        })
    }

    pub(crate) fn project_filter(&self) -> Filter {
        let choice = match &self.identity {
            Some(id) => id.filter_choice.as_ref(),
            None => self.filter_proposal.as_ref(),
        };
        if let Some(choice) = choice {
            // Une composition déjà décrite par le fichier garde son mode couleur.
            if !choice.confirmed {
                match hp_analyze::filter::normalize(&choice.raw).as_str() {
                    "sho" => return Filter::Sho,
                    "hoo" => return Filter::Hoo,
                    _ => {}
                }
            }
            return Filter::from_kind(choice.kind);
        }
        Filter::from_header(
            self.analysis.as_ref().and_then(|a| a.header.filter.as_deref()),
            self.identity
                .as_ref()
                .is_some_and(|id| id.image_type == ImageType::BiBand),
        )
    }

    pub fn color_settings(&self, params: &Params) -> Result<ColorParams, ProcessError> {
        let header = self.analysis.as_ref().map(|analysis| &analysis.header);
        let mut settings = ColorParams::parse(params)?;
        if params.get("filter").is_none() {
            settings.filter = self.project_filter();
        }
        settings.camera = header.and_then(|h| h.camera.clone());
        Ok(settings)
    }

    fn boost_bands(&self) -> Bands {
        if self.current.image().channels() == 1 || self.image_type() == Some(ImageType::Mono) {
            return Bands::Mono;
        }
        if self.identity.as_ref().is_some_and(|id| id.image_type == ImageType::Osc) {
            return Bands::Broadband;
        }
        let narrowband = self.image_type() == Some(ImageType::BiBand);
        let from_recipe = self
            .recipe
            .entries()
            .iter()
            .rev()
            .find(|e| e.step == 4 && e.action == Action::Applied)
            .and_then(|e| ColorParams::parse(&e.params).ok())
            .map(|p| p.filter);
        let filter = from_recipe
            .filter(|f| !narrowband || matches!(f, Filter::Sho | Filter::Hoo | Filter::DualBand))
            .unwrap_or_else(|| self.project_filter());
        match filter {
            Filter::DualBand => Bands::Dual,
            Filter::Sho => Bands::Sho,
            Filter::Hoo => Bands::Hoo,
            _ => Bands::Broadband,
        }
    }

    pub fn boost_settings(&self, params: &Params) -> Result<BoostParams, UiMessage> {
        self.can_run(9)?;
        let bands = self.boost_bands();
        let wide = self.ctx.object == ObjectKind::Nebula;
        let mut settings = if params.is_null() {
            BoostParams::for_image(self.source(9).image(), self.ctx.object, bands)
        } else {
            BoostParams::parse(params).map_err(UiMessage::from)?
        };
        settings.bands = bands;
        settings.wide = wide;
        if bands == Bands::Mono {
            settings.saturation = 0;
            settings.hues = [0; 6];
            settings.saturation_profile = None;
            settings.hue_profiles = None;
        }
        settings.validate().map_err(UiMessage::from)?;
        Ok(settings)
    }

    pub fn color_available(&self) -> bool {
        !self.ctx.stretched && self.image_type() != Some(ImageType::Mono) && self.current.image().channels() == 3
    }

    pub fn can_suggest_green(&self) -> bool {
        !matches!(self.image_type(), Some(ImageType::BiBand | ImageType::Mono))
    }

    pub fn green_source(&self) -> Option<Arc<Shown>> {
        (self.can_adjust(7)
            && self.ctx.stretched
            && self.current.image().channels() == 3
            && self.image_type() != Some(ImageType::Mono))
        .then(|| self.green_original.clone().unwrap_or_else(|| self.current.clone()))
    }

    /// Réduction du vert à refaire avec l’étirement. Sans demande, celle déjà appliquée est conservée.
    pub fn green_with_stretch(&self, wanted: Option<u8>) -> u8 {
        if self.source(7).image().channels() != 3 || self.image_type() == Some(ImageType::Mono) {
            return 0;
        }
        wanted.unwrap_or(self.green_intensity)
    }

    /// Enregistre la finition de l’étirement. L’image linéaire et le réglage GHS
    /// de départ restent disponibles tant que l’étape est ajustable.
    pub fn apply_green(&mut self, label: String, params: Params, result: Shown, duration_ms: u64) {
        let source = self.green_original.clone().unwrap_or_else(|| self.current.clone());
        let intensity = params["intensity"].as_u64().unwrap_or(0) as u8;
        self.preview = None;
        self.current = if intensity == 0 {
            self.green_original.take().unwrap_or_else(|| Arc::new(result))
        } else {
            self.green_original.get_or_insert_with(|| self.current.clone());
            Arc::new(result)
        };
        self.green_intensity = intensity;
        self.recipe.push(Entry {
            step: 7,
            action: Action::Applied,
            preview_sd: recipe_sd::shown(&self.current, false),
            quality: Some(quality::record(
                "stretch.green",
                &params,
                Some(source.metrics()),
                self.current.metrics(),
                duration_ms,
                None,
            )),
            process: "stretch.green".into(),
            label,
            params,
            at: now_secs(),
            duration_ms,
        });
    }

    /// Enregistre l’étirement et la réduction du vert calculée avec lui. Les deux entrées de la recette
    /// arrivent ensemble : `withStretch` permet à l’historique de les montrer sur une seule ligne.
    pub fn apply_stretch(&mut self, process: &str, label: &str, params: Params, shown: Shown, finish: StretchFinish) {
        self.apply(7, process, label, params, shown, finish.duration_ms);
        self.green_suggested = finish.green_suggested;
        if let Some((intensity, result, duration_ms)) = finish.green {
            let params = serde_json::json!({ "intensity": intensity, "withStretch": true });
            self.apply_green(
                Green.history_label(self.current.image(), &params),
                params,
                result,
                duration_ms,
            );
        }
    }

    pub fn restart_stretch(&mut self) -> Result<(), UiMessage> {
        let start = self.before_stretch.take().ok_or(UiMessage::new(
            "error.stretch.beforeImageUnavailable",
            "Image avant étirement indisponible.",
        ))?;
        let identifications: Vec<_> = self.recipe.entries()[start.recipe_len..]
            .iter()
            .filter(|entry| entry.step == 1)
            .cloned()
            .collect();
        let cropped = self.cropped_since(start.recipe_len);
        self.recipe.truncate(start.recipe_len);
        self.current = start.image;
        // Une résolution astrométrique plus récente reste valable si la
        // géométrie n'a pas changé entre-temps.
        if cropped {
            self.crop_source_wcs = start.geometry.crop_source_wcs;
            if let Some(wcs) = start.geometry.wcs {
                self.set_wcs(wcs);
            } else {
                self.wcs = None;
                self.header.retain(|(key, _)| !hp_analyze::wcs::is_wcs_key(key));
                if let Some(analysis) = self.analysis.as_mut() {
                    analysis.scale_arcsec = None;
                    analysis.field_deg = None;
                }
            }
        }
        for mut identification in identifications {
            identification.quality = Some(quality::record(
                "identify",
                &identification.params,
                Some(self.current.metrics()),
                self.current.metrics(),
                0,
                None,
            ));
            self.recipe.push(identification);
        }
        self.previous = self
            .noise_checkpoint()
            .filter(|checkpoint| Arc::ptr_eq(&checkpoint.after, &self.current))
            .map(|checkpoint| checkpoint.before.clone());
        self.previous_offset = None;
        self.ctx.stretched = false;
        self.star_layers = None;
        self.finish_preview = None;
        self.preview = None;
        self.stretch_reference = Arc::new(OnceLock::new());
        self.stretch_draft = None;
        self.color = None;
        self.green_original = None;
        self.green_intensity = 0;
        self.green_suggested = false;
        Ok(())
    }

    /// Enregistre le résultat d'un traitement : il devient l'image courante.
    pub fn apply(&mut self, step: u8, process: &str, label: &str, params: Params, mut result: Shown, duration_ms: u64) {
        let source = self.source(step);
        let mut report = quality::record(
            process,
            &params,
            Some(source.metrics()),
            result.metrics(),
            duration_ms,
            source.preview_time(&result.pyramid),
        );
        quality::effects(&mut report, source.image(), result.image(), step);
        if step == 2
            && let Ok(crop) = hp_process::crop::CropParams::from_params(&params)
        {
            if !self.can_adjust_last(2) {
                self.crop_source_wcs = self.wcs;
            }
            if let Some(wcs) = self.crop_source_wcs {
                let w = crop.frame.width as f64 - 1.0;
                let h = crop.frame.height as f64 - 1.0;
                let rw = if matches!(crop.rotate, 90 | 270) { h } else { w };
                let original = |x: f64, y: f64| {
                    let x = if crop.mirror { rw - x } else { x };
                    let (u, v) = match crop.rotate {
                        90 => (y, h - x),
                        180 => (w - x, h - y),
                        270 => (w - y, x),
                        _ => (x, y),
                    };
                    [u + crop.frame.x as f64, v + crop.frame.y as f64]
                };
                self.set_wcs(wcs.remap(original(0.0, 0.0), original(1.0, 0.0), original(0.0, 1.0)));
            } else {
                self.wcs = None;
                self.header.retain(|(key, _)| !hp_analyze::wcs::is_wcs_key(key));
            }
        }
        self.preview = None;
        self.finish_preview = None;
        if matches!(step, 3 | 4 | 5 | 6 | 11 | 12) && !self.ctx.stretched {
            // Garder l’éclaircissement vu avant le traitement : le recalculer
            // masquerait la correction du gradient et changerait le « avant ».
            use crate::graxpert::display::Pair;
            result.stretch = if let Some(linked) = Pair::linked(step, process, &params) {
                Pair::new(source.clone(), result.pyramid.clone(), linked).stretch()
            } else if step == 4 {
                source.linked_stretch().clone()
            } else {
                source.stretch.clone()
            };
        }
        if step != 4 {
            self.color = None;
        }
        self.stretch_reference = Arc::new(OnceLock::new());
        self.stretch_draft = None;
        self.green_original = None;
        self.green_intensity = 0;
        self.green_suggested = false;
        // Recadrage sans rotation ni miroir : le comparateur pourra aligner l'image d'avant.
        let offset = hp_process::crop::CropParams::from_params(&params)
            .ok()
            .filter(|p| step == 2 && p.rotate == 0 && !p.mirror)
            .map(|p| (p.frame.x, p.frame.y));
        let result = Arc::new(result);
        if step == 6 {
            self.noise_checkpoint = Some(NoiseCheckpoint {
                before: self.source(6),
                after: result.clone(),
                index: self.recipe.entries().len(),
                context: self.ctx.clone(),
                identity: self.identity.clone(),
            });
        }
        if self.can_adjust_last(step) {
            // Nouveaux réglages pour la dernière étape : l'image d'avant ne change pas.
            self.current = result;
            self.previous_offset = offset;
            self.recipe.push(Entry {
                step,
                action: Action::Applied,
                quality: Some(report),
                preview_sd: recipe_sd::shown(&self.current, !self.ctx.stretched),
                process: process.into(),
                label: format!("{label} · réglages ajustés"),
                params,
                at: now_secs(),
                duration_ms,
            });
            return;
        }
        let mut before = std::mem::replace(&mut self.current, result);
        if !self.ctx.stretched && by_number(step).is_some_and(|s| s.phase == 2) {
            // Première étape de la phase 2 : le comparateur montre l'image linéaire telle qu'elle est
            // (presque noire), pour bien voir ce que l'étirement a révélé.
            self.before_stretch = Some(BeforeStretch {
                image: before.clone(),
                recipe_len: self.recipe.entries().len(),
                geometry: SkyGeometry {
                    wcs: self.wcs,
                    crop_source_wcs: self.crop_source_wcs,
                },
            });
            self.ctx.stretched = true;
            before = Arc::new(before.as_is());
        }
        self.previous = Some(before);
        self.previous_offset = offset;
        self.recipe.push(Entry {
            step,
            action: Action::Applied,
            quality: Some(report),
            preview_sd: recipe_sd::shown(&self.current, !self.ctx.stretched),
            process: process.into(),
            label: label.into(),
            params,
            at: now_secs(),
            duration_ms,
        });
    }
}

/// Ce qui accompagne un étirement : durée, vert réduit (intensité, image, durée) et suggestion.
pub struct StretchFinish {
    pub green: Option<(u8, Shown, u64)>,
    pub green_suggested: bool,
    pub duration_ms: u64,
}

pub struct Stretched {
    pub shown: Shown,
    pub finish: StretchFinish,
}

/// Étire l’image puis réduit le vert, en un seul calcul. `green` à 0 : étirement seul.
pub fn run_stretch(
    process: &dyn Process,
    source: &Shown,
    ctx: &Context,
    params: &Params,
    green: u8,
    suggest_green: bool,
    job: &Job,
) -> Result<Stretched, ProcessError> {
    let started = Instant::now();
    let work = if green == 0 { job.clone() } else { job.segment(0.0, 0.8) };
    let shown = run_step(process, 7, source.image(), ctx, params, &work)?;
    let green_suggested = suggest_green && green::detect(shown.image(), &work)?;
    let duration_ms = started.elapsed().as_millis() as u64;
    let green = if green == 0 {
        None
    } else {
        let started = Instant::now();
        let settings = serde_json::json!({ "intensity": green });
        let reduced = Green.run(shown.image(), &settings, &job.segment(0.8, 1.0))?;
        let reduced = Shown::new(reduced, true);
        reduced.metrics();
        Some((green, reduced, started.elapsed().as_millis() as u64))
    };
    Ok(Stretched {
        shown,
        finish: StretchFinish {
            green,
            green_suggested,
            duration_ms,
        },
    })
}

/// Lance un traitement sur une image. Fonction libre : elle tourne hors de tout verrou.
pub fn run_step(
    process: &dyn Process,
    step: u8,
    img: &Image,
    ctx: &Context,
    params: &Params,
    job: &Job,
) -> Result<Shown, ProcessError> {
    let out = process.run(img, params, job)?;
    let stretched = ctx.stretched || by_number(step).is_some_and(|s| s.phase == 2);
    Ok(Shown::new(out, stretched))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project() -> Project {
        let data = (0..300 * 200).map(|i| 0.03 + 0.001 * (i % 5) as f32).collect();
        Project::open("test.fits".into(), Image::from_planes(300, 200, 1, data).unwrap())
    }

    fn state(v: &ProjectView, n: u8) -> &'static str {
        v.steps[n as usize - 1].state
    }

    #[test]
    fn color_filter_preserves_processed_pixels_and_color_source() {
        use hp_analyze::filter::{FilterChoice, FilterKind};
        let mut p = Project::open("filtre.fits".into(), genfits::generate(128, 96));
        p.analysis = Some(hp_analyze::analyze(
            p.current.image(),
            &[("FILTER".into(), "LP".into())],
            &[],
        ));
        p.confirm(Identity::proposed(p.analysis.as_ref().unwrap()));
        for (step, process) in [(2, "crop"), (11, "optics.integrated.v7"), (3, "gradient.integre")] {
            p.apply(
                step,
                process,
                "Traitement conservé",
                Params::Null,
                Shown::new(genfits::generate(120, 88), false),
                1,
            );
        }
        p.apply(
            4,
            "color.balance",
            "Couleurs",
            serde_json::json!({"filter":"broadband","neutralize":false}),
            Shown::new(genfits::generate(120, 88), false),
            1,
        );
        let current = p.current.clone();
        let source = p.source(4);
        let recipe = p.recipe.clone();
        let header = p.header.clone();
        let choice = FilterChoice {
            raw: "faux nom source".into(),
            name: "ZWO Duo-Band".into(),
            kind: FilterKind::DualBand,
            confirmed: true,
            record: None,
            snapshot: None,
        };
        p.change_color_filter(choice.clone()).unwrap();
        assert!(Arc::ptr_eq(&p.current, &current));
        assert!(Arc::ptr_eq(&p.source(4), &source));
        assert_eq!(&p.recipe.entries()[..recipe.entries().len()], recipe.entries());
        assert_eq!(p.header, header);
        assert!(p.can_adjust(4));
        assert!(p.color_filter_changed());
        assert_eq!(p.identity.as_ref().unwrap().filter_choice.as_ref().unwrap().raw, "LP");
        assert_eq!(p.identity.as_ref().unwrap().image_type, ImageType::BiBand);
        assert_eq!(
            p.default_params(4, None, &Registry::new()).unwrap()["filter"],
            "dual-band"
        );
        assert!(p.boost_bands() == Bands::Dual);
        assert_eq!(
            p.default_params(4, None, &Registry::new()).unwrap()["neutralize"],
            false
        );
        let before_invalid = p.recipe.clone();
        let mut invalid = choice.clone();
        invalid.name = "Nom\ninterdit".into();
        assert!(p.change_color_filter(invalid).is_err());
        assert_eq!(p.recipe, before_invalid);
        p.apply(
            6,
            "noise.integre",
            "Bruit",
            Params::Null,
            Shown::new(genfits::generate(120, 88), false),
            1,
        );
        let late = p.recipe.clone();
        assert!(p.change_color_filter(choice).is_err());
        assert_eq!(p.recipe, late);
    }

    #[test]
    fn linear_corrections_keep_the_visible_source_curve() {
        for step in [3, 4, 5, 6, 11, 12] {
            let mut p = project();
            let source = p.current.clone();
            let mut image = source.image().clone();
            for value in image.data_mut() {
                *value *= 0.6;
            }
            let result = Shown::new(image, false);
            assert_ne!(source.stretch.transitions(), result.stretch.transitions());
            p.apply(step, "test.correction", "Correction", Params::Null, result, 0);
            assert_eq!(source.stretch.transitions(), p.current.stretch.transitions());
            let area = hp_preview::Region {
                x: 0.,
                y: 0.,
                w: 300.,
                h: 200.,
                out_w: 150,
                out_h: 100,
            };
            let before = hp_preview::render(&source.pyramid, &source.stretch, area);
            let after = hp_preview::render(&p.current.pyramid, &p.current.stretch, area);
            assert_ne!(before, after, "correction masquée à l’étape {step}");
            assert_eq!(
                before,
                hp_preview::render(
                    &p.previous.as_ref().unwrap().pyramid,
                    &p.previous.as_ref().unwrap().stretch,
                    area
                )
            );
        }
    }

    #[test]
    fn sharp_preview_reuses_only_the_same_source_area_and_star_protection() {
        use hp_analyze::{Frame, psf::Psf};
        use hp_process::deconvolution::{Settings, apply};

        let source = project().current;
        let psf = Some(Psf {
            fwhm: 3.4,
            beta: 2.8,
            count: 24,
        });
        assert!(source.psf.set(psf).is_ok());
        let mut frame = Frame {
            x: 15,
            y: 30,
            width: 80,
            height: 64,
        };
        for (x, strength, protect_stars) in [(15, 50, true), (15, 81, true), (15, 81, false), (85, 81, false)] {
            frame.x = x;
            let settings = Settings {
                strength,
                protect_stars,
            };
            let preview = source.sharp_preview(frame, settings).unwrap();
            assert_eq!(
                preview,
                apply(source.image(), frame, psf, settings, &Job::new()).unwrap()
            );
            assert!(
                source
                    .sharp_patch
                    .lock()
                    .unwrap()
                    .as_ref()
                    .unwrap()
                    .matches(frame, protect_stars)
            );
        }
        let other = project().current;
        assert!(other.sharp_patch.lock().unwrap().is_none());
        let zero = Settings {
            strength: 0,
            ..Settings::default()
        };
        assert_eq!(
            other.sharp_preview(frame, zero).unwrap(),
            hp_process::denoise::extract(other.image(), frame)
        );
        assert!(other.psf.get().is_none());
    }

    #[test]
    fn sharp_settings_are_adjustable_from_the_original_source() {
        for (id, settings) in [
            (
                "sharp.rc-astro.bxt",
                serde_json::json!({"engine":"bxt","stars":35,"details":65,"correctOnly":false}),
            ),
            (
                "sharp.deconvolution",
                serde_json::json!({"strength":81,"protectStars":true}),
            ),
            (
                "sharp.deconvolution.v2",
                serde_json::json!({"strength":89,"protectStars":false}),
            ),
        ] {
            let mut p = project();
            let original = p.current.clone();
            p.apply(
                5,
                id,
                "Netteté",
                settings.clone(),
                Shown::new(original.image().clone(), false),
                1,
            );
            assert!(p.can_adjust(5));
            assert!(Arc::ptr_eq(&original, &p.source(5)));
            assert_eq!(p.default_params(5, None, &Registry::new()).unwrap(), settings);
        }
    }

    #[test]
    fn filter_estimate_cannot_invent_a_palette_or_replace_a_composition() {
        for (raw, expected) in [
            ("S-H-O", Filter::Sho),
            ("HOO", Filter::Hoo),
            ("Antlia Tri-Band", Filter::Multiband),
            ("Inédit", Filter::Unknown),
        ] {
            let mut p = Project::open("test.fits".into(), Image::black(32, 32, 3).unwrap());
            p.analysis = Some(hp_analyze::analyze(
                p.current.image(),
                &[("FILTER".into(), raw.into())],
                &[],
            ));
            let mut identity = Identity::proposed(p.analysis.as_ref().unwrap());
            identity.image_type = ImageType::BiBand;
            p.confirm(identity);
            assert!(p.color_settings(&Params::Null).unwrap().filter == expected);
            if expected.unresolved() {
                assert!(p.boost_bands() == Bands::Broadband);
            }
        }
    }

    #[test]
    fn explicit_filter_choice_survives_recipe_without_touching_pixels_or_legacy_params() {
        let mut p = project();
        p.analysis = Some(hp_analyze::analyze(
            p.current.image(),
            &[("FILTER".into(), "Antlia Tri-Band".into())],
            &[],
        ));
        let original = p.current.image().clone();
        let mut identity = Identity::proposed(p.analysis.as_ref().unwrap());
        identity.filter_choice = Some(hp_analyze::filter::FilterChoice {
            raw: "Antlia Tri-Band".into(),
            name: "ZWO Duo-Band".into(),
            kind: hp_analyze::filter::FilterKind::DualBand,
            confirmed: true,
            record: None,
            snapshot: None,
        });
        p.confirm(identity.clone());
        assert_eq!(p.current.image(), &original);
        assert_eq!(
            serde_json::from_value::<Identity>(p.recipe.entries().last().unwrap().params.clone()).unwrap(),
            identity
        );
        assert!(p.color_settings(&Params::Null).unwrap().filter == Filter::DualBand);
        // A saved explicit choice of colour method wins over a newly interpreted header.
        assert!(
            p.color_settings(&serde_json::json!({"filter":"broadband"}))
                .unwrap()
                .filter
                == Filter::Broadband
        );
        let legacy: Identity =
            serde_json::from_value(serde_json::json!({"object":"M51","objectKind":"galaxy","imageType":"osc"}))
                .unwrap();
        assert!(legacy.filter_choice.is_none());
        assert!(serde_json::to_value(legacy).unwrap().get("filterChoice").is_none());
    }

    #[test]
    fn legacy_gaia_settings_keep_the_capture_filter_and_camera() {
        let mut p = project();
        p.analysis = Some(hp_analyze::analyze(
            p.current.image(),
            &[
                ("FILTER".into(), "UV/IR cut".into()),
                ("INSTRUME".into(), "Camera RGB".into()),
            ],
            &[],
        ));
        let legacy = serde_json::json!({"method": "gaia", "neutralize": false});
        let settings = p.color_settings(&legacy).unwrap();
        assert!(settings.filter == Filter::UvIr);
        assert_eq!(settings.camera.as_deref(), Some("Camera RGB"));
        assert!(!settings.neutralize);
        let selected = p.color_settings(&serde_json::json!({"filter": "broadband"})).unwrap();
        assert!(selected.filter == Filter::Broadband);
    }

    #[test]
    fn step_one_is_done_once_identity_is_confirmed() {
        let r = Registry::new();
        let mut p = project();
        p.analysis = Some(hp_analyze::analyze(
            p.current.image(),
            &[("OBJECT".into(), "M51".into())],
            &[],
        ));
        let v = p.view(&r);
        assert_eq!(state(&v, 1), "todo");
        assert_eq!(v.steps[0].advice.level, Level::Recommended);
        let id = Identity::proposed(p.analysis.as_ref().unwrap());
        assert_eq!(id.object, "M 51");
        assert_eq!(id.object_kind, ObjectKind::Galaxy);
        p.confirm(id);
        let v = p.view(&r);
        assert_eq!(state(&v, 1), "done");
        assert_eq!(p.ctx.object, ObjectKind::Galaxy);
        assert_eq!(v.history.len(), 2);
        assert_eq!(v.history[1].params, p.recipe.entries()[1].params);
        assert!(
            v.history[1]
                .label
                .starts_with("Identification validée : M 51 · galaxie")
        );
        assert!(v.steps[6].advice.sentence.contains("galaxie"));
    }

    #[test]
    fn opening_records_the_file() {
        let r = Registry::new();
        let v = project().view(&r);
        assert_eq!(state(&v, 7), "todo");
        assert_eq!(v.steps[6].advice.level, Level::Recommended);
        assert_eq!(v.steps[2].advice.level, Level::Available);
        assert_eq!(v.history.len(), 1);
        assert!(!v.can_compare);
    }

    #[test]
    fn running_step_seven_stretches_and_records() {
        let r = Registry::new();
        let mut p = project();
        let params = p.default_params(7, None, &r).unwrap();
        let process = r.for_step(7).unwrap();
        let shown = run_step(process.as_ref(), 7, p.current.image(), &p.ctx, &params, &Job::new()).unwrap();
        p.apply(7, process.id(), process.done_label(), params, shown, 5);
        let v = p.view(&r);
        assert_eq!(state(&v, 7), "done");
        assert!(v.stretched && v.can_compare);
        assert_eq!(v.stretch_result_custom, Some(false));
        assert_eq!(v.history.last().unwrap().label, "Image étirée (GHS)");
        assert_eq!(v.steps[6].advice.level, Level::Available);
    }

    #[test]
    fn recadrage_ajustable_et_comparable() {
        let r = Registry::new();
        let mut p = project();
        let crop = r.for_step(2).unwrap();
        let params = serde_json::json!({
            "frame": { "x": 10, "y": 20, "width": 200, "height": 100 },
            "auto": { "x": 0, "y": 0, "width": 300, "height": 200 },
            "ratio": "free", "rotate": 0, "mirror": false
        });
        let out = run_step(crop.as_ref(), 2, p.current.image(), &p.ctx, &params, &Job::new()).unwrap();
        p.apply(2, crop.id(), "Image recadrée", params.clone(), out, 1);
        let v = p.view(&r);
        assert_eq!((v.width, v.height), (200, 100));
        assert!(v.can_compare, "un recadrage sans rotation se compare");
        assert_eq!(p.previous_offset, Some((10, 20)));
        assert!(p.can_adjust(2));
        assert_eq!(p.source(2).image().width(), 300);
        // Avec une rotation, l'image d'avant ne peut plus être superposée.
        let mut turned = params.clone();
        turned["rotate"] = serde_json::json!(90);
        let out = run_step(crop.as_ref(), 2, p.source(2).image(), &p.ctx, &turned, &Job::new()).unwrap();
        p.apply(2, crop.id(), "Image recadrée", turned, out, 1);
        let v = p.view(&r);
        assert_eq!((v.width, v.height), (100, 200));
        assert!(!v.can_compare);
    }

    #[test]
    fn export_note_dans_l_historique_sans_changer_l_image() {
        let r = Registry::new();
        let mut p = project();
        assert_eq!(p.view(&r).steps[9].advice.level, Level::Available);
        p.exported(
            &[ExportFormat::Png, ExportFormat::Tiff16],
            &["M51.png".into(), "M51.tif".into()],
            12,
        );
        let v = p.view(&r);
        assert_eq!(state(&v, 10), "done");
        assert!(!p.can_adjust(10));
        assert!(p.previous.is_none());
        let last = p.recipe.entries().last().unwrap();
        assert_eq!(last.label, "Image exportée : PNG, TIFF 16 bits");
        assert_eq!(last.params["formats"], serde_json::json!(["png", "tiff16"]));
    }

    #[test]
    fn dust_is_optional_and_restarts_from_the_uncorrected_image() {
        let registry = Registry::new();
        let process = registry.for_step(DUST.number).unwrap();
        let mut p = project();
        p.confirm(Identity {
            filter_choice: None,
            object: "IC 443".into(),
            object_kind: ObjectKind::Nebula,
            image_type: ImageType::Mono,
        });
        assert!(!p.dust_available());
        p.skip(2).unwrap();
        let original = p.current.clone();
        let mut skipped = p.clone();
        skipped.skip(DUST.number).unwrap();
        assert!(Arc::ptr_eq(&skipped.current, &original));
        assert!(skipped.optics_available());
        assert!(p.dust_available());
        let params = serde_json::json!({"version":1,"width":300,"height":200,"channels":1,
            "zones":[{"x":145.5,"y":98,"radius":42,"sign":"dark","log_profile":vec![-0.01;15]}]});
        for _ in 0..2 {
            let source = p.source(DUST.number);
            assert!(Arc::ptr_eq(&original, &source));
            let out = run_step(
                process.as_ref(),
                DUST.number,
                source.image(),
                &p.ctx,
                &params,
                &Job::new(),
            )
            .unwrap();
            p.apply(DUST.number, process.id(), "ByeByeDonut", params.clone(), out, 1);
            assert!(p.can_adjust(DUST.number) && p.optics_available());
            assert!(!p.can_adjust(2));
            assert_eq!(p.default_params(DUST.number, None, &registry).unwrap(), params);
            assert!(p.skip(DUST.number).is_err());
        }
        let corrected = p.current.clone();
        assert_ne!(original.image(), corrected.image());
        assert!(Arc::ptr_eq(&corrected, &p.source(11)));
        let out = Shown::new(corrected.image().clone(), false);
        p.apply(11, "optics.integrated.v6", "Optique", Params::Null, out, 1);
        assert!(!p.dust_available());
    }

    #[test]
    fn optics_requires_crop_decision_and_precedes_other_linear_treatments() {
        let registry = Registry::new();
        let mut p = project();
        p.confirm(Identity {
            filter_choice: None,
            object: "NGC 7000".into(),
            object_kind: ObjectKind::Nebula,
            image_type: ImageType::Osc,
        });
        let native = p.view(&registry).steps.pop().unwrap();
        assert_eq!(native.step.number, OPTICS.number);
        assert!(!native.bxt_available);
        assert_eq!(native.advice.level, Level::Unavailable);
        p.skip(2).unwrap();
        assert!(p.optics_available());
        p.optics_cli = Some(Cli {
            path: "rc-astro".into(),
            version: None,
        });
        let optics = p.view(&registry).steps.pop().unwrap();
        assert_eq!(optics.step.number, OPTICS.number);
        assert!(optics.bxt_available);
        assert_eq!(optics.advice.level, Level::Available);
        assert!(p.optics_available());
        let shown = Shown::new(p.current.image().clone(), false);
        p.apply(
            OPTICS.number,
            "optics.rc-astro.bxt",
            "Correction optique",
            serde_json::json!({"correctOnly": true}),
            shown,
            0,
        );
        assert_eq!(p.last_image_step(), Some(OPTICS.number));
        assert!(p.can_compare());
        let shown = Shown::new(p.current.image().clone(), false);
        p.apply(3, "gradient.integre", "Gradient", Params::Null, shown, 0);
        assert!(!p.optics_available());
    }

    #[test]
    fn skipping() {
        let r = Registry::new();
        let mut p = project();
        p.skip(5).unwrap();
        assert_eq!(state(&p.view(&r), 5), "skipped");
        assert!(p.skip(1).is_err());
        assert!(p.skip(10).is_err());
    }

    #[test]
    fn skipping_stretch_keeps_pixels_and_opens_stars_and_finishing() {
        let mut p = project();
        let image = p.current.clone();
        p.star_engine_available = true;
        assert!(p.can_run(8).is_err() && p.can_run(9).is_err());
        p.skip(7).unwrap();
        let v = p.view(&Registry::new());
        assert!(Arc::ptr_eq(&p.current.pyramid, &image.pyramid));
        assert_eq!(p.current.stretch.transitions(), image.raw.transitions());
        assert_eq!(state(&v, 7), "skipped");
        assert!(v.stretched && !v.can_restart_stretch && p.linear_guide().is_none());
        assert!(p.skip(7).is_err() && p.can_run(7).is_err());
        for n in [8, 9] {
            assert_ne!(v.steps[n - 1].advice.level, Level::Unavailable);
            assert!(p.can_run(n as u8).is_ok());
        }
        p.skip(8).unwrap();
        assert!(p.can_run(9).is_ok());
    }

    #[test]
    fn earlier_steps_require_restoring_their_source() {
        let mut p = project();
        assert!(p.can_run(10).is_ok());
        assert!(p.can_run(11).is_err() && p.can_run(12).is_err());
        p.apply(3, "gradient.integre", "Gradient", Params::Null, p.current.as_is(), 0);
        assert!(p.can_run(2).is_err() && p.skip(2).is_err());
        assert_eq!(p.view(&Registry::new()).steps[1].advice.level, Level::Unavailable);
        assert!(p.can_run(3).is_ok());
        p.apply(7, "stretch.ghs", "Étirement", Params::Null, p.current.as_is(), 0);
        assert!(p.can_run(7).is_ok());
        let original = p.current.clone();
        p.apply(8, "stars.starnet", "Étoiles", Params::Null, p.current.as_is(), 0);
        p.set_layers(crate::star_layers::Layers::new(original, p.current.clone()));
        for step in [2, 3, 4, 5, 6, 7, 11, 12] {
            assert!(p.can_run(step).is_err(), "étape {step}");
        }
        assert!(p.can_run(8).is_ok());
        p.apply(9, "boost.objet", "Finition", Params::Null, p.current.as_is(), 0);
        p.exported(&[], &[], 0);
        assert!(p.can_run(8).is_err());
        assert!(p.can_run(9).is_ok() && p.can_run(10).is_ok());
    }

    #[test]
    fn green_correction_keeps_the_stretched_reference_and_ghs_settings() {
        let r = Registry::new();
        let data = [0.20_f32, 0.30, 0.21]
            .into_iter()
            .flat_map(|v| vec![v; 80 * 80])
            .collect();
        let image = Image::from_planes(80, 80, 3, data).unwrap();
        let mut p = Project::open("couleur.fits".into(), image.clone());
        let params = p.default_params(7, None, &r).unwrap();
        p.apply(
            7,
            "stretch.ghs",
            "Image étirée (GHS)",
            params.clone(),
            Shown::new(image, true),
            0,
        );
        let source = p.green_source().unwrap();
        let linear = p.source(7);
        let green = hp_process::green::Green;
        for intensity in [35, 75, 0] {
            let settings = serde_json::json!({ "intensity": intensity });
            let expected = green.run(source.image(), &settings, &Job::new()).unwrap();
            p.apply_green(
                green.history_label(source.image(), &settings),
                settings,
                Shown::new(expected.clone(), true),
                0,
            );
            assert_eq!(p.current.image(), &expected);
            assert!(Arc::ptr_eq(&p.green_source().unwrap(), &source));
            assert!(Arc::ptr_eq(&p.source(7), &linear));
            assert_eq!(p.default_params(7, None, &r).unwrap(), params);
        }
        assert!(Arc::ptr_eq(&p.current, &source));
    }

    #[test]
    fn stretch_and_green_are_applied_together() {
        let r = Registry::new();
        let data = [0.20_f32, 0.30, 0.21]
            .into_iter()
            .flat_map(|v| (0..80 * 80).map(move |i| v + (i % 97) as f32 * 1e-4))
            .collect();
        let mut p = Project::open("couleur.fits".into(), Image::from_planes(80, 80, 3, data).unwrap());
        let process = r.for_step(7).unwrap();
        let mut params = p.default_params(7, None, &r).unwrap();
        let apply = |p: &mut Project, params: &Params, wanted: Option<u8>| {
            let green = p.green_with_stretch(wanted);
            let source = p.source(7);
            let out = run_stretch(
                process.as_ref(),
                &source,
                &p.ctx,
                params,
                green,
                p.can_suggest_green(),
                &Job::new(),
            )
            .unwrap();
            p.apply_stretch(
                process.id(),
                "Image étirée (GHS)",
                params.clone(),
                out.shown,
                out.finish,
            );
        };
        let linear = p.current.clone();
        apply(&mut p, &params, None);
        assert_eq!(p.recipe.entries().last().unwrap().process, "stretch.ghs");
        assert_eq!(p.view(&r).green_intensity, Some(0));

        // Même résultat que les deux traitements appliqués l’un après l’autre.
        params["b"] = serde_json::json!(params["b"].as_f64().unwrap() + 1.0);
        apply(&mut p, &params, Some(40));
        let stretched = process.run(linear.image(), &params, &Job::new()).unwrap();
        let expected = Green
            .run(&stretched, &serde_json::json!({ "intensity": 40 }), &Job::new())
            .unwrap();
        assert_eq!(p.current.image(), &expected);
        assert_eq!(p.green_source().unwrap().image(), &stretched);
        assert_eq!(p.source(7).image(), linear.image());
        let entry = p.recipe.entries().last().unwrap();
        assert_eq!(
            (entry.process.as_str(), &entry.params["withStretch"]),
            ("stretch.green", &true.into())
        );

        // Le vert reste quand seul l’étirement change, et disparaît sur demande.
        params["b"] = serde_json::json!(params["b"].as_f64().unwrap() + 1.0);
        apply(&mut p, &params, None);
        assert_eq!(p.view(&r).green_intensity, Some(40));
        assert_eq!(p.default_params(7, None, &r).unwrap(), params);
        apply(&mut p, &params, Some(0));
        assert_eq!(p.view(&r).green_intensity, Some(0));
        assert_eq!(
            p.current.image(),
            &process.run(linear.image(), &params, &Job::new()).unwrap()
        );
    }

    #[test]
    fn cancelled_stretch_returns_no_result() {
        let job = Job::new();
        job.cancel();
        let r = Registry::new();
        let p = project();
        let params = p.default_params(7, None, &r).unwrap();
        let process = r.for_step(7).unwrap();
        let out = run_stretch(process.as_ref(), &p.current, &p.ctx, &params, 0, false, &job);
        assert!(matches!(out, Err(ProcessError::Cancelled)));
    }

    #[test]
    fn restart_stretch_restores_prepared_pixels_and_keeps_reidentification() {
        let r = Registry::new();
        let mut p = project();
        // Une préparation appliquée avant l’étirement doit rester la source.
        let prepared = Image::from_planes(300, 200, 1, vec![0.06; 300 * 200]).unwrap();
        p.apply(
            4,
            "color.balance",
            "Préparation",
            Params::Null,
            Shown::new(prepared.clone(), false),
            0,
        );
        let source = p.current.clone();
        let process = r.for_step(7).unwrap();
        let params = p.default_params(7, None, &r).unwrap();
        let out = run_step(process.as_ref(), 7, source.image(), &p.ctx, &params, &Job::new()).unwrap();
        p.apply(7, process.id(), process.done_label(), params, out, 0);
        p.skip(8).unwrap();
        let out = Shown::new(p.current.image().clone(), true);
        p.apply(9, "boost.objet", "Objet sublimé", Params::Null, out, 0);
        p.exported(&[], &[], 0);
        p.confirm(Identity {
            filter_choice: None,
            object: "NGC 7000".into(),
            object_kind: ObjectKind::Nebula,
            image_type: ImageType::Mono,
        });

        assert!(p.view(&r).can_restart_stretch);
        p.restart_stretch().unwrap();
        let view = p.view(&r);
        assert!(Arc::ptr_eq(&p.current, &source));
        assert_eq!(view.identity.unwrap().object, "NGC 7000");
        assert_eq!(view.steps[3].state, "done");
        assert!(view.steps[6..].iter().all(|step| step.state == "todo"));
        assert!(!view.stretched && !view.can_compare && !view.can_restart_stretch);
        assert!(p.restart_stretch().is_err());

        let params = p.default_params(7, None, &r).unwrap();
        let out = run_step(process.as_ref(), 7, p.current.image(), &p.ctx, &params, &Job::new()).unwrap();
        p.apply(7, process.id(), process.done_label(), params, out, 0);
        assert_eq!(p.source(7).image(), &prepared);
        assert!(p.can_adjust(7));
    }

    #[test]
    fn reidentification_keeps_ghs_adjustable_until_a_new_image_treatment() {
        let r = Registry::new();
        let process = r.for_step(7).unwrap();
        let mut p = project();
        let original = p.current.clone();
        let params = p.default_params(7, None, &r).unwrap();
        let out = run_step(process.as_ref(), 7, original.image(), &p.ctx, &params, &Job::new()).unwrap();
        p.apply(7, process.id(), process.done_label(), params.clone(), out, 0);
        let before = p.source(7);
        assert_eq!(before.image(), original.image());
        p.confirm(Identity {
            filter_choice: None,
            object: "NGC 7000".into(),
            object_kind: ObjectKind::Nebula,
            image_type: ImageType::Mono,
        });
        assert!(p.view(&r).steps[6].adjustable);
        assert!(Arc::ptr_eq(&p.source(7), &before));
        assert_eq!(p.default_params(7, None, &r).unwrap(), params);
        let out = run_step(process.as_ref(), 7, p.source(7).image(), &p.ctx, &params, &Job::new()).unwrap();
        p.apply(7, process.id(), process.done_label(), params, out, 1);
        assert!(Arc::ptr_eq(&p.source(7), &before));
        assert!(p.recipe.entries().last().unwrap().label.ends_with("réglages ajustés"));
        let shown = Shown::new(p.current.image().clone(), true);
        p.apply(9, "boost.objet", "Objet sublimé", Params::Null, shown, 1);
        let stretch = &p.view(&r).steps[6];
        assert!(!stretch.adjustable);
        assert_eq!(stretch.advice.title, "Étirement appliqué");
    }

    #[test]
    fn confirmed_osc_overrides_old_narrowband_filter_and_palette() {
        let r = Registry::new();
        let img = Image::black(80, 80, 3).unwrap();
        let mut p = Project::open("couleurs.fits".into(), img.clone());
        p.confirm(Identity {
            filter_choice: None,
            object: "NGC 7000".into(),
            object_kind: ObjectKind::Nebula,
            image_type: ImageType::BiBand,
        });
        p.apply(
            4,
            "color.balance",
            "Canaux équilibrés",
            serde_json::json!({"filter":"dual-band"}),
            Shown::new(img.clone(), false),
            0,
        );
        p.apply(
            7,
            "stretch.ghs",
            "Image étirée (GHS)",
            Params::Null,
            Shown::new(img.clone(), true),
            0,
        );
        let mut settings = p.default_params(9, None, &r).unwrap();
        settings["palette"] = serde_json::json!("hoo");
        assert_eq!(p.boost_settings(&settings).unwrap().bands, Bands::Dual);
        p.apply(
            9,
            "boost.objet",
            "Palette HOO",
            settings.clone(),
            Shown::new(img, true),
            0,
        );

        p.confirm(Identity {
            filter_choice: None,
            object: "NGC 7000".into(),
            object_kind: ObjectKind::Nebula,
            image_type: ImageType::Osc,
        });
        assert!(p.boost_settings(&settings).is_err());
        let suggested = p.boost_settings(&Params::Null).unwrap();
        assert_eq!(suggested.bands, Bands::Broadband);
        let draft = p.default_params(9, None, &r).unwrap();
        assert_eq!(draft["bands"], "broadband");
        assert_eq!(draft["palette"], "natural");
        assert_eq!(draft["paletteReset"], true);
        assert!(
            p.recipe
                .entries()
                .iter()
                .any(|e| e.step == 9 && e.params["palette"] == "hoo")
        );
    }

    #[test]
    fn la_derniere_etape_faite_peut_etre_ajustee() {
        let r = Registry::new();
        let mut p = project();
        let ghs = r.for_step(7).unwrap();
        let params = p.default_params(7, None, &r).unwrap();
        let out = run_step(ghs.as_ref(), 7, p.current.image(), &p.ctx, &params, &Job::new()).unwrap();
        p.apply(7, ghs.id(), ghs.done_label(), params.clone(), out, 0);
        assert!(p.can_adjust(7));
        let linear = p.previous.clone().unwrap();
        // L’édition repart des réglages appliqués et de la source linéaire.
        assert_eq!(p.default_params(7, None, &r).unwrap(), params);
        assert!(Arc::ptr_eq(&p.source(7), &linear));
        // Refaire l'étape remplace l'image courante sans toucher à l'image d'avant.
        let automatic = params.clone();
        let mut params = params;
        params["custom"] = serde_json::Value::Bool(true);
        let out = run_step(ghs.as_ref(), 7, linear.image(), &p.ctx, &params, &Job::new()).unwrap();
        p.apply(7, ghs.id(), ghs.done_label(), params.clone(), out, 0);
        assert_eq!(p.default_params(7, None, &r).unwrap(), params);
        assert_eq!(p.suggested_params(7, None, &r).unwrap(), automatic);
        assert!(Arc::ptr_eq(p.previous.as_ref().unwrap(), &linear));
        assert!(p.recipe.entries().last().unwrap().label.ends_with("réglages ajustés"));
        assert!(p.view(&r).steps[6].adjustable);
        assert_eq!(p.stretch_result_custom(), Some(true));
        p.exported(&[], &[], 0);
        assert_eq!(p.stretch_result_custom(), Some(true));
    }
}
