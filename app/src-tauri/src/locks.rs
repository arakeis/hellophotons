//! Une panique dans une commande ne doit pas interdire les commandes suivantes,
//! en particulier l'enregistrement de la session encore ouverte.
//! La garde reste détenue pendant la levée du drapeau d'empoisonnement.
//! Les validations métier (état, génération, instantané) restent nécessaires.
use std::sync::{LockResult, Mutex, MutexGuard, RwLock, RwLockReadGuard, RwLockWriteGuard};

#[track_caller]
fn recover<G>(result: LockResult<G>, clear: impl FnOnce()) -> G {
    match result {
        Ok(guard) => guard,
        Err(poisoned) => {
            let guard = poisoned.into_inner();
            clear();
            crate::diagnostics::lock_recovered();
            guard
        }
    }
}

pub(crate) trait RecoverMutex<T> {
    fn acquire(&self) -> MutexGuard<'_, T>;
}

impl<T> RecoverMutex<T> for Mutex<T> {
    #[track_caller]
    fn acquire(&self) -> MutexGuard<'_, T> {
        recover(self.lock(), || self.clear_poison())
    }
}

pub(crate) trait RecoverRwLock<T> {
    fn read_safe(&self) -> RwLockReadGuard<'_, T>;
    fn write_safe(&self) -> RwLockWriteGuard<'_, T>;
}

impl<T> RecoverRwLock<T> for RwLock<T> {
    #[track_caller]
    fn read_safe(&self) -> RwLockReadGuard<'_, T> {
        recover(self.read(), || self.clear_poison())
    }

    #[track_caller]
    fn write_safe(&self) -> RwLockWriteGuard<'_, T> {
        recover(self.write(), || self.clear_poison())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_recovers_and_clears_the_flag() {
        let lock = RwLock::new(12);
        let failure = std::panic::catch_unwind(|| {
            let _guard = lock.write_safe();
            panic!("test de récupération");
        });
        assert!(failure.is_err() && lock.is_poisoned());
        *lock.write_safe() += 1;
        assert!(!lock.is_poisoned());
        assert_eq!(*lock.read_safe(), 13);
    }
}
