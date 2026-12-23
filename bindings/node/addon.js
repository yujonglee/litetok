// The native addon. It takes text as UTF-8 bytes only, because Node transcodes a string for an
// addon far slower than encoding directly into a reusable Buffer here.

import {
  AudioCounter,
  VideoCounter,
  Estimator as NativeEstimator,
  ImageCounter,
  Model,
  PrefixEstimate,
  TextTokenizer,
  audioSpecs,
  videoSpecs,
  estimateChatCompletions as chatCompletions,
  estimateMessages as messages,
  estimateResponses as responses,
  estimateText as estimate,
  imageDimensions,
  imageSpecs,
  requestModels,
  tokenizers,
} from './native.js'
import { estimatorClass, registryClass } from './registry.js'
import { toJson } from './requests.js'
import { ENCODE_INTO_MAX, SHORT_UTF8_MAX, encodeShortUtf8 } from './utf8.js'

let buffer = Buffer.alloc(1 << 16)
let byteLength

// The next argument reads byteLength immediately after bytes() returns. Only the
// scratch buffer needs an explicit length. Other inputs use the entire slice.
function bytes(text) {
  if (typeof text !== 'string') {
    byteLength = undefined
    return text
  }
  const most = text.length * 3
  if (most > ENCODE_INTO_MAX) {
    byteLength = undefined
    return Buffer.from(text, 'utf8')
  }
  if (most > buffer.length) buffer = Buffer.alloc(most)
  const written = text.length <= SHORT_UTF8_MAX ? encodeShortUtf8(text, buffer) : -1
  byteLength = written < 0 ? buffer.utf8Write(text, 0) : written
  return buffer
}

const { countEstimate } = TextTokenizer.prototype
TextTokenizer.prototype.countEstimate = function (text) {
  return countEstimate.call(this, bytes(text), byteLength)
}

const { append } = PrefixEstimate.prototype
PrefixEstimate.prototype.append = function (suffix) {
  return append.call(this, bytes(suffix), byteLength)
}

export function estimateText(model, text) {
  return estimate(model, bytes(text), byteLength)
}

class NativeSession extends NativeEstimator {
  countEstimate(model, text) {
    return super.countEstimate(model, bytes(text), byteLength)
  }
}

const Registry = registryClass((json) => new NativeEstimator('[]', json).registryVersion)
export const Estimator = estimatorClass(Registry, (models, json) => new NativeSession(models, json))

export const estimateChatCompletions = (body) => chatCompletions(toJson(body))
export const estimateMessages = (body) => messages(toJson(body))
export const estimateResponses = (body) => responses(toJson(body))

export {
  AudioCounter,
  VideoCounter,
  ImageCounter,
  Model,
  PrefixEstimate,
  Registry,
  TextTokenizer,
  audioSpecs,
  videoSpecs,
  imageDimensions,
  imageSpecs,
  requestModels,
  tokenizers,
}
