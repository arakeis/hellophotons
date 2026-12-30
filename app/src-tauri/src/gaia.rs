//! Étalonnage photométrique large bande sur les magnitudes synthétiques B/V/R de Gaia DR3.
use hp_core::UiMessage;
use std::{path::Path, sync::Arc, time::Duration};

use hp_analyze::{ImageType, stars::Star, wcs::Wcs};
use hp_core::{Image, Job, stats::median_in_place};
use hp_process::color::{self, ColorAnalysis, GaiaColor};
use hp_process::color_profile::{ResponseProfile, SpectralWeights};
use serde::Serialize;

use crate::{
    AppState,
    project::{ProjectView, Shown},
    with_project,
};
use tauri::{State, ipc::Channel};

#[path = "gaia_cache.rs"]
mod cache;

const TAP: &str = "https://gea.esac.esa.int/tap-server/tap/sync";
#[path = "gaia_solar.rs"]
mod solar;
#[path = "gaia_spectra.rs"]
mod spectra;

#[derive(Clone)]
struct Reference {
    id: u64,
    x: f64,
    y: f64,
    magnitudes: Option<[f32; 3]>,
}

#[derive(Serialize)]
pub struct Preview {
    pub project: ProjectView,
    #[serde(serialize_with = "crate::native_message::serialize_color")]
    pub report: ColorAnalysis,
}

/// Attend une réponse du réseau, sauf si l’utilisateur annule entre-temps. La requête est alors
/// abandonnée sans attendre son délai maximal.
async fn unless_cancelled<T>(job: &Job, work: impl Future<Output = Result<T, UiMessage>>) -> Result<T, UiMessage> {
    let mut work = std::pin::pin!(work);
    let mut check = tokio::time::interval(Duration::from_millis(100));
    loop {
        tokio::select! {
            done = &mut work => return done,
            _ = check.tick() => {
                if job.is_cancelled() {
                    return Err(UiMessage::cancelled());
                }
            }
        }
    }
}

struct Fit {
    stars: Vec<Star>,
    colors: Vec<GaiaColor>,
    gains: [f32; 3],
    solar_slope: Option<f32>,
}

fn candidates<'a>(star: &Star, refs: &'a [Reference]) -> impl Iterator<Item = (usize, &'a Reference)> {
    let [x, y] = [f64::from(star.x) - 0.5, f64::from(star.y) - 0.5];
    refs.iter()
        .enumerate()
        .filter(move |(_, r)| (x - r.x).powi(2) + (y - r.y).powi(2) <= 9.0)
}

fn tally(stars: &[Star], refs: &[Reference], spectral: bool) -> Option<Fit> {
    let mut broadband = Vec::new();
    let mut matches = Vec::new();
    let mut used = vec![false; refs.len()];
    for star in stars {
        let mut candidates = candidates(star, refs);
        let Some((i, r)) = candidates.next() else { continue };
        if used[i] || candidates.next().is_some() || star.flux.len() != 3 {
            continue;
        }
        let Some([r, v, b]) = r.magnitudes else { continue };
        if !spectral {
            broadband.push((star, b - r));
            used[i] = true;
            continue;
        }
        let red = -0.4 * (r - v) - (star.flux[0] / star.flux[1]).log10();
        let blue = -0.4 * (b - v) - (star.flux[2] / star.flux[1]).log10();
        if red.abs() < 0.6 && blue.abs() < 0.6 {
            let color = GaiaColor {
                catalog: b - r,
                measured: -2.5 * (star.flux[2] / star.flux[0]).log10(),
            };
            matches.push((star.clone(), [red, blue], color));
            used[i] = true;
        }
    }
    if !spectral {
        return solar::fit(broadband.into_iter());
    }
    let median = |matches: &[(Star, [f32; 2], GaiaColor)], channel: usize| {
        median_in_place(&mut matches.iter().map(|(_, pair, _)| pair[channel]).collect::<Vec<_>>())
    };
    let (red, blue) = (median(&matches, 0), median(&matches, 1));
    matches.retain(|(_, [r, b], _)| (r - red).abs() <= 0.16 && (b - blue).abs() <= 0.16);
    (matches.len() >= 5).then(|| {
        let gains = [10_f32.powf(median(&matches, 0)), 1.0, 10_f32.powf(median(&matches, 1))];
        let (stars, colors) = matches.into_iter().map(|(star, _, color)| (star, color)).unzip();
        Fit {
            stars,
            colors,
            gains,
            solar_slope: None,
        }
    })
}

async fn references(
    wcs: Wcs,
    img: &Image,
    spectral: bool,
    cache_root: Option<&Path>,
) -> Result<Vec<Reference>, UiMessage> {
    let [ra, dec] = wcs.pixel_to_sky(img.width() as f64 / 2.0, img.height() as f64 / 2.0);
    let radius = (wcs.scale() * (img.width() as f64).hypot(img.height() as f64) / 7200.0 * 1.05).clamp(0.01, 4.0);
    const DEPTH: u8 = 8;
    const SOURCE_SHIFT: u32 = 35 + 2 * (12 - DEPTH as u32);
    let mut cells =
        cdshealpix::nested::cone_coverage_approx_flat(DEPTH, ra.to_radians(), dec.to_radians(), radius.to_radians())
            .into_vec();
    cells.sort_unstable();
    let mut ranges: Vec<(u64, u64)> = Vec::new();
    for cell in cells {
        if let Some((_, end)) = ranges.last_mut()
            && cell <= *end + 1
        {
            *end = cell;
        } else {
            ranges.push((cell, cell));
        }
    }
    let ranges = ranges
        .into_iter()
        .map(|(start, end)| {
            format!(
                "s.source_id BETWEEN {} AND {}",
                start << SOURCE_SHIFT,
                ((end + 1) << SOURCE_SHIFT) - 1
            )
        })
        .collect::<Vec<_>>()
        .join(" OR ");
    if ranges.is_empty() {
        return Err(UiMessage::new("error.gaia.emptyField", "Le champ résolu est vide."));
    }
    let (columns, catalog, criterion, expected) = if spectral {
        (
            "s.source_id,s.ra,s.dec",
            "gaiadr3.gaia_source AS s",
            "s.has_xp_sampled='t'",
            "source_id",
        )
    } else {
        (
            "s.source_id,s.ra,s.dec,p.r_jkc_mag,p.v_jkc_mag,p.b_jkc_mag",
            "gaiadr3.gaia_source AS s JOIN gaiadr3.synthetic_photometry_gspc AS p ON s.source_id=p.source_id",
            "p.r_jkc_mag IS NOT NULL AND p.v_jkc_mag IS NOT NULL AND p.b_jkc_mag IS NOT NULL",
            "r_jkc_mag",
        )
    };
    let query = format!(
        "SELECT TOP 10000 {columns} FROM {catalog} WHERE ({ranges}) AND 1=CONTAINS(POINT('ICRS',s.ra,s.dec),CIRCLE('ICRS',{ra:.8},{dec:.8},{radius:.8})) AND s.phot_g_mean_mag BETWEEN 7 AND 15 AND {criterion} ORDER BY s.phot_g_mean_mag ASC, s.source_id ASC"
    );
    let csv = catalog_csv(&query, expected, cache_root, TAP).await?;
    Ok(project_references(&csv, wcs, img, spectral))
}

fn project_references(csv: &str, wcs: Wcs, img: &Image, spectral: bool) -> Vec<Reference> {
    csv.lines()
        .skip(1)
        .filter_map(|line| {
            let mut values = line.split(',').map(|value| value.trim().trim_matches('"'));
            let id = values.next()?.parse().ok()?;
            let ra = values.next()?.parse::<f64>().ok()?;
            let dec = values.next()?.parse::<f64>().ok()?;
            let [x, y] = wcs.sky_to_pixel(ra, dec)?;
            if x < 0.0 || y < 0.0 || x >= img.width() as f64 || y >= img.height() as f64 {
                return None;
            }
            Some(Reference {
                id,
                x,
                y,
                magnitudes: if spectral {
                    None
                } else {
                    Some([
                        values.next()?.parse().ok()?,
                        values.next()?.parse().ok()?,
                        values.next()?.parse().ok()?,
                    ])
                },
            })
        })
        .collect()
}

/// Les réponses sont conservées en coordonnées célestes : jamais en pixels d'une autre image.
async fn catalog_csv(
    query: &str,
    expected: &str,
    cache_root: Option<&Path>,
    endpoint: &str,
) -> Result<String, UiMessage> {
    let cache = cache_root.map(cache::Cache::new);
    if let Some(csv) = cache.as_ref().and_then(|cache| cache.load(query))
        && valid_catalog_csv(&csv, expected)
    {
        return Ok(csv);
    }
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(40))
        .build()
        .map_err(|e| e.to_string())?;
    let response = client
        .post(endpoint)
        .form(&[
            ("REQUEST", "doQuery"),
            ("LANG", "ADQL"),
            ("FORMAT", "csv"),
            ("QUERY", query),
        ])
        .send()
        .await
        .map_err(|_| UiMessage::new("error.gaia.catalogueUnavailable", "Le catalogue Gaia est inaccessible."))?
        .error_for_status()
        .map_err(|_| UiMessage::new("error.gaia.requestRejected", "Le catalogue Gaia a refusé la requête."))?;
    let csv = response
        .text()
        .await
        .map_err(|_| UiMessage::new("error.gaia.invalidResponse", "Réponse Gaia illisible."))?;

    if !valid_catalog_csv(&csv, expected) {
        return Err(UiMessage::new(
            "error.gaia.missingReferences",
            "La réponse Gaia ne contient pas les références attendues.",
        ));
    }
    if let Some(cache) = cache {
        cache.store(query, &csv);
    }
    Ok(csv)
}

fn valid_catalog_csv(csv: &str, expected: &str) -> bool {
    let columns: &[&str] = if expected == "source_id" {
        &["source_id", "ra", "dec"]
    } else {
        &["source_id", "ra", "dec", "r_jkc_mag", "v_jkc_mag", "b_jkc_mag"]
    };
    let fields = |line: &str| {
        line.split(',')
            .map(|value| value.trim().trim_matches('"').to_owned())
            .collect::<Vec<_>>()
    };
    let mut lines = csv.lines();
    if !lines.next().is_some_and(|line| {
        fields(line)
            .iter()
            .map(|v| v.to_ascii_lowercase())
            .eq(columns.iter().copied())
    }) {
        return false;
    }
    for (count, line) in lines.filter(|line| !line.trim().is_empty()).enumerate() {
        let values = fields(line);
        if count >= 10000 || values.len() != columns.len() || values[0].parse::<u64>().is_err() {
            return false;
        }
        let Some(numbers) = values[1..]
            .iter()
            .map(|v| v.parse::<f64>().ok().filter(|v| v.is_finite()))
            .collect::<Option<Vec<_>>>()
        else {
            return false;
        };
        if !(0.0..360.0).contains(&numbers[0]) || numbers[1].abs() > 90.0 {
            return false;
        }
    }
    true
}

async fn fill_sampled_magnitudes(
    refs: &mut [Reference],
    stars: &[Star],
    weights: SpectralWeights,
    job: Arc<Job>,
) -> Result<(), UiMessage> {
    let ids = stars
        .iter()
        .filter_map(|star| {
            let mut matches = candidates(star, refs);
            let (_, reference) = matches.next()?;
            matches.next().is_none().then_some(reference.id)
        })
        .collect();
    let values = spectra::magnitudes(ids, weights, &job).await?;
    for reference in refs {
        reference.magnitudes = values.get(&reference.id).copied();
    }
    Ok(())
}

// Retrouver les mesures de la source avant correction, y compris dans les projets V1.
fn saved_fit(report: &ColorAnalysis) -> Option<Fit> {
    if report.gaia_profile.is_some() || report.gaia_colors.len() != report.stars.len() {
        return None;
    }
    solar::fit(
        report
            .stars
            .iter()
            .zip(&report.gaia_colors)
            .map(|(star, color)| (star, color.catalog)),
    )
}

fn update_report(report: &mut ColorAnalysis, fit: Fit, profile: Option<&ResponseProfile>) {
    report.stars = fit.stars;
    report.gaia_colors = fit.colors;
    report.gains = fit.gains;
    report.gaia_profile = profile.map(|p| p.name.clone());
    report.gaia_solar = fit.solar_slope.map(|slope| color::SolarFit {
        white_br: solar::SOLAR_BR,
        slope,
    });
    report.can_apply = true;
    report.advice = hp_core::Advice::localized(
        hp_core::Level::Available,
        UiMessage::new("advice.gaia.matched.title", "Étoiles Gaia appariées"),
        UiMessage::new(
            "advice.gaia.matched.sentence",
            format!("{} références Gaia DR3.", report.stars.len()),
        )
        .arg("count", report.stars.len()),
    );
}

#[tauri::command(rename = "import_color_profile")]
pub fn import_color_profile_ipc(
    name: &str,
    csv: &str,
    native_messages: crate::native_message::NativeMessages,
) -> Result<ResponseProfile, tauri::ipc::InvokeError> {
    native_messages.reply(import_color_profile(name, csv))
}

fn import_color_profile(name: &str, csv: &str) -> Result<ResponseProfile, UiMessage> {
    ResponseProfile::from_csv(name, csv)
}

#[tauri::command(rename = "check_color_profile")]
pub fn check_color_profile_ipc(
    profile: ResponseProfile,
    native_messages: crate::native_message::NativeMessages,
) -> Result<(), tauri::ipc::InvokeError> {
    native_messages.reply(profile.for_gaia().map(|_| ()))
}

#[tauri::command(rename = "calibrate_gaia")]
pub async fn calibrate_gaia_ipc(
    apply: bool,
    params: serde_json::Value,
    on_progress: Channel<f32>,
    state: State<'_, AppState>,
    native_messages: crate::native_message::NativeMessages,
) -> Result<Preview, tauri::ipc::InvokeError> {
    native_messages.reply(calibrate_gaia(apply, params, on_progress, state).await)
}

// Vérifier la demande avant la désérialisation permissive des anciennes recettes.
// La fiche du projet reste documentaire, même si elle contient une courbe mesurée.
fn check_transmission(params: &serde_json::Value) -> Result<(), UiMessage> {
    for source in [params, &params["responseProfile"]] {
        if ["transmission", "transmissionCurve", "filterTransmission"]
            .iter()
            .any(|key| !source[*key].is_null())
        {
            return Err(hp_process::color_profile::transmission_conflict());
        }
    }
    Ok(())
}

// Tracer la méthode sans consulter la bibliothèque au rejeu. Les mesures
// retenues et les couleurs Gaia sont conservées dans le rapport du projet.
fn gaia_recipe(
    settings: &color::ColorParams,
    choice: Option<&hp_analyze::filter::FilterChoice>,
) -> Result<serde_json::Value, UiMessage> {
    use serde_json::json;
    use sha2::{Digest, Sha256};

    let mut params = serde_json::to_value(settings).map_err(UiMessage::unknown)?;
    params["method"] = json!("gaia");
    if let Some(record) = choice {
        params["gaiaFilter"] = json!(record);
    }
    params["gaiaMethod"] = if let Some(profile) = &settings.response_profile {
        let bytes = serde_json::to_vec(profile).map_err(UiMessage::unknown)?;
        json!({
            "version": 1, "catalogue": "Gaia DR3 XP", "white": "flatPhoton",
            "gridNm": [336, 1020, 2], "interpolation": "linear", "responseUnit": "fraction",
            "profileSha256": format!("{:x}", Sha256::digest(bytes)),
        })
    } else {
        json!({"version": 1, "catalogue": "Gaia DR3 GSPC", "white": "solar"})
    };
    Ok(params)
}

fn check_filter(project_filter: color::Filter, settings: &color::ColorParams) -> Result<(), UiMessage> {
    if settings.filter != project_filter {
        return Err(UiMessage::new(
            "error.profile.identity",
            "Le filtre diffère de celui du projet. Vérifie le montage à l’étape 1.",
        ));
    }
    if settings.filter.unresolved()
        || matches!(
            settings.filter,
            color::Filter::DualBand | color::Filter::Sho | color::Filter::Hoo
        )
    {
        return Err(UiMessage::new(
            "error.gaia.broadbandFilter",
            "Choisis un filtre large bande pour utiliser Gaia.",
        ));
    }
    // Les fenêtres des filtres antipollution ne sont pas qualifiées pour XP.
    if settings.response_profile.is_some() && settings.filter == color::Filter::LightPollution {
        return Err(UiMessage::new(
            "error.profile.windows",
            "Pour ce filtre antipollution, seul le blanc solaire estimé est proposé avec Gaia.",
        ));
    }
    Ok(())
}

async fn calibrate_gaia(
    apply: bool,
    params: serde_json::Value,
    on_progress: Channel<f32>,
    state: State<'_, AppState>,
) -> Result<Preview, UiMessage> {
    check_transmission(&params)?;
    let (source, wcs, settings, recipe, saved) = with_project(&state, |p| {
        if p.ctx.stretched
            || p.source(4).image().channels() != 3
            || p.identity.as_ref().is_none_or(|i| i.image_type != ImageType::Osc)
        {
            return Err(UiMessage::new(
                "error.gaia.linearBroadband",
                "Gaia utilise une image couleur linéaire en large bande.",
            ));
        }
        let settings = p.color_settings(&params).map_err(UiMessage::from)?;
        check_filter(p.project_filter(), &settings)?;
        Ok((
            p.source(4),
            p.wcs.ok_or(UiMessage::new(
                "error.gaia.solveFirst",
                "Résous le champ à l’étape 1 avant d’utiliser Gaia.",
            ))?,
            settings,
            p.recipe.clone(),
            p.color.clone().filter(|r| {
                p.can_adjust(4) && r.gaia_solar.is_none() && r.gaia_profile.is_none() && !r.gaia_colors.is_empty()
            }),
        ))
    })?;
    let profile = settings.response_profile.as_ref();
    let weights = profile.map(ResponseProfile::for_gaia).transpose()?;
    let job = Arc::new(Job::with_progress(move |value| {
        let _ = on_progress.send(value);
    }));
    {
        let mut running = state.running.lock().expect("verrou");
        if running.is_some() {
            return Err(UiMessage::new("error.operation.busy", "Un calcul est déjà en cours."));
        }
        *running = Some(job.clone());
    }
    let started = std::time::Instant::now();
    let calculation = async {
        let cached = source
            .gaia
            .lock()
            .expect("verrou")
            .clone()
            .filter(|(saved, options, _, _)| saved == &wcs && options == &settings);
        if let Some((_, _, report, result)) = cached {
            return Ok((report, result));
        }
        let local = saved
            .filter(|_| weights.is_none())
            .and_then(|r| saved_fit(&r).map(|fit| (r, fit)));
        let (mut report, fit) = if let Some(pair) = local {
            pair
        } else {
            let spectral = weights.is_some();
            let mut refs = unless_cancelled(
                &job,
                references(wcs, source.image(), spectral, state.gaia_cache_root.as_deref()),
            )
            .await?;
            let work = job.segment(0.10, 0.42);
            let input = source.clone();
            let color_settings = settings.clone();
            let report = tauri::async_runtime::spawn_blocking(move || {
                color::analyze(input.image(), &color_settings, &work).map_err(UiMessage::from)
            })
            .await
            .map_err(|e| e.to_string())??;
            if let Some(weights) = weights {
                let work = Arc::new(job.segment(0.42, 0.82));
                unless_cancelled(&job, fill_sampled_magnitudes(&mut refs, &report.stars, weights, work)).await?;
            }
            let fit = tally(&report.stars, &refs, spectral).ok_or_else(|| {
                if spectral {
                    UiMessage::new(
                        "error.gaia.tooFewPhotometricStars",
                        "Moins de cinq étoiles concordantes avec la photométrie Gaia.",
                    )
                } else {
                    UiMessage::new(
                        "error.gaia.noSolarWhite",
                        "Les étoiles appariées ne permettent pas d’estimer un blanc solaire fiable.",
                    )
                }
            })?;
            (report, fit)
        };
        update_report(&mut report, fit, profile);
        let work = job.segment(0.82, 1.0);
        let input = source.clone();
        let color_settings = settings.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let img = input.image();
            let corrected = color::apply(img, &color_settings, &report, &work).map_err(UiMessage::from)?;
            Ok::<_, UiMessage>((report, Arc::new(Shown::new(corrected, false))))
        })
        .await
        .map_err(|e| e.to_string())?
    }
    .await;
    let committed = (|| {
        if job.is_cancelled() {
            return Err(UiMessage::cancelled());
        }
        let (report, result) = calculation?;
        let mut guard = state.project.write().expect("verrou");
        let p = guard
            .as_mut()
            .ok_or(UiMessage::new("error.project.none", "Aucune image ouverte."))?;
        if p.recipe != recipe || !Arc::ptr_eq(&p.source(4), &source) || p.wcs != Some(wcs) {
            return Err(UiMessage::new(
                "error.gaia.sourceChanged",
                "L’image a changé pendant l’étalonnage.",
            ));
        }
        if !apply {
            source.remember_preview(&result.pyramid, started);
        }
        *source.gaia.lock().expect("verrou") = Some((wcs, settings.clone(), report.clone(), result.clone()));
        if apply {
            let shown = Shown::with_pyramid(result.pyramid.clone(), source.linked_stretch().clone());
            let label = format!("Couleurs étalonnées (Gaia DR3, {} étoiles)", report.stars.len());
            let mut params = gaia_recipe(&settings, p.identity.as_ref().and_then(|i| i.filter_choice.as_ref()))?;
            if let Some(solar) = &report.gaia_solar {
                params["gaiaSolar"] = serde_json::json!(solar);
            }
            params["gains"] = serde_json::json!(report.gains);
            params["sky"] = serde_json::json!(report.sky);
            params["referenceCount"] = serde_json::json!(report.stars.len());
            p.apply(
                4,
                "color.gaia",
                &label,
                params,
                shown,
                started.elapsed().as_millis() as u64,
            );
            p.color = Some(report.clone());
        }
        Ok(Preview {
            project: state.record(p),
            report,
        })
    })();
    *state.running.lock().expect("verrou") = None;
    committed
}

pub async fn render_preview(
    state: &AppState,
    after: bool,
    raw: bool,
    region: hp_preview::Region,
) -> Result<tauri::ipc::Response, UiMessage> {
    let (source, result) = with_project(state, |p| {
        let source = p.source(4);
        let result = if after {
            source
                .gaia
                .lock()
                .expect("verrou")
                .as_ref()
                .filter(|(wcs, _, _, _)| Some(*wcs) == p.wcs)
                .map(|(_, _, _, shown)| shown.clone())
        } else {
            None
        };
        Ok((source, result))
    })?;
    tauri::async_runtime::spawn_blocking(move || {
        let image = result.as_ref().unwrap_or(&source);
        tauri::ipc::Response::new(hp_preview::render(
            &image.pyramid,
            source.color_display(result.is_some(), raw),
            region,
        ))
    })
    .await
    .map_err(UiMessage::unknown)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gaia_recipe_freezes_the_method_and_the_declared_input() {
        let mut settings = color::ColorParams::default();
        let solar = gaia_recipe(&settings, None).unwrap();
        assert_eq!(solar["gaiaMethod"]["white"], "solar");
        assert!(solar.get("responseProfile").is_none());
        let mut profile = example_profile();
        profile.filter_in_rgb = Some(true);
        settings.response_profile = Some(profile);
        let choice = serde_json::from_value(serde_json::json!({
            "raw": "L", "kind": "broadband", "name": "Luminance", "confirmed": true
        }))
        .unwrap();
        let recipe = gaia_recipe(&settings, Some(&choice)).unwrap();
        assert_eq!(recipe["gaiaFilter"]["name"], "Luminance");
        assert_eq!(recipe["gaiaMethod"]["white"], "flatPhoton");
        assert_eq!(recipe["responseProfile"]["filterInRgb"], true);
        let restored = color::ColorParams::parse(&recipe).unwrap();
        assert_eq!(restored.response_profile, settings.response_profile);
        assert_eq!(gaia_recipe(&restored, Some(&choice)).unwrap(), recipe);
    }

    #[test]
    fn gaia_respects_the_project_filter_and_limits_multiband_photometry() {
        use color::Filter::*;
        let mut settings = color::ColorParams::default();
        for filter in [Multiband, Unknown, DualBand, Sho, Hoo] {
            settings.filter = Broadband;
            assert!(check_filter(filter, &settings).is_err());
            settings.filter = filter;
            assert!(check_filter(filter, &settings).is_err());
        }
        settings.filter = LightPollution;
        assert!(check_filter(LightPollution, &settings).is_ok());
        settings.response_profile = Some(example_profile());
        assert!(check_filter(LightPollution, &settings).is_err());
        for filter in [Broadband, UvIr] {
            settings.filter = filter;
            assert!(check_filter(filter, &settings).is_ok());
        }
    }

    #[test]
    fn gaia_refuses_a_second_transmission_before_preview_or_apply() {
        use serde_json::json;
        for profile in [serde_json::Value::Null, json!(example_profile())] {
            let params = json!({"filter":"uv-ir", "responseProfile":profile});
            assert!(check_transmission(&params).is_ok());
            for key in ["transmission", "transmissionCurve", "filterTransmission"] {
                let mut extra = params.clone();
                extra[key] = json!([[400, 0.2], [600, 1.0]]);
                assert!(check_transmission(&extra).is_err());
                let mut nested = params.clone();
                nested["responseProfile"][key] = extra[key].clone();
                assert!(check_transmission(&nested).is_err());
            }
        }
    }

    /// Une réponse HTTP réelle, puis arrêt du serveur : une seconde lecture ne peut
    /// réussir qu'en utilisant les données persistées, sans accès à Internet.
    fn serve_catalog(body: &str, status: &str) -> (String, std::thread::JoinHandle<()>) {
        use std::io::{BufRead, Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = format!("http://{}", listener.local_addr().unwrap());
        let response = format!(
            "HTTP/1.1 {status}\r\nContent-Type: text/csv\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let thread = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            let mut reader = std::io::BufReader::new(&mut stream);
            let mut length = 0;
            loop {
                let mut line = String::new();
                assert!(reader.read_line(&mut line).unwrap() > 0);
                if line == "\r\n" {
                    break;
                }
                if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    length = value.trim().parse::<usize>().unwrap();
                }
            }
            reader.read_exact(&mut vec![0; length]).unwrap();
            stream.write_all(response.as_bytes()).unwrap();
        });
        (endpoint, thread)
    }

    #[test]
    fn catalogue_cache_reuses_exact_response_offline_and_reprojects_for_current_image() {
        let dir = tempfile::tempdir().unwrap();
        let csv = "source_id,ra,dec,r_jkc_mag,v_jkc_mag,b_jkc_mag\n42,180,30,10.123456,11.234567,12.345678\n";
        let query = "field A BVR";
        let (endpoint, server) = serve_catalog(csv, "200 OK");
        let fresh =
            tauri::async_runtime::block_on(catalog_csv(query, "r_jkc_mag", Some(dir.path()), &endpoint)).unwrap();
        server.join().unwrap();
        let cached =
            tauri::async_runtime::block_on(catalog_csv(query, "r_jkc_mag", Some(dir.path()), &endpoint)).unwrap();
        assert_eq!(fresh, cached);
        let image = Image::from_planes(100, 100, 3, vec![0.0; 30000]).unwrap();
        let wcs = Wcs {
            sky: [180., 30.],
            reference: [50., 50.],
            cd: [[-0.001, 0.], [0., 0.001]],
        };
        let online = project_references(&fresh, wcs, &image, false);
        let offline = project_references(&cached, wcs, &image, false);
        assert_eq!(online.len(), 1);
        assert_eq!(
            (online[0].x, online[0].y, online[0].magnitudes),
            (offline[0].x, offline[0].y, offline[0].magnitudes)
        );
        let shifted = Wcs {
            reference: [25., 35.],
            ..wcs
        };
        let refs = project_references(&cached, shifted, &image, false);
        assert_eq!((refs[0].x, refs[0].y), (25., 35.));
        assert_eq!(refs[0].magnitudes, online[0].magnitudes);
        let outside = Wcs {
            reference: [-10., 50.],
            ..wcs
        };
        assert!(project_references(&cached, outside, &image, false).is_empty());
    }

    #[test]
    fn catalogue_cache_refetches_corruption_and_survives_unavailable_storage() {
        let dir = tempfile::tempdir().unwrap();
        let csv = "source_id,ra,dec\n42,180,30\n";
        let cache = cache::Cache::new(dir.path());
        cache.store("field", csv);
        let path = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().path())
            .find(|p| p.extension().is_some_and(|ext| ext == "json"))
            .unwrap();
        std::fs::write(path, "interrupted write").unwrap();
        let (endpoint, server) = serve_catalog(csv, "200 OK");
        assert_eq!(
            tauri::async_runtime::block_on(catalog_csv("field", "source_id", Some(dir.path()), &endpoint)).unwrap(),
            csv
        );
        server.join().unwrap();
        assert_eq!(cache.load("field").as_deref(), Some(csv));
        let file = dir.path().join("unavailable");
        std::fs::write(&file, "keep").unwrap();
        let (endpoint, server) = serve_catalog(csv, "200 OK");
        assert_eq!(
            tauri::async_runtime::block_on(catalog_csv("field", "source_id", Some(&file), &endpoint)).unwrap(),
            csv
        );
        server.join().unwrap();
    }

    #[test]
    fn catalogue_cache_does_not_store_http_errors_or_incomplete_rows() {
        let dir = tempfile::tempdir().unwrap();
        for (body, status) in [
            ("source_id,ra,dec\n42,180,30\n", "503 Unavailable"),
            ("source_id,ra,dec\n42,180", "200 OK"),
            ("<html>error</html>", "200 OK"),
        ] {
            let (endpoint, server) = serve_catalog(body, status);
            assert!(
                tauri::async_runtime::block_on(catalog_csv("field", "source_id", Some(dir.path()), &endpoint)).is_err()
            );
            server.join().unwrap();
            assert!(cache::Cache::new(dir.path()).load("field").is_none());
        }
        assert!(!valid_catalog_csv("source_id,ra,dec\n42,NaN,30", "source_id"));
        assert!(!valid_catalog_csv("source_id,ra,dec\n42,180,91", "source_id"));
        assert!(!valid_catalog_csv("source_id,ra,dec\n42,180,30", "r_jkc_mag"));
    }

    #[test]
    fn network_wait_stops_as_soon_as_cancelled() {
        tauri::async_runtime::block_on(async {
            let job = Job::new();
            let stop = job.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(Duration::from_millis(50)).await;
                stop.cancel();
            });
            let started = std::time::Instant::now();
            let slow = async {
                tokio::time::sleep(Duration::from_secs(40)).await;
                Ok(())
            };
            assert_eq!(unless_cancelled(&job, slow).await, Err(UiMessage::cancelled()));
            assert!(started.elapsed() < Duration::from_secs(2));
            assert_eq!(unless_cancelled(&Job::new(), async { Ok(3) }).await, Ok(3));
        });
    }

    #[test]
    fn solar_white_recovers_camera_response_with_outlier() {
        let mut stars = Vec::new();
        let mut refs = Vec::new();
        for i in 0..25 {
            let x = f64::from(i * 16);
            let d = (i as f32 - 7.) * 0.06;
            let flux = if i == 9 {
                vec![1.9, 1., 0.25]
            } else {
                vec![0.8 * 10_f32.powf(0.09 * d), 1., 1.2 * 10_f32.powf(-0.15 * d)]
            };
            stars.push(Star {
                x: x as f32 + 0.5,
                y: 1.5,
                fwhm: 3.,
                flux,
            });
            refs.push(Reference {
                id: i as u64,
                x,
                y: 1.,
                magnitudes: Some([10., 10.352, 10. + solar::SOLAR_BR + d]),
            });
        }
        let fit = tally(&stars, &refs, false).unwrap();
        assert_eq!(fit.stars.len(), 24);
        assert!((fit.solar_slope.unwrap() - 0.6).abs() < 1e-5);
        assert!((fit.gains[0] * 0.8 - 1.).abs() < 1e-5);
        assert!((fit.gains[2] * 1.2 - 1.).abs() < 1e-5);
        assert!(tally(&stars[12..], &refs, false).is_none());
        assert!(solar::fit(stars.iter().map(|s| (s, solar::SOLAR_BR))).is_none());
        assert!(solar::fit(stars[..4].iter().map(|s| (s, solar::SOLAR_BR))).is_none());
    }

    #[test]
    #[ignore = "nécessite une copie du projet NGC 7023 étalonné sur 196 étoiles"]
    fn iris_gaia_display() {
        let path = std::path::PathBuf::from(std::env::var_os("HP_GAIA_IRIS").unwrap());
        let (timeline, _, _) = crate::project::file::load(&path).unwrap();
        let p = timeline.snapshot(4).unwrap();
        let source = p.source(4);
        let report = p.color.as_ref().unwrap();
        assert_eq!(report.gaia_colors.len(), 196);
        let settings = p.color_settings(&p.recipe.entries().last().unwrap().params).unwrap();
        let corrected = color::apply(source.image(), &settings, report, &Job::new()).unwrap();
        assert!(corrected.data() == p.current.image().data());
        let sky = report.sky.unwrap()[1];
        let rgb = |curve: &hp_preview::DisplayStretch| [0, 1, 2].map(|c| curve.apply(c, sky));
        assert_eq!(rgb(&source.stretch), [45, 44, 0]);
        assert_eq!(rgb(&p.current.stretch), [44; 3]);
        let region = hp_preview::Region {
            x: 0.,
            y: 0.,
            w: 4141.,
            h: 2809.,
            out_w: 646,
            out_h: 438,
        };
        let preview = hp_preview::render(&p.current.pyramid, source.color_display(true, false), region);
        assert!(preview == hp_preview::render(&p.current.pyramid, &p.current.stretch, region));
        if let Some(dir) = std::env::var_os("HP_GAIA_DIAGNOSTICS") {
            for (name, curve) in [("ancien", &source.stretch), ("corrige", &p.current.stretch)] {
                let rgba = hp_preview::render(&p.current.pyramid, curve, region);
                let file = std::path::Path::new(&dir).join(format!("{name}.jpg"));
                jpeg_encoder::Encoder::new_file(file, 96)
                    .unwrap()
                    .encode(&rgba, 646, 438, jpeg_encoder::ColorType::Rgba)
                    .unwrap();
            }
        }
    }

    #[test]
    #[ignore = "nécessite une copie du projet M51 avec les 69 mesures Gaia V1"]
    fn solar_m51_saved_measurements() {
        let path = std::path::PathBuf::from(std::env::var_os("HP_GAIA_PROJECT").unwrap());
        let (timeline, _, _) = crate::project::file::load(&path).unwrap();
        let project = timeline.past.last().unwrap();
        assert!(project.can_adjust(4));
        let mut report = project.color.clone().unwrap();
        assert_eq!(report.stars.len(), 69);
        assert!(report.gaia_solar.is_none());
        let settings = project
            .color_settings(&project.recipe.entries().last().unwrap().params)
            .unwrap();
        let source = project.source(4);
        let job = Job::new();
        let old = color::apply(source.image(), &settings, &report, &job).unwrap();
        assert!(old.data() == project.current.image().data());
        let fit = saved_fit(&report).unwrap();
        update_report(&mut report, fit, None);
        let corrected = color::apply(source.image(), &settings, &report, &job).unwrap();
        assert!(corrected.data().iter().all(|v| v.is_finite()));
        let mut ratios = Vec::new();
        for (s, c) in report.stars.iter().zip(&report.gaia_colors) {
            if (c.catalog - solar::SOLAR_BR).abs() < 0.1 {
                ratios.push(s.flux[0] * report.gains[0] / (s.flux[2] * report.gains[2]));
            }
        }
        let neutral = median_in_place(&mut ratios);
        let br = |img: &Image| {
            let signal = |channel: usize| {
                let mut sky = Vec::new();
                let mut disk = Vec::new();
                for (i, &v) in img.plane(channel).iter().enumerate() {
                    let r2 = (i as i32 % 3002 - 1480).pow(2) + (i as i32 / 3002 - 1500).pow(2);
                    if r2 > 900 * 900 {
                        sky.push(v);
                    }
                    if r2 > 65 * 65 && r2 < 200 * 200 {
                        disk.push(v);
                    }
                }
                median_in_place(&mut disk) - median_in_place(&mut sky)
            };
            signal(0) / signal(2)
        };
        eprintln!(
            "M51: {} stars, slope {}, gains {:?}, solar R/B {} on {}, disk R/B input {}, old {}, new {}",
            report.stars.len(),
            report.gaia_solar.as_ref().unwrap().slope,
            report.gains,
            neutral,
            ratios.len(),
            br(source.image()),
            br(&old),
            br(&corrected)
        );
        assert!(ratios.len() >= 15 && (neutral - 1.).abs() < 0.05);
        assert!(br(&old) > 2.8 && (0.9..1.25).contains(&br(&corrected)));
        let preview = Shown::new(corrected, false);
        let applied = Shown::with_pyramid(preview.pyramid.clone(), source.linked_stretch().clone());
        let region = hp_preview::Region {
            x: 0.,
            y: 0.,
            w: 3002.,
            h: 2994.,
            out_w: 968,
            out_h: 965,
        };
        assert!(
            hp_preview::render(&preview.pyramid, source.color_display(true, false), region)
                == hp_preview::render(&applied.pyramid, &applied.stretch, region)
        );
    }

    fn example_profile() -> ResponseProfile {
        ResponseProfile::from_csv(
            "Profil de test",
            "nm,r,v,b\n360,0,0,0\n440,0,0,1\n540,0,1,0\n650,1,0,0\n750,0,0,0",
        )
        .unwrap()
    }

    #[test]
    #[ignore = "nécessite un FITS de test résolu et une connexion à Gaia"]
    fn real_gaia_spectral_profile() {
        let path = std::path::PathBuf::from(std::env::var_os("HP_REAL_GAIA").expect("HP_REAL_GAIA"));
        let image = hp_io::read_fits(&path).unwrap().image;
        let astap = std::path::PathBuf::from(std::env::var_os("HP_REAL_WCS").expect("HP_REAL_WCS"));
        let wcs = crate::astrometry::read_solution(&std::fs::read_to_string(astap).unwrap()).unwrap();
        let profile = example_profile();
        let settings = color::ColorParams {
            response_profile: Some(profile.clone()),
            ..Default::default()
        };
        let job = Arc::new(Job::new());
        let mut report = color::analyze(&image, &settings, &job).unwrap();
        let mut refs = tauri::async_runtime::block_on(references(wcs, &image, true, None)).unwrap();
        eprintln!(
            "{} étoiles mesurées, {} références Gaia avec spectres",
            report.stars.len(),
            refs.len()
        );
        tauri::async_runtime::block_on(fill_sampled_magnitudes(
            &mut refs,
            &report.stars,
            profile.weights().unwrap(),
            job.clone(),
        ))
        .unwrap();
        eprintln!(
            "{} spectres reçus et intégrés",
            refs.iter().filter(|r| r.magnitudes.is_some()).count()
        );
        let fit = tally(&report.stars, &refs, true).expect("appariements spectraux fiables");
        eprintln!("{} étoiles retenues · gains spectraux {:?}", fit.stars.len(), fit.gains);
        report.gains = fit.gains;
        report.can_apply = true;
        assert_ne!(color::apply(&image, &settings, &report, &job).unwrap(), image);
    }

    #[test]
    fn fits_relative_gains_and_rejects_an_isolated_mismatch() {
        let mut stars = Vec::new();
        let mut refs = Vec::new();
        for i in 0..10 {
            let x = f64::from(i * 16);
            stars.push(Star {
                x: x as f32 + 0.5,
                y: 10.5,
                fwhm: 2.0,
                flux: if i == 9 {
                    vec![1.0, 1.0, 1.0]
                } else {
                    vec![0.8, 1.0, 0.5]
                },
            });
            refs.push(Reference {
                id: i as u64,
                x,
                y: 10.0,
                magnitudes: Some([10.0; 3]),
            });
        }
        let fit = tally(&stars, &refs, true).unwrap();
        assert_eq!(fit.stars.len(), 9);
        assert_eq!(fit.colors.len(), 9);
        assert!((fit.gains[0] - 1.25).abs() < 1e-5 && (fit.gains[2] - 2.0).abs() < 1e-5);
        let offset = 2.5 * (fit.gains[2] / fit.gains[0]).log10();
        assert!(
            fit.colors
                .iter()
                .all(|color| (color.measured - offset - color.catalog).abs() < 1e-5)
        );
    }

    #[test]
    #[ignore = "nécessite un FITS de test résolu et une connexion à Gaia"]
    fn real_gaia_crossmatch() {
        let path = std::path::PathBuf::from(std::env::var_os("HP_REAL_GAIA").expect("HP_REAL_GAIA"));
        let file = hp_io::read_fits(&path).unwrap();
        let astap = std::path::PathBuf::from(std::env::var_os("HP_REAL_WCS").expect("HP_REAL_WCS"));
        let wcs = crate::astrometry::read_solution(&std::fs::read_to_string(astap).unwrap()).unwrap();
        let refs = tauri::async_runtime::block_on(references(wcs, &file.image, false, None)).unwrap();
        let settings = color::ColorParams::default();
        let job = Job::new();
        let mut report = color::analyze(&file.image, &settings, &job).unwrap();
        let standard_gains = report.gains;
        let standard = color::apply(&file.image, &settings, &report, &job).unwrap();
        let fit = tally(&report.stars, &refs, false).unwrap_or_else(|| {
            panic!(
                "{} références Gaia, {} étoiles mesurées",
                refs.len(),
                report.stars.len()
            )
        });
        let slope = fit.solar_slope.unwrap();
        update_report(&mut report, fit, None);
        let output = color::apply(&file.image, &settings, &report, &job).unwrap();
        assert_ne!(output, file.image);
        assert!(output.data().iter().all(|sample| sample.is_finite()));
        assert!(standard.data().iter().all(|sample| sample.is_finite()));
        let median_error = |gains: [f32; 3]| {
            let offset = 2.5 * (gains[2] / gains[0]).log10();
            let mut deviations = report
                .gaia_colors
                .iter()
                .map(|pair| (pair.measured - offset - slope * (pair.catalog - solar::SOLAR_BR)).abs())
                .collect::<Vec<_>>();
            median_in_place(&mut deviations)
        };
        let source = Shown::new(file.image, false);
        let corrected = Shown::new(output, false);
        let applied = Shown::with_pyramid(corrected.pyramid.clone(), source.linked_stretch().clone());
        let region = hp_preview::Region {
            x: 0.0,
            y: 0.0,
            w: source.image().width() as f64,
            h: source.image().height() as f64,
            out_w: 400,
            out_h: 640,
        };
        assert_eq!(
            hp_preview::render(&corrected.pyramid, source.color_display(true, false), region),
            hp_preview::render(&applied.pyramid, &applied.stretch, region),
        );
        eprintln!(
            "{} étoiles concordantes · gains intégrés {standard_gains:?} · gains Gaia {:?} · écarts B−R médians {:.3} et {:.3} mag",
            report.stars.len(),
            report.gains,
            median_error(standard_gains),
            median_error(report.gains),
        );
    }
}
