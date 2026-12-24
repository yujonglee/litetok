# Token counting server

Run from the repository root with `cargo run --locked --release -p stopdividingbyfour-server`.

## Endpoints

### `POST /count` (native)

Supply `model` and at least one of `text`, `image`, `audio`, or `video`. Each field accepts one item or an array of items. The response mirrors the supplied fields, preserving each array's length and order. Empty arrays return `[]`. Each item is estimated independently.

```sh
curl -H 'Content-Type: application/json' \
  -d '{"model":"gpt-4o","text":["Hello","","Hello, world!"],"image":{"width":512,"height":512,"detail":"low"}}' \
  http://127.0.0.1:3000/count
```

```json
{"text":[1,0,5],"image":85}
```

- `text` accepts a raw string. Use a provider route for messages, instructions and tools.
- `image` requires positive integer `width` and `height` in pixels. `detail` defaults to `auto` and also accepts `low` or `high`.
- `audio` takes `{"duration_ms":1000}` for a one-second clip.
- `video` requires `duration_ms`. Optional fields are `resolution` (default, low, medium or high), `fps`, `include_audio` (defaults to true), `width` and `height` together, `source_frames` and `sampled_frames`. [Sampling rules vary by model](../../crates/stopdividingbyfour/README.md#video-sampling-by-model). Set `include_audio` to false when counting a separate soundtrack.

The server estimates locally using the SDK. For text, `X-Tokenizer` identifies the weights. Models without a raw fit, including request-only models, use substitute weights. `X-Token-Count-Fallback` identifies `no_estimator` or `unknown_model` when applicable. Explicit text exclusions, invalid inputs and unsupported media return errors for the entire request.

When migrating, replace `texts` with an array under `text`, read counts by modality, and omit `tokenizer` and `mode`. Only [passthrough routes](#optional-upstream-passthrough-routes) contact providers.

### `POST /v1/chat/completions/input_tokens` (OpenAI Chat Completions shape)

This local counting endpoint takes a Chat Completions body and returns `{"object":"chat.completion.input_tokens","input_tokens":N}`.

Send each audio clip as standard base64 in `input_audio.data` with `format` set to `wav` (RIFF/WAVE integer PCM or IEEE float) or `mp3` (MPEG Layer III). This example includes one second of mono PCM.

```sh
curl -H 'Content-Type: application/json' \
  -d '{"model":"gpt-4o-audio-preview","messages":[{"role":"user","content":[{"type":"text","text":"Listen."},{"type":"input_audio","input_audio":{"format":"wav","data":"UklGRi4AAABXQVZFZm10IBAAAAABAAEACgAAAAoAAAABAAgAZGF0YQoAAACAgICAgICAgICA"}}]}]}' \
  http://127.0.0.1:3000/v1/chat/completions/input_tokens
```

The server reads complete WAV sample frames or MP3 frame headers and rounds each clip up to milliseconds. For WAV clips piped from tools such as ffmpeg, `0xffffffff` in the RIFF or `data` size field means the chunk extends to the end of the clip. The model's audio rule applies once per clip. For example, one second adds 10 tokens for `gpt-4o-audio-preview`. The body limit includes the base64 encoding. Invalid clips, unsupported formats, stored audio IDs and models without an audio counter return `422`.

#### Cohere

Use `/count` for raw text and `/v1/chat/completions/input_tokens` for a Cohere model ID with
`messages`. The local estimate targets [Chat](https://docs.cohere.com/reference/chat)
`usage.tokens.input_tokens` plus `usage.tokens.image_tokens`. Billing uses separate
`usage.billed_units`. The hosted [Tokenize](https://docs.cohere.com/reference/tokenize) endpoint
only takes text.

- A single `Hello` yielded 496 input tokens on Command A and 26 on Command A+. A leading
  system message replaces the first-turn wrapper. The estimate supports unnamed turns ending
  with a user message. Whitespace and adjacent text parts can change token boundaries.
- For a single text user turn with function definitions, Command A, A+, A Reasoning, R,
  R+, R7B and North Mini Code use measured wrappers plus the compact tool JSON. This
  approximates schema rendering.
- On a single user turn, the counter also recognizes one measured setting at a time on supported
  models. These include `safety_mode: "STRICT"`, `thinking: {"type":"disabled"}`, schema-free
  `response_format: {"type":"json_object"}`, and `documents` containing only `data.text`.
  On Command A, adding one `Hello` document to `Hello` raised the input count to 1,646.
  On A Reasoning, disabling thinking dropped it from 1,387 to 496.
  Combined settings, tool histories and unmeasured shapes use generic framing, which can miss
  substantial overhead. Tiny Aya and Aya Vision reported the same input count with and without
  documents in our probes.
- For [vision](https://docs.cohere.com/docs/image-inputs), send an inline image or use its
  dimensions with `/count`. A 1024 × 768 image in auto detail measured 1,287 image tokens
  on Command A Vision and 3,343 on Aya Vision 32B. Low detail measured 259 on both.
- [Embed](https://docs.cohere.com/docs/embeddings) v4 and v5 use separate image patch budgets.
  Embed v3 reports image units. The four image-only v3 IDs have no text checkpoint.
  Rerank, Parse and Transcribe text counts cover supplied strings only. They exclude document
  chunking, pages and audio duration.

### `POST /v1/responses/input_tokens` (OpenAI Responses shape)

Accepts a `POST /v1/responses` body: `input` (string or items), `instructions`, and `tools`. A string `input` counts as one user message, framing included. Returns `{"object":"response.input_tokens","input_tokens":N}` with `X-Tokenizer` and `X-Token-Count-Engine` response headers.

```sh
curl -H 'Content-Type: application/json' \
  -d '{"model":"gpt-4o","input":"Tell me a joke."}' \
  http://127.0.0.1:3000/v1/responses/input_tokens
```

### `POST /v1/messages/count_tokens` (Anthropic Messages shape)

Accepts a `POST /v1/messages` body: `system`, `messages` (text, thinking, images, `tool_use`, `tool_result`), and `tools`. Claude counts are calibrated on one user text message and approximate for anything more. Returns `{"input_tokens":N}` with the same metadata headers and Anthropic-formatted error responses.

```sh
curl -H 'Content-Type: application/json' \
  -d '{"model":"claude-sonnet-5-5","system":"You are a scientist","messages":[{"role":"user","content":"Hello, Claude"}]}' \
  http://127.0.0.1:3000/v1/messages/count_tokens
```

All three provider routes estimate locally using the model, framing, tools and supported media. Images sent as base64 are counted. Only Chat Completions accepts inline audio. Image URLs, files, PDFs, and stored conversations return `422` with the place in the body.

Valid text requests with an unknown model or missing counter use the SDK's substitute weights. The response identifies the local engine in `X-Token-Count-Engine`. Explicit registry exclusions and lookup failures still return errors.

### `POST /v1/models/{model}:countTokens` and `POST /v1beta/models/{model}:countTokens` (Gemini)

Both routes return a local `{"totalTokens":N}` estimate for text-only `contents` or `generateContentRequest` bodies. The [nine measured models](../../crates/stopdividingbyfour-registry/families/unknown/gemini.toml) use substitute raw-text weights plus the measured first turn, role transitions and system instruction. Other models use one role token per turn. For Google's count, including tools and media, use the [passthrough routes](#optional-upstream-passthrough-routes).

Sampling settings such as `temperature` and `maxOutputTokens` are accepted. Use passthrough for structured output. On Gemini 4 Carbon, setting `responseMimeType` to `application/json` raised the measured cost of one `Hello` user turn from 35 to 102 tokens.

### `GET /healthz`

Returns `{"status":"ok"}`.

### Optional upstream passthrough routes

Each route requires its own server-side API key. The server forwards the raw JSON body and returns the upstream status, content type, and body with `X-Token-Count-Engine: passthrough`. Routes without a key return `404`.

- `OPENAI_API_KEY` enables `POST /v1/passthrough/responses/input_tokens` on `OPENAI_BASE_URL` (default `https://api.openai.com`).
- `MISTRAL_API_KEY` enables `POST /v1/passthrough/mistral/responses/input_tokens` on `MISTRAL_BASE_URL` (default `https://api.mistral.ai`). The server sends the request to [Mistral's Responses API](https://docs.mistral.ai/inference/conversations/responses#count-input-tokens) at `/v1/responses/input_tokens`.
- `ANTHROPIC_API_KEY` enables `POST /v1/passthrough/messages/count_tokens` on `ANTHROPIC_BASE_URL` (default `https://api.anthropic.com`) with `ANTHROPIC_VERSION` (default `2023-06-01`, or the caller's `anthropic-version` header).

```sh
curl -H 'Content-Type: application/json' \
  -d '{"model":"mistral-large-4","input":"Hello, Mistral"}' \
  http://127.0.0.1:3000/v1/passthrough/mistral/responses/input_tokens
```

Set `GEMINI_API_KEY` to enable `POST /v1/passthrough/models/{model}:countTokens` and `POST /v1beta/passthrough/models/{model}:countTokens`. The server forwards the raw [Gemini countTokens request](https://ai.google.dev/api/tokens) to the same API version at `GEMINI_BASE_URL` (default `https://generativelanguage.googleapis.com`) with the configured key in `x-goog-api-key`.

```sh
curl -H 'Content-Type: application/json' \
  -d '{"contents":[{"parts":[{"text":"Hello, Gemini!"}]}]}' \
  http://127.0.0.1:3000/v1beta/passthrough/models/gemini-4-carbon:countTokens
```

The response preserves Google's status, content type and body, including `totalTokens` and any modality breakdown. The server adds `X-Token-Count-Engine: passthrough`.

With `COHERE_API_KEY`, `POST /v1/passthrough/tokenize` forwards `{"model":"command-a-03-2025","text":"Hello"}` to [Cohere Tokenize](https://docs.cohere.com/reference/tokenize) at `/v1/tokenize` on `COHERE_BASE_URL` (default `https://api.cohere.com`). Count the returned `tokens` array for the exact text length. Cohere accepts 1–65,536 characters and can recognize literal special tokens. Use this route for provider token IDs. Local raw estimates treat control strings as plain text.

With `GROK_API_KEY`, `POST /v1/passthrough/tokenize-text` forwards the JSON body to `GROK_BASE_URL` (default `https://api.x.ai`) at `/v1/tokenize-text`. For example, `{"model":"grok-build-latest","text":"hello"}` returns xAI's response including the `token_ids` array. The server preserves the requested alias and upstream status.

## Configuration

Set `TOKENIZER_SOURCES` to a TOML file to add private raw-text aliases. An alias replaces any provider framing and counting endpoint associated with that ID.

```toml
[[source]]
kind = "alias"
models = ["acme/chat"]
tokenizer = "cl100k_base"
```

- `BIND_ADDR` defaults to `127.0.0.1:3000`.
- `TOKENIZER_CATALOG_DIR` defaults to the registry's `families` directory in the build checkout. Model IDs assigned to single-user request estimators must be compiled into the server binary. Media rules always come from the binary.
- `MAX_CONCURRENT_REQUESTS` defaults to `32`.
- `BODY_LIMIT_BYTES` defaults to `2097152` (2 MiB).
- `BODY_TIMEOUT_SECS` defaults to `30`.

## Container

Build the server image from the repository root.

```sh
docker build -f apps/server/Dockerfile -t stopdividingbyfour-server .
docker run --rm -p 3000:3000 stopdividingbyfour-server
```

[`apps/server-worker`](../server-worker) runs this image on [Cloudflare Containers](https://developers.cloudflare.com/containers/). One `basic` instance handles every request and stops after 10 minutes without traffic. It has no public URL. These tasks need Docker, and deploying also needs a Workers Paid plan:

```sh
mise exec -- pnpm nx run @stopdividingbyfour/server-worker:dev
mise exec -- pnpm nx run @stopdividingbyfour/server-worker:deploy
```

[`server.yaml`](../../.github/workflows/server.yaml) deploys it when a push to `main` changes the server, its crates, or the Worker. It uploads the `OPENAI_API_KEY` and `ANTHROPIC_API_KEY` Actions secrets and the optional `COHERE_API_KEY`, `GEMINI_API_KEY`, `MISTRAL_API_KEY`, and `GROK_API_KEY`. Removing an optional secret from Actions clears its value on the next deployment. The Worker passes these secrets to the container at startup. A running container picks up a changed key the next time it starts.

While the container starts, HTTP requests wait up to 25 seconds and then get a `503` with `Retry-After`. The startup continues for the next request. A container that is still unhealthy after 60 seconds is stopped, and the next request starts a new one. The Worker logs each startup with its duration and image, and each failure with its reason.

Call it from another Worker in the same account by adding a service binding to that Worker's `cloudflare.config.ts`:

```ts
env: { TOKENIZER: bindings.worker({ worker: 'stopdividingbyfour-server' }) }
```

The binding has a typed RPC method for text estimates and explicit Grok or Cohere passthrough. Its types are in [`packages/tokenizer-contract`](../../packages/tokenizer-contract/src/index.ts):

```ts
const result = await env.TOKENIZER.count({ model: 'Qwen/Qwen3-8B', text }, { startupWaitMs: 2000 });
```

It also serves the HTTP API. The URL's host is ignored:

```ts
const response = await env.TOKENIZER.fetch('http://tokenizer/count', {
  method: 'POST',
  headers: { 'Content-Type': 'application/json' },
  body: JSON.stringify({ model: 'Qwen/Qwen3-8B', text }),
});
```
