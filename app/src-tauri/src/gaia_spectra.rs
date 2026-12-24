//! Photométrie synthétique à partir de la distribution publique Gaia DR3 (échantillons XP).
use hp_core::UiMessage;
use std::{
    collections::{HashMap, HashSet},
    io::{BufRead, BufReader, Write},
    sync::Arc,
    time::Duration,
};

use flate2::bufread::GzDecoder;
use hp_core::Job;
use hp_process::color_profile::SpectralWeights;
use quick_xml::{Reader, events::Event};

const ARCHIVE: &str = "https://gaia-dr4.eu-1.cdn77-storage.com/";
const PREFIX: &str = "Gaia/gdr3/Spectroscopy/xp_sampled_mean_spectrum/";
const FILE_PREFIX: &str = "XpSampledMeanSpectrum_";
// 35 bits pour l'identifiant local, puis deux bits par niveau HEALPix entre 12 et 8.
const SOURCE_SHIFT: u32 = 43;
const DOWNLOAD_LIMIT: u64 = 96 * 1024 * 1024;

#[derive(Debug)]
struct Chunk {
    key: String,
    size: u64,
    cells: std::ops::RangeInclusive<u64>,
}

fn archive_index(xml: &str) -> Result<(Vec<Chunk>, Option<String>), UiMessage> {
    let mut reader = Reader::from_str(xml);
    let mut chunks = Vec::new();
    let mut marker: Option<String> = None;
    let mut key = String::new();
    let mut size = 0;
    loop {
        match reader.read_event().map_err(|e| e.to_string())? {
            Event::Start(event) => match event.name().as_ref() {
                "Key" => key = reader.read_text(event.name()).map_err(|e| e.to_string())?.to_string(),
                "Size" => {
                    size = reader
                        .read_text(event.name())
                        .map_err(|e| e.to_string())?
                        .parse::<u64>()
                        .map_err(|e| e.to_string())?
                }
                "NextMarker" => marker = Some(reader.read_text(event.name()).map_err(|e| e.to_string())?.to_string()),
                _ => {}
            },
            Event::End(event) if event.name().as_ref() == "Contents" => {
                if let Some((start, end)) = key
                    .strip_prefix(PREFIX)
                    .and_then(|name| name.strip_prefix(FILE_PREFIX))
                    .and_then(|name| name.strip_suffix(".csv.gz"))
                    .and_then(|range| range.split_once('-'))
                    .and_then(|(start, end)| Some((start.parse().ok()?, end.parse().ok()?)))
                {
                    chunks.push(Chunk {
                        key: std::mem::take(&mut key),
                        size,
                        cells: start..=end,
                    });
                }
            }
            Event::Eof => return Ok((chunks, marker)),
            _ => {}
        }
    }
}

fn flux_entry(line: &str, ids: &HashSet<u64>, weights: &SpectralWeights) -> Option<(u64, [f32; 3])> {
    let mut fields = line.splitn(5, ',');
    let id = fields.next()?.parse().ok()?;
    if !ids.contains(&id) {
        return None;
    }
    let array = fields.nth(3)?.strip_prefix("\"[")?.split_once("]\"")?.0;
    let fluxes = array
        .split(',')
        .map(|value| value.trim().parse::<f64>())
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    Some((id, weights.magnitudes(&fluxes)?))
}

async fn get_chunk(
    client: &reqwest::Client,
    chunk: &Chunk,
    ids: HashSet<u64>,
    weights: Arc<SpectralWeights>,
    job: Arc<Job>,
) -> Result<HashMap<u64, [f32; 3]>, UiMessage> {
    let mut response = client
        .get(format!("{ARCHIVE}{}", chunk.key))
        .send()
        .await
        .map_err(|_| {
            UiMessage::new(
                "error.gaia.spectrumUnavailable",
                "Un fichier spectral Gaia est inaccessible.",
            )
        })?
        .error_for_status()
        .map_err(|_| {
            UiMessage::new(
                "error.gaia.spectraRejected",
                "L’archive a refusé la demande de spectres Gaia.",
            )
        })?;
    let mut bytes = 0_u64;
    let mut file = tempfile::tempfile().map_err(|e| e.to_string())?;
    while let Some(data) = response.chunk().await.map_err(|_| {
        UiMessage::new(
            "error.gaia.spectraInterrupted",
            "Le téléchargement des spectres Gaia a été interrompu.",
        )
    })? {
        if job.is_cancelled() {
            return Err(UiMessage::cancelled());
        }
        bytes += data.len() as u64;
        if bytes > chunk.size {
            return Err(UiMessage::new(
                "error.gaia.spectrumSizeMismatch",
                "La taille du fichier spectral Gaia diffère de l’index.",
            ));
        }
        file.write_all(&data).map_err(|e| e.to_string())?;
    }
    use std::io::Seek;
    file.rewind().map_err(|e| e.to_string())?;
    if bytes != chunk.size {
        return Err(UiMessage::new(
            "error.gaia.spectrumIncomplete",
            "Le fichier spectral Gaia est incomplet.",
        ));
    }
    tauri::async_runtime::spawn_blocking(move || {
        let mut values = HashMap::new();
        let gzip = GzDecoder::new(BufReader::new(file));
        for line in BufReader::new(gzip).lines() {
            if job.is_cancelled() {
                return Err(UiMessage::cancelled());
            }
            if let Some((id, magnitude)) = flux_entry(&line.map_err(|e| e.to_string())?, &ids, &weights) {
                values.insert(id, magnitude);
                if values.len() == ids.len() {
                    break;
                }
            }
        }
        Ok(values)
    })
    .await
    .map_err(|e| e.to_string())?
}

pub async fn magnitudes(
    ids: HashSet<u64>,
    weights: SpectralWeights,
    job: &Arc<Job>,
) -> Result<HashMap<u64, [f32; 3]>, UiMessage> {
    if ids.len() < 5 {
        return Err(UiMessage::new(
            "error.gaia.tooFewSpectra",
            "Moins de cinq étoiles concordantes disposent d’un spectre Gaia.",
        ));
    }
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| e.to_string())?;
    let cells: HashSet<_> = ids.iter().map(|id| id >> SOURCE_SHIFT).collect();
    let mut indexed = Vec::new();
    let mut marker: Option<String> = None;
    // Le répertoire public contient quelques milliers de fichiers, avec 1 000 entrées par page.
    for _ in 0..10 {
        if job.is_cancelled() {
            return Err(UiMessage::cancelled());
        }
        let mut url = reqwest::Url::parse(ARCHIVE).map_err(|e| e.to_string())?;
        url.query_pairs_mut()
            .extend_pairs([("prefix", PREFIX), ("delimiter", "/"), ("max-keys", "1000")]);
        if let Some(ref previous) = marker {
            url.query_pairs_mut().append_pair("marker", previous);
        }
        let response = client
            .get(url)
            .send()
            .await
            .map_err(|_| {
                UiMessage::new(
                    "error.gaia.spectraIndexUnreachable",
                    "L’index des spectres Gaia est inaccessible.",
                )
            })?
            .error_for_status()
            .map_err(|_| {
                UiMessage::new(
                    "error.gaia.spectraIndexUnavailable",
                    "L’index des spectres Gaia est indisponible.",
                )
            })?;
        let (chunks, next) = archive_index(&response.text().await.map_err(|e| e.to_string())?)?;
        indexed.extend(
            chunks
                .into_iter()
                .filter(|chunk| cells.iter().any(|cell| chunk.cells.contains(cell))),
        );

        let covered = cells
            .iter()
            .all(|cell| indexed.iter().any(|chunk| chunk.cells.contains(cell)));
        if next.is_none() || next == marker || covered {
            break;
        }
        marker = next;
    }
    if indexed.is_empty() {
        return Err(UiMessage::new(
            "error.gaia.uncoveredStars",
            "Aucun fichier spectral Gaia ne couvre les étoiles appariées.",
        ));
    }
    let mut choices: Vec<_> = indexed
        .into_iter()
        .map(|chunk| {
            let selected: HashSet<_> = ids
                .iter()
                .copied()
                .filter(|id| chunk.cells.contains(&(id >> SOURCE_SHIFT)))
                .collect();
            (chunk, selected)
        })
        .collect();
    choices.sort_by(|(a, ids_a), (b, ids_b)| ids_b.len().cmp(&ids_a.len()).then_with(|| a.key.cmp(&b.key)));
    let weights = Arc::new(weights);
    let mut total = 0;
    let mut values = HashMap::new();
    let mut failure = None;
    for (chunk, selected) in choices {
        job.step(total as f32 / DOWNLOAD_LIMIT as f32)
            .map_err(|_| UiMessage::cancelled())?;
        if total + chunk.size > DOWNLOAD_LIMIT {
            continue;
        }
        total += chunk.size;
        match get_chunk(&client, &chunk, selected, weights.clone(), job.clone()).await {
            Ok(batch) => values.extend(batch),
            Err(error) => failure = Some(error),
        }
        if values.len() >= 40 {
            break;
        }
    }
    job.step(1.0).map_err(|_| UiMessage::cancelled())?;
    if values.len() < 5 {
        return Err(failure.unwrap_or_else(|| {
            UiMessage::new(
                "error.gaia.insufficientSpectra",
                "L’archive n’a fourni que quelques spectres Gaia exploitables pour ce champ.",
            )
        }));
    }
    Ok(values)
}

#[cfg(test)]
mod tests {
    use super::*;
    use hp_process::color_profile::ResponseProfile;

    #[test]
    fn official_chunk_format_indexes_and_reads_a_complete_spectrum() {
        let xml = format!(
            "<ListBucketResult><Contents><Key>{PREFIX}{FILE_PREFIX}462225-462254.csv.gz</Key><Size>17715866</Size></Contents><NextMarker>page2</NextMarker></ListBucketResult>"
        );
        let (chunks, marker) = archive_index(&xml).unwrap();
        assert_eq!(marker.as_deref(), Some("page2"));
        assert_eq!(chunks[0].cells, 462225..=462254);
        assert_eq!(chunks[0].size, 17_715_866);
        let profile = ResponseProfile::from_csv(
            "Test",
            "nm,r,v,b\n360,0,0,0\n440,0,0,1\n540,0,1,0\n650,1,0,0\n750,0,0,0",
        )
        .unwrap();
        let flux: Vec<_> = (336..=1020)
            .step_by(2)
            .map(|nm| (1.0 / f64::from(nm)).to_string())
            .collect();
        let line = format!("42,420,45.1,0.5,\"[{}]\",\"[1,2]\"", flux.join(","));
        let (_, magnitudes) = flux_entry(&line, &HashSet::from([42]), &profile.weights().unwrap()).unwrap();
        assert!(magnitudes.iter().all(|v| v.abs() < 1e-6));
    }
}
