//! Empilement FITS et XISF. Les décisions utilisateur sont portées par une recette distincte
//! du projet de post-traitement. Les calculs ne modifient jamais les acquisitions.
mod align;
mod calibration;
mod cosmetic;
pub mod headers;
mod integrate;
mod inventory;
mod live;
mod measure;
mod preview;
mod progress;
mod recent;
pub use align::{Registration, Transform};
pub use calibration::{Calibrations, DarkGainOverride, Master};
pub use integrate::*;
pub use inventory::*;
pub use live::{Look, Show, View, portrait, tile};
pub use measure::Metrics;
pub use preview::{
    CalibrationView, Comparison, Detail, Pair, alignment_preview, calibration_preview, thumbnail, trail_preview,
};
pub use recent::{Card, card};

use hp_core::{Image, UiMessage};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
pub use progress::{Channel, Progress, ProgressData, ProgressEvent, Stage};

/// Préserve la cause avant conversion en texte aux frontières de la vue.
pub fn ui_error(error: &(dyn std::error::Error + 'static)) -> UiMessage {
    if let Some(message) = error.downcast_ref::<UiMessage>() {
        return message.clone();
    }
    if let Some(error) = error.downcast_ref::<hp_io::ReadError>() {
        let code = match error {
            hp_io::ReadError::Io(_) => "error.file.read",
            hp_io::ReadError::NotFits(_) => "error.fits.invalid",
            hp_io::ReadError::NoImage => "error.fits.noImage",
            hp_io::ReadError::BadShape(_) => "error.fits.shape",
        };
        return UiMessage::new(code, error.to_string()).detail(error);
    }
    UiMessage::unknown(error)
}

fn digest(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
fn signature<T: Serialize>(v: &T) -> Result<String> {
    Ok(digest(&serde_json::to_vec(v)?))
}
/// Erreur de fichier en clair, pour les cas que l'on peut résoudre soi-même.
pub fn plain(e: std::io::Error) -> String {
    match e.kind() {
        std::io::ErrorKind::NotFound => "Introuvable. Son disque est-il branché ?".into(),
        std::io::ErrorKind::PermissionDenied => "Accès refusé par le système.".into(),
        _ => e.to_string(),
    }
}
/// Lecture d'un projet ou d'un bilan choisi par l'utilisateur.
pub fn read_document(path: &Path) -> Result<Vec<u8>> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    Ok(fs::read(path).map_err(|error| {
        let code = match error.kind() {
            std::io::ErrorKind::NotFound => "error.stack.file.documentMissing",
            std::io::ErrorKind::PermissionDenied => "error.stack.file.documentDenied",
            _ => "error.stack.file.documentRead",
        };
        let detail = error.to_string();
        UiMessage::new(code, format!("« {name} » · {}", plain(error)))
            .arg("name", name.as_ref())
            .detail(detail)
    })?)
}
pub fn file_hash(path: &Path) -> Result<String> {
    let mut f = fs::File::open(path)?;
    let mut h = Sha256::new();
    std::io::copy(&mut f, &mut h)?;
    Ok(format!("{:x}", h.finalize()))
}
fn volume<'a>(path: &Path, disks: &'a sysinfo::Disks) -> Option<&'a sysinfo::Disk> {
    let path = path.canonicalize().ok()?;
    disks
        .iter()
        .filter(|disk| {
            let mount = disk.mount_point();
            // Windows ajoute le préfixe de chemin étendu en canonisant le dossier.
            #[cfg(windows)]
            let mount = mount.canonicalize().unwrap_or_else(|_| mount.to_path_buf());
            path.starts_with(mount)
        })
        .max_by_key(|d| d.mount_point().as_os_str().len())
}

pub fn free_space(path: &Path) -> Option<u64> {
    let disks = sysinfo::Disks::new_with_refreshed_list().ok()?;
    volume(path, &disks).map(|d| d.available_space())
}
/// Synchronise les écritures avant publication. Sur macOS, certains partages
/// SMB refusent F_FULLFSYNC mais acceptent fsync. Toute autre erreur reste fatale.
pub fn sync_file(file: &fs::File) -> std::io::Result<()> {
    let result = file.sync_all();
    #[cfg(target_os = "macos")]
    if matches!(&result, Err(e) if e.kind() == std::io::ErrorKind::Unsupported) {
        use std::os::fd::AsRawFd;
        // SAFETY: le fichier reste ouvert pendant l'appel, qui ne conserve pas le descripteur.
        return if unsafe { libc::fsync(file.as_raw_fd()) } == 0 {
            Ok(())
        } else {
            Err(std::io::Error::last_os_error())
        };
    }
    result
}
/// Publie un nouveau fichier sans remplacer une acquisition ou un résultat.
/// Certains volumes exFAT refusent les liens physiques et le renommage exclusif.
/// On y réserve d'abord le nom par création exclusive, puis on renomme sur
/// cette réservation. Les octets sont déjà synchronisés dans le même dossier.
pub fn publish_new(tmp: tempfile::NamedTempFile, path: &Path) -> Result<()> {
    match tmp.persist_noclobber(path) {
        Ok(_) => Ok(()),
        Err(error) if error.error.kind() == std::io::ErrorKind::Unsupported => {
            let reserved = fs::File::create_new(path)?;
            drop(reserved);
            if let Err(failure) = error.file.persist(path) {
                if path.metadata().is_ok_and(|m| m.len() == 0) {
                    let _ = fs::remove_file(path);
                }
                return Err(failure.into());
            }
            Ok(())
        }
        Err(error) => Err(error.into()),
    }
}
pub fn atomic_write(path: &Path, data: &[u8], replace: bool) -> Result<()> {
    use std::io::Write;
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().ok_or(hp_core::UiMessage::new(
        "error.stack.file.pathWithoutFolder",
        "Chemin sans dossier",
    ))?)?;
    tmp.write_all(data)?;
    sync_file(tmp.as_file())?;
    if replace {
        tmp.persist(path)?;
    } else {
        publish_new(tmp, path)?;
    }
    Ok(())
}
fn median(v: &mut [f32]) -> f32 {
    if v.is_empty() {
        return 0.;
    }
    let n = v.len();
    let (lo, mid, _) = v.select_nth_unstable_by(n / 2, f32::total_cmp);
    if n.is_multiple_of(2) {
        (*mid + lo.iter().copied().fold(f32::NEG_INFINITY, f32::max)) * 0.5
    } else {
        *mid
    }
}
fn sample(values: &[f32]) -> Vec<f32> {
    values
        .iter()
        .step_by((values.len() / 50000).max(1) | 1)
        .copied()
        .filter(|v| v.is_finite())
        .collect()
}
fn quoted(s: &str) -> String {
    let mut value = String::new();
    for c in s.chars() {
        if value.len() >= 67 {
            break;
        }
        if c == '\'' {
            value.push(c);
        }
        value.push(if c.is_ascii_graphic() || c == ' ' { c } else { '_' });
    }
    format!("'{value}'")
}
fn save_fits(path: &Path, img: &Image, cards: &[(&str, String)]) -> Result<()> {
    save_fits_with_white(path, img, cards, 1.)
}
fn save_fits_with_white(path: &Path, img: &Image, cards: &[(&str, String)], white: f32) -> Result<()> {
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().ok_or(hp_core::UiMessage::new(
        "error.stack.file.folderMissing",
        "Dossier absent",
    ))?)?;
    hp_io::write_fits_with_white(
        &mut tmp,
        img,
        &cards.iter().map(|(k, v)| (*k, v.as_str())).collect::<Vec<_>>(),
        white,
    )?;
    sync_file(tmp.as_file())?;
    verify_pixels(tmp.path(), img)?;
    publish_new(tmp, path)?;
    Ok(())
}
fn verify_pixels(path: &Path, image: &Image) -> Result<()> {
    let check = hp_io::read_sensor_fits(&fs::read(path)?)?.image;
    if check.width() != image.width()
        || check.height() != image.height()
        || check.channels() != image.channels()
        || !check
            .data()
            .iter()
            .zip(image.data())
            .all(|(a, b)| a == b || (a.is_nan() && b.is_nan()))
    {
        return Err(hp_core::UiMessage::new(
            "error.stack.verify.pixelMismatch",
            "La relecture du FITS ne retrouve pas les pixels écrits.",
        )
        .into());
    }
    Ok(())
}

#[cfg(test)]
mod tests;
