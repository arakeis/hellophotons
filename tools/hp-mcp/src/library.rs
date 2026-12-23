//! Seule frontière d'accès aux fichiers demandés par le client.
use cap_std::{ambient_authority, fs::Dir};
use hp_io::Format;
use serde_json::{Value, json};
use std::fs::File;
use std::io::Read;
use std::path::Path;

use crate::ReadResult;

const DENIED: &str = "Chemin relatif attendu dans le dossier autorisé, sans lien ni composant masqué.";
const MISSING: &str = "Fichier ou dossier absent ou inaccessible.";
const MAX_IMAGE: u64 = 2 * 1024 * 1024 * 1024;
const MAX_ENTRIES: usize = 50_000;

pub struct Library(Dir);

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Image(Format),
    Project,
    Recipe,
}

impl Kind {
    fn parse(name: &str) -> Option<Self> {
        let lower = name.to_ascii_lowercase();
        if lower.ends_with(".hellophotons") {
            Some(Self::Project)
        } else if lower.ends_with(".recette.json") {
            Some(Self::Recipe)
        } else {
            Format::from_path(Path::new(name)).map(Self::Image)
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Image(Format::Fits) => "fits",
            Self::Image(Format::Xisf) => "xisf",
            Self::Image(Format::Tiff) => "tiff",
            Self::Recipe => "recipe",
            Self::Project => "project",
        }
    }
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && !name.contains(['/', '\\', ':'])
        && !name.chars().any(char::is_control)
}

fn check_path(path: &str) -> ReadResult<()> {
    if path.len() > 4096 || !path.split('/').all(valid_name) {
        return Err(DENIED);
    }
    Ok(())
}

pub struct Page {
    pub files: Vec<String>,
    pub total: usize,
    pub next: Option<usize>,
}

impl Library {
    pub fn new(path: &Path) -> ReadResult<Self> {
        if !path.is_absolute() || path.parent().is_none() {
            return Err("Indique un sous-dossier absolu à partager, et non la racine du disque.");
        }
        let root = path.canonicalize().map_err(|_| MISSING)?;
        if root.parent().is_none() {
            return Err(DENIED);
        }
        Dir::open_ambient_dir(root, ambient_authority())
            .map(Self)
            .map_err(|_| MISSING)
    }

    // cap-std limite aussi l'ouverture à la racine si un lien change pendant la requête.
    fn folder(&self, path: &str) -> ReadResult<Dir> {
        if path.is_empty() || path == "." {
            return self.0.try_clone().map_err(|_| MISSING);
        }
        check_path(path)?;
        let mut dir = self.0.try_clone().map_err(|_| MISSING)?;
        for part in path.split('/') {
            if !dir.symlink_metadata(part).map_err(|_| MISSING)?.is_dir() {
                return Err(DENIED);
            }
            dir = dir.open_dir(part).map_err(|_| MISSING)?;
        }
        Ok(dir)
    }

    pub fn open(&self, path: &str) -> ReadResult<(Kind, File)> {
        check_path(path)?;
        let (parent, name) = path.rsplit_once('/').unwrap_or(("", path));
        let kind = Kind::parse(name).ok_or("Extension non prise en charge.")?;
        let dir = self.folder(parent)?;
        if !dir.symlink_metadata(name).map_err(|_| MISSING)?.is_file() {
            return Err(DENIED);
        }
        let file = dir.open(name).map_err(|_| MISSING)?.into_std();
        let meta = file.metadata().map_err(|_| MISSING)?;
        if !meta.is_file() {
            return Err(DENIED);
        }
        if matches!(kind, Kind::Image(_)) && meta.len() > MAX_IMAGE {
            return Err("Image supérieure à 2 Gio.");
        }
        Ok((kind, file))
    }

    pub fn image(&self, path: &str) -> ReadResult<(Format, Vec<u8>)> {
        let (format, file) = self.open_image(path)?;
        Ok((format, read_bytes(file)?))
    }

    pub fn open_image(&self, path: &str) -> ReadResult<(Format, File)> {
        let (Kind::Image(format), file) = self.open(path)? else {
            return Err("Image FITS, XISF ou TIFF attendue.");
        };
        Ok((format, file))
    }

    pub fn page(&self, folder: &str, offset: usize, limit: usize, fits_only: bool) -> ReadResult<Page> {
        if !(1..=100).contains(&limit) {
            return Err("La taille de page doit être comprise entre 1 et 100.");
        }
        let dir = self.folder(folder)?;
        let mut files = vec![];
        for (index, entry) in dir.entries().map_err(|_| MISSING)?.enumerate() {
            if index >= MAX_ENTRIES {
                return Err("Plus de 50 000 entrées. Choisis un sous-dossier.");
            }
            let entry = entry.map_err(|_| MISSING)?;
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if !valid_name(&name) {
                continue;
            }
            let ty = entry.file_type().map_err(|_| MISSING)?;
            let take = if ty.is_dir() {
                !fits_only
            } else {
                ty.is_file() && Kind::parse(&name).is_some_and(|k| !fits_only || k == Kind::Image(Format::Fits))
            };
            if take {
                let mut path = if folder.is_empty() || folder == "." {
                    name
                } else {
                    format!("{folder}/{name}")
                };
                if ty.is_dir() {
                    path.push('/');
                }
                files.push(path);
            }
        }
        files.sort_unstable();
        let total = files.len();
        let end = offset.saturating_add(limit).min(total);
        Ok(Page {
            files: files.into_iter().skip(offset).take(limit).collect(),
            total,
            next: (end < total).then_some(end),
        })
    }

    pub fn list(&self, folder: &str, offset: usize, limit: usize) -> ReadResult<Value> {
        let page = self.page(folder, offset, limit, false)?;
        let entries: Vec<_> = page
            .files
            .iter()
            .map(|name| {
                let path = name.trim_end_matches('/');
                let kind = if name.ends_with('/') {
                    "folder"
                } else {
                    Kind::parse(name).unwrap().label()
                };
                json!({"path":path,"kind":kind})
            })
            .collect();
        Ok(json!({"entries": entries, "total":page.total,"nextOffset":page.next}))
    }
}

pub fn read_bytes(file: File) -> ReadResult<Vec<u8>> {
    let mut data = Vec::new();
    file.take(MAX_IMAGE + 1).read_to_end(&mut data).map_err(|_| MISSING)?;
    if data.len() as u64 > MAX_IMAGE {
        return Err("Image supérieure à 2 Gio.");
    }
    Ok(data)
}
