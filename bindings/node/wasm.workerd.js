// Cloudflare Workers cannot compile WebAssembly from bytes, so the module is imported.
import { create } from './glue.js'
import module from './stopdividingbyfour.wasm'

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
  imageDimensions,
  imageSpecs,
  requestModels,
  tokenizers,
} = create(new WebAssembly.Instance(module))
