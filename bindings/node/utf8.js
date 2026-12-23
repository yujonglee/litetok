// At most three UTF-8 bytes per UTF-16 unit. Larger inputs use host-specific
// paths to avoid keeping an oversized scratch buffer.
export const ENCODE_INTO_MAX = 4 << 20
export const SHORT_UTF8_MAX = 24

// Encodes a short BMP string directly into `dst` as UTF-8, returning the byte count, or `-1`
// when a surrogate is encountered so the caller can fall back to the host encoder.
export function encodeShortUtf8(text, dst) {
  let pos = 0
  for (let i = 0; i < text.length; i++) {
    const c = text.charCodeAt(i)
    if (c < 0x80) {
      dst[pos++] = c
    } else if (c < 0x800) {
      dst[pos++] = 0xc0 | (c >> 6)
      dst[pos++] = 0x80 | (c & 0x3f)
    } else if (c < 0xd800 || c >= 0xe000) {
      dst[pos++] = 0xe0 | (c >> 12)
      dst[pos++] = 0x80 | ((c >> 6) & 0x3f)
      dst[pos++] = 0x80 | (c & 0x3f)
    } else {
      return -1
    }
  }
  return pos
}
