// The native addon. It takes text as UTF-8 bytes only, because Node transcodes a string for an
// addon far slower than encoding directly into a reusable Buffer here.

import {
  AudioCounter,
  Estimator as NativeEstimator,
  ImageCounter,
  Model,
  PrefixEstimate,
  TextTokenizer,
  audioSpecs,
  estimateChatCompletions as chatCompletions,
  estimateMessages as messages,
  estimateResponses as responses,
  estimateSingleUser as single,
  estimateText as estimate,
  imageDimensions,
  imageSpecs,
  requestModels,
  tokenizers,
} from './native.js'
import { modelsJson } from './models.js'
import { registryClass, fetchEstimator } from './registry.js'
import { toJson } from './requests.js'

// Maximum UTF-8 byte capacity (4 MiB) kept in the reusable scratch buffer; longer strings encode
// into a one-off Buffer so a single huge input does not pin memory for the process lifetime.
const ENCODE_INTO_MAX = 4 << 20
// Strings up to 24 UTF-16 units take the inline BMP encoder to avoid `utf8Write` call overhead.
// Invariant: `SMALL_STRING_MAX * 3 <= INITIAL_BUFFER_SIZE`, so the inline loop never resizes.
const SMALL_STRING_MAX = 24
const INITIAL_BUFFER_SIZE = 1 << 16

let buffer = Buffer.alloc(INITIAL_BUFFER_SIZE)

// Encodes `text` (with `text.length * 3 <= ENCODE_INTO_MAX`) into the module's reusable `buffer`
// and returns the written byte length. A JavaScript string needs at most three bytes per UTF-16
// code unit.
function encodeUtf8(text) {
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
  if (most > buffer.length) buffer = Buffer.alloc(most)
  return buffer.utf8Write(text, 0)
}

const { countEstimate } = TextTokenizer.prototype
TextTokenizer.prototype.countEstimate = function (text) {
  if (typeof text !== 'string') return countEstimate.call(this, text)
  if (text.length * 3 > ENCODE_INTO_MAX) return countEstimate.call(this, Buffer.from(text, 'utf8'))
  const len = encodeUtf8(text)
  return countEstimate.call(this, buffer, len)
}

const { append } = PrefixEstimate.prototype
PrefixEstimate.prototype.append = function (suffix) {
  if (typeof suffix !== 'string') return append.call(this, suffix)
  if (suffix.length * 3 > ENCODE_INTO_MAX) return append.call(this, Buffer.from(suffix, 'utf8'))
  const len = encodeUtf8(suffix)
  return append.call(this, buffer, len)
}

function withText(fn, model, text) {
  if (typeof text !== 'string') return fn(model, text)
  if (text.length * 3 > ENCODE_INTO_MAX) return fn(model, Buffer.from(text, 'utf8'))
  const len = encodeUtf8(text)
  return fn(model, buffer, len)
}

export function estimateSingleUser(model, text) {
  return withText(single, model, text)
}

export function estimateText(model, text) {
  return withText(estimate, model, text)
}

const Registry = registryClass((json) => new NativeEstimator('[]', json).registryVersion)

export class Estimator extends NativeEstimator {
  #fetchError

  constructor(options, fetchError = null) {
    super(modelsJson(options), options?.registry?.json)
    this.#fetchError = fetchError
  }

  static fetch(options) {
    return fetchEstimator(Estimator, Registry, options)
  }

  get registryVersion() {
    return super.registryVersion
  }

  get registryError() {
    return this.#fetchError
  }

  countEstimate(model, text) {
    if (typeof text !== 'string') return super.countEstimate(model, text)
    if (text.length * 3 > ENCODE_INTO_MAX) return super.countEstimate(model, Buffer.from(text, 'utf8'))
    const len = encodeUtf8(text)
    return super.countEstimate(model, buffer, len)
  }

  estimateMessages(body) {
    return super.estimateMessages(toJson(body))
  }

  estimateChatCompletions(body) {
    return super.estimateChatCompletions(toJson(body))
  }

  estimateResponses(body) {
    return super.estimateResponses(toJson(body))
  }

  estimateSingleUser(model, text) {
    if (typeof text !== 'string') return super.estimateSingleUser(model, text)
    if (text.length * 3 > ENCODE_INTO_MAX) return super.estimateSingleUser(model, Buffer.from(text, 'utf8'))
    const len = encodeUtf8(text)
    return super.estimateSingleUser(model, buffer, len)
  }
}

export const estimateChatCompletions = (body) => chatCompletions(toJson(body))
export const estimateMessages = (body) => messages(toJson(body))
export const estimateResponses = (body) => responses(toJson(body))

export {
  AudioCounter,
  ImageCounter,
  Model,
  PrefixEstimate,
  Registry,
  TextTokenizer,
  audioSpecs,
  imageDimensions,
  imageSpecs,
  requestModels,
  tokenizers,
}
