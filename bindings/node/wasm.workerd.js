// Cloudflare Workers cannot compile WebAssembly from bytes, so the module is imported.
import { create } from './glue.js'
import module from './stopdividingbyfour.wasm'

import registry from './registry.wasm'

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
} = create(new WebAssembly.Instance(module), () => registry)
