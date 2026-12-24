//! Catalogues ASTAP officiels. Aucun chemin ou lien de téléchargement ne vient de la vue.
use hp_core::Job;
use hp_core::UiMessage;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Read, Seek, Write},
    path::{Path, PathBuf},
    time::Duration,
};

#[derive(Clone, Copy, serde::Serialize)]
pub struct Catalog {
    pub id: &'static str,
    mb: f64,
    #[serde(skip)]
    hash: &'static str,
}

const D05: Catalog = Catalog {
    id: "d05",
    mb: 102.2,
    hash: "39d59b73cb960fa0956c35162e70b09a8af10ef20a1e8f5cae7b77d48be5ce31",
};
const D20: Catalog = Catalog {
    id: "d20",
    mb: 399.6,
    hash: "c1cb092cb47563ebf095988358746e0c905a16f6a9b860152bc1caf10b788252",
};
const D50: Catalog = Catalog {
    id: "d50",
    mb: 901.3,
    hash: "ca89a958ca0808185f0e546541b4ac73addc40fee4ad8bdd8bb79981c1dd8b43",
};
const G05: Catalog = Catalog {
    id: "g05",
    mb: 101.6,
    hash: "2e00b5b327b967570415fd3a0b99067e1d687c819fb049e42c374e56b6fa3f0a",
};
const W08: Catalog = Catalog {
    id: "w08",
    mb: 0.33,
    hash: "4bdc6a563909a4dfaaa2aa25d9b87b6e364f97418973c536df68ce79526e66a5",
};

pub fn choose(height: Option<f64>, root: &Path) -> Catalog {
    let choices: &[Catalog] = match height {
        Some(h) if h > 20. => &[W08],
        Some(h) if h > 6. => &[G05],
        Some(h) if h < 0.3 => &[D50],
        Some(h) if h < 0.6 => &[D20, D50],
        Some(h) if h >= 3. => &[D05, D20, D50, G05],
        _ => &[D05, D20, D50],
    };
    choices.iter().copied().find(|c| c.ready(root)).unwrap_or(choices[0])
}

impl Catalog {
    pub fn path(self, root: &Path) -> PathBuf {
        root.join(format!("{}-{}", self.id, &self.hash[..12]))
    }

    pub fn ready(self, root: &Path) -> bool {
        self.path(root).join("complete").is_file()
    }

    pub fn download(self, root: &Path, job: &Job) -> Result<(), UiMessage> {
        let name = if self.id == "w08" {
            "w08_star_database_mag08_astap".into()
        } else {
            format!("{}_star_database", self.id)
        };
        let url = format!("https://downloads.sourceforge.net/project/astap-program/star_databases/{name}.zip");
        let result = (|| -> Result<(), Box<dyn std::error::Error>> {
            let client = reqwest::blocking::Client::builder()
                .https_only(true)
                .connect_timeout(Duration::from_secs(12))
                .timeout(Duration::from_secs(45))
                .build()?;
            let response = client.get(url).send()?.error_for_status()?;
            self.install(root, response, job)?;
            Ok(())
        })();
        if job.is_cancelled() {
            return Err(UiMessage::cancelled());
        }
        result.map_err(|err| {
            let catalogue = self.id.to_uppercase();
            UiMessage::new(
                "error.astrometry.catalogueDownload",
                format!("Catalogue ASTAP {catalogue} indisponible. {err}"),
            )
            .arg("catalogue", catalogue)
            .detail(err)
        })
    }

    fn install(self, root: &Path, mut source: impl Read, job: &Job) -> io::Result<()> {
        fs::create_dir_all(root)?;
        let stage = tempfile::tempdir_in(root)?;
        let mut file = tempfile::tempfile_in(root)?;
        let mut digest = Sha256::new();
        let mut buffer = [0; 65536];
        let mut size = 0;
        let progress = |p| job.step(p).map_err(|_| io::Error::other("annulé"));
        loop {
            progress(0.85 * size as f32 / (self.mb * 1e6) as f32)?;
            let n = source.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            size += n;
            if size > (self.mb * 1e6) as usize + 100_000 {
                return Err(io::Error::other("Archive trop grande"));
            }
            digest.update(&buffer[..n]);
            file.write_all(&buffer[..n])?;
        }
        if format!("{:x}", digest.finalize()) != self.hash {
            return Err(io::Error::other("Empreinte SHA-256 incorrecte"));
        }
        file.rewind()?;
        let mut zip = zip::ZipArchive::new(file)?;
        let count = zip.len();
        let prefix = format!("{}_", self.id);
        let mut tiles = 0;
        for i in 0..count {
            progress(0.85 + 0.14 * i as f32 / count as f32)?;
            let mut item = zip.by_index(i)?;
            let Some(name) = item.enclosed_name().and_then(|p| p.file_name().map(|n| n.to_owned())) else {
                continue;
            };
            if !name.to_string_lossy().to_ascii_lowercase().starts_with(&prefix) {
                continue;
            }
            let mut out = File::create_new(stage.path().join(name))?;
            io::copy(&mut item, &mut out)?;
            tiles += 1;
        }
        if tiles == 0 {
            return Err(io::Error::other("Catalogue vide"));
        }
        progress(0.99)?;
        fs::write(stage.path().join("complete"), self.hash)?;
        fs::rename(stage.path(), self.path(root))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn coverage_and_reuse() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for (height, id) in [(0.25, "d50"), (0.45, "d20"), (3.99, "d05"), (12., "g05"), (35., "w08")] {
            assert_eq!(choose(Some(height), root).id, id);
        }
        fs::create_dir(D50.path(root)).unwrap();
        fs::write(D50.path(root).join("complete"), D50.hash).unwrap();
        assert_eq!(choose(None, root).id, "d50");
        assert_eq!(choose(Some(1.), root).id, "d50");
    }
    #[test]
    fn invalid_or_cancelled_download_leaves_no_files() {
        let dir = tempfile::tempdir().unwrap();
        let job = Job::new();
        assert!(D05.install(dir.path(), &b"bad"[..], &job).is_err());
        job.cancel();
        assert!(D05.install(dir.path(), io::repeat(0), &job).is_err());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}
