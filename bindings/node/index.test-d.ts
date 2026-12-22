import type {
  AudioCounter as DefaultAudioCounter,
  ImageCounter as DefaultImageCounter,
  Model as DefaultModel,
  PrefixEstimate as DefaultPrefixEstimate,
  TextTokenizer as DefaultTextTokenizer,
  audioSpecs as defaultAudioSpecs,
  estimateChatCompletions as defaultEstimateChatCompletions,
  estimateMessages as defaultEstimateMessages,
  estimateResponses as defaultEstimateResponses,
  estimateSingleUser as defaultEstimateSingleUser,
  imageDimensions as defaultImageDimensions,
  imageSpecs as defaultImageSpecs,
  requestModels as defaultRequestModels,
  tokenizers as defaultTokenizers,
} from 'stopdividingbyfour'
import type {
  AudioCounter as NodeAudioCounter,
  ImageCounter as NodeImageCounter,
  Model as NodeModel,
  PrefixEstimate as NodePrefixEstimate,
  TextTokenizer as NodeTextTokenizer,
  audioSpecs as nodeAudioSpecs,
  estimateChatCompletions as nodeEstimateChatCompletions,
  estimateMessages as nodeEstimateMessages,
  estimateResponses as nodeEstimateResponses,
  estimateSingleUser as nodeEstimateSingleUser,
  imageDimensions as nodeImageDimensions,
  imageSpecs as nodeImageSpecs,
  requestModels as nodeRequestModels,
  tokenizers as nodeTokenizers,
} from 'stopdividingbyfour/node'
import type {
  AudioCounter as WasmAudioCounter,
  ImageCounter as WasmImageCounter,
  Model as WasmModel,
  PrefixEstimate as WasmPrefixEstimate,
  TextTokenizer as WasmTextTokenizer,
  audioSpecs as wasmAudioSpecs,
  estimateChatCompletions as wasmEstimateChatCompletions,
  estimateMessages as wasmEstimateMessages,
  estimateResponses as wasmEstimateResponses,
  estimateSingleUser as wasmEstimateSingleUser,
  imageDimensions as wasmImageDimensions,
  imageSpecs as wasmImageSpecs,
  requestModels as wasmRequestModels,
  tokenizers as wasmTokenizers,
} from 'stopdividingbyfour/wasm'

type AssertSame<A, B> = [A] extends [B] ? ([B] extends [A] ? true : never) : never

export type _ExportsMatch = [
  AssertSame<DefaultTextTokenizer, WasmTextTokenizer>,
  AssertSame<DefaultTextTokenizer, NodeTextTokenizer>,
  AssertSame<DefaultImageCounter, WasmImageCounter>,
  AssertSame<DefaultImageCounter, NodeImageCounter>,
  AssertSame<DefaultAudioCounter, WasmAudioCounter>,
  AssertSame<DefaultAudioCounter, NodeAudioCounter>,
  AssertSame<DefaultModel, WasmModel>,
  AssertSame<DefaultModel, NodeModel>,
  AssertSame<DefaultPrefixEstimate, WasmPrefixEstimate>,
  AssertSame<DefaultPrefixEstimate, NodePrefixEstimate>,
  AssertSame<typeof defaultEstimateSingleUser, typeof wasmEstimateSingleUser>,
  AssertSame<typeof defaultEstimateSingleUser, typeof nodeEstimateSingleUser>,
  AssertSame<typeof defaultEstimateChatCompletions, typeof wasmEstimateChatCompletions>,
  AssertSame<typeof defaultEstimateChatCompletions, typeof nodeEstimateChatCompletions>,
  AssertSame<typeof defaultEstimateMessages, typeof wasmEstimateMessages>,
  AssertSame<typeof defaultEstimateMessages, typeof nodeEstimateMessages>,
  AssertSame<typeof defaultEstimateResponses, typeof wasmEstimateResponses>,
  AssertSame<typeof defaultEstimateResponses, typeof nodeEstimateResponses>,
  AssertSame<typeof defaultRequestModels, typeof wasmRequestModels>,
  AssertSame<typeof defaultRequestModels, typeof nodeRequestModels>,
  AssertSame<typeof defaultTokenizers, typeof wasmTokenizers>,
  AssertSame<typeof defaultTokenizers, typeof nodeTokenizers>,
  AssertSame<typeof defaultImageSpecs, typeof wasmImageSpecs>,
  AssertSame<typeof defaultImageSpecs, typeof nodeImageSpecs>,
  AssertSame<typeof defaultAudioSpecs, typeof wasmAudioSpecs>,
  AssertSame<typeof defaultAudioSpecs, typeof nodeAudioSpecs>,
  AssertSame<typeof defaultImageDimensions, typeof wasmImageDimensions>,
  AssertSame<typeof defaultImageDimensions, typeof nodeImageDimensions>,
]

declare const tokenizer: DefaultTextTokenizer
export const _estimateText: number = tokenizer.countEstimate('hello')
export const _estimateBytes: number = tokenizer.countEstimate(new Uint8Array([104, 105]))
export const _prefix: DefaultPrefixEstimate = tokenizer.prefix()

declare const model: DefaultModel
export const _imgTokens: number = model.countImage(1024, 1024, 'high')
export const _audTokens: number = model.countAudio(1000)

declare const image: DefaultImageCounter
declare const imageDimensions: typeof defaultImageDimensions
const png = new Uint8Array()
export const _imageBytes = [image.countBytes(png), model.countImageBytes(png), imageDimensions(png).width]
// @ts-expect-error Image data is bytes only.
image.countBytes('image')
// @ts-expect-error Image data is bytes only.
model.countImageBytes('image')
// @ts-expect-error Image data is bytes only.
imageDimensions('image')
