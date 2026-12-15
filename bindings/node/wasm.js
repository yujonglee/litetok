import { create } from './glue.js'
import base64 from './wasm-bytes.js'

const bytes = Uint8Array.from(atob(base64), (c) => c.charCodeAt(0))

export const { PrefixEstimate, Tokenizer, estimateSingleUser, requestModels, tokenizers } = create(
  new WebAssembly.Instance(new WebAssembly.Module(bytes)),
)
