//! Lecture des images alignées dans l'ordre des poses. Le lecteur ne touche
//! ni au rejet ni à la pondération et ne crée aucun fichier.
use super::{Result, open_projection};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;
use sysinfo::{DiskKind, DiskRefreshKind, Disks, MemoryRefreshKind, System};

const MIB: usize = 1 << 20;
const PAGE: usize = 8192; // pixels, soit 32 Kio de flottants
type Buffers = Vec<Vec<u8>>;

/// Taille historique des blocs de calcul, indépendante du support.
pub(super) fn compute_pixels(poses: usize) -> usize {
    (48_000_000 / poses).clamp(PAGE, 524288) / PAGE * PAGE
}

fn medium(path: &Path) -> Option<DiskKind> {
    let path = path.canonicalize().ok()?;
    let disks = Disks::new_with_refreshed_list_specifics(DiskRefreshKind::nothing().with_kind()).ok()?;
    disks
        .iter()
        .filter(|d| {
            let mount = d.mount_point();
            // Sous Windows, canonicalize ajoute le préfixe de chemin étendu.
            #[cfg(windows)]
            let mount = mount.canonicalize().unwrap_or_else(|_| mount.to_path_buf());
            path.starts_with(mount)
        })
        .max_by_key(|d| d.mount_point().as_os_str().len())
        .map(|d| d.kind())
}

pub(super) fn available() -> Option<u64> {
    let mut system = System::new().ok()?;
    system.refresh_memory_specifics(MemoryRefreshKind::nothing().with_ram());
    let total = system.total_memory();
    // Certains systèmes comptent des pages actives dans la RAM disponible.
    (total > 0).then(|| {
        system
            .available_memory()
            .min(total.saturating_sub(system.used_memory()))
    })
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Layout {
    pixels: usize,
    ahead: bool,
}

impl Layout {
    pub(super) fn detect(path: &Path, poses: usize, len: usize) -> Self {
        Self::choose(medium(path), available(), poses, len)
    }

    fn choose(kind: Option<DiskKind>, ram: Option<u64>, poses: usize, len: usize) -> Self {
        let target = match kind {
            Some(DiskKind::HDD) => 8 * MIB,
            Some(DiskKind::SSD) => 2 * MIB,
            _ => 4 * MIB, // certains boîtiers USB ne précisent pas le support
        };
        // Budget commun aux deux jeux de tampons, avec un plancher de 16 Mio.
        let budget = ram
            .map(|n| (n.saturating_sub(512 << 20) / 4).clamp(16 << 20, 2560 << 20) as usize)
            .unwrap_or(64 * MIB);
        let per_file = budget / poses;
        // Sur HDD, éviter que le double tampon multiplie les changements de
        // fichier lorsque la mémoire permet à peine une bande classique.
        let min_pixels = if kind == Some(DiskKind::SSD) {
            PAGE
        } else {
            compute_pixels(poses)
        };
        let ahead =
            ram.is_some() && budget >= 128 * MIB && per_file >= 2 * 4 * min_pixels && len > target.min(per_file) / 4;
        let bytes = target.min(per_file / if ahead { 2 } else { 1 });
        let room = bytes / 4;
        let pixels = if room < PAGE { room.max(1) } else { room / PAGE * PAGE }.min(len);
        Self { pixels, ahead }
    }

    fn allocate(mut self, count: usize) -> Result<(Self, Buffers, Option<Buffers>)> {
        loop {
            let buffers = || -> Option<Buffers> {
                let mut set = Vec::new();
                set.try_reserve_exact(count).ok()?;
                for _ in 0..count {
                    let mut row = Vec::new();
                    row.try_reserve_exact(self.pixels * 4).ok()?;
                    row.resize(self.pixels * 4, 0);
                    set.push(row);
                }
                Some(set)
            };
            if let Some(first) = buffers() {
                let second = if self.ahead { buffers() } else { None };
                return Ok((self, first, second));
            }
            if self.pixels <= PAGE {
                return Err(hp_core::UiMessage::new(
                    "error.stack.read.allocation",
                    "Mémoire insuffisante pour lire les poses.",
                )
                .into());
            }
            self.pixels = (self.pixels / 2).max(PAGE);
            self.ahead = false;
        }
    }
}

struct Reader<'a> {
    paths: &'a [PathBuf],
    streams: Option<Vec<File>>,
}
impl Reader<'_> {
    fn read(&mut self, data: &mut Buffers, start: usize, len: usize, stop: &AtomicBool) -> std::io::Result<()> {
        for (i, dst) in data.iter_mut().enumerate() {
            if stop.load(Ordering::Relaxed) {
                return Err(std::io::ErrorKind::Interrupted.into());
            }
            let mut file;
            let source = if let Some(files) = &mut self.streams {
                &mut files[i]
            } else {
                file = open_projection(&self.paths[i])?;
                file.seek(SeekFrom::Start(start as u64 * 4))?;
                &mut file
            };
            source.read_exact(&mut dst[..len * 4])?;
        }
        Ok(())
    }
}

/// Un seul lecteur. Les deux jeux circulent par transfert de propriété.
/// L'appelant garde le calcul, la progression et l'annulation sur son fil.
pub(super) fn visit(
    paths: &[PathBuf],
    len: usize,
    layout: Layout,
    mut waiting: impl FnMut(usize) -> Result<()>,
    mut consume: impl FnMut(usize, usize, &[Vec<u8>]) -> Result<()>,
) -> Result<()> {
    let (layout, mut first, second) = layout.allocate(paths.len())?;
    let block = layout.pixels;
    // Sur exFAT, conserver les flux évite de reparcourir les chaînes de blocs.
    let open = || {
        let streams = if paths.len() <= 512 {
            paths
                .iter()
                .map(open_projection)
                .collect::<std::io::Result<Vec<_>>>()
                .ok()
        } else {
            None
        };
        Reader { paths, streams }
    };
    let stop = AtomicBool::new(false);
    std::thread::scope(|scope| {
        if let Some(second) = second {
            let (recycle, empty) = mpsc::sync_channel::<Buffers>(2);
            let (publish, full) = mpsc::sync_channel(2);
            recycle.send(second).map_err(|_| "Lecteur interrompu.")?;
            let stopped = &stop;
            let worker = std::thread::Builder::new()
                .name("hp-stack-read".into())
                .spawn_scoped(scope, move || {
                    let mut reader = open();
                    for start in (0..len).step_by(block) {
                        let Ok(mut data) = empty.recv() else { break };
                        let size = block.min(len - start);
                        let read = reader.read(&mut data, start, size, stopped);
                        let failed = read.is_err();
                        if publish.send(read.map(|_| (start, size, data))).is_err() || failed {
                            break;
                        }
                    }
                });
            if let Ok(worker) = worker {
                let outcome = (|| -> Result<()> {
                    let _ = recycle.send(first);

                    let mut done = 0;
                    while done < len {
                        match full.recv_timeout(Duration::from_millis(500)) {
                            Ok(result) => {
                                let (start, size, data) = result?;
                                consume(start, size, &data)?;
                                done += size;
                                // En fin de lecture, le lecteur peut déjà avoir quitté.
                                let _ = recycle.send(data);
                            }
                            Err(RecvTimeoutError::Timeout) => waiting(done)?,
                            Err(RecvTimeoutError::Disconnected) => {
                                return Err(hp_core::UiMessage::new(
                                    "error.stack.read.incomplete",
                                    "Lecture incomplète.",
                                )
                                .into());
                            }
                        }
                    }
                    Ok(())
                })();
                stop.store(true, Ordering::Relaxed);
                drop(recycle);
                drop(full);
                worker.join().map_err(|_| "Interruption du lecteur des poses.")?;
                return outcome;
            }
        }
        let mut reader = open();
        for start in (0..len).step_by(block) {
            let size = block.min(len - start);
            reader.read(&mut first, start, size, &stop)?;
            consume(start, size, &first)?;
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn memory_budget_includes_both_buffers_and_last_band() {
        let n = 148;
        let len: usize = 4267 * 3003 * 3;
        let large = Some(16u64 << 30);
        let hdd = Layout::choose(Some(DiskKind::HDD), large, n, len);
        let ssd = Layout::choose(Some(DiskKind::SSD), large, n, len);
        let unknown = Layout::choose(None, large, n, len);
        assert!(hdd.ahead && ssd.ahead);
        assert!(ssd.pixels < unknown.pixels && unknown.pixels < hdd.pixels);
        assert_eq!(n * len.div_ceil(hdd.pixels), 2812);
        assert!(2 * n * hdd.pixels * 4 <= 2560 * MIB);
        let small = Layout::choose(Some(DiskKind::HDD), Some(600 << 20), n, len);
        assert!(!small.ahead && small.pixels * n * 4 <= 22 * MIB);
        let limited = Layout::choose(Some(DiskKind::HDD), Some(1536 << 20), n, len);
        assert!(!limited.ahead && limited.pixels >= 48_000_000 / n);
        let missing = Layout::choose(None, None, 4096, len);
        assert!(!missing.ahead && missing.pixels * 4096 * 4 <= 64 * MIB);
        let tiny = Layout::choose(None, large, 6, 70);
        assert!(!tiny.ahead && tiny.pixels == 70);
    }

    fn fixtures(root: &Path) -> Vec<PathBuf> {
        (0..5u32)
            .map(|k| {
                let path = root.join(format!("{k}.raw"));
                let bytes: Vec<_> = (0..31).flat_map(|j| (100 * k + j).to_le_bytes()).collect();
                fs::write(&path, bytes).unwrap();
                path
            })
            .collect()
    }

    #[test]
    fn ordered_bands_include_tail_with_and_without_prefetch() {
        let dir = tempfile::tempdir().unwrap();
        let paths = fixtures(dir.path());
        for ahead in [false, true] {
            let mut done = 0;
            visit(
                &paths,
                31,
                Layout { pixels: 7, ahead },
                |_| Ok(()),
                |start, size, data| {
                    assert_eq!(start, done);
                    for (i, row) in data.iter().enumerate() {
                        for (j, v) in row[..size * 4].as_chunks::<4>().0.iter().enumerate() {
                            assert_eq!(u32::from_le_bytes(*v) as usize, 100 * i + start + j);
                        }
                    }
                    done += size;
                    Ok(())
                },
            )
            .unwrap();
            assert_eq!(done, 31);
        }
    }

    #[test]
    fn cancellation_and_short_read_stop_the_reader() {
        let dir = tempfile::tempdir().unwrap();
        let paths = fixtures(dir.path());
        let layout = Layout { pixels: 3, ahead: true };
        let cancelled = visit(&paths, 31, layout, |_| Ok(()), |_, _, _| Err("annulé".into()));
        assert_eq!(cancelled.unwrap_err().to_string(), "annulé");
        fs::write(&paths[3], [0; 16]).unwrap();
        let mut done = 0;
        let truncated = visit(
            &paths,
            31,
            layout,
            |_| Ok(()),
            |_, n, _| {
                done += n;
                Ok(())
            },
        );
        assert_eq!(done, 3);
        assert_eq!(
            truncated.unwrap_err().downcast::<std::io::Error>().unwrap().kind(),
            std::io::ErrorKind::UnexpectedEof
        );
    }

    #[test]
    fn reopening_projections_at_the_right_offset() {
        let dir = tempfile::tempdir().unwrap();
        let paths = fixtures(dir.path());
        let mut reader = Reader {
            paths: &paths,
            streams: None,
        };
        let mut data = vec![vec![0; 4]; paths.len()];
        reader.read(&mut data, 19, 1, &AtomicBool::new(false)).unwrap();
        assert_eq!(&data[2], &219u32.to_le_bytes());
    }
}

#[cfg(test)]
#[test]
fn sample_rows_match_disk_after_restart() {
    use super::{Bounds, Image, aligned_cache, sample_rows};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("pose.raw");
    let b = Bounds {
        x: 0,
        y: 0,
        width: 23,
        height: 37,
        channels: 3,
        scale: 1,
    };
    let data = (0..23 * 37 * 3)
        .map(|k| if k % 5 == 0 { f32::NAN } else { k as f32 * -0.5 })
        .collect();
    let image = Image::from_planes(23, 37, 3, data).unwrap();
    // Aucun fichier sur disque au moment du premier prélèvement.
    let now = sample_rows(&path, b, Some(&image)).unwrap();
    aligned_cache(&path, &image).unwrap();
    let later = sample_rows(&path, b, None).unwrap();
    assert_eq!(now.len(), 3);
    for (a, b) in now.iter().zip(later) {
        assert_eq!(a.len(), 12 * 23);
        assert!(a.iter().map(|x| x.to_bits()).eq(b.iter().map(|x| x.to_bits())));
    }
}
