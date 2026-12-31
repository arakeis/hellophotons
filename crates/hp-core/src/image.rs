use thiserror::Error;

/// Erreurs possibles à la création d'une image.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ImageError {
    #[error("taille invalide : {width} × {height} px, {channels} canal(aux)")]
    BadSize {
        width: usize,
        height: usize,
        channels: usize,
    },
    #[error("nombre de valeurs incorrect : {got} reçues, {expected} attendues")]
    BadLength { got: usize, expected: usize },
}

/// Une image du moteur : `channels` plans de `width × height` valeurs `f32`.
///
/// Voir [`crate::scale`] pour les unités et les valeurs hors plage nominale.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    width: usize,
    height: usize,
    channels: usize,
    data: Vec<f32>,
}

impl Image {
    fn sample_count(width: usize, height: usize, channels: usize) -> Result<usize, ImageError> {
        if width == 0 || height == 0 || !(channels == 1 || channels == 3) {
            return Err(ImageError::BadSize {
                width,
                height,
                channels,
            });
        }
        width
            .checked_mul(height)
            .and_then(|n| n.checked_mul(channels))
            .filter(|&n| n <= isize::MAX as usize / size_of::<f32>())
            .ok_or(ImageError::BadSize {
                width,
                height,
                channels,
            })
    }

    /// Crée une image à partir de ses valeurs, rangées plan par plan.
    pub fn from_planes(width: usize, height: usize, channels: usize, data: Vec<f32>) -> Result<Self, ImageError> {
        let expected = Self::sample_count(width, height, channels)?;
        if data.len() != expected {
            return Err(ImageError::BadLength {
                got: data.len(),
                expected,
            });
        }
        Ok(Self {
            width,
            height,
            channels,
            data,
        })
    }

    /// Crée une image noire (toutes les valeurs à 0).
    pub fn black(width: usize, height: usize, channels: usize) -> Result<Self, ImageError> {
        Self::from_planes(
            width,
            height,
            channels,
            vec![0.0; Self::sample_count(width, height, channels)?],
        )
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    /// 1 pour une image monochrome, 3 pour une image couleur (rouge, vert, bleu).
    pub fn channels(&self) -> usize {
        self.channels
    }

    /// Nombre de pixels d'un plan.
    pub fn plane_len(&self) -> usize {
        self.width * self.height
    }

    /// Le plan d'un canal, en lecture.
    pub fn plane(&self, c: usize) -> &[f32] {
        let n = self.plane_len();
        &self.data[c * n..(c + 1) * n]
    }

    /// Le plan d'un canal, en écriture.
    pub fn plane_mut(&mut self, c: usize) -> &mut [f32] {
        let n = self.plane_len();
        &mut self.data[c * n..(c + 1) * n]
    }

    /// Toutes les valeurs, plan par plan.
    pub fn data(&self) -> &[f32] {
        &self.data
    }

    pub fn data_mut(&mut self) -> &mut [f32] {
        &mut self.data
    }

    /// Taille occupée en mémoire par les valeurs, en octets.
    pub fn bytes(&self) -> usize {
        self.data.len() * std::mem::size_of::<f32>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_wrong_length() {
        let err = Image::from_planes(2, 2, 3, vec![0.0; 5]).unwrap_err();
        assert_eq!(err, ImageError::BadLength { got: 5, expected: 12 });
    }

    #[test]
    fn rejects_overflow_before_allocating() {
        assert!(Image::from_planes(usize::MAX, 2, 3, vec![]).is_err());
        assert!(Image::black(usize::MAX, 1, 1).is_err());
    }

    #[test]
    fn rejects_two_channels() {
        assert!(Image::black(2, 2, 2).is_err());
    }

    #[test]
    fn planes_are_separate() {
        let data = (0..12).map(|v| v as f32).collect();
        let img = Image::from_planes(2, 2, 3, data).unwrap();
        assert_eq!(img.plane(0), &[0.0, 1.0, 2.0, 3.0]);
        assert_eq!(img.plane(2), &[8.0, 9.0, 10.0, 11.0]);
        assert_eq!(img.bytes(), 48);
    }
}
