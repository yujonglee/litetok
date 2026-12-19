//! Lenient UTF-8 decoding.

use super::class::{feature_class_2byte, feature_class_3byte, feature_class_4byte, LATIN_OTHER};

/// Decodes and classifies a valid 3-byte UTF-8 scalar value at `i` with lead byte `b` in
/// `0xE0..0xF0`. Returns `None` if truncated, malformed, overlong, or a surrogate.
#[inline(always)]
pub(super) fn decode_3byte(s: &[u8], i: usize, b: u8) -> Option<(u32, u8)> {
    if i + 2 < s.len() {
        let c1 = s[i + 1] ^ 0x80;
        let c2 = s[i + 2] ^ 0x80;
        if (c1 | c2) < 0x40 {
            let cp = (((b & 0x0F) as u32) << 12) | ((c1 as u32) << 6) | (c2 as u32);
            if cp >= 0x800 && (cp & 0xF800) != 0xD800 {
                return Some((cp, feature_class_3byte(cp)));
            }
        }
    }
    None
}

/// Decodes and classifies one non-ASCII scalar value at `i` with lead byte `b >= 0x80`.
/// Invalid, truncated, overlong and surrogate sequences return `(b as u32, 1, LATIN_OTHER)`.
#[inline(always)]
pub(super) fn decode_non_ascii(s: &[u8], i: usize, b: u8) -> (u32, usize, u8) {
    let n = s.len();
    if b < 0xE0 {
        if b >= 0xC2 && i + 1 < n {
            let c1 = s[i + 1] ^ 0x80;
            if c1 < 0x40 {
                // `b - 0xC0` is in `2..=31`, which lets LLVM prove `0x0080 <= cp <= 0x07FF`.
                let cp = (((b - 0xC0) as u32) << 6) | (c1 as u32);
                return (cp, 2, feature_class_2byte(cp));
            }
        }
        (b as u32, 1, LATIN_OTHER)
    } else if b < 0xF0 {
        if let Some((cp, kind)) = decode_3byte(s, i, b) {
            return (cp, 3, kind);
        }
        (b as u32, 1, LATIN_OTHER)
    } else {
        if b <= 0xF4 && i + 3 < n {
            let c1 = s[i + 1] ^ 0x80;
            let c2 = s[i + 2] ^ 0x80;
            let c3 = s[i + 3] ^ 0x80;
            if (c1 | c2 | c3) < 0x40 {
                let cp = (((b & 0x07) as u32) << 18)
                    | ((c1 as u32) << 12)
                    | ((c2 as u32) << 6)
                    | (c3 as u32);
                if (0x10000..=0x10FFFF).contains(&cp) {
                    return (cp, 4, feature_class_4byte(cp));
                }
            }
        }
        (b as u32, 1, LATIN_OTHER)
    }
}
