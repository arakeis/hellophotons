//! Copie de partage. Le cadre est celui de la synthèse, avant le zoom de consultation.
use super::{Disk, FAILED, Image, Job};
use std::io::Cursor;

const LIMIT: usize = 2_000_000;

pub(super) fn encode(image: &Image, disk: Option<Disk>, job: &Job) -> Result<Vec<u8>, String> {
    let (left, top, width, height) = match disk {
        Some(d) => {
            let r = d.preview_half;
            (
                d.x.round() as isize - r as isize,
                d.y.round() as isize - r as isize,
                2 * r,
                2 * r,
            )
        }
        None => (0, 0, image.width(), image.height()),
    };
    let channels = image.channels();
    let mut scale = 1.0;
    loop {
        let w = ((width as f64 * scale).round() as usize).max(1);
        let h = ((height as f64 * scale).round() as usize).max(1);
        let mut pixels = Vec::with_capacity(w * h * channels);
        // Intégrer la surface couverte par chaque pixel. Toujours repartir de la
        // finition flottante pour éviter d'accumuler les erreurs de réduction.
        let dx = width as f64 / w as f64;
        let dy = height as f64 / h as f64;
        for y in 0..h {
            if job.is_cancelled() {
                return Err("cancelled".into());
            }
            let y0 = y as f64 * dy;
            let y1 = (y + 1) as f64 * dy;
            for x in 0..w {
                let x0 = x as f64 * dx;
                let x1 = (x + 1) as f64 * dx;
                let mut sums = [0.; 3];
                for j in y0 as usize..y1.ceil() as usize {
                    let row = (top + j as isize) as usize;
                    if row >= image.height() {
                        continue;
                    }
                    let wy = y1.min((j + 1) as f64) - y0.max(j as f64);
                    for i in x0 as usize..x1.ceil() as usize {
                        let col = (left + i as isize) as usize;
                        if col >= image.width() {
                            continue;
                        }
                        let weight = wy * (x1.min((i + 1) as f64) - x0.max(i as f64));
                        for (c, sum) in sums.iter_mut().enumerate().take(channels) {
                            let value = image.plane(c)[row * image.width() + col];
                            if value.is_finite() {
                                *sum += f64::from(value.clamp(0., 1.)) * weight
                            }
                        }
                    }
                }
                pixels.extend(sums[..channels].iter().map(|s| (255. * s / (dx * dy)).round() as u8));
            }
        }
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, w as u32, h as u32);
        encoder.set_color(if channels == 1 {
            png::ColorType::Grayscale
        } else {
            png::ColorType::Rgb
        });
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Balanced);
        let mut writer = encoder.write_header().map_err(|_| FAILED)?;
        writer.write_image_data(&pixels).map_err(|_| FAILED)?;
        writer.finish().map_err(|_| FAILED)?;
        if bytes.len() < LIMIT {
            return Ok(bytes);
        }
        scale *= (0.97 * LIMIT as f64 / bytes.len() as f64).sqrt().min(0.95);
    }
}

pub(super) fn verify(bytes: &[u8]) -> Result<(u32, u32), String> {
    if bytes.len() >= LIMIT {
        return Err(FAILED.into());
    }
    let mut reader = png::Decoder::new(Cursor::new(bytes)).read_info().map_err(|_| FAILED)?;
    let mut out = vec![0; reader.output_buffer_size().ok_or(FAILED)?];
    let frame = reader.next_frame(&mut out).map_err(|_| FAILED)?;
    Ok((frame.width, frame.height))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn social_png_preserves_crop_and_pads_outside_the_sensor() {
        let image = Image::from_planes(3, 2, 1, vec![1., 0.5, 0., 0.25, 0., 1.]).unwrap();
        let disk = Disk {
            x: 0.,
            y: 1.,
            radius: 1.,
            preview_half: 1,
        };
        let data = encode(&image, Some(disk), &Job::new()).unwrap();
        assert_eq!(verify(&data).unwrap(), (2, 2));
        let mut reader = png::Decoder::new(Cursor::new(data)).read_info().unwrap();
        let mut pixels = [0; 4];
        reader.next_frame(&mut pixels).unwrap();
        assert_eq!(pixels, [0, 255, 0, 64]);
    }
    #[test]
    fn social_png_only_shrinks_when_necessary() {
        let mut seed = 42u32;
        let noise = (0..1400 * 900 * 3)
            .map(|_| {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                (seed >> 24) as f32 / 255.
            })
            .collect();
        let image = Image::from_planes(1400, 900, 3, noise).unwrap();
        let data = encode(&image, None, &Job::new()).unwrap();
        let (w, h) = verify(&data).unwrap();
        assert!(data.len() < 2_000_000 && w < 1400 && (w as f64 / h as f64 - 14. / 9.).abs() < 0.003);
        let image = Image::from_planes(1400, 900, 3, vec![0.5; 1400 * 900 * 3]).unwrap();
        let data = encode(&image, None, &Job::new()).unwrap();
        assert_eq!(verify(&data).unwrap(), (1400, 900));
        assert!(verify(&vec![0; LIMIT]).is_err());
    }
}
