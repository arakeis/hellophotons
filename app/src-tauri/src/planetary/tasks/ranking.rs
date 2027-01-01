//! Empreinte rapide du SER : trois extraits de 1 %, sans lecture intégrale.
use super::{Analysis, File, Job, Live, Tasks};
use hp_planetary::{quality::analyze, video::SerReader};
use sha2::{Digest, Sha256};
use std::io::{Read, Seek, SeekFrom};
use std::ops::Range;

const CHANGED: &str = "sourceChanged";
const BLOCK: u64 = 1024 * 1024;

fn samples(size: u64) -> [Range<u64>; 3] {
    let len = size / 100;
    [0, size / 2 - len / 2, size - len].map(|start| start..start + len)
}

fn quick(source: &mut (impl Read + Seek), size: u64, job: &Job) -> Result<String, String> {
    let mut hash = Sha256::new()
        .chain_update(b"ser-sampled-3pct-v1")
        .chain_update(size.to_le_bytes());
    let mut buf = vec![0; BLOCK.min(size / 100) as usize];
    for range in samples(size) {
        source.seek(SeekFrom::Start(range.start)).map_err(|_| CHANGED)?;
        let mut left = range.end - range.start;
        while left > 0 {
            if job.is_cancelled() {
                return Err("cancelled".into());
            }
            let bytes = &mut buf[..left.min(BLOCK) as usize];
            source.read_exact(bytes).map_err(|_| CHANGED)?;
            hash.update(&*bytes);
            left -= bytes.len() as u64;
        }
    }
    if job.is_cancelled() {
        return Err("cancelled".into());
    }
    Ok(format!("{:x}", hash.finalize()))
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
    fn samples_read_only_three_percent_including_start_middle_and_end() {
        struct Counted {
            inner: Cursor<Vec<u8>>,
            read: usize,
        }
        impl Read for Counted {
            fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                let n = self.inner.read(buf)?;
                self.read += n;
                Ok(n)
            }
        }
        impl Seek for Counted {
            fn seek(&mut self, pos: SeekFrom) -> std::io::Result<u64> {
                self.inner.seek(pos)
            }
        }
        for size in [178, 10000, 104857601] {
            let ranges = samples(size);
            assert_eq!(ranges[0].start, 0);
            assert!(ranges[1].contains(&(size / 2)));
            assert_eq!(ranges[2].end, size);
            let mut source = Counted {
                inner: Cursor::new(vec![0; size as usize]),
                read: 0,
            };
            quick(&mut source, size, &Job::new()).unwrap();
            assert_eq!(source.read as u64, 3 * (size / 100));
            assert!(source.read as u64 <= size * 3 / 100);
        }
    }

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
