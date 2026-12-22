//! Un calcul en cours : progression et annulation.
//!
//! Le calcul tourne dans un fil séparé. L'interface lit la progression et peut demander l'arrêt.
//! Le calcul, lui, appelle régulièrement [`Job::step`] : c'est là qu'il signale où il en est
//! et qu'il apprend qu'on lui demande de s'arrêter.
//!
//! Parallèle PHP : un objet partagé entre le script et une barre de progression, avec un
//! drapeau « stop » que le script vérifie à chaque tour de boucle.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use crate::ProcessError;

/// Fonction appelée à chaque progrès, avec une valeur entre 0 et 1.
pub type ProgressFn = Box<dyn Fn(f32) + Send + Sync>;

/// Suivi d'un calcul. Se partage entre fils (`Arc<Job>`).
#[derive(Clone)]
pub struct Job {
    /// Progression en millièmes (un entier se partage sans verrou).
    permille: Arc<AtomicU32>,
    cancelled: Arc<AtomicBool>,
    on_progress: Option<Arc<ProgressFn>>,
}

impl Default for Job {
    fn default() -> Self {
        Self::new()
    }
}

impl Job {
    /// Un suivi sans personne pour écouter la progression (tests, ligne de commande).
    pub fn new() -> Self {
        Self {
            permille: Arc::new(AtomicU32::new(0)),
            cancelled: Arc::new(AtomicBool::new(false)),
            on_progress: None,
        }
    }

    /// Un suivi qui prévient `f` à chaque progrès d'au moins 1 %.
    pub fn with_progress(f: impl Fn(f32) + Send + Sync + 'static) -> Self {
        Self {
            on_progress: Some(Arc::new(Box::new(f))),
            ..Self::new()
        }
    }

    /// Réserve une portion de la progression à un calcul qui partage l’annulation du parent.
    pub fn segment(&self, start: f32, end: f32) -> Self {
        let parent = self.clone();
        Self {
            permille: Arc::new(AtomicU32::new(0)),
            cancelled: self.cancelled.clone(),
            on_progress: Some(Arc::new(Box::new(move |progress| {
                let _ = parent.step(start + (end - start) * progress);
            }))),
        }
    }

    /// Demande l'arrêt. Le calcul s'arrêtera à son prochain appel de [`Job::step`].
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }

    /// Progression actuelle, entre 0 et 1.
    pub fn progress(&self) -> f32 {
        self.permille.load(Ordering::Relaxed) as f32 / 1000.0
    }

    /// À appeler par le calcul : « j'en suis à `fraction` ». Renvoie une erreur si on a demandé l'arrêt.
    pub fn step(&self, fraction: f32) -> Result<(), ProcessError> {
        if self.is_cancelled() {
            return Err(ProcessError::Cancelled);
        }
        let new = (fraction.clamp(0.0, 1.0) * 1000.0) as u32;
        let old = self.permille.fetch_max(new, Ordering::Relaxed);
        // On ne prévient l'interface qu'à chaque pour-cent gagné, pour ne pas l'inonder.
        if new / 10 > old / 10
            && let Some(f) = &self.on_progress
        {
            f(new as f32 / 1000.0);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn reports_progress_by_percent() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let s = seen.clone();
        let job = Job::with_progress(move |p| s.lock().unwrap().push(p));
        for i in 0..=1000 {
            job.step(i as f32 / 1000.0).unwrap();
        }
        assert_eq!(seen.lock().unwrap().len(), 100);
        assert_eq!(job.progress(), 1.0);
    }

    #[test]
    fn borrowed_segments_share_progress_and_cancellation() {
        let parent = Job::new();
        let first = parent.segment(0., 0.6);
        first.step(1.).unwrap();
        assert_eq!(parent.progress(), 0.6);
        let second = parent.segment(0.6, 1.);
        second.step(0.5).unwrap();
        assert_eq!(parent.progress(), 0.8);
        parent.cancel();
        assert!(matches!(second.step(1.), Err(ProcessError::Cancelled)));
    }

    #[test]
    fn stops_when_cancelled() {
        let job = Job::new();
        job.step(0.2).unwrap();
        job.cancel();
        assert!(matches!(job.step(0.3), Err(ProcessError::Cancelled)));
    }
}
