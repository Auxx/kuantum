//! A stable EDID hash, so pairing (REQ-MON-003) can compare what Plasma
//! reports with what libddcutil reports.

/// The EDID's base block: libddcutil gives only these 128 bytes, Plasma
/// the whole EDID.
const BASE_BLOCK: usize = 128;

/// 64-bit FNV-1a of the EDID's base block (all of it if shorter), as 16
/// lowercase hex digits; `""` for an empty EDID.
pub fn hash(edid: &[u8]) -> String {
    if edid.is_empty() {
        return String::new();
    }
    let hash = edid[..edid.len().min(BASE_BLOCK)]
        .iter()
        .fold(0xcbf2_9ce4_8422_2325_u64, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    format!("{hash:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        (0..=255).collect()
    }

    #[test]
    fn edid_hash_is_stable() {
        assert_eq!(hash(&sample()[..128]), "356c6cc8137514a5");
    }

    #[test]
    fn edid_hash_uses_base_block() {
        assert_eq!(hash(&sample()), hash(&sample()[..128]));
    }

    #[test]
    fn empty_edid_hashes_to_empty() {
        assert_eq!(hash(&[]), "");
    }

    #[test]
    fn short_edid_hashes_all_of_it() {
        assert_ne!(hash(&sample()[..10]), hash(&sample()[..11]));
    }
}
