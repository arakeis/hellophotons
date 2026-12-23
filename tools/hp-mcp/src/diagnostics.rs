use crate::{ReadResult, library::Library};
use hp_core::{Job, stats::median_in_place};
use hp_io::Format;
use serde_json::{Value, json};
use std::path::Path;

pub fn decode(format: Format, data: Vec<u8>) -> ReadResult<hp_io::ImageFile> {
    let file = match format {
        Format::Fits => hp_io::read_fits_bytes(&data).map_err(|_| "FITS illisible ou incompatible.")?,
        Format::Xisf => hp_io::read_xisf_bytes(&data).map_err(|_| "XISF illisible ou incompatible.")?,
        Format::Tiff => hp_io::read_tiff_bytes(&data).map_err(|_| "TIFF illisible ou incompatible.")?,
    };
    drop(data);
    let image = &file.image;
    if image.width().min(image.height()) < 16 || !image.data().iter().any(|v| v.is_finite()) {
        return Err("Image trop petite ou sans pixels valides.");
    }
    Ok(file)
}

pub fn analyze(library: &Library, path: &str) -> ReadResult<Value> {
    let (format, data) = library.image(path)?;
    let file = decode(format, data)?;
    let image = &file.image;
    let analysis = hp_analyze::analyze(image, &file.header, &file.properties);
    let job = Job::new();
    let stars = hp_analyze::stars::detect(image, &job).map_err(|_| "Mesure des étoiles impossible.")?;
    let mut widths: Vec<_> = stars
        .iter()
        .map(|s| s.fwhm)
        .filter(|v| v.is_finite() && *v > 0.)
        .collect();
    let fwhm = (!widths.is_empty()).then(|| median_in_place(&mut widths));
    let sky = hp_analyze::noise::references(image, &job).ok().map(|r| {
        json!({
            "reliable":r.reliable,"samples":r.frames.len(),"noiseSigma":r.sigma,"snr":r.snr
        })
    });
    let gradient = hp_process::gradient::analyze(image, &Default::default(), &job)
        .ok()
        .map(|g| {
            json!({"degree":g.degree,"direction":g.direction,"spread":g.spread,
            "possibleVignetting":g.possible_vignetting,"advice":g.advice()})
        });
    Ok(json!({
        "path":path,"analysis":analysis,"cropSuggestion":hp_analyze::edges::detect(image),
        "referenceStars":{"sampleSize":widths.len(),"medianFwhmPx":fwhm},"sky":sky,"gradient":gradient,
    }))
}

pub fn series(
    library: &Library,
    folder: &str,
    offset: usize,
    limit: usize,
    cancelled: impl Fn() -> bool,
) -> ReadResult<Value> {
    let page = library.page(folder, offset, limit, true)?;
    let mut frames = vec![];
    let mut issues = vec![];
    let mut widths = vec![];
    let mut lights = 0;
    let mut exposure = 0.;
    let mut flats = 0;
    for path in &page.files {
        if cancelled() {
            return Err("Analyse interrompue.");
        }
        let frame = library.image(path).and_then(|(_, buf)| {
            hp_stack::inspect_bytes(Path::new(path), &buf, false).map_err(|_| "FITS illisible ou incompatible.")
        });
        let f = match frame {
            Ok(f) => f,
            Err(error) => {
                issues.push(json!({"path":path,"error":error}));
                continue;
            }
        };
        let light = f.kind == hp_stack::Kind::Light && !f.master;
        if light {
            lights += 1;
            exposure += f.exposure;
        }
        if f.kind == hp_stack::Kind::Flat {
            flats += 1;
        }
        let metrics = f.metrics.map(|m| {
            let measured = m.stars > 0;
            if light && measured {
                widths.push(m.width);
            }
            json!({"stars":m.stars,"medianFwhmPx":measured.then_some(m.width),
                "roundness":measured.then_some(m.round),"noise":m.noise,"background":m.background,
                "gradient":m.gradient,"saturatedPct":m.saturation*100.,"invalidPct":m.invalid*100.,
                "trail":m.trail})
        });
        frames.push(
            json!({"path":path,"kind":f.kind,"master":f.master,"width":f.width,"height":f.height,
            "object":f.object,"filter":f.filter,"camera":f.camera,"bayer":f.bayer,"bits":f.bits,
            "exposureS":f.exposure,"gain":f.gain,"bin":f.bin,"metrics":metrics}),
        );
    }
    let median = (!widths.is_empty()).then(|| median_in_place(&mut widths));
    Ok(
        json!({"totalFits":page.total,"nextOffset":page.next,"frames":frames,"issues":issues,
        "pageSummary":{"lights":lights,"exposureS":exposure,"flatFiles":flats,"medianLightFwhmPx":median}}),
    )
}
