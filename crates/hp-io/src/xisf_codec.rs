//! Compression des blocs de données XISF, codée à partir de la norme XISF 1.0.
//!
//! Un bloc peut être compressé avec trois algorithmes publics : zlib, LZ4 et Zstandard.
//! Avant la compression, on peut « brasser » les octets (byte shuffling) :
//! on range ensemble tous les premiers octets des nombres, puis tous les deuxièmes, etc.
//! Les octets de poids fort se ressemblent beaucoup d'un pixel à l'autre : regroupés,
//! ils se compressent bien mieux.

use std::io::{Read, Write};

/// Un algorithme de compression de la norme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Codec {
    Zlib,
    Lz4,
    /// LZ4 « haute compression » : même format de données que LZ4, seul le compresseur change.
    Lz4Hc,
    Zstd,
}

impl Codec {
    pub fn name(self) -> &'static str {
        match self {
            Codec::Zlib => "zlib",
            Codec::Lz4 => "lz4",
            Codec::Lz4Hc => "lz4hc",
            Codec::Zstd => "zstd",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "zlib" => Some(Codec::Zlib),
            "lz4" => Some(Codec::Lz4),
            "lz4hc" => Some(Codec::Lz4Hc),
            "zstd" => Some(Codec::Zstd),
            _ => None,
        }
    }
}

/// Le contenu de l'attribut `compression="codec[+sh]:taille[:taille-élément]"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Compression {
    pub codec: Codec,
    /// Taille du bloc une fois décompressé, en octets.
    pub uncompressed: usize,
    /// Taille d'un élément brassé (4 pour un `f32`), ou `None` sans brassage.
    pub shuffle: Option<usize>,
}

impl Compression {
    pub fn parse(attr: &str) -> Result<Self, String> {
        let mut parts = attr.split(':');
        let name = parts.next().unwrap_or_default();
        let (codec_name, shuffled) = match name.strip_suffix("+sh") {
            Some(n) => (n, true),
            None => (name, false),
        };
        let codec = Codec::from_name(codec_name).ok_or_else(|| format!("compression inconnue : {codec_name}"))?;
        let uncompressed = parts
            .next()
            .and_then(|v| v.parse().ok())
            .ok_or_else(|| format!("attribut compression invalide : {attr}"))?;
        let shuffle = if shuffled {
            let size: usize = parts
                .next()
                .and_then(|v| v.parse().ok())
                .ok_or_else(|| format!("taille d'élément manquante : {attr}"))?;
            Some(size.max(1))
        } else {
            None
        };
        Ok(Self {
            codec,
            uncompressed,
            shuffle,
        })
    }

    pub fn to_attr(self) -> String {
        match self.shuffle {
            Some(n) => format!("{}+sh:{}:{}", self.codec.name(), self.uncompressed, n),
            None => format!("{}:{}", self.codec.name(), self.uncompressed),
        }
    }
}

/// Brasse les octets : pour des éléments de `size` octets, tous les octets n° 0, puis tous les n° 1…
/// Les octets en trop à la fin (si la taille n'est pas un multiple) restent à leur place.
pub fn shuffle(data: &[u8], size: usize) -> Vec<u8> {
    let n = data.len() / size;
    let mut out = vec![0u8; data.len()];
    for j in 0..size {
        let dst = &mut out[j * n..(j + 1) * n];
        for (i, d) in dst.iter_mut().enumerate() {
            *d = data[i * size + j];
        }
    }
    out[n * size..].copy_from_slice(&data[n * size..]);
    out
}

/// L'opération inverse de [`shuffle`].
pub fn unshuffle(data: &[u8], size: usize) -> Vec<u8> {
    let n = data.len() / size;
    let mut out = vec![0u8; data.len()];
    for j in 0..size {
        let src = &data[j * n..(j + 1) * n];
        for (i, s) in src.iter().enumerate() {
            out[i * size + j] = *s;
        }
    }
    out[n * size..].copy_from_slice(&data[n * size..]);
    out
}

/// Décompresse un sous-bloc vers `expected` octets.
fn inflate(codec: Codec, data: &[u8], expected: usize) -> Result<Vec<u8>, String> {
    // Norme (révision 2) : un sous-bloc dont la taille compressée égale la taille d'origine est stocké
    // tel quel. Des fichiers plus anciens ont pu compresser quand même : on essaie d'abord de décompresser,
    // et on garde les octets tels quels si cela échoue.
    if data.len() == expected {
        return Ok(match decode(codec, data, expected) {
            Ok(out) if out.len() == expected => out,
            _ => data.to_vec(),
        });
    }
    let out = decode(codec, data, expected)?;
    if out.len() != expected {
        return Err(format!(
            "bloc décompressé de taille inattendue ({} octets au lieu de {expected})",
            out.len()
        ));
    }
    Ok(out)
}

/// Le décompresseur de chaque algorithme.
fn decode(codec: Codec, data: &[u8], expected: usize) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(expected);
    match codec {
        Codec::Zlib => {
            flate2::read::ZlibDecoder::new(data)
                .read_to_end(&mut out)
                .map_err(|e| format!("zlib : {e}"))?;
        }
        Codec::Lz4 | Codec::Lz4Hc => {
            out = lz4_flex::decompress(data, expected).map_err(|e| format!("lz4 : {e}"))?;
        }
        Codec::Zstd => {
            let mut dec = ruzstd::decoding::StreamingDecoder::new(data).map_err(|e| format!("zstd : {e}"))?;
            dec.read_to_end(&mut out).map_err(|e| format!("zstd : {e}"))?;
        }
    }
    Ok(out)
}

/// Décompresse un bloc entier. `subblocks` : les paires (taille compressée, taille d'origine)
/// quand le bloc a été découpé (gros blocs) ; vide sinon.
pub fn decompress(c: Compression, data: &[u8], subblocks: &[(usize, usize)]) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(c.uncompressed);
    if subblocks.is_empty() {
        out = inflate(c.codec, data, c.uncompressed)?;
    } else {
        let mut pos = 0;
        for &(cs, us) in subblocks {
            let part = data.get(pos..pos + cs).ok_or("sous-bloc hors du bloc")?;
            out.extend_from_slice(&inflate(c.codec, part, us)?);
            pos += cs;
        }
    }
    if out.len() != c.uncompressed {
        return Err("taille décompressée différente de celle annoncée".into());
    }
    Ok(match c.shuffle {
        Some(size) if size > 1 => unshuffle(&out, size),
        _ => out,
    })
}

/// Compresse un bloc : (octets compressés, description pour l'en-tête).
pub fn compress_block(codec: Codec, data: &[u8], item_size: Option<usize>) -> (Vec<u8>, Compression) {
    let shuffled;
    let src = match item_size {
        Some(size) if size > 1 => {
            shuffled = shuffle(data, size);
            &shuffled[..]
        }
        _ => data,
    };
    let packed = match codec {
        Codec::Zlib => {
            let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
            enc.write_all(src).expect("écriture en mémoire");
            enc.finish().expect("écriture en mémoire")
        }
        Codec::Lz4 | Codec::Lz4Hc => lz4_flex::compress(src),
        Codec::Zstd => ruzstd::encoding::compress_to_vec(src, ruzstd::encoding::CompressionLevel::Fastest),
    };
    let desc = Compression {
        codec,
        uncompressed: data.len(),
        shuffle: item_size.filter(|&s| s > 1),
    };
    (packed, desc)
}

/// Décode du texte en base 64 (blocs « inline » ou « embedded »). Les espaces sont ignorés.
pub fn base64_decode(text: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for b in text.bytes() {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            b if b.is_ascii_whitespace() => continue,
            _ => return Err("base 64 invalide".into()),
        };
        acc = (acc << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Ok(out)
}

/// Décode du texte en hexadécimal (autre encodage permis par la norme).
pub fn hex_decode(text: &str) -> Result<Vec<u8>, String> {
    let digits: Vec<u8> = text.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    digits
        .chunks(2)
        .map(|p| {
            std::str::from_utf8(p)
                .ok()
                .and_then(|s| u8::from_str_radix(s, 16).ok())
                .ok_or_else(|| "hexadécimal invalide".to_string())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shuffle_roundtrip_with_tail() {
        let data: Vec<u8> = (0..23).collect();
        let s = shuffle(&data, 4);
        assert_eq!(&s[..5], &[0, 4, 8, 12, 16]);
        assert_eq!(unshuffle(&s, 4), data);
    }

    #[test]
    fn every_codec_roundtrips() {
        let data: Vec<u8> = (0..10_000u32).flat_map(|i| ((i % 300) as f32).to_le_bytes()).collect();
        for codec in [Codec::Zlib, Codec::Lz4, Codec::Lz4Hc, Codec::Zstd] {
            for item in [None, Some(4)] {
                let (packed, c) = compress_block(codec, &data, item);
                assert!(packed.len() < data.len(), "{codec:?} compresse");
                let back = Compression::parse(&c.to_attr()).unwrap();
                assert_eq!(back, c);
                assert_eq!(decompress(back, &packed, &[]).unwrap(), data);
            }
        }
    }

    #[test]
    fn parses_attributes() {
        let c = Compression::parse("zstd+sh:1000:4").unwrap();
        assert_eq!((c.codec, c.uncompressed, c.shuffle), (Codec::Zstd, 1000, Some(4)));
        assert!(Compression::parse("bzip2:10").is_err());
    }

    #[test]
    fn decodes_text() {
        assert_eq!(base64_decode("SGVs\nbG8=").unwrap(), b"Hello");
        assert_eq!(hex_decode("48 65").unwrap(), b"He");
    }
}
