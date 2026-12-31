//! Contrat des pixels de travail ([`crate::Image`]).
//!
//! Le noir de référence vaut 0 et le blanc de référence 1. Les flottants finis
//! sous 0 (bruit, soustraction) et au-dessus de 1 (étoiles, gains RVB) restent
//! dans l'image, y compris lors d'un aller-retour FITS ou XISF. Une même
//! échelle sert à tous les canaux. L'affichage, les traitements qui le prévoient
//! explicitement et les sorties entières peuvent borner leur résultat à [0, 1].
//!
//! À l'ouverture, l'échelle déclarée prime. Sans indication, voir [estimate_white].
//! Les valeurs non finies sont comptées et remplacées par zéro à l'import,
//! refusées au retour d'un outil externe. Exception avant intégration : les
//! acquisitions et masters conservent leurs unités physiques et pixels manquants.

/// Le blanc et le gain nécessaire à la conversion doivent être représentables.
pub fn valid_white(white: f32) -> bool {
    white.is_finite() && white > 0. && white.recip().is_finite()
}

/// Estime le blanc de référence des flottants sans indication d'échelle.
/// Le rang inférieur de 99,9 % écarte les pics isolés. Avec moins de trois
/// mesures finies on garde les deux extrémités (par exemple une mire `[0, 65535]`).
/// Comme à l'empilement, on tolère jusqu'à un facteur deux de dépassement
/// avant de supposer des unités de capteur 16 bits. Au-delà de 65 535,
/// le centile lui-même sert de blanc. Cette estimation reste ambiguë sur un champ très sombre.
pub fn estimate_white(data: &[f32]) -> f32 {
    // Compter les franchissements suffit dans les deux cas courants.
    let (mut finite, mut above_unit, mut above_16) = (0usize, 0usize, 0usize);
    for &v in data {
        if v.is_finite() {
            finite += 1;
            above_unit += usize::from(v > 2.0);
            above_16 += usize::from(v > 65_535.0);
        }
    }
    let skip = if finite < 3 { 0 } else { (finite - 1).div_ceil(1000) };
    if above_unit <= skip {
        return 1.0;
    }
    if above_16 <= skip {
        return 65_535.0;
    }

    // Grandes dynamiques : sélectionner le rang exact en ne gardant que
    // les plus grandes valeurs de chaque lot, sans dupliquer l'image.
    let limit = (2 * (skip + 1)).max(1024);
    let mut peaks = Vec::with_capacity(limit);
    let descending = |a: &f32, b: &f32| b.total_cmp(a);
    for &v in data {
        if v > 65_535.0 && v.is_finite() {
            peaks.push(v);
            if peaks.len() == limit {
                peaks.select_nth_unstable_by(skip, descending);
                peaks.truncate(skip + 1);
            }
        }
    }
    *peaks.select_nth_unstable_by(skip, descending).1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn isolated_peaks_do_not_choose_the_unit() {
        assert_eq!(estimate_white(&[0., 0.5, 1.02]), 1.);
        assert_eq!(estimate_white(&[0., 0.5, 100_000., f32::NAN, f32::INFINITY]), 1.);
        assert_eq!(estimate_white(&[1.02; 100]), 1.);
        assert_eq!(estimate_white(&[f32::NAN, f32::NEG_INFINITY]), 1.);
        assert_eq!(estimate_white(&[0., 65_535.]), 65_535.);
        let mut v = [0.2; 1000];
        v[0] = 90_000.;
        assert_eq!(estimate_white(&v), 1.);
        v[999] = 512.;
        assert_eq!(estimate_white(&v), 65_535.);
    }

    #[test]
    fn wide_range_uses_the_quantile_even_across_chunks() {
        let mut data: Vec<f32> = (0..10_001).map(|i| (100_000 + i) as f32).collect();
        assert_eq!(estimate_white(&data), 109_990.);
        data.reverse();
        assert_eq!(estimate_white(&data), 109_990.);
    }
}
