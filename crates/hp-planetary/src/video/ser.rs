//! SER v3. L'en-tête et les horodatages sont toujours en petit-boutiste.
use super::{Description, Error, Format, Frame, TimeTable, VideoReader};
use std::io::{Read, Seek, SeekFrom};

const HEADER: u64 = 178;
const MAX_FRAME: u64 = 64 * 1024 * 1024;
const LAST_TICK: u64 = 3_155_378_975_999_999_999;

pub struct SerReader<R> {
    stream: R,
    description: Description,
    stride: u64,
    trailer: u64,
}

fn field(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).trim().to_owned()
}

fn ticks(bytes: &[u8]) -> u64 {
    u64::from_le_bytes(bytes.try_into().expect("champ de 8 octets"))
}

fn validate_times(stream: &mut impl Read, mut count: u32) -> Result<Option<[String; 2]>, Error> {
    let mut buffer = [0; 8192];
    let mut first = 0;
    let mut previous = 0;
    while count > 0 {
        let n = count.min(1024);
        let chunk = &mut buffer[..n as usize * 8];
        stream.read_exact(chunk)?;
        for stamp in chunk.as_chunks::<8>().0 {
            let time = ticks(stamp);
            if time <= previous || time > LAST_TICK {
                return Ok(None);
            }
            if previous == 0 {
                first = time;
            }
            previous = time;
        }
        count -= n;
    }
    Ok(Some([first.to_string(), previous.to_string()]))
}

impl<R: Read + Seek> SerReader<R> {
    pub fn open(mut stream: R) -> Result<Self, Error> {
        let len = stream.seek(SeekFrom::End(0))?;
        if len < HEADER {
            return Err(Error::InvalidHeader);
        }
        stream.rewind()?;
        let mut bytes = [0; HEADER as usize];
        stream.read_exact(&mut bytes)?;
        if &bytes[..14] != b"LUCAM-RECORDER" {
            return Err(Error::InvalidHeader);
        }
        let number = |pos: usize| u32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap());
        let date = |pos: usize| {
            let value = ticks(&bytes[pos..pos + 8]);
            (1..=LAST_TICK).contains(&value).then(|| value.to_string())
        };
        let (width, height, declared) = (number(26), number(30), number(38));
        let endian_flag = number(22);
        let (format, pixel_size) = match (number(18), number(34)) {
            (0, 8) => (Format::Mono8, 1),
            (0, 16) if endian_flag <= 1 => (Format::Mono16, 2),
            (8, 8) => (Format::Rggb8, 1),
            (8, 16) if endian_flag <= 1 => (Format::Rggb16, 2),
            (9, 8) => (Format::Grbg8, 1),
            (100, 16) if endian_flag <= 1 => (Format::Rgb16, 6),
            (101, 8) => (Format::Bgr8, 3),
            (101, 16) if endian_flag <= 1 => (Format::Bgr16, 6),
            _ => return Err(Error::UnsupportedFormat),
        };
        if width == 0 || height == 0 || (format.is_bayer() && width.min(height) < 2) {
            return Err(Error::InvalidHeader);
        }
        let stride = (u64::from(width) * u64::from(height))
            .checked_mul(pixel_size)
            .filter(|&n| n <= MAX_FRAME)
            .ok_or(Error::SizeOverflow)?;
        // La borne de stride et le compteur u32 garantissent des positions représentables en u64.
        let trailer = HEADER + u64::from(declared) * stride;
        let readable = ((len - HEADER) / stride).min(u64::from(declared)) as u32;
        if readable == 0 {
            return Err(Error::NoUsableFrames);
        }
        let expected = 8 * u64::from(declared);
        let (time_table, frame_utc_bounds) = match len.checked_sub(trailer) {
            None | Some(0) => (TimeTable::Absent, None),
            Some(n) if n < expected => (TimeTable::Partial, None),
            Some(n) if n == expected => {
                stream.seek(SeekFrom::Start(trailer))?;
                match validate_times(&mut stream, declared)? {
                    Some(bounds) => (TimeTable::Ordered, Some(bounds)),
                    None => (TimeTable::Invalid, None),
                }
            }
            Some(_) => return Err(Error::InvalidHeader),
        };
        let description = Description {
            width,
            height,
            declared,
            readable,
            format,
            endian_flag,
            time_table,
            frame_utc_bounds,
            observer: field(&bytes[42..82]),
            camera: field(&bytes[82..122]),
            telescope: field(&bytes[122..162]),
            header_local_ticks: date(162),
            header_utc_ticks: date(170),
        };
        Ok(Self {
            stream,
            description,
            stride,
            trailer,
        })
    }
    /// Lecture de la table seule pour la provenance de l’empilement.
    pub fn utc_at(&mut self, index: u32) -> Result<Option<u64>, Error> {
        if index >= self.description.readable {
            return Err(Error::OutOfRange);
        }
        Ok(if self.description.time_table == TimeTable::Ordered {
            self.stream.seek(SeekFrom::Start(self.trailer + 8 * u64::from(index)))?;
            let mut raw = [0; 8];
            self.stream.read_exact(&mut raw)?;
            Some(ticks(&raw))
        } else {
            None
        })
    }
}

impl<R: Read + Seek> VideoReader for SerReader<R> {
    fn description(&self) -> &Description {
        &self.description
    }

    fn frame(&mut self, index: u32) -> Result<Frame, Error> {
        let d = &self.description;
        if index >= d.readable {
            return Err(Error::OutOfRange);
        }
        self.stream
            .seek(SeekFrom::Start(HEADER + u64::from(index) * self.stride))?;
        let mut bytes = vec![0; self.stride as usize];
        self.stream.read_exact(&mut bytes)?;
        let utc_ticks = self.utc_at(index)?;
        let d = &self.description;
        Ok(Frame {
            index,
            utc_ticks,
            width: d.width as usize,
            height: d.height as usize,
            format: d.format,
            big_endian: d.endian_flag == 1,
            bytes,
        })
    }
}
