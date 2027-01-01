use crate::video::{Format, Frame};

/// RVB d'affichage uniquement. Aucune balance des blancs ou normalisation par image.
pub struct Preview {
    pub width: u32,
    pub height: u32,
    pub rgb: Vec<u8>,
}

impl Frame {
    /// Ne dématrice que les positions échantillonnées par cet aperçu.
    pub fn preview(&self, max_side: u32, swap: bool) -> Preview {
        let longest = self.width.max(self.height);
        let side = (max_side.clamp(1, 1600) as usize).min(longest);
        let scale = |n: usize| (n as u64 * side as u64).div_ceil(longest as u64) as usize;
        let sample = |i: usize, n: usize, size: usize| ((2 * i + 1) as u64 * n as u64 / (2 * size) as u64) as usize;
        let (width, height) = (scale(self.width), scale(self.height));
        let mut rgb = Vec::with_capacity(width * height * 3);
        for row in 0..height {
            let y = sample(row, self.height, height);
            for col in 0..width {
                let x = sample(col, self.width, width);
                let pixel = self.rgb_at(x, y, swap);
                rgb.extend_from_slice(&pixel);
            }
        }
        Preview {
            width: width as u32,
            height: height as u32,
            rgb,
        }
    }

    fn rgb_at(&self, x: usize, y: usize, swap: bool) -> [u8; 3] {
        let i = y * self.width + x;
        match self.format {
            Format::Mono8 => [self.bytes[i]; 3],
            Format::Mono16 => [(self.sample16(i, swap) >> 8) as u8; 3],
            Format::Bgr8 => [self.bytes[3 * i + 2], self.bytes[3 * i + 1], self.bytes[3 * i]],
            Format::Rgb16 | Format::Bgr16 => self.rgb16_at(i, swap).map(|v| (v >> 8) as u8),
            Format::Rggb8 | Format::Grbg8 | Format::Rggb16 => self.bayer(x, y, swap),
        }
    }

    /// Recadrage borné, sans dématricer tout le capteur ni changer la phase Bayer.
    pub fn disk_preview(&self, disk: &crate::quality::Disk, swap: bool) -> Preview {
        let span = 2 * disk.preview_half.clamp(1, 512);
        let side = span.min(256);
        let coord = |center: f32, i: usize| {
            (center.round() as i64).saturating_add(((2 * i + 1) * span / (2 * side)) as i64 - (span / 2) as i64)
                as usize
        };
        let mut rgb = Vec::with_capacity(side * side * 3);
        for row in 0..side {
            let y = coord(disk.y, row);
            for col in 0..side {
                let x = coord(disk.x, col);
                let pixel = if x < self.width && y < self.height {
                    self.rgb_at(x, y, swap)
                } else {
                    [0; 3]
                };
                rgb.extend_from_slice(&pixel);
            }
        }
        Preview {
            width: side as u32,
            height: side as u32,
            rgb,
        }
    }

    fn bayer(&self, x: usize, y: usize, swap: bool) -> [u8; 3] {
        let phase = usize::from(self.format == Format::Grbg8);
        let channel = |x: usize, y: usize| ((x ^ phase) & 1) + (y & 1);
        let own = channel(x, y);
        let mut sum = [0u32; 3];
        let mut count = [0u32; 3];
        for row in y.saturating_sub(1)..=(y + 1).min(self.height - 1) {
            for col in x.saturating_sub(1)..=(x + 1).min(self.width - 1) {
                let c = channel(col, row);
                if c != own || (col == x && row == y) {
                    let i = row * self.width + col;
                    sum[c] += if self.format == Format::Rggb16 {
                        u32::from(self.sample16(i, swap))
                    } else {
                        u32::from(self.bytes[i])
                    };
                    count[c] += 1;
                }
            }
        }
        // Pour un Bayer d'au moins 2 × 2, les trois couleurs existent même au bord.
        let shift = if self.format == Format::Rggb16 { 8 } else { 0 };
        std::array::from_fn(|c| (((sum[c] + count[c] / 2) / count[c]) >> shift) as u8)
    }
}
