//! Empreinte rapide du SER : trois extraits de 1 %, sans lecture intégrale.
use super::{Analysis, File, Job, Live, Tasks};
use hp_planetary::{quality::analyze, video::SerReader};
use std::io::{Read, Seek};

const CHANGED: &str = "sourceChanged";
fn quick(source: &mut (impl Read + Seek), size: u64, job: &Job) -> Result<String, String> {
    hp_io::sampled_sha256(source, size, b"ser-sampled-3pct-v1", || job.is_cancelled())
        .map_err(|_| if job.is_cancelled() { "cancelled" } else { CHANGED }.to_owned())
}

impl Tasks {
    // Le descripteur est partagé avec le lecteur SER. Appeler sous son verrou.
    // Aucun événement de progression : ce contrôle reste interne.
    pub(super) fn fingerprint(&self, job: &Job) -> Result<String, String> {
        self.check()?;
        let hash = quick(&mut self.file.as_file(), self.stamp.ok_or(CHANGED)?.0, job)?;
        self.check()?;
        Ok(hash)
    }

    pub(super) fn rank(
        &self,
        reader: &mut SerReader<File>,
        swap: bool,
        job: &Job,
        live: Option<Live>,
    ) -> Result<(Analysis, String), String> {
        let hash = self.fingerprint(job)?;
        let analysis = match live {
            Some(events) => events.scan(reader, swap, job, job),
            None => analyze(reader, swap, job),
        }
        .map_err(|e| e.to_string())?;
        self.check()?;
        Ok((analysis, hash))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn sampled_changes_size_and_cancellation() {
        let mut data = vec![0; 10000];
        let fingerprint = |b: &[u8]| quick(&mut Cursor::new(b), b.len() as u64, &Job::new()).unwrap();
        let initial = fingerprint(&data);
        for at in [42, data.len() / 2, data.len() - 1] {
            data[at] ^= 1;
            assert_ne!(fingerprint(&data), initial);
            data[at] ^= 1;
        }
        data[2500] ^= 1;
        assert_eq!(fingerprint(&data), initial);
        data.push(0);
        assert_ne!(fingerprint(&data), initial);
        let stopped = Job::new();
        stopped.cancel();
        assert_eq!(
            quick(&mut Cursor::new(&data), data.len() as u64, &stopped).unwrap_err(),
            "cancelled"
        );
    }
}
