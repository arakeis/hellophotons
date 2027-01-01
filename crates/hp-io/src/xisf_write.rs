//! Écriture d'un fichier XISF monolithique, codée à partir de la norme publique XISF 1.0.
//!
//! On écrit des flottants 32 bits sans écrêtage, rangés par plans (tout le rouge, puis le vert…),
//! ce qui est exactement la forme de l'image dans le moteur.

use crate::xisf_codec::{self, Codec};
use crate::xisf_read::SIGNATURE;
use hp_core::Image;
use std::io::{self, Write};
use std::time::{SystemTime, UNIX_EPOCH};

/// Les blocs de données commencent à une position multiple de 4 096 octets
/// (facultatif dans la norme, mais plus rapide à lire sur disque).
const ALIGN: usize = 4096;

/// Options d'écriture.
#[derive(Debug, Clone, Copy, Default)]
pub struct XisfOptions {
    /// `None` : données non compressées (le plus rapide, et lisible partout).
    pub compression: Option<Codec>,
    /// Brassage des octets avant compression (meilleure compression des flottants).
    pub shuffle: bool,
}

/// Écrit `img` en XISF.
///
/// `keywords` : mots-clés FITS à conserver (`("OBJECT", "M51")`). Les chaînes sont écrites
/// entre apostrophes, comme dans un FITS ; les nombres et `T`/`F` tels quels.
pub fn write_xisf<W: Write>(
    out: &mut W,
    img: &Image,
    keywords: &[(String, String)],
    options: XisfOptions,
) -> io::Result<()> {
    // --- 1. Les données, en octets petit-boutistes ---
    let mut raw = Vec::with_capacity(img.bytes());
    for v in img.data() {
        raw.extend_from_slice(&v.to_le_bytes());
    }
    let (block, compression) = match options.compression {
        Some(codec) => {
            let (packed, c) = xisf_codec::compress_block(codec, &raw, options.shuffle.then_some(4));
            // Norme : si la compression ne réduit pas la taille, on écrit les données sans compression.
            if packed.len() < raw.len() {
                (packed, Some(c.to_attr()))
            } else {
                (raw, None)
            }
        }
        None => (raw, None),
    };

    // --- 2. L'en-tête XML ---
    // La position des données est écrite dans l'en-tête, mais dépend de sa longueur :
    // on recommence tant que la position annoncée ne suffit pas (2 tours au plus en pratique).
    let mut pos = ALIGN;
    let xml = loop {
        let xml = header_xml(img, keywords, pos, block.len(), compression.as_deref());
        let needed = align(16 + xml.len());
        if needed <= pos {
            break xml;
        }
        pos = needed;
    };

    // --- 3. Le fichier : signature, longueur, réservé, en-tête, remplissage, données ---
    out.write_all(SIGNATURE)?;
    out.write_all(&(xml.len() as u32).to_le_bytes())?;
    out.write_all(&[0u8; 4])?;
    out.write_all(xml.as_bytes())?;
    out.write_all(&vec![0u8; pos - 16 - xml.len()])?;
    out.write_all(&block)?;
    Ok(())
}

fn align(n: usize) -> usize {
    n.div_ceil(ALIGN) * ALIGN
}

fn header_xml(
    img: &Image,
    keywords: &[(String, String)],
    pos: usize,
    size: usize,
    compression: Option<&str>,
) -> String {
    let color = if img.channels() == 1 { "Gray" } else { "RGB" };
    let mut x = String::new();
    x.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    x.push_str(
        "<xisf version=\"1.0\" xmlns=\"http://www.pixinsight.com/xisf\" \
         xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" \
         xsi:schemaLocation=\"http://www.pixinsight.com/xisf http://pixinsight.com/xisf/xisf-1.0.xsd\">\n",
    );
    x.push_str(&format!(
        "<Image geometry=\"{}:{}:{}\" sampleFormat=\"Float32\" bounds=\"0:1\" colorSpace=\"{color}\" \
         location=\"attachment:{pos}:{size}\"",
        img.width(),
        img.height(),
        img.channels()
    ));
    if let Some(c) = compression {
        x.push_str(&format!(" compression=\"{c}\""));
    }
    x.push_str(">\n");
    for (name, value) in keywords {
        x.push_str(&format!(
            "<FITSKeyword name=\"{}\" value=\"{}\" comment=\"\"/>\n",
            escape(name),
            escape(&fits_value(value))
        ));
    }
    x.push_str("</Image>\n<Metadata>\n");
    x.push_str(&format!(
        "<Property id=\"XISF:CreationTime\" type=\"TimePoint\" value=\"{}\"/>\n",
        iso_now()
    ));
    x.push_str("<Property id=\"XISF:CreatorApplication\" type=\"String\">");
    // Norme : le nom et la version de l'application.
    x.push_str(concat!("HelloPhotons ", env!("CARGO_PKG_VERSION")));
    x.push_str("</Property>\n");
    x.push_str("</Metadata>\n</xisf>\n");
    x
}

/// Une valeur FITS : les nombres et les booléens tels quels, le reste entre apostrophes.
pub(crate) fn fits_value(v: &str) -> String {
    let v = v.trim();
    if v.is_empty() || v.parse::<f64>().is_ok() || v == "T" || v == "F" {
        v.to_string()
    } else {
        format!("'{}'", v.replace('\'', "''"))
    }
}

/// Protège les caractères spéciaux du XML.
fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// L'heure actuelle au format ISO 8601 (`2026-12-17T08:30:00Z`).
fn iso_now() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    iso_from_unix(secs)
}

/// Conversion d'un nombre de secondes depuis 1970 en date du calendrier grégorien.
/// Algorithme « jours depuis l'époque → date civile » publié par Howard Hinnant (domaine public).
fn iso_from_unix(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rest = secs % 86_400;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        rest / 60 % 60,
        rest % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::read_xisf_bytes;

    fn sample(c: usize) -> Image {
        let data: Vec<f32> = (0..6 * 4 * c).map(|i| i as f32 / (6 * 4 * c) as f32).collect();
        Image::from_planes(6, 4, c, data).unwrap()
    }

    #[test]
    fn roundtrip_plain_mono_and_color() {
        for c in [1, 3] {
            let img = sample(c);
            let kw = vec![
                ("OBJECT".to_string(), "M51".to_string()),
                ("EXPTIME".into(), "180".into()),
            ];
            let mut bytes = Vec::new();
            write_xisf(&mut bytes, &img, &kw, XisfOptions::default()).unwrap();
            assert_eq!(&bytes[..8], b"XISF0100");
            assert_eq!(bytes.len(), ALIGN + img.bytes(), "données alignées sur 4 096 octets");
            let f = read_xisf_bytes(&bytes).unwrap();
            assert_eq!(f.image, img);
            assert_eq!(f.header, kw);
            assert!(
                f.properties
                    .iter()
                    .any(|(k, v)| k == "XISF:CreatorApplication" && v.starts_with("HelloPhotons "))
            );
        }
    }

    #[test]
    fn roundtrip_compressed() {
        let img = sample(3);
        for codec in [Codec::Zlib, Codec::Lz4, Codec::Zstd] {
            for shuffle in [false, true] {
                let mut bytes = Vec::new();
                let opts = XisfOptions {
                    compression: Some(codec),
                    shuffle,
                };
                write_xisf(&mut bytes, &img, &[], opts).unwrap();
                assert_eq!(read_xisf_bytes(&bytes).unwrap().image, img, "{codec:?} {shuffle}");
            }
        }
    }

    #[test]
    fn special_characters_are_escaped() {
        let kw = vec![("OBSERVER".to_string(), "Arnaud & <co> l'ami".to_string())];
        let mut bytes = Vec::new();
        write_xisf(&mut bytes, &sample(1), &kw, XisfOptions::default()).unwrap();
        assert_eq!(read_xisf_bytes(&bytes).unwrap().header, kw);
    }

    #[test]
    fn dates() {
        assert_eq!(iso_from_unix(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso_from_unix(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(iso_from_unix(1_797_500_000), "2026-12-17T09:33:20Z");
    }
}
