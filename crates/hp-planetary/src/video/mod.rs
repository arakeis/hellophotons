//! Les indices désignent les positions d'origine à partir de zéro.
mod ser;

pub use ser::SerReader;
use serde::Serialize;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Format {
    Mono8,
    Mono16,
    Rggb8,
    Grbg8,
    Bgr8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TimeTable {
    Absent,
    Ordered,
    Partial,
    Invalid,
}

#[derive(Clone, Debug, PartialEq, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Description {
    pub width: u32,
    pub height: u32,
    pub declared: u32,
    pub readable: u32,
    pub format: Format,
    pub endian_flag: u32,
    pub camera: String,
    pub observer: String,
    pub telescope: String,
    // Les ticks SER dépassent la précision entière des nombres JavaScript.
    pub header_utc_ticks: Option<String>,
    pub header_local_ticks: Option<String>,
    pub time_table: TimeTable,
    /// Extrémités incluses, uniquement si tous les temps sont strictement croissants.
    pub frame_utc_bounds: Option<[String; 2]>,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalidHeader")]
    InvalidHeader,
    #[error("unsupportedFormat")]
    UnsupportedFormat,
    #[error("sizeOverflow")]
    SizeOverflow,
    #[error("noUsableFrames")]
    NoUsableFrames,
    #[error("outOfRange")]
    OutOfRange,
    #[error("unreadableFrame")]
    Read(#[from] std::io::Error),
}

pub trait VideoReader {
    fn description(&self) -> &Description;
    fn frame(&mut self, index: u32) -> Result<Frame, Error>;
}

/// Les octets restent dans leur ordre d'origine, y compris pour le mono 16 bits.
#[derive(Debug)]
pub struct Frame {
    pub index: u32,
    pub utc_ticks: Option<u64>,
    pub(super) width: usize,
    pub(super) height: usize,
    pub(super) format: Format,
    pub(super) big_endian: bool,
    pub(super) bytes: Vec<u8>,
}

impl Frame {
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn mono16(&self, swap: bool) -> Option<impl Iterator<Item = u16> + '_> {
        (self.format == Format::Mono16).then(|| {
            self.bytes.as_chunks::<2>().0.iter().map(move |&v| {
                if self.big_endian ^ swap {
                    u16::from_be_bytes(v)
                } else {
                    u16::from_le_bytes(v)
                }
            })
        })
    }
}
