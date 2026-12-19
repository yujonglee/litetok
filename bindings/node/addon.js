// The native addon. It takes text as UTF-8 bytes only, because Node transcodes a string for an
// addon far slower than encoding directly into a reusable Buffer here.

import { PrefixEstimate, Tokenizer, estimateSingleUser as single, requestModels, tokenizers } from './native.js'

const ENCODE_INTO_MAX = 4 << 20
const SMALL_STRING_MAX = 24

let buffer = Buffer.allocUnsafeSlow(1 << 16)

// Encodes `text` into the module's reusable `buffer` and returns the written byte length.
// A JavaScript string needs at most three bytes per UTF-16 unit.
function encodeIntoBuffer(text) {
  const n = text.length
  if (n <= SMALL_STRING_MAX) {
    const dst = buffer
    let j = 0
    for (let i = 0; i < n; i++) {
      const c = text.charCodeAt(i)
      if (c < 0x80) {
        dst[j++] = c
      } else if (c < 0x800) {
        dst[j++] = 0xc0 | (c >> 6)
        dst[j++] = 0x80 | (c & 0x3f)
      } else if (c < 0xd800 || c >= 0xe000) {
        dst[j++] = 0xe0 | (c >> 12)
        dst[j++] = 0x80 | ((c >> 6) & 0x3f)
        dst[j++] = 0x80 | (c & 0x3f)
      } else {
        return dst.utf8Write(text, 0)
      }
    }
    return j
  }
  const most = n * 3
  if (most > buffer.length) buffer = Buffer.allocUnsafeSlow(most)
  return buffer.utf8Write(text, 0)
}

const { countEstimate } = Tokenizer.prototype
Tokenizer.prototype.countEstimate = function (text) {
  if (typeof text !== 'string') return countEstimate.call(this, text)
  if (text.length * 3 > ENCODE_INTO_MAX) return countEstimate.call(this, Buffer.from(text, 'utf8'))
  const len = encodeIntoBuffer(text)
  return this.countEstimateLen(buffer, len)
}

const { append } = PrefixEstimate.prototype
PrefixEstimate.prototype.append = function (suffix) {
  if (typeof suffix !== 'string') return append.call(this, suffix)
  if (suffix.length * 3 > ENCODE_INTO_MAX) return append.call(this, Buffer.from(suffix, 'utf8'))
  const len = encodeIntoBuffer(suffix)
  return this.appendLen(buffer, len)
}

const { estimateSingleUserLen: singleLen } = Tokenizer
export function estimateSingleUser(model, text) {
  if (typeof text !== 'string') return single(model, text)
  if (text.length * 3 > ENCODE_INTO_MAX) return single(model, Buffer.from(text, 'utf8'))
  const len = encodeIntoBuffer(text)
  return singleLen(model, buffer, len)
}

export { PrefixEstimate, Tokenizer, requestModels, tokenizers }
