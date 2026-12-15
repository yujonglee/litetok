//! Lenient UTF-8 decoding.

/// Decodes one scalar value at `i`. Invalid, truncated, overlong and surrogate sequences return
/// the lead byte as its own value with size 1.
#[inline]
pub(super) fn decode_utf8(s: &[u8], i: usize) -> (u32, usize) {
    let n = s.len();
    let c = s[i] as u32;
    let cont = |j: usize| s[j] & 0xC0 == 0x80;
    let low = |j: usize| (s[j] & 0x3F) as u32;
    if c < 0x80 {
        (c, 1)
    } else if c & 0xE0 == 0xC0 {
        if i + 1 >= n || !cont(i + 1) || c < 0xC2 {
            return (c, 1);
        }
        (((c & 0x1F) << 6) | low(i + 1), 2)
    } else if c & 0xF0 == 0xE0 {
        if i + 2 >= n || !cont(i + 1) || !cont(i + 2) {
            return (c, 1);
        }
        let u = ((c & 0x0F) << 12) | (low(i + 1) << 6) | low(i + 2);
        if u < 0x800 || (0xD800..=0xDFFF).contains(&u) {
            return (c, 1);
        }
        (u, 3)
    } else if c & 0xF8 == 0xF0 {
        if i + 3 >= n || !cont(i + 1) || !cont(i + 2) || !cont(i + 3) {
            return (c, 1);
        }
        let u = ((c & 0x07) << 18) | (low(i + 1) << 12) | (low(i + 2) << 6) | low(i + 3);
        if !(0x10000..=0x10FFFF).contains(&u) {
            return (c, 1);
        }
        (u, 4)
    } else {
        (c, 1)
    }
}
