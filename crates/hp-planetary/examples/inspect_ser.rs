//! Sonde P1 à exécuter seule sous un outil de mesure de la mémoire résidente.
use hp_planetary::video::{Error, SerReader, VideoReader};
use std::{fs::File, hint::black_box};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args_os().nth(1).ok_or("inspect_ser <capture.ser>")?;
    let mut reader = SerReader::open(File::open(path)?)?;
    let count = reader.description().readable;
    println!("{}", serde_json::to_string(reader.description())?);
    for index in [0, count / 2, count - 1]
        .into_iter()
        .chain((1..=40).map(|i| (337 * i) % count))
    {
        let frame = reader.frame(index)?;
        assert_eq!(frame.index, index);
        black_box(frame.preview(1280, false));
        println!("{index} {} {}", frame.utc_ticks.unwrap_or_default(), frame.bytes()[0]);
    }
    assert!(matches!(reader.frame(count), Err(Error::OutOfRange)));
    Ok(())
}
