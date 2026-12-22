# stopdividingbyfour

Fast token count estimates selected by tokenizer name, such as `cl100k_base`, `o200k_base` or `llama3`.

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

The model comes from the body. `calibrated` is `false` when the estimator was not measured on this model and shape of request. Content whose tokens cannot be known from the body, such as an image URL, throws an error naming its place: `messages[0].content[1]`.

Use `requestModels()` to list provider models. For a single nonempty Claude user message with default settings, call `estimateSingleUser('claude-sonnet-5-5', 'Summarize this paragraph.')`. The result includes message overhead.

Text is a string, or a `Uint8Array` of UTF-8 when you already have the bytes, such as a request body. Invalid sequences in bytes are counted byte by byte.

Errors throw an `Error` whose `code` is `'InvalidArg'`.

## Entries

The package is ESM-only and has two builds of the same Rust code with the same API and the same results.

| Import | Build | Runs in |
|---|---|---|
| `stopdividingbyfour`, `stopdividingbyfour/wasm` | WebAssembly, about 10 KB, inlined | Node, Bun, Deno, browsers, Cloudflare Workers |
| `stopdividingbyfour/node` | Native addon, one optional package per platform | Node, Bun |

The WebAssembly build is the default because it needs nothing from the platform. Neither is faster throughout: the native addon is about 1.5 times faster on long text, and the WebAssembly build is faster on short strings, where its lower call overhead shows. The WebAssembly build uses WebAssembly SIMD, which every current runtime has. On Cloudflare Workers the `workerd` export condition imports `stopdividingbyfour.wasm` as a module, since Workers cannot compile WebAssembly from bytes.

The package is estimate-only. Exact encoding is in the Rust crate, behind its `exact` feature.

## Develop

From the repository root, run `pnpm install --frozen-lockfile` and `pnpm exec nx run stopdividingbyfour-node:build`. The build needs the `wasm32-unknown-unknown` Rust target. The WebAssembly module is built without `std`, an allocator or panic messages, then optimized with Binaryen. `pnpm exec nx run stopdividingbyfour-node:test` runs the same tests against each entry and checks that they agree. `pnpm exec nx run stopdividingbyfour-node:bench` times both entries across text shapes and sizes.
