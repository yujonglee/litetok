# stopdividingbyfour

Estimate raw text locally by model ID, including models without dedicated weights.

```js
import { estimateText } from 'stopdividingbyfour'

estimateText('gemini-3.8-flash', 'Hello, world!')
// { count: 5, estimator: 'o200k_base', fallback: 'no_estimator' }
```

`fallback` is `null` for assigned weights, `'no_estimator'` for a known model without raw-text weights, and `'unknown_model'` for an unrecognized ID. The default substitute is `o200k_base`. Use `TextTokenizer.fromModel(id)` for strict lookup or choose a tokenizer by name.

```js
import { TextTokenizer, tokenizers } from 'stopdividingbyfour'

const tokenizer = new TextTokenizer('o200k_base')
tokenizer.countEstimate('Hello, world!') // fast, approximate
tokenizers() // every supported name
```

For a growing conversation, `tokenizer.prefix()` returns a checkpoint with `append(text)`, `estimate()` and `fork()`.

Pass the exact body of an OpenAI or Anthropic request to estimate all of it, including base64 images and tools:

```js
import { estimateChatCompletions, estimateMessages, estimateResponses } from 'stopdividingbyfour'

estimateMessages(body) // POST /v1/messages
estimateChatCompletions(body) // POST /v1/chat/completions
estimateResponses(body) // POST /v1/responses
// { total, text, image, audio, overhead, calibrated }
```

The model comes from the body. `calibrated` is `false` when the estimator was not measured on this model and shape of request. Missing text weights and unknown model IDs use the same substitutes as `estimateText`. An explicit registry exclusion still prevents text estimation. Framing and media resolve independently. Content whose tokens cannot be known from the body, such as an image URL, throws an error naming its place: `messages[0].content[1]`.

In Chat Completions, send `{ type: 'input_audio', input_audio: { format: 'wav', data: base64 } }` in message content. WAV (integer PCM or IEEE float) and MP3 clips contribute to `.audio` and `.total` using the model's audio rule for each clip.

Use `requestModels()` to list provider models. For a single Claude message, pass one user entry in `messages`. The result includes message overhead in `.total`.

### Static Gemini video

```js
import { Model, VideoCounter } from 'stopdividingbyfour'

const model = Model.fromId('gemini-3.5-flash')
model.countVideo(60_000) // 6,000 tokens
const video = VideoCounter.fromModel(model.id)
video.count(60_000, 'high', 0.5, false) // 8,550 tokens for 30 frames
```

Pass the duration in milliseconds after clipping. Static sampling defaults to one frame per
second and includes the soundtrack once. For silent video or separately counted audio, set
`includeAudio` to `false`. The sampling rate accepts 0.001 to 24 FPS in steps of 0.001.

Pass the effective FPS after capping it at the source frame rate. If the provider redirects
a retired model ID, use the model that processes the clip. These estimates use the model's
per-frame budget and about five tokens per timestamp.
Long clips and subsecond timestamps can cost more. Auto routing, agentic sampling and
transcripts require information beyond the clip duration.
[Google's video processing guide](https://ai.google.dev/gemini-api/docs/video-understanding)

### Video sampling by model

```js
import { VideoCounter } from 'stopdividingbyfour'

VideoCounter.fromModel('amazon.nova-pro-v1:0').count(60_000) // 17,280
const qwen = VideoCounter.fromModel('qwen3-vl-plus')
qwen.count(10_600, 'default', 2, false, { width: 1280, height: 720, sourceFrames: 318 }) // 6,536
const read = VideoCounter.fromModel('gpt-6.3-astra')
read.count(2000, 'default', undefined, true, { width: 768, height: 432, sampledFrames: 4 }) // 1,656
```

`Model.countVideo` takes the same arguments. Omit FPS for the model default. Supply
`sourceFrames` before sampling or `sampledFrames` for actual frames with FPS omitted.
MiMo needs source dimensions. Qwen files and BytePlus Seed also need the source frame
count. Count each OpenAI read separately at the returned dimensions before compression.
Local checkpoints count visual positions from selected frames. For grid processors, use
the aligned dimensions after resizing. Unsupported models and missing inputs raise errors.
See the [model guide](https://github.com/yujonglee/stopdividingbyfour/tree/main/crates/stopdividingbyfour#video-sampling-by-model)
for sampling limits and embedding models.

### Custom models

To use a model that is not built in, or to correct one that is, make an estimator with your own values. The numbers here are made up:

```js
import { Estimator } from 'stopdividingbyfour'

const estimator = new Estimator({
  models: [{ id: 'claude-next', base: 'claude-sonnet-5-5', framing: { reply: 7, tools: { present: 310 } } }],
})
estimator.estimateMessages({ ...body, model: 'claude-next' })
```

`base` is a model in `requestModels()`. It supplies the text and image counts, and every `framing` value you leave out. Leave `base` out to correct a built-in model, such as `claude-mythos-5`. The estimator supports all three request methods and keeps its custom models local to that instance. `calibrated` is always `false` for a custom model. Each value is an integer from 0 to 65535:

| Field                                      | Tokens added                                                                       |
| ------------------------------------------ | ---------------------------------------------------------------------------------- |
| `perMessage`                               | for every message                                                                  |
| `perName`                                  | for every message with a name                                                      |
| `reply`                                    | once per request                                                                   |
| `system`                                   | once, when there is a system prompt                                                |
| `tools.present`                            | once, when the request has tools                                                   |
| `tools.presentSerial`                      | in place of `present`, when `tool_choice` is `auto` with parallel calls turned off |
| `tools.choiceAny`, `tools.choiceTool`      | on top of `present`, when `tool_choice` is `any` or names a tool                   |
| `tools.singleCall`                         | for every message with one tool call                                               |
| `tools.parallelTurn`, `tools.parallelCall` | for every message with several tool calls, and for each of those calls             |
| `tools.perInput`                           | for every top-level input of a tool call                                           |

To measure a Claude model you have access to, send pairs of requests that differ in one thing to Anthropic's `/v1/messages/count_tokens`, and use the difference in `input_tokens`. For example, adding one tool gives `tools.present` plus the tokens of the tool itself, so subtract the `text` we estimate for it. A second one-word message gives `perMessage` plus the tokens of the word. For `reply`, take `perMessage` and the text from the total of a request with one message.

### Current model data

A release has the model data of its day. `Estimator.fetch` downloads the newest data, so fixes and new models arrive without an upgrade:

```js
const estimator = await Estimator.fetch({ models: [] })
estimator.registryVersion // null if the download failed
estimator.countEstimate('gpt-4o', 'Hello world')
```

- The top-level `estimateText` uses only the release's bundled data and ignores fetched registries and custom models. `estimator.countEstimate` uses the selected catalog and custom models and throws an error when no weights are assigned.
- A successful fetch selects a complete v1 catalog, including tokenizer mappings, weights, framing and media parameters. Custom models override it and can use a fetched `base`. Only a missing ID falls back to the bundled catalog. Existing estimators keep their original data.
- `registryVersion` identifies the loaded revision. Save the downloaded JSON to reuse the same catalog later.
- A failed download leaves the built-in data in use, and `registryError` says why.
- The SDK validates the entire snapshot before use. A model may support only some operations.
- Pass `url` to use a copy you serve at `<url>/latest.json`.
- Pass `fetch` to control the request: headers, a proxy, a retry or an `AbortSignal`. It is called with the URL only. Without it, the global `fetch` is used with a timeout of 3 seconds.

`Registry` is the data on its own. `Registry.fetch` takes the same `url` and `fetch`, and always rejects on a failure. `Registry.fromJson` uses no network, for a file you bundle or save:

```js
import { Estimator, Registry } from 'stopdividingbyfour'

const registry = await Registry.fetch({
  url: 'https://models.internal/v1',
  fetch: (url) => fetch(url, { headers: { authorization }, signal }),
})
await writeFile('registry.json', registry.json)

const estimator = new Estimator({
  registry: Registry.fromJson(await readFile('registry.json', 'utf8')),
})
```

Set these variables to control every download in the process, including those of your dependencies:

| Variable | Effect |
|---|---|
| `STOPDIVIDINGBYFOUR_REGISTRY_URL` | The base URL when the code gives none |
| `STOPDIVIDINGBYFOUR_OFFLINE` | Any nonempty value other than `0` stops every download, even with your own HTTP client |

Browsers have no environment variables. The constructors and the rest of the package never use the network. New counting algorithms require SDK support.

### Text and errors

Text is a string, or a `Uint8Array` of UTF-8 when you already have the bytes, such as a request body. Invalid sequences in bytes are counted byte by byte.

Errors throw an `Error` whose `code` is `'InvalidArg'`.

## Entries

The package is ESM-only and has two builds of the same Rust code with the same API and the same results.

| Import                                          | Build                                           | Runs in                                       |
| ----------------------------------------------- | ----------------------------------------------- | --------------------------------------------- |
| `stopdividingbyfour`, `stopdividingbyfour/wasm` | WebAssembly with separate registry support     | Node, Bun, Deno, browsers, Cloudflare Workers |
| `stopdividingbyfour/node`                       | Native addon, one optional package per platform | Node, Bun                                     |

The WebAssembly build is the default because it needs nothing from the platform. Neither is faster throughout: the native addon is about 1.5 times faster on long text, and the WebAssembly build is faster on short strings, where its lower call overhead shows. The WebAssembly build uses WebAssembly SIMD, which every current runtime has. On Cloudflare Workers the `workerd` export condition imports `stopdividingbyfour.wasm` as a module, since Workers cannot compile WebAssembly from bytes.

Bundlers with tree shaking can omit the registry WebAssembly module when you only import core APIs such as `TextTokenizer` or `estimateMessages`. Importing `Estimator` or `Registry` includes registry support.

The package estimates tokens locally using learned text weights and model-specific media formulas.

## Develop

From the repository root, run `mise exec -- pnpm install --frozen-lockfile` and `mise exec -- pnpm nx run stopdividingbyfour-node:build`. The build needs the `wasm32-unknown-unknown` Rust target. The WebAssembly module is built without `std`, an allocator or panic messages, then optimized with Binaryen. `mise exec -- pnpm nx run stopdividingbyfour-node:test` runs the same tests against each entry and checks that they agree. `mise exec -- pnpm nx run stopdividingbyfour-node:bench` times both entries across text shapes and sizes.
