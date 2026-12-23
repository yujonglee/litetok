import type {
  CustomModel,
  Estimator,
  ImageCounter,
  Model,
  PrefixEstimate,
  Registry,
  TextTokenizer,
  VideoCounter,
  imageDimensions,
} from 'stopdividingbyfour'
import type * as native from './native.js'

declare const tokenizer: TextTokenizer
export const _estimateText: number = tokenizer.countEstimate('hello')
export const _estimateBytes: number = tokenizer.countEstimate(new Uint8Array([104, 105]))
export const _prefix: PrefixEstimate = tokenizer.prefix()

declare const model: Model
export const _imgTokens: number = model.countImage(1024, 1024, 'high')
// @ts-expect-error Image detail does not support the medium video resolution.
model.countImage(1024, 1024, 'medium')
export const _audTokens: number = model.countAudio(1000)

export const _videoTokens: number = model.countVideo(2000, 'high', 0.5, false)
export const _file: number = model.countVideo(10600, 'default', 2, false, {
  width: 1280,
  height: 720,
  sourceFrames: 318,
})
declare const video: VideoCounter
export const _static: number = video.count(1000)
// @ts-expect-error Video has no ultra-high resolution.
video.count(1000, 'ultra_high')

declare const image: ImageCounter
declare const sniff: typeof imageDimensions
const png = new Uint8Array()
export const _imageBytes = [image.countBytes(png), model.countImageBytes(png), sniff(png).width]
export const _imageFormat: 'png' | 'jpeg' | 'webp' | 'gif' = sniff(png).format
// @ts-expect-error Image data is bytes only.
image.countBytes('image')
// @ts-expect-error Image data is bytes only.
model.countImageBytes('image')
// @ts-expect-error Image data is bytes only.
sniff('image')

export const _customModel: CustomModel = {
  id: 'claude-next',
  base: 'claude-sonnet-5-5',
  framing: { tools: { present: 310 } },
}
declare const EstimatorClass: typeof Estimator
export const _customTokens: number = new EstimatorClass({ models: [_customModel] }).estimateMessages({
  model: 'claude-next',
  messages: [{ role: 'user', content: 'Hi' }],
}).total
export const _fetched: Promise<Estimator> = EstimatorClass.fetch({ models: [_customModel] })
export const _registryVersion: Promise<number | null> = _fetched.then((estimator) => estimator.registryVersion)
// @ts-expect-error A custom model needs an ID.
new EstimatorClass({ models: [{ base: 'claude-sonnet-5-5' }] })

declare const requests: typeof import('stopdividingbyfour')
declare const estimator: Estimator
const messages = [{ role: 'user', content: 'Hi' }] as const
requests.estimateMessages({ model: 'claude-sonnet-5-5', messages, system: 'Be brief' })
estimator.estimateMessages({ model: 'claude-next', messages, system: [{ type: 'text', text: 'Be brief' }] })
requests.estimateChatCompletions({
  model: 'gpt-4o',
  messages,
  tools: [{ type: 'function', function: { name: 'look' } }],
})
estimator.estimateChatCompletions({ model: 'gpt-4o', messages, functions: [{ name: 'look' }] })
requests.estimateResponses({ model: 'gpt-4o', input: 'Hi', instructions: 'Be brief' })
estimator.estimateResponses({ model: 'gpt-4o', input: messages, instructions: 'Be brief' })
estimator.estimateResponses({ model: 'gpt-4o', input: [{ type: null, role: 'user' }], parallel_tool_calls: false })
requests.estimateResponses({
  model: 'gpt-4o',
  input: [{ type: 'function_call', id: 'fc_1', call_id: 'call_1', status: 'completed', name: 'look', arguments: '{}' }],
})
estimator.estimateResponses({
  model: 'gpt-4o',
  input: [{ type: 'function_call_output', id: 'out_1', call_id: 'call_1', status: 'completed', output: 'ok' }],
})
// @ts-expect-error An Anthropic message requires content.
requests.estimateMessages({ model: 'claude-next', messages: [{ role: 'user' }] })
// @ts-expect-error Chat messages require a role even when they have content.
estimator.estimateChatCompletions({ model: 'gpt-4o', messages: [{ content: 'Hi' }] })
// @ts-expect-error A Responses function call requires arguments.
requests.estimateResponses({ model: 'gpt-4o', input: [{ type: 'function_call', name: 'look' }] })
// @ts-expect-error Responses accepts input items in an array.
estimator.estimateResponses({ model: 'gpt-4o', input: { role: 'user', content: 'Hi' } })
requests.estimateChatCompletions({
  model: 'gpt-4o',
  // @ts-expect-error A call needs a function or custom tool payload.
  messages: [{ role: 'assistant', tool_calls: [{ type: 'function' }] }],
})
// @ts-expect-error Parallel tool calls is a boolean option.
requests.estimateChatCompletions({ model: 'gpt-4o', messages, parallel_tool_calls: 'false' })
// @ts-expect-error Stored prompts cannot be counted.
estimator.estimateResponses({ model: 'gpt-4o', prompt: { id: 'stored' } })
// @ts-expect-error Responses requires a model even for plain text.
requests.estimateResponses({ input: 'Hi' })
// @ts-expect-error An Estimator also needs a model in the request.
estimator.estimateResponses({ input: 'Hi' })
// @ts-expect-error Instructions must be text when provided.
requests.estimateResponses({ model: 'gpt-4o', instructions: messages })
// @ts-expect-error Chat Completions requires messages.
requests.estimateChatCompletions({ model: 'gpt-4o' })
// @ts-expect-error Chat Completions takes system prompts in messages.
estimator.estimateChatCompletions({ model: 'gpt-4o', messages, system: 'Be brief' })
// @ts-expect-error A system prompt does not replace messages.
estimator.estimateMessages({ model: 'claude-next', system: 'Be brief' })

declare const RegistryClass: typeof Registry
export const _registry: Promise<Registry> = RegistryClass.fetch({ url: 'https://models.internal/v1', fetch })
export const _fromRegistry: Estimator = new EstimatorClass({ registry: RegistryClass.fromJson('') })
// @ts-expect-error A registry is made by `fromJson` or `fetch`.
new RegistryClass()

declare const addon: typeof native
const embedded = new addon.Estimator('[]')
embedded.estimateMessages(JSON.stringify({ model: 'claude-next', messages: [] }))
addon.estimateResponses('{"input":"Hi"}')
// @ts-expect-error The addon requires the custom models as JSON.
new addon.Estimator()
// @ts-expect-error Only the package wrapper serializes a request object.
addon.estimateChatCompletions({ model: 'gpt-4o', messages: [] })
