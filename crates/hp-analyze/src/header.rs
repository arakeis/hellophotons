//! Lire l'en-tête du fichier : objet, capteur, filtre, pose, focale, taille des pixels.
//!
//! Un FITS range ces informations dans des **mots-clés** (`OBJECT = 'M51'`), un XISF dans des
//! **propriétés** (`Observation:Object:Name`). On lit les deux et on garde la première valeur trouvée.
//! Parallèle PHP : `$header['OBJECT'] ?? $props['Observation:Object:Name'] ?? null`.

use serde::{Deserialize, Serialize};

/// Les informations utiles trouvées dans l'en-tête. Tout est facultatif.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeaderInfo {
    pub object: Option<String>,
    pub camera: Option<String>,
    pub telescope: Option<String>,
    pub date_obs: Option<String>,
    pub filter: Option<String>,
    /// Pose d'une image, en secondes.
    pub exposure_s: Option<f64>,
    /// Nombre d'images empilées.
    pub frames: Option<u32>,
    /// Pose totale (temps d'intégration), en secondes.
    pub total_s: Option<f64>,
    /// Focale, en millimètres.
    pub focal_mm: Option<f64>,
    /// Taille d'un pixel, en micromètres (binning compris).
    pub pixel_um: Option<f64>,
    /// Motif de la matrice de Bayer (RGGB…) : présent sur une image couleur pas encore dématricée.
    pub bayer: Option<String>,
}

impl HeaderInfo {
    pub fn read(header: &[(String, String)], properties: &[(String, String)]) -> Self {
        let key = |names: &[&str]| -> Option<String> {
            names.iter().find_map(|n| {
                header
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case(n))
                    .map(|(_, v)| clean(v))
                    .filter(|v| !v.is_empty())
            })
        };
        let prop = |id: &str| -> Option<String> {
            properties
                .iter()
                .find(|(k, _)| k == id)
                .map(|(_, v)| clean(v))
                .filter(|v| !v.is_empty())
        };
        let num = |s: Option<String>| {
            s.and_then(|v| v.replace(',', ".").parse::<f64>().ok())
                .filter(|v| v.is_finite() && *v > 0.0)
        };

        let exposure_s = num(key(&["EXPTIME", "EXPOSURE"]).or_else(|| prop("Instrument:ExposureTime")));
        let frames = num(key(&["STACKCNT", "NCOMBINE", "NFRAMES"])).map(|v| v.round() as u32);
        let total_s = num(key(&["LIVETIME"])).or(match (exposure_s, frames) {
            (Some(e), Some(n)) if n > 1 => Some(e * n as f64),
            _ => None,
        });
        // La focale XISF est en mètres, celle du FITS en millimètres.
        let focal_mm =
            num(key(&["FOCALLEN"])).or_else(|| num(prop("Instrument:Telescope:FocalLength")).map(|m| m * 1000.0));
        // XPIXSZ suit la convention la plus répandue : taille du pixel binning compris.
        let pixel_um = num(key(&["XPIXSZ", "PIXSIZE"])).or_else(|| {
            let size = num(prop("Instrument:Sensor:XPixelSize"))?;
            let bin = num(prop("Instrument:Camera:XBinning")).unwrap_or(1.0);
            Some(size * bin)
        });
        Self {
            object: key(&["OBJECT", "OBJNAME"]).or_else(|| prop("Observation:Object:Name")),
            camera: key(&["INSTRUME"]).or_else(|| prop("Instrument:Camera:Name")),
            telescope: key(&["TELESCOP"]).or_else(|| prop("Instrument:Telescope:Name")),
            date_obs: key(&["DATE-OBS"]).or_else(|| prop("Observation:Time:Start")),
            filter: key(&["FILTER"]).or_else(|| prop("Instrument:Filter:Name")),
            exposure_s,
            frames,
            total_s,
            focal_mm,
            pixel_um,
            bayer: key(&["BAYERPAT", "COLORTYP"]),
        }
    }

    /// Échelle en secondes d'arc par pixel : `206,265 × taille du pixel (µm) / focale (mm)`.
    ///
    /// 206 265 est le nombre de secondes d'arc dans un radian ; le facteur 1 000 entre
    /// micromètres et millimètres le ramène à 206,265.
    pub fn scale_arcsec(&self) -> Option<f64> {
        Some(206.265 * self.pixel_um? / self.focal_mm?)
    }
}

/// Motif de Bayer au premier pixel du tableau, décalages de la fenêtre du capteur compris.
/// `Ok(None)` pour une image sans mosaïque, `Err` si les indications ne s'accordent pas.
pub fn bayer_pattern(
    channels: usize,
    height: usize,
    header: &[(String, String)],
    properties: &[(String, String)],
) -> Result<Option<[u8; 4]>, &'static str> {
    // Un empilement RVB peut garder les mots-clés du capteur après dématriçage.
    if channels != 1 {
        return Ok(None);
    }
    let text = |list: &[(String, String)], name: &str| {
        let found = list.iter().find(|(k, _)| k.eq_ignore_ascii_case(name));
        found.map_or(String::new(), |(_, v)| {
            clean(v).to_uppercase().split_whitespace().collect()
        })
    };
    let known = |v: &str| <[u8; 4]>::try_from(v.as_bytes()).ok().filter(|p| PATTERNS.contains(&p));
    let mut written = text(header, "BAYERPAT");
    if written.is_empty() && known(&text(header, "COLORTYP")).is_some() {
        written = text(header, "COLORTYP");
    }
    let sensor = match written.as_str() {
        "" | "MONO" | "NONE" | "RGB" => None,
        other => {
            let pattern = known(other).ok_or("Motif de Bayer inconnu.")?;
            let mut phase = 0;
            for (name, bit) in [("XBAYROFF", 1), ("YBAYROFF", 2)] {
                let value = text(header, name);
                let offset = if value.is_empty() {
                    Ok(0.0)
                } else {
                    value.parse::<f64>()
                };
                let offset = offset
                    .ok()
                    .filter(|v| v.fract() == 0.0)
                    .ok_or("Décalage de Bayer invalide.")?;
                phase |= if offset.rem_euclid(2.0) == 1.0 { bit } else { 0 };
            }
            // Le premier échantillon stocké correspond à la ligne h - 1 en BOTTOM-UP.
            // La mosaïque change de phase pour une hauteur paire. Ne pas retourner les pixels.
            if text(header, "ROWORDER") == "BOTTOM-UP" && height.is_multiple_of(2) {
                phase ^= 2;
            }
            Some(std::array::from_fn(|i| pattern[i ^ phase]))
        }
    };
    let native = match text(properties, "ColorFilterArray:pattern").as_str() {
        "" => return Ok(sensor),
        other => known(other).ok_or("Matrice de couleur non prise en charge.")?,
    };
    if sensor.is_some_and(|pattern| pattern != native) {
        return Err("Motifs de Bayer contradictoires.");
    }
    Ok(Some(native))
}

const PATTERNS: [&[u8; 4]; 4] = [b"RGGB", b"GRBG", b"GBRG", b"BGGR"];

/// Retire les apostrophes d'une chaîne FITS et les espaces autour.
fn clean(v: &str) -> String {
    let t = v.trim();
    let t = t.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')).unwrap_or(t);
    t.replace("''", "'").trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kv(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn motif_de_bayer_au_premier_pixel() {
        let read = |keys: &[(&str, &str)], cfa: &[(&str, &str)]| bayer_pattern(1, 200, &kv(keys), &kv(cfa));
        let cfa = |p| [("ColorFilterArray:pattern", p)];
        assert_eq!(read(&[], &[]), Ok(None));
        assert_eq!(read(&[("BAYERPAT", "'RGGB    '")], &[]), Ok(Some(*b"RGGB")));
        assert_eq!(read(&[("COLORTYP", "GBRG")], &[]), Ok(Some(*b"GBRG")));
        assert_eq!(read(&[("COLORTYP", "couleur")], &[]), Ok(None));
        assert_eq!(
            read(&[("BAYERPAT", "RGGB"), ("XBAYROFF", "1")], &[]),
            Ok(Some(*b"GRBG"))
        );
        assert_eq!(
            read(&[("BAYERPAT", "RGGB"), ("YBAYROFF", "-3.0")], &[]),
            Ok(Some(*b"GBRG"))
        );
        assert_eq!(read(&[], &cfa("BGGR")), Ok(Some(*b"BGGR")));
        assert_eq!(read(&[("BAYERPAT", "BGGR")], &cfa("BGGR")), Ok(Some(*b"BGGR")));
        assert!(read(&[("BAYERPAT", "RGGB")], &cfa("BGGR")).is_err());
        assert!(read(&[("BAYERPAT", "XTRANS")], &[]).is_err());
        assert!(read(&[("BAYERPAT", "RGGB"), ("XBAYROFF", "0.5")], &[]).is_err());
        assert_eq!(bayer_pattern(3, 200, &kv(&[("BAYERPAT", "RGGB")]), &[]), Ok(None));
    }

    #[test]
    fn en_tete_fits() {
        let h = kv(&[
            ("OBJECT", "'M 31    '"),
            ("INSTRUME", "ZWO ASI2600MC Pro"),
            ("FILTER", "L-eXtreme"),
            ("EXPTIME", "300"),
            ("STACKCNT", "48"),
            ("FOCALLEN", "400."),
            ("XPIXSZ", "3.76"),
            ("BAYERPAT", "RGGB"),
        ]);
        let i = HeaderInfo::read(&h, &[]);
        assert_eq!(i.object.as_deref(), Some("M 31"));
        assert_eq!(i.camera.as_deref(), Some("ZWO ASI2600MC Pro"));
        assert_eq!(i.frames, Some(48));
        assert_eq!(i.total_s, Some(14_400.0));
        assert!((i.scale_arcsec().unwrap() - 1.9389).abs() < 1e-3);
        assert_eq!(i.bayer.as_deref(), Some("RGGB"));
    }

    #[test]
    fn livetime_prioritaire_et_minuscules() {
        let i = HeaderInfo::read(
            &kv(&[("exptime", "120"), ("NCOMBINE", "10"), ("LIVETIME", "1500")]),
            &[],
        );
        assert_eq!(i.exposure_s, Some(120.0));
        assert_eq!(i.total_s, Some(1500.0));
    }

    #[test]
    fn proprietes_xisf() {
        let p = kv(&[
            ("Observation:Object:Name", "NGC 7000"),
            ("Instrument:Telescope:FocalLength", "0.53"),
            ("Instrument:Sensor:XPixelSize", "2.4"),
            ("Instrument:Camera:XBinning", "2"),
            ("Instrument:Filter:Name", "Ha"),
        ]);
        let i = HeaderInfo::read(&[], &p);
        assert_eq!(i.object.as_deref(), Some("NGC 7000"));
        assert_eq!(i.focal_mm, Some(530.0));
        assert_eq!(i.pixel_um, Some(4.8));
        assert_eq!(i.filter.as_deref(), Some("Ha"));
    }

    #[test]
    fn valeurs_absentes_ou_vides() {
        let i = HeaderInfo::read(&kv(&[("OBJECT", "''"), ("FOCALLEN", "0")]), &[]);
        assert_eq!(i, HeaderInfo::default());
        assert!(i.scale_arcsec().is_none());
    }
}
