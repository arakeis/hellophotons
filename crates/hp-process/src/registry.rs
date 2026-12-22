//! Le registre : quel traitement fait quelle étape.
//!
//! Parallèle PHP : un conteneur de services, où l'on demande « le service de l'étape 7 ».

use std::collections::BTreeMap;
use std::sync::Arc;

use hp_core::Process;

use crate::boost::Boost;
use crate::color::Color;
use crate::crop::Crop;
use crate::deconvolution::Deconvolution;
use crate::denoise::Denoise;

use crate::ghs::Ghs;
use crate::gradient::Gradient;

/// Les traitements disponibles, rangés par numéro d'étape.
#[derive(Clone)]
pub struct Registry {
    by_step: BTreeMap<u8, Arc<dyn Process>>,
}

impl Default for Registry {
    fn default() -> Self {
        Self::new()
    }
}

impl Registry {
    /// Le registre de l'appli, avec tous les traitements déjà codés.
    pub fn new() -> Self {
        let mut r = Self::empty();
        r.register(2, Arc::new(Crop::default()));
        r.register(crate::steps::DUST.number, Arc::new(crate::dust::Dust));
        r.register(3, Arc::new(Gradient));
        r.register(4, Arc::new(Color));
        r.register(5, Arc::new(Deconvolution));

        r.register(6, Arc::new(Denoise));
        r.register(7, Arc::new(Ghs));
        r.register(9, Arc::new(Boost));
        r
    }

    /// Un registre vide (tests).
    pub fn empty() -> Self {
        Self {
            by_step: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, step: u8, p: Arc<dyn Process>) {
        self.by_step.insert(step, p);
    }

    /// Le traitement de l'étape `step`, s'il est déjà codé.
    pub fn for_step(&self, step: u8) -> Option<Arc<dyn Process>> {
        self.by_step.get(&step).cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_seven_is_ready() {
        let r = Registry::new();
        assert_eq!(r.for_step(7).unwrap().id(), "stretch.ghs");
        assert_eq!(r.for_step(3).unwrap().id(), "gradient.integre");
        assert_eq!(r.for_step(4).unwrap().id(), "color.balance");
    }
}
