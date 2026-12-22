import { create } from './glue.js'
import base64 from './wasm-bytes.js'

const bytes = Uint8Array.from(atob(base64), (c) => c.charCodeAt(0))

export { Registry } from './registry.js'

export const {
  AudioCounter,
  Estimator,
  ImageCounter,
  Model,
  PrefixEstimate,
  TextTokenizer,
  audioSpecs,
  estimateChatCompletions,
  estimateMessages,
  estimateResponses,
  estimateSingleUser,
  estimateText,
  imageDimensions,
  imageSpecs,
  requestModels,
  tokenizers,
} = create(new WebAssembly.Instance(new WebAssembly.Module(bytes)))
