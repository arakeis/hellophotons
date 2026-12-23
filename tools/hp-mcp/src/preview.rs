//! Aperçus sans état. Un fichier ouvert une fois par requête et une seule
//! courbe d'affichage pour les deux variantes, même sur une petite zone.
use crate::{ReadResult, Server, answer, diagnostics, library, processing::Processing};
use base64::{Engine, engine::general_purpose::STANDARD};
use hp_analyze::Frame;
use hp_core::{Image, Job};
use hp_preview::{ChannelStats, DisplayStretch, Pyramid, Region};
use rmcp::{
    RoleServer,
    model::{CallToolResult, ContentBlock},
    service::RequestContext,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io::Seek;

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PreviewInput {
    /// Chemin relatif de l'image FITS, XISF ou TIFF.
    path: String,
    #[serde(default)]
    view: View,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProcessingInput {
    /// Chemin relatif de l'image linéaire FITS, XISF ou TIFF.
    path: String,
    #[serde(default)]
    view: View,
    /// Au moins un traitement actif.
    processing: Processing,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CompareInput {
    /// Chemin relatif de l'image linéaire commune aux deux variantes.
    path: String,
    #[serde(default)]
    view: View,
    /// Première variante. L'original par défaut.
    #[serde(default)]
    a: Processing,
    /// Deuxième variante. Utiliser les mêmes options de détection pour A et B.
    b: Processing,
}

#[derive(Clone, Copy, Default, Deserialize, JsonSchema, Serialize)]
#[serde(rename_all = "lowercase")]
enum Display {
    /// Éclaircissement de l'original à 25 %, canaux liés pour l'équilibrage, affichage direct si GHS.
    #[default]
    Auto,
    /// Courbe d'écran du vert commune aux canaux.
    Linked,
    /// Aucun éclaircissement. Pour une image déjà étirée.
    Direct,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Area {
    x: usize,
    y: usize,
    #[schemars(range(min = 1))]
    width: usize,
    #[schemars(range(min = 1))]
    height: usize,
}

#[derive(Default, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
struct View {
    /// Rectangle entier en pixels de l'original. Origine en haut à gauche (0,0).
    region: Option<Area>,
    /// Plus grand côté du rendu en pixels, de 64 à 1024. Par défaut 768, sans agrandissement.
    #[schemars(range(min = 64, max = 1024))]
    max_side: Option<usize>,
    display: Display,
    /// Convertir seulement le rendu en niveaux de gris.
    monochrome: bool,
}

impl View {
    fn frame(&self, img: &Image) -> ReadResult<Frame> {
        let Some(r) = &self.region else {
            return Ok(Frame::full(img));
        };
        if r.width == 0
            || r.height == 0
            || r.x >= img.width()
            || r.y >= img.height()
            || r.width > img.width() - r.x
            || r.height > img.height() - r.y
        {
            return Err("La zone doit être non vide et entièrement dans l'image.");
        }
        Ok(Frame {
            x: r.x,
            y: r.y,
            width: r.width,
            height: r.height,
        })
    }
}

pub struct Request {
    path: String,
    view: View,
    variants: Vec<Processing>,
}

impl From<PreviewInput> for Request {
    fn from(p: PreviewInput) -> Self {
        Self {
            path: p.path,
            view: p.view,
            variants: vec![],
        }
    }
}
impl From<ProcessingInput> for Request {
    fn from(p: ProcessingInput) -> Self {
        Self {
            path: p.path,
            view: p.view,
            variants: vec![p.processing],
        }
    }
}
impl From<CompareInput> for Request {
    fn from(p: CompareInput) -> Self {
        Self {
            path: p.path,
            view: p.view,
            variants: vec![p.a, p.b],
        }
    }
}

impl Server {
    pub async fn preview(&self, req: Request, ctx: RequestContext<RoleServer>) -> CallToolResult {
        let job = Job::new();
        tokio::select! {
            _ = ctx.ct.cancelled() => {
                job.cancel();
                answer(Err("Aperçu annulé."))
            },
            result = self.calculate(req,job.clone()) => result.unwrap_or_else(|e| answer(Err(e)))
        }
    }

    async fn calculate(&self, mut req: Request, job: Job) -> ReadResult<CallToolResult> {
        let diffuse = req.validate()?;
        let guard = self.compute.clone().acquire_owned().await.expect("sémaphore ouvert");
        let (format, mut file) = self.library.open_image(&req.path)?;
        let detector = if let Some(option) = diffuse {
            // Le clone partage le curseur. Revenir au début après lecture du compagnon.
            let handle = file.try_clone().map_err(|_| "Lecture des poussières impossible.")?;
            let report = self.detect(format, handle, option, true).await?;
            file.rewind().map_err(|_| "Relecture de l'image impossible.")?;
            Some(report)
        } else {
            None
        };
        tokio::task::spawn_blocking(move || {
            let _guard = guard;
            let source = diagnostics::decode(format, library::read_bytes(file)?)?;
            req.render(source, detector.as_ref(), &job)
        })
        .await
        .map_err(|_| "Calcul de l'aperçu interrompu.")?
    }
}

impl Request {
    // Une seule détection partagée par les deux variantes. Ne jamais associer
    // un numéro de zone au profil d'une autre recherche.
    fn validate(&mut self) -> ReadResult<Option<bool>> {
        if !(64..=1024).contains(&self.view.max_side.unwrap_or(768)) {
            return Err("maxSide doit être compris entre 64 et 1024 pixels.");
        }
        if self.variants.is_empty() {
            self.variants.push(Processing::default());
        } else if self.variants.iter().all(Processing::is_original) {
            return Err("Active au moins un traitement ou utilise get_preview.");
        }
        let mut diffuse = None;
        for variant in &self.variants {
            variant.validate()?;
            if let Some(d) = &variant.dust
                && diffuse.replace(d.diffuse).is_some_and(|other| other != d.diffuse)
            {
                return Err("Garde la même option diffuse pour les deux sélections de poussières.");
            }
        }
        if self.variants.iter().any(|v| v.stretch) && matches!(self.view.display, Display::Linked) {
            return Err("Utilise l’affichage direct ou automatique avec le GHS.");
        }
        Ok(diffuse)
    }

    fn render(self, source: hp_io::ImageFile, detector: Option<&Value>, job: &Job) -> ReadResult<CallToolResult> {
        let img = &source.image;
        let frame = self.view.frame(img)?;
        let longest = frame.width.max(frame.height);
        let factor = self.view.max_side.unwrap_or(768).min(longest) as f64 / longest as f64;
        let scale = |v: usize| ((v as f64 * factor).round() as usize).max(1);
        let (width, height) = (scale(frame.width), scale(frame.height));
        let analysis = hp_analyze::analyze(img, &source.header, &source.properties);
        let display = match self.view.display {
            Display::Auto if self.variants.iter().any(|v| v.stretch) => Display::Direct,
            Display::Auto if self.variants.iter().any(|v| v.color) => Display::Linked,
            mode => mode,
        };
        let stretch = match display {
            Display::Direct => DisplayStretch::identity(img.channels()),
            Display::Auto | Display::Linked => {
                let curve = DisplayStretch::auto(&ChannelStats::measure(img, 16), 0.25);
                if matches!(display, Display::Linked) {
                    curve.linked_to_green()
                } else {
                    curve
                }
            }
        };
        let mut images = vec![];
        let mut metadata = vec![];
        let mut first = None;
        let mut difference = None;
        for (index, variant) in self.variants.iter().enumerate() {
            if job.is_cancelled() {
                return Err("Aperçu annulé.");
            }
            let processed = variant.apply(img, &analysis, detector, job)?;
            let tile = match processed {
                Some(image) if frame == Frame::full(img) => image,
                image => hp_process::denoise::extract(image.as_ref().unwrap_or(img), frame),
            };
            let pixels = render_rgb(tile, width, height, &stretch, self.view.monochrome);
            let encoded = encode_png(&pixels, width, height)?;
            images.push(ContentBlock::image(STANDARD.encode(encoded), "image/png"));
            metadata
                .push(json!({"label":if index==0{"A"}else{"B"},"original":variant.is_original(),"processing":variant}));
            if let Some(a) = first.take() {
                difference = Some(compare(a, &pixels));
            } else {
                first = Some(pixels);
            }
        }
        let mut result = CallToolResult::structured(json!({
            "path":self.path,"source":{"width":img.width(),"height":img.height(),"channels":img.channels(),
                "bayer":analysis.header.bayer},
            "region":frame,"width":width,"height":height,"display":display,
            "monochrome":self.view.monochrome || img.channels()==1,
            "images":metadata,"displayDifference":difference
        }));
        result.content.extend(images);
        Ok(result)
    }
}

fn render_rgb(img: Image, width: usize, height: usize, stretch: &DisplayStretch, mono: bool) -> Vec<u8> {
    let step = (img.width() as f64 / width as f64).max(img.height() as f64 / height as f64);
    let pyr = Pyramid::build(img, width.max(height));
    // Chaque réduction par deux ignore les demi-cellules du bord impair.
    // Borner la vue aux cellules disponibles évite de convertir la transparence en noir.
    let level = pyr.level_for(step);
    let extent = &pyr.levels()[level];
    let region = Region {
        x: 0.,
        y: 0.,
        w: (extent.width() << level) as f64,
        h: (extent.height() << level) as f64,
        out_w: width,
        out_h: height,
    };
    let rgba = hp_preview::render(&pyr, stretch, region);
    let mut rgb = Vec::with_capacity(width * height * 3);
    for p in rgba.as_chunks::<4>().0 {
        if mono {
            let y = (0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32).round() as u8;
            rgb.extend_from_slice(&[y; 3]);
        } else {
            rgb.extend_from_slice(&p[..3]);
        }
    }
    rgb
}

fn encode_png(rgb: &[u8], width: usize, height: usize) -> ReadResult<Vec<u8>> {
    const ERROR: &str = "Encodage PNG impossible.";
    let mut bytes = Vec::new();
    let mut enc = png::Encoder::new(&mut bytes, width as u32, height as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header().map_err(|_| ERROR)?;
    writer.write_image_data(rgb).map_err(|_| ERROR)?;
    writer.finish().map_err(|_| ERROR)?;
    Ok(bytes)
}

// Mesures sur les pixels d'écran envoyés, sans prétendre mesurer le signal physique.
fn compare(a: Vec<u8>, b: &[u8]) -> Value {
    let changed = a
        .as_chunks::<3>()
        .0
        .iter()
        .zip(b.as_chunks::<3>().0)
        .filter(|(p, q)| p != q)
        .count();
    let delta = a.iter().zip(b).map(|(p, q)| u64::from(p.abs_diff(*q))).sum::<u64>();
    json!({"changedPixels":changed,"meanAbsoluteChannelDelta8":delta as f64/b.len() as f64})
}
