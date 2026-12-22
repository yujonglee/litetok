import { create } from './glue.js'
import base64, { registryBytes } from './wasm-bytes.js'

const bytes = Uint8Array.from(atob(base64), (c) => c.charCodeAt(0))

export const {
  AudioCounter,
  VideoCounter,
  Estimator,
  Registry,
  ImageCounter,
  Model,
  PrefixEstimate,
  TextTokenizer,
  audioSpecs,
  videoSpecs,
  estimateChatCompletions,
  estimateMessages,
  estimateResponses,
  estimateText,
  imageDimensions,
  imageSpecs,
  requestModels,
  tokenizers,
} = create(
  new WebAssembly.Instance(new WebAssembly.Module(bytes)),
  () => new WebAssembly.Module(Uint8Array.from(atob(registryBytes()), (c) => c.charCodeAt(0))),
)
