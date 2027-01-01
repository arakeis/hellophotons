use sha2::{Digest, Sha256};
use std::io::{self, Read, Seek, SeekFrom};
use std::ops::Range;

const BLOCK: u64 = 1024 * 1024;

fn sample_ranges(size: u64) -> [Range<u64>; 3] {
    let len = size / 100;
    [0, size / 2 - len / 2, size - len].map(|start| start..start + len)
}

/// Même contrôle rapide pour les SER et les acquisitions du ciel profond.
/// Le domaine distingue les usages et permet de conserver les projets SER existants.
/// Cette empreinte ne certifie pas l’intégrité des octets hors des trois extraits.
pub fn sampled_sha256(
    source: &mut (impl Read + Seek),
    size: u64,
    domain: &[u8],
    cancelled: impl Fn() -> bool,
) -> io::Result<String> {
    let check = || {
        if cancelled() {
            Err(io::Error::from(io::ErrorKind::Interrupted))
        } else {
            Ok(())
        }
    };
    let mut hash = Sha256::new().chain_update(domain).chain_update(size.to_le_bytes());
    let mut buf = vec![0; BLOCK.min(size / 100) as usize];
    for range in sample_ranges(size) {
        source.seek(SeekFrom::Start(range.start))?;
        let mut left = range.end - range.start;
        while left > 0 {
            check()?;
            let bytes = &mut buf[..left.min(BLOCK) as usize];
            source.read_exact(bytes)?;
            hash.update(&*bytes);
            left -= bytes.len() as u64;
        }
    }
    check()?;
    Ok(hex(&hash.finalize()))
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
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
            let ranges = sample_ranges(size);
            assert_eq!(ranges[0].start, 0);
            assert!(ranges[1].contains(&(size / 2)));
            assert_eq!(ranges[2].end, size);
            let mut source = Counted {
                inner: Cursor::new(vec![0; size as usize]),
                read: 0,
            };
            sampled_sha256(&mut source, size, b"test", || false).unwrap();
            assert_eq!(source.read as u64, 3 * (size / 100));
            assert!(source.read as u64 <= size * 3 / 100);
        }
    }
}
