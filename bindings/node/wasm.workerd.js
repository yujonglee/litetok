// Cloudflare Workers cannot compile WebAssembly from bytes, so the module is imported.
import { create } from './glue.js'
import module from './stopdividingbyfour.wasm'

export const { PrefixEstimate, Tokenizer, estimateSingleUser, requestModels, tokenizers } = create(
  new WebAssembly.Instance(module),
)
