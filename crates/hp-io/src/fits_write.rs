//! Écriture d'un fichier FITS 32 bits flottants, codée à partir de la norme FITS.

use hp_core::Image;
use std::io::{self, Write};
use thiserror::Error;

/// Taille d'un bloc FITS, imposée par la norme.
const BLOCK: usize = 2880;
/// Taille d'une ligne (« carte ») de l'en-tête.
const CARD: usize = 80;

#[derive(Debug, Error)]
pub enum WriteError {
    #[error("écriture impossible : {0}")]
    Io(#[from] io::Error),
    #[error("mot-clé invalide : {0}")]
    BadKeyword(String),
}

/// Écrit `img` en FITS, valeurs `f32` (BITPIX = -32).
///
/// `extra` : mots-clés supplémentaires, par exemple `("OBJECT", "'M51'")`.
/// La valeur est écrite telle quelle : mettre les chaînes entre apostrophes.
pub fn write_fits<W: Write>(out: &mut W, img: &Image, extra: &[(&str, &str)]) -> Result<(), WriteError> {
    write_fits_with_white(out, img, extra, 1.)
}

/// Écrit les pixels tels quels. Pour les masters en unités de capteur,
/// indiquer la valeur correspondant au blanc dans ces mêmes unités.
pub fn write_fits_with_white<W: Write>(
    out: &mut W,
    img: &Image,
    extra: &[(&str, &str)],
    white: f32,
) -> Result<(), WriteError> {
    if !hp_core::scale::valid_white(white) {
        return Err(WriteError::BadKeyword("HPWHITE".into()));
    }
    // --- 1. L'en-tête ---
    let mut header = String::new();
    push_card(&mut header, "SIMPLE", "T")?;
    push_card(&mut header, "BITPIX", "-32")?;
    let naxis = if img.channels() == 1 { 2 } else { 3 };
    push_card(&mut header, "NAXIS", &naxis.to_string())?;
    push_card(&mut header, "NAXIS1", &img.width().to_string())?;
    push_card(&mut header, "NAXIS2", &img.height().to_string())?;
    if naxis == 3 {
        push_card(&mut header, "NAXIS3", &img.channels().to_string())?;
    }
    push_card(&mut header, "HPWHITE", &format!("{white:E}"))?;
    for (k, v) in extra {
        if *k != "HPWHITE" {
            push_card(&mut header, k, v)?;
        }
    }
    header.push_str(&format!("{:<80}", "END"));
    pad_to_block(&mut header, b' ');
    out.write_all(header.as_bytes())?;

    // --- 2. Les données ---
    // La norme impose l'ordre « gros-boutiste » (octet de poids fort en premier).
    // Notre image est déjà rangée comme FITS l'attend : x varie le plus vite, puis y, puis le canal.
    let mut buf = Vec::with_capacity(1 << 20);
    for chunk in img.data().chunks(1 << 18) {
        buf.clear();
        for v in chunk {
            buf.extend_from_slice(&v.to_be_bytes());
        }
        out.write_all(&buf)?;
    }
    let written = img.bytes() % BLOCK;
    if written != 0 {
        out.write_all(&vec![0u8; BLOCK - written])?;
    }
    Ok(())
}

/// Ajoute une carte `MOTCLE  = valeur` de 80 caractères.
fn push_card(header: &mut String, key: &str, value: &str) -> Result<(), WriteError> {
    let valid = !key.is_empty()
        && key.len() <= 8
        && key
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'-' || b == b'_');
    if !valid || value.len() > 70 || !value.is_ascii() {
        return Err(WriteError::BadKeyword(key.to_string()));
    }
    // Norme : mot-clé sur 8 colonnes, puis « = », puis la valeur cadrée à droite en colonne 30.
    let card = format!("{key:<8}= {value:>20}");
    header.push_str(&format!("{card:<CARD$}"));
    Ok(())
}

fn pad_to_block(s: &mut String, fill: u8) {
    let rest = s.len() % BLOCK;
    if rest != 0 {
        s.push_str(&String::from(fill as char).repeat(BLOCK - rest));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_and_data_are_block_aligned() {
        let img = Image::from_planes(3, 2, 1, vec![0.0, 0.5, 1.0, 0.25, 0.75, 0.125]).unwrap();
        let mut out = Vec::new();
        write_fits(&mut out, &img, &[("OBJECT", "'TEST'")]).unwrap();
        assert_eq!(out.len(), 2 * BLOCK);
        let header = std::str::from_utf8(&out[..BLOCK]).unwrap();
        assert!(header.starts_with("SIMPLE  =                    T"));
        assert!(header.contains("BITPIX  =                  -32"));
        assert!(header.contains("NAXIS1  =                    3"));
        assert!(header.contains("END"));
        // Le deuxième pixel vaut 0,5 : 0x3F000000 en gros-boutiste.
        assert_eq!(&out[BLOCK + 4..BLOCK + 8], &[0x3F, 0x00, 0x00, 0x00]);
    }

    #[test]
    fn rejects_lowercase_keyword() {
        let img = Image::black(1, 1, 1).unwrap();
        assert!(write_fits(&mut Vec::new(), &img, &[("object", "'x'")]).is_err());
    }
}
