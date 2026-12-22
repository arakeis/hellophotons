//! Correction explicite des trois cartes modifiables. Sauvegarde durable avant
//! remplacement, données et extensions recopiées à l'identique, sans écriture partielle.
use super::*;
use std::io::Write;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Change {
    pub path: PathBuf,
    pub hash: String,
    pub cards: Vec<(String, String, String)>,
}

fn values(f: &Frame) -> [(&'static str, &str); 3] {
    let kind = match f.kind {
        Kind::Light => "Light Frame",
        Kind::Bias => "Bias Frame",
        Kind::Dark => "Dark Frame",
        Kind::Flat => "Flat Frame",
        Kind::DarkFlat => "Dark Flat Frame",
        _ => "",
    };
    [("FILTER", &f.filter), ("OBJECT", &f.object), ("IMAGETYP", kind)]
}

pub fn preview(frames: &[Frame]) -> Result<Vec<Change>> {
    let mut list = vec![];
    for frame in frames {
        let original = inspect(&frame.path, false)?;
        if frame.hash != original.hash {
            return Err(format!("{} a changé avant la correction.", frame.name()).into());
        }
        if frame.library || frame.master || original.master || original.kind == Kind::Result {
            return Err("Correction réservée aux images originales.".into());
        }
        let mut cards = vec![];
        for ((key, old), (_, new)) in values(&original).into_iter().zip(values(frame)) {
            if old == new || key == "IMAGETYP" && new.is_empty() {
                continue;
            }
            if !new.is_ascii() || new.chars().any(|c| c.is_control()) || new.replace('\'', "''").len() > 66 {
                return Err(format!("Valeur FITS invalide pour {key}. Utilise au plus 66 caractères ASCII.").into());
            }
            let previous = if key == "IMAGETYP" {
                let b = fs::read(&frame.path)?;
                hp_io::read_sensor_fits(&b)?
                    .header
                    .into_iter()
                    .find(|(k, _)| k == "IMAGETYP")
                    .map(|(_, v)| v.trim().to_owned())
                    .unwrap_or_default()
            } else {
                old.to_owned()
            };
            cards.push((key.to_owned(), previous, new.to_owned()))
        }
        if !cards.is_empty() {
            list.push(Change {
                path: frame.path.clone(),
                hash: frame.hash.clone(),
                cards,
            })
        }
    }
    Ok(list)
}
fn split(bytes: &[u8]) -> Result<(usize, usize)> {
    for (i, card) in bytes.as_chunks::<80>().0.iter().enumerate() {
        if &card[..8] == b"END     " {
            let start = ((i + 1) * 80).div_ceil(2880) * 2880;
            if start >= bytes.len() {
                return Err("FITS incomplet".into());
            }
            return Ok((i * 80, start));
        }
    }
    Err("En-tête FITS incomplet".into())
}
fn replace(path: &Path, header: &[u8], pixels: &[u8], previous: &str) -> Result<()> {
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().ok_or("Chemin absent")?)?;
    tmp.write_all(header)?;
    tmp.write_all(pixels)?;
    tmp.as_file().sync_all()?;
    let bytes = fs::read(tmp.path())?;
    hp_io::read_sensor_fits(&bytes)?;
    if &bytes[split(&bytes)?.1..] != pixels {
        return Err("Données FITS modifiées".into());
    }
    tmp.as_file().set_permissions(fs::metadata(path)?.permissions())?;
    if file_hash(path)? != previous {
        return Err("Le fichier a changé depuis la confirmation.".into());
    }
    tmp.persist(path)?;
    Ok(())
}
fn patch(change: &Change) -> Result<Frame> {
    let path = &change.path;
    let bytes = fs::read(path)?;
    if digest(&bytes) != change.hash
        || path.symlink_metadata()?.file_type().is_symlink()
        || fs::metadata(path)?.permissions().readonly()
    {
        return Err("Fichier modifié, lié ou en lecture seule".into());
    }
    hp_io::read_sensor_fits(&bytes)?;
    let (end, start) = split(&bytes)?;
    let mut h = bytes[..end].to_vec();
    if h.as_chunks::<80>().0.iter().any(|c| &c[..8] == b"CHECKSUM") {
        return Err("FITS avec CHECKSUM protégé, conserve la correction dans le projet.".into());
    }
    for (key, _, value) in &change.cards {
        if !matches!(key.as_str(), "FILTER" | "OBJECT" | "IMAGETYP")
            || value.replace('\'', "''").len() > 66
            || !value.is_ascii()
            || value.chars().any(|c| c.is_control())
        {
            return Err("Modification de carte non permise.".into());
        }
        let card = format!("{:<80}", format!("{key:<8}= {}", quoted(value)));
        let mut found = false;
        for c in h.as_chunks_mut::<80>().0 {
            if c[..8] == format!("{key:<8}").as_bytes()[..] {
                if found {
                    return Err("Mot-clé en double dans l’en-tête.".into());
                }
                c.copy_from_slice(card.as_bytes());
                found = true;
            }
        }
        if !found {
            h.extend_from_slice(card.as_bytes())
        }
    }
    h.extend_from_slice(format!("{:<80}", "END").as_bytes());
    h.resize(h.len().div_ceil(2880) * 2880, b' ');
    let backup = path.with_file_name(format!(".hp-{}-{}.header", change.hash, digest(&bytes[start..])));
    if !backup.exists() {
        atomic_write(&backup, &bytes[..start], false)?;
    }
    if fs::read(&backup)? != bytes[..start] {
        return Err("Échec du contrôle de la sauvegarde".into());
    }
    replace(path, &h, &bytes[start..], &change.hash)?;
    let expected = file_hash(path);
    let verify = || -> Result<Frame> {
        let checked = fs::read(path)?;
        if checked[..split(&checked)?.1] != h || checked[split(&checked)?.1..] != bytes[start..] {
            return Err("Échec de la relecture".into());
        }
        let decoded = hp_io::read_sensor_fits(&checked)?;
        if !change
            .cards
            .iter()
            .all(|(k, _, v)| decoded.header.iter().any(|(name, val)| name == k && val.trim() == v))
        {
            return Err("Les mots-clés relus diffèrent des valeurs confirmées.".into());
        }
        inspect(path, false)
    };
    match verify() {
        Ok(f) => Ok(f),
        Err(e) => {
            let restored = expected
                .and_then(|hash| replace(path, &bytes[..start], &bytes[start..], &hash))
                .is_ok();
            Err(format!(
                "{e} · {} · sauvegarde {}",
                if restored {
                    "original restauré"
                } else {
                    "restauration à contrôler"
                },
                backup.display()
            )
            .into())
        }
    }
}
#[derive(Serialize)]
pub struct PatchResult {
    pub updated: Vec<Frame>,
    pub failure: Option<String>,
}
pub fn apply(changes: &[Change]) -> PatchResult {
    let mut updated = vec![];
    for c in changes {
        match patch(c) {
            Ok(f) => updated.push(f),
            Err(e) => {
                return PatchResult {
                    updated,
                    failure: Some(format!(
                        "{} · {e}. Les fichiers suivants sont intacts.",
                        c.path.display()
                    )),
                };
            }
        }
    }
    PatchResult { updated, failure: None }
}
