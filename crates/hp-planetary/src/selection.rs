use crate::quality::{Analysis, Error, Measurement};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Selection {
    pub percent: u8,
    #[serde(default)]
    pub exclude: Vec<u32>,
    #[serde(default)]
    pub include: Vec<u32>,
}

impl Selection {
    /// La fraction s'applique aux images techniquement utilisables. Les ajouts
    /// sont explicites, les exclusions ne sont pas remplacées silencieusement.
    pub fn resolve<'a>(&self, analysis: &'a Analysis) -> Result<Vec<&'a Measurement>, Error> {
        if !(1..=100).contains(&self.percent) {
            return Err(Error::Selection);
        }
        let exclude: BTreeSet<_> = self.exclude.iter().copied().collect();
        let mut include: BTreeSet<_> = self.include.iter().copied().collect();
        if !exclude.is_disjoint(&include)
            || exclude.len() != self.exclude.len()
            || include.len() != self.include.len()
            || exclude.iter().any(|&i| i >= analysis.count)
        {
            return Err(Error::Selection);
        }
        let n = (analysis.ranked.len() * self.percent as usize).div_ceil(100);
        let mut selected = Vec::new();
        for (rank, m) in analysis.ranked.iter().enumerate() {
            let forced = include.remove(&m.index);
            if (rank < n || forced) && !exclude.contains(&m.index) {
                selected.push(m);
            }
        }
        if !include.is_empty() {
            return Err(Error::Selection);
        }
        if selected.is_empty() {
            return Err(Error::Empty);
        }
        Ok(selected)
    }
}
