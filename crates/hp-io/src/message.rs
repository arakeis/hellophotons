use crate::{ExportError, OpenError, ReadError, SaveError, TiffError, WriteError, XisfError};
use hp_core::UiMessage;
use std::io;

fn io_read(error: &io::Error, fallback: String) -> UiMessage {
    let code = match error.kind() {
        io::ErrorKind::NotFound => "error.file.notFound",
        io::ErrorKind::PermissionDenied => "error.file.accessDenied",
        _ => "error.file.read",
    };
    UiMessage::new(code, fallback).detail(error)
}

impl From<ReadError> for UiMessage {
    fn from(error: ReadError) -> Self {
        let fallback = error.to_string();
        match error {
            ReadError::Io(error) => io_read(&error, fallback),
            ReadError::NotFits(detail) => Self::new("error.fits.invalid", fallback).detail(detail),
            ReadError::NoImage => Self::new("error.fits.noImage", fallback),
            ReadError::BadShape(shape) => Self::new("error.fits.shape", fallback).detail(format!("{shape:?}")),
        }
    }
}

impl From<XisfError> for UiMessage {
    fn from(error: XisfError) -> Self {
        let fallback = error.to_string();
        match error {
            XisfError::Io(error) => io_read(&error, fallback),
            XisfError::Invalid(detail) => Self::new("error.xisf.invalid", fallback).detail(detail),
            XisfError::NoImage => Self::new("error.xisf.noImage", fallback),
            XisfError::Unsupported(detail) => Self::new("error.xisf.unsupported", fallback).detail(detail),
            XisfError::Checksum(algorithm) => Self::new("error.xisf.checksum", fallback).arg("algorithm", algorithm),
        }
    }
}

impl From<TiffError> for UiMessage {
    fn from(error: TiffError) -> Self {
        let fallback = error.to_string();
        match error {
            TiffError::Io(error) => io_read(&error, fallback),
            TiffError::Invalid(detail) => Self::new("error.tiff.invalid", fallback).detail(detail),
            TiffError::Unsupported(detail) => Self::new("error.tiff.unsupported", fallback).detail(detail),
        }
    }
}

impl From<OpenError> for UiMessage {
    fn from(error: OpenError) -> Self {
        match error {
            OpenError::Fits(error) => error.into(),
            OpenError::Xisf(error) => error.into(),
            OpenError::Tiff(error) => error.into(),
            OpenError::UnknownFormat => Self::new("error.file.openFormat", error.to_string()),
        }
    }
}

impl From<WriteError> for UiMessage {
    fn from(error: WriteError) -> Self {
        let fallback = error.to_string();
        match error {
            WriteError::Io(error) => Self::new("error.file.write", fallback).detail(error),
            WriteError::BadKeyword(key) => Self::new("error.fits.keyword", fallback).arg("keyword", key),
        }
    }
}

impl From<SaveError> for UiMessage {
    fn from(error: SaveError) -> Self {
        let fallback = error.to_string();
        match error {
            SaveError::Fits(error) => error.into(),
            SaveError::Io(error) => Self::new("error.file.write", fallback).detail(error),
            SaveError::UnknownFormat => Self::new("error.file.saveFormat", fallback),
        }
    }
}

impl From<ExportError> for UiMessage {
    fn from(error: ExportError) -> Self {
        let fallback = error.to_string();
        match error {
            ExportError::Save(error) => error.into(),
            ExportError::Io(error) => Self::new("error.file.write", fallback).detail(error),
            ExportError::Jpeg(error) => Self::new("error.export.encoder", fallback)
                .arg("format", "JPEG")
                .detail(error),
            ExportError::Png(error) => Self::new("error.export.encoder", fallback)
                .arg("format", "PNG")
                .detail(error),
            ExportError::Tiff(error) => Self::new("error.export.encoder", fallback)
                .arg("format", "TIFF")
                .detail(error),
            ExportError::TooLarge => Self::new("error.export.jpegSize", fallback),
        }
    }
}
