// The native addon. It takes text as UTF-8 bytes only, because Node transcodes a string for an
// addon far slower than `TextEncoder` writes the same bytes, so strings are encoded here.

import { PrefixEstimate, Tokenizer, estimateSingleUser as single, requestModels, tokenizers } from './native.js'

const ENCODE_INTO_MAX = 4 << 20

const encoder = new TextEncoder()
let buffer = new Uint8Array(1 << 16)

// A JavaScript string needs at most three bytes per UTF-16 unit.
function utf8(text) {
  if (typeof text !== 'string') return text
  const most = text.length * 3
  if (most > ENCODE_INTO_MAX) return encoder.encode(text)
  if (most > buffer.length) buffer = new Uint8Array(most)
  return buffer.subarray(0, encoder.encodeInto(text, buffer).written)
}

const { countEstimate } = Tokenizer.prototype
Tokenizer.prototype.countEstimate = function (text) {
  return countEstimate.call(this, utf8(text))
}

const { append } = PrefixEstimate.prototype
PrefixEstimate.prototype.append = function (suffix) {
  return append.call(this, utf8(suffix))
}

export function estimateSingleUser(model, text) {
  return single(model, utf8(text))
}

export { PrefixEstimate, Tokenizer, requestModels, tokenizers }
