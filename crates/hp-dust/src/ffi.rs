//! Interface native versionnée pour les tableaux NumPy de ByeByeDonut.
use crate::Zone;
use std::ffi::c_void;
use std::slice;

/// # Safety
/// Le client garde le JSON lisible et le tableau aligné, contigu et exclusivement
/// accessible pendant l’appel. Les longueurs sont en octets, les plans en ordre natif.
/// Les deux tampons doivent être disjoints et vivants jusqu’au retour.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hp_dust_apply_v1(
    json: *const u8,
    size: usize,
    pixels: *mut c_void,
    bytes: usize,
    width: usize,
    height: usize,
    item_size: usize,
) -> bool {
    if json.is_null()
        || !(1..=16384).contains(&size)
        || pixels.is_null()
        || bytes > isize::MAX as usize
        || !matches!(item_size, 4 | 8)
        || !bytes.is_multiple_of(item_size)
        || !(pixels as usize).is_multiple_of(item_size)
    {
        return false;
    }
    std::panic::catch_unwind(|| {
        // SAFETY: tampon JSON fourni pour toute la durée de l'appel.
        let recipe = unsafe { slice::from_raw_parts(json, size) };
        let Ok(zone) = serde_json::from_slice::<Zone>(recipe) else {
            return false;
        };
        let len = bytes / item_size;
        // SAFETY: le client garantit l'exclusivité. Alignement et taille vérifiés
        // avant de construire la tranche. Le moteur vérifie dimensions et profil.
        unsafe {
            if item_size == 4 {
                zone.apply_f32(slice::from_raw_parts_mut(pixels.cast(), len), width, height)
            } else {
                zone.apply(
                    slice::from_raw_parts_mut::<f64>(pixels.cast(), len),
                    width,
                    height,
                    |v| v,
                )
            }
        }
    })
    .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn native_and_host_profiles_match_bit_for_bit() {
        let json = json!({
            "x": 85.25, "y": 92.4, "radius": 39.6, "axis_ratio": 0.81, "angle": 0.456,
            "sign": "bright", "log_profile": (0..15).map(|i| i as f64 * 0.003).collect::<Vec<_>>(),
        });
        let recipe = json.to_string();
        let zone: Zone = serde_json::from_value(json).unwrap();
        let mut host = vec![0.1245_f32; 180 * 200 * 3];
        let mut native = host.clone();
        let bytes = size_of_val(native.as_slice());
        let mut run = |width, item_size| {
            // SAFETY: les deux allocations disjointes restent vivantes et non redimensionnées.
            unsafe {
                hp_dust_apply_v1(
                    recipe.as_ptr(),
                    recipe.len(),
                    native.as_mut_ptr().cast(),
                    bytes,
                    width,
                    200,
                    item_size,
                )
            }
        };
        assert!(!run(181, 4));
        assert!(!run(180, 2));
        assert!(!run(usize::MAX, 4));
        assert!(run(180, 4));
        assert!(zone.apply_f32(&mut host, 180, 200));
        assert_ne!(host[92 * 180 + 96], 0.1245);
        assert_eq!(native, host);
    }
}
