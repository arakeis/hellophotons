//! Champ résiduel régulier. Un nœud peu fiable conserve la translation globale.
//! Méthode et seuils expérimentaux HelloPhotons : docs/PLAN-PLANETAIRE-V2-P2.md.
use crate::global::{Guide, Patch, Shift};
use crate::quality::{Disk, Error};
use hp_core::Job;
use serde::Serialize;

#[derive(Debug, Serialize, serde::Deserialize)]
pub struct Field {
    pub step: usize,
    pub cols: usize,
    pub nodes: Vec<Option<Shift>>,
}

impl Field {
    pub(crate) fn build(reference: &Guide, image: &Guide, disk: Disk, global: Shift, job: &Job) -> Result<Self, Error> {
        let step = 32;
        let cols = reference.w.div_ceil(step) + 1;
        let rows = reference.h.div_ceil(step) + 1;
        let mut nodes = Vec::with_capacity(rows * cols);
        for j in 0..rows {
            if job.is_cancelled() {
                return Err(Error::Cancelled);
            }
            for i in 0..cols {
                let (x, y) = ((i * step) as i32, (j * step) as i32);
                // En dehors du disque et de ses abords, conserver le fond et les satellites.
                let distance = (x as f32 - disk.x).hypot(y as f32 - disk.y);
                let node = if distance <= disk.radius * 1.35 {
                    Patch {
                        x,
                        y,
                        radius: 20,
                        step: 2,
                    }
                    .track(reference, image, global, 2)
                    .filter(|s| s.confidence >= 0.85 && (s.dx - global.dx).hypot(s.dy - global.dy) <= 1.5)
                } else {
                    None
                };
                nodes.push(node);
            }
        }
        Ok(Self { step, cols, nodes })
    }

    pub(crate) fn at(&self, x: usize, y: usize, g: Shift) -> (f32, f32) {
        let start = y / self.step * self.cols + x / self.step;
        let tx = (x % self.step) as f32 / self.step as f32;
        let ty = (y % self.step) as f32 / self.step as f32;
        let [a, b, c, d] =
            [start, start + 1, start + self.cols, start + self.cols + 1].map(|i| self.nodes[i].unwrap_or(g));
        let mix = |a: f32, b: f32, c: f32, d: f32| (a + (b - a) * tx) * (1. - ty) + (c + (d - c) * tx) * ty;
        (mix(a.dx, b.dx, c.dx, d.dx), mix(a.dy, b.dy, c.dy, d.dy))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fallback_is_continuous_across_cell_boundaries() {
        let global = Shift {
            dx: 2.,
            dy: -4.,
            confidence: 1.,
        };
        let mut field = Field {
            step: 32,
            cols: 3,
            nodes: vec![None; 9],
        };
        field.nodes[4] = Some(Shift {
            dx: 3.,
            dy: -5.,
            confidence: 1.,
        });
        for y in 0..64 {
            for x in 0..64 {
                let t = (1. - (x as f32 - 32.).abs() / 32.) * (1. - (y as f32 - 32.).abs() / 32.);
                assert_eq!(field.at(x, y, global), (2. + t, -4. - t));
            }
        }
    }
}
