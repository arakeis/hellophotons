//! Stockage des poses alignées, sous le verrou du calcul. Les reprises et le
//! mode de conservation utilisent toujours les fichiers contrôlés par empreinte.
use super::{Bounds, Image, PathBuf, Result, aligned_cache, bands, fs, read_aligned};
use std::borrow::Cow;
use std::sync::mpsc::sync_channel;

const MIB: u64 = 1 << 20;
const GIB: u64 = 1 << 30;

#[derive(Clone, Copy, PartialEq, Debug)]
struct Storage {
    // Les premières poses sont écrites sur disque, les dernières restent en mémoire.
    // Les deux tranches sont contiguës et toujours dans l'ordre de la recette.
    on_disk: usize,
    parallel: bool,
}

fn reserve(bytes: u64) -> u64 {
    // Référence, dématriçage, relief, résultat et vérifications.
    (512 * MIB).saturating_add(bytes.saturating_mul(5))
}

fn choose(available: Option<u64>, bytes: u64, count: usize, disposable: bool) -> Storage {
    let spare = available.unwrap_or(0).saturating_sub(reserve(bytes));
    // Limiter aussi le volume à sauvegarder en cas d'interruption volontaire.
    let budget = if disposable { (spare / 3).min(3 * GIB) } else { 0 };
    let on_disk = count.saturating_sub((budget / bytes) as usize);
    Storage {
        on_disk,
        parallel: on_disk > 1 && bytes >= MIB && bytes <= spare / 2,
    }
}

pub(super) struct Projections {
    paths: Vec<PathBuf>,
    valid: Vec<bool>,
    bytes: usize,
    storage: Storage,
    images: Vec<Image>,
}

impl Projections {
    pub(super) fn new(paths: Vec<PathBuf>, valid: Vec<bool>, bytes: usize, economic: bool) -> Self {
        let fresh = cfg!(target_endian = "little") && economic && !valid.contains(&true);
        let free = bands::available();
        let mut storage = choose(free, bytes as u64, paths.len(), fresh);
        // Une ancienne projection tronquée doit être remplacée puis nettoyée.
        if paths[storage.on_disk..].iter().any(|p| p.exists()) {
            storage = choose(free, bytes as u64, paths.len(), false);
        }
        Self {
            paths,
            valid,
            bytes,
            storage,
            images: Vec::new(),
        }
    }

    /// Une erreur ou une annulation conserve les poses déjà calculées, même
    /// lorsque le calcul avait la place de se passer de fichiers intermédiaires.
    pub(super) fn checkpoint(&mut self) -> Result<()> {
        for (path, image) in self.paths[self.storage.on_disk..].iter().zip(&self.images) {
            aligned_cache(path, image)?;
        }
        self.images.clear();
        Ok(())
    }

    pub(super) fn produce(
        &mut self,
        mut make: impl FnMut(usize, bool, &std::path::Path) -> Result<Option<Image>>,
    ) -> Result<()> {
        let split = self.storage.on_disk;
        if split > 0 {
            self.write_prefix(&mut make)?;
        }
        for i in split..self.paths.len() {
            if i > 0 && (i - split).is_multiple_of(4) && bands::available().unwrap_or(0) < reserve(self.bytes as u64) {
                self.checkpoint()?;
                self.storage.on_disk = self.paths.len();
                for (j, path) in self.paths.iter().enumerate().skip(i) {
                    let image = make(j, false, path)?.ok_or_else(|| {
                        hp_core::UiMessage::new("error.stack.align.missingProjection", "Pose alignée manquante.")
                    })?;
                    aligned_cache(path, &image)?;
                }
                return Ok(());
            }
            self.images.push(make(i, false, &self.paths[i])?.ok_or_else(|| {
                hp_core::UiMessage::new("error.stack.align.missingProjection", "Pose alignée manquante.")
            })?);
        }
        Ok(())
    }

    fn write_prefix(&self, mut make: impl FnMut(usize, bool, &std::path::Path) -> Result<Option<Image>>) -> Result<()> {
        // Pas de file d'attente. Au plus une image en écriture en plus de
        // celle en calcul. Attendre la publication avant de lire ou de sortir.
        let paths = &self.paths[..self.storage.on_disk];
        let flags = &self.valid[..self.storage.on_disk];
        std::thread::scope(|scope| {
            if self.storage.parallel && flags.contains(&false) {
                let (send, receive) = sync_channel::<(usize, Image)>(0);
                let worker = std::thread::Builder::new().name("hp-stack-write".into()).spawn_scoped(
                    scope,
                    move || -> Result<()> {
                        for (i, image) in receive {
                            aligned_cache(&paths[i], &image)?;
                        }
                        Ok(())
                    },
                );
                if let Ok(worker) = worker {
                    let result = (|| -> Result<()> {
                        for (i, &valid) in flags.iter().enumerate() {
                            if let Some(image) = make(i, valid, &paths[i])? {
                                send.send((i, image)).map_err(|_| "Écriture des poses interrompue.")?;
                            }
                        }
                        Ok(())
                    })();
                    drop(send);
                    worker.join().map_err(|_| "Écriture des poses interrompue.")??;
                    return result;
                }
            }
            for (i, &valid) in flags.iter().enumerate() {
                if let Some(image) = make(i, valid, &paths[i])? {
                    aligned_cache(&paths[i], &image)?;
                }
            }
            Ok(())
        })
    }

    pub(super) fn read(&self, i: usize, b: Bounds) -> Result<Cow<'_, Image>> {
        if i >= self.storage.on_disk {
            Ok(Cow::Borrowed(&self.images[i - self.storage.on_disk]))
        } else {
            Ok(Cow::Owned(read_aligned(&self.paths[i], b)?))
        }
    }

    pub(super) fn visit(
        &self,
        len: usize,
        waiting: impl FnMut(usize) -> Result<()>,
        mut consume: impl FnMut(usize, usize, &[&[u8]]) -> Result<()>,
    ) -> Result<()> {
        use zerocopy::IntoBytes;
        let memory: Vec<_> = self.images.iter().map(|im| im.data().as_bytes()).collect();
        let paths = &self.paths[..self.storage.on_disk];
        if paths.is_empty() {
            return consume(0, len, &memory);
        }
        let layout = bands::Layout::detect(&paths[0], paths.len(), len);
        bands::visit(paths, len, layout, waiting, |start, size, bytes| {
            let mut slices = Vec::with_capacity(self.paths.len());
            slices.extend(bytes.iter().map(|v| &v[..size * 4]));
            slices.extend(memory.iter().map(|v| &v[start * 4..(start + size) * 4]));
            consume(start, size, &slices)
        })
    }

    pub(super) fn release(&mut self) -> u64 {
        self.images.clear();
        let mut released = 0;
        for path in &self.paths[..self.storage.on_disk] {
            if fs::remove_file(path).is_ok() {
                released += self.bytes as u64;
                let _ = fs::remove_file(path.with_extension("sha256"));
            }
        }
        released
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::integrate::cache_valid;
    use std::path::Path;

    #[test]
    fn memory_budget_keeps_room_for_calculation_and_preserves_persistent_caches() {
        let bytes = 142_156_404;
        assert_eq!(choose(Some(12 * GIB), bytes, 12, true).on_disk, 0);
        assert_eq!(choose(Some(12 * GIB), bytes, 12, false).on_disk, 12);
        let large = choose(Some(32 * GIB), bytes, 148, true);
        assert_eq!(large.on_disk, 126);
        assert!(large.parallel);
        assert_eq!(
            choose(Some(GIB), bytes, 12, true),
            Storage {
                on_disk: 12,
                parallel: false
            }
        );
        assert_eq!(
            choose(None, bytes, 12, true),
            Storage {
                on_disk: 12,
                parallel: false
            }
        );
    }

    const MEMORY: Storage = Storage {
        on_disk: 0,
        parallel: false,
    };
    const PIPELINE: Storage = Storage {
        on_disk: 3,
        parallel: true,
    };
    const SERIAL: Storage = Storage {
        on_disk: 3,
        parallel: false,
    };

    fn store(dir: &Path, storage: Storage) -> Projections {
        Projections {
            paths: (0..3).map(|i| dir.join(format!("{i}.raw"))).collect(),
            valid: vec![false; 3],
            bytes: 16,
            storage,
            images: vec![],
        }
    }

    fn image(i: usize) -> Image {
        Image::from_planes(2, 2, 1, vec![i as f32, -0.0, f32::from_bits(0x7fc00123), 0.125]).unwrap()
    }

    #[test]
    fn writer_is_joined_on_cancel_and_checkpoint_is_readable() {
        for storage in [MEMORY, PIPELINE, SERIAL] {
            let dir = tempfile::tempdir().unwrap();
            let mut p = store(dir.path(), storage);
            let result = p.produce(|i, _, _| {
                if i == 2 {
                    Err("annulé".into())
                } else {
                    Ok(Some(image(i)))
                }
            });
            assert_eq!(result.unwrap_err().to_string(), "annulé");
            assert_eq!(p.paths[1].exists(), storage != MEMORY);
            p.checkpoint().unwrap();
            for (i, path) in p.paths.iter().take(2).enumerate() {
                assert!(cache_valid(path, 16));
                let expected: Vec<_> = image(i).data().iter().flat_map(|x| x.to_le_bytes()).collect();
                assert_eq!(fs::read(path).unwrap(), expected);
            }
            assert!(!p.paths[2].exists());
        }
    }

    #[test]
    fn writer_errors_propagate_without_discarding_earlier_images() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = store(dir.path(), PIPELINE);
        p.paths[1] = dir.path().join("absent/1.raw");
        assert!(p.produce(|i, _, _| Ok(Some(image(i)))).is_err());
        assert!(cache_valid(&p.paths[0], 16));
        assert!(!p.paths[1].exists());
        assert!(!p.paths[2].exists());
    }

    #[test]
    #[cfg(target_endian = "little")]
    fn mixed_images_keep_recipe_order_across_bands_and_checkpoints() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = store(
            dir.path(),
            Storage {
                on_disk: 1,
                parallel: false,
            },
        );
        // Dépasser même la plus grande bande HDD et terminer sur une bande courte.
        let len = 2 * 1024 * 1024 + 3;
        p.bytes = len * 4;
        for i in 0..3 {
            let data = (0..len).map(|j| (i * len + j) as f32).collect();
            let frame = Image::from_planes(len, 1, 1, data).unwrap();
            if i == 0 {
                aligned_cache(&p.paths[i], &frame).unwrap();
            } else {
                p.images.push(frame);
            }
        }
        let mut seen = 0;
        p.visit(
            len,
            |_| Ok(()),
            |start, size, slices| {
                assert_eq!(seen, start);
                assert_eq!(slices.len(), 3);
                for (i, bytes) in slices.iter().enumerate() {
                    assert_eq!(bytes.len(), size * 4);
                    for j in [0, size - 1] {
                        assert_eq!(bytes[j * 4..j * 4 + 4], ((i * len + start + j) as f32).to_le_bytes());
                    }
                }
                seen += size;
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(seen, len);
        assert!(!p.paths[1].exists());
        p.checkpoint().unwrap();
        for (i, path) in p.paths.iter().enumerate() {
            assert!(cache_valid(path, p.bytes));
            assert_eq!(fs::read(path).unwrap()[..4], ((i * len) as f32).to_le_bytes());
        }
    }

    #[test]
    fn resident_images_do_not_create_or_claim_disk_files() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = store(dir.path(), MEMORY);
        p.produce(|i, _, _| Ok(Some(image(i)))).unwrap();
        assert_eq!(p.images.len(), 3);
        assert_eq!(p.release(), 0);
        assert!(p.images.is_empty());
        assert!(dir.path().read_dir().unwrap().next().is_none());
    }
}
