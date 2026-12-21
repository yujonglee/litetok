import type {
  PrefixEstimate as DefaultPrefixEstimate,
  Tokenizer as DefaultTokenizer,
  estimateSingleUser as defaultEstimateSingleUser,
  requestModels as defaultRequestModels,
  tokenizers as defaultTokenizers,
} from 'stopdividingbyfour'
import type {
  PrefixEstimate as NodePrefixEstimate,
  Tokenizer as NodeTokenizer,
  estimateSingleUser as nodeEstimateSingleUser,
  requestModels as nodeRequestModels,
  tokenizers as nodeTokenizers,
} from 'stopdividingbyfour/node'
import type {
  PrefixEstimate as WasmPrefixEstimate,
  Tokenizer as WasmTokenizer,
  estimateSingleUser as wasmEstimateSingleUser,
  requestModels as wasmRequestModels,
  tokenizers as wasmTokenizers,
} from 'stopdividingbyfour/wasm'

type AssertSame<A, B> = [A] extends [B] ? ([B] extends [A] ? true : never) : never

export type _ExportsMatch = [
  AssertSame<DefaultTokenizer, WasmTokenizer>,
  AssertSame<DefaultTokenizer, NodeTokenizer>,
  AssertSame<DefaultPrefixEstimate, WasmPrefixEstimate>,
  AssertSame<DefaultPrefixEstimate, NodePrefixEstimate>,
  AssertSame<typeof defaultEstimateSingleUser, typeof wasmEstimateSingleUser>,
  AssertSame<typeof defaultEstimateSingleUser, typeof nodeEstimateSingleUser>,
  AssertSame<typeof defaultRequestModels, typeof wasmRequestModels>,
  AssertSame<typeof defaultRequestModels, typeof nodeRequestModels>,
  AssertSame<typeof defaultTokenizers, typeof wasmTokenizers>,
  AssertSame<typeof defaultTokenizers, typeof nodeTokenizers>,
]

declare const tokenizer: DefaultTokenizer
export const _estimateText: number = tokenizer.countEstimate('hello')
export const _estimateBytes: number = tokenizer.countEstimate(new Uint8Array([104, 105]))
export const _prefix: DefaultPrefixEstimate = tokenizer.prefix()
