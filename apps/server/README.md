# Token counting server

Run from the repository root with `cargo run --locked --release -p stopdividingbyfour-server`.

## Endpoints

### `POST /count` (native)

Takes `mode` (`auto`, `estimate`, or `exact`, defaulting to `auto`), exactly one of `model` or `tokenizer`, and exactly one of `text`, `texts`, or `messages`.

`text` and `texts` count raw text without message framing. Each entry in `texts` is independent. Empty strings contribute zero. Models with only a request estimator, including Claude, use the same substitute raw-text weights as Rust’s `estimate_text`. Use `messages` or the provider’s request endpoint to include framing.

```sh
curl -H 'Content-Type: application/json' \
  -d '{"model":"gpt-4o","mode":"exact","text":"Hello, world!"}' \
  http://127.0.0.1:3000/count
```

```json
{"tokenizer":"o200k_base","mode":"exact","engine":"tiktoken","count":4,"fallback":null}
```

For a valid `model` ID, `estimate` and `auto` use substitute weights when the requested mode has no counter. `auto` first tries the model's normal counting path, including any [configured provider fallback](#provider-counting-fallback). Explicit `tokenizer` selections and `exact` mode require a matching counter. Lookup failures such as a registry outage still return errors.

Local estimates identify the weights in `estimator`. A `fallback` of `null` means the server used the normal counting path. A known model without a usable estimator gets `"no_estimator"`, and an unrecognized model gets `"unknown_model"`. For example, with provider fallback disabled, `{"model":"gemini-3.8-flash","text":"Hello, world!"}` returns

```json
{"tokenizer":"o200k_base","mode":"estimate","engine":"estimate","count":5,"estimator":"o200k_base","fallback":"no_estimator"}
```

### `POST /v1/chat/completions/input_tokens` (OpenAI Chat Completions shape)

This local counting endpoint takes a Chat Completions body and returns `{"object":"chat.completion.input_tokens","input_tokens":N}`. It uses local counters in every mode, including when provider fallback is enabled.

Send each audio clip as standard base64 in `input_audio.data` with `format` set to `wav` (RIFF/WAVE integer PCM or IEEE float) or `mp3` (MPEG Layer III). This example includes one second of mono PCM.

```sh
curl -H 'Content-Type: application/json' \
  -d '{"model":"gpt-4o-audio-preview","messages":[{"role":"user","content":[{"type":"text","text":"Listen."},{"type":"input_audio","input_audio":{"format":"wav","data":"UklGRi4AAABXQVZFZm10IBAAAAABAAEACgAAAAoAAAABAAgAZGF0YQoAAACAgICAgICAgICA"}}]}]}' \
  http://127.0.0.1:3000/v1/chat/completions/input_tokens
```

The server reads complete WAV sample frames or MP3 frame headers and rounds each clip up to milliseconds. For WAV clips piped from tools such as ffmpeg, `0xffffffff` in the RIFF or `data` size field means the chunk extends to the end of the clip. The model's audio rule applies once per clip even in `exact` text mode. For example, one second adds 10 tokens for `gpt-4o-audio-preview`. The body limit includes the base64 encoding. Invalid clips, unsupported formats, stored audio IDs and models without an audio counter return `422`.

### `POST /v1/responses/input_tokens` (OpenAI Responses shape)

Accepts a `POST /v1/responses` body: `input` (string or items), `instructions`, and `tools`. A string `input` counts as one user message, framing included. Returns `{"object":"response.input_tokens","input_tokens":N}` with `X-Tokenizer`, `X-Token-Count-Mode`, and `X-Token-Count-Engine` response headers.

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

All three provider endpoints default to `auto` mode (exact via `tiktoken` or Hugging Face when available, falling back to the `stopdividingbyfour` estimator for closed models like Claude). Override per request with `?mode=exact|estimate|auto` or the `X-Token-Count-Mode` header. Images sent as base64 are counted. Only Chat Completions accepts inline audio. Image URLs, files, PDFs, and stored conversations return `422` with the place in the body.

In `auto` and `estimate` mode, valid text requests with an unknown model or missing counter use the SDK's substitute weights. The response identifies the local engine in `X-Token-Count-Engine`. Explicit registry exclusions and lookup failures still return errors.

### `POST /v1/models/{model}:countTokens` and `POST /v1beta/models/{model}:countTokens` (Gemini)

Both routes return a local `{"totalTokens":N}` estimate for text-only `contents` or `generateContentRequest` bodies. The [nine measured models](../../crates/stopdividingbyfour-registry/families/unknown/gemini.toml) use substitute raw-text weights plus the measured first turn, role transitions and system instruction. Other models use one role token per turn. Exact mode returns `422`. For Google's count, including tools and media, use the [passthrough routes](#optional-upstream-passthrough-routes).

Sampling settings such as `temperature` and `maxOutputTokens` are accepted. Use passthrough for structured output. On Gemini 4 Carbon, setting `responseMimeType` to `application/json` raised the measured cost of one `Hello` user turn from 35 to 102 tokens.

Native `/count` messages use the same estimator. Leading system messages form one instruction, and `assistant` maps to `model`. A single `Hello` user turn estimates 35 tokens on Gemini 4 Carbon and 2 on Flash 3.8.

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

The response preserves Google's status, content type and body, including `totalTokens` and any modality breakdown. The server adds `X-Token-Count-Engine: passthrough`. These routes work independently of `COUNT_API_FALLBACK`.

With `GROK_API_KEY`, `POST /v1/passthrough/tokenize-text` forwards the JSON body to `GROK_BASE_URL` (default `https://api.x.ai`) at `/v1/tokenize-text`. For example, `{"model":"grok-build-latest","text":"hello"}` returns xAI's response including the `token_ids` array. The server preserves the requested alias and upstream status. This route sends text to xAI independently of `COUNT_API_FALLBACK`.

### Provider counting fallback

With `COUNT_API_FALLBACK=true`, a model that has no local tokenizer or estimator is counted by its provider. **This sends the request's text to OpenAI, Anthropic, Mistral or Google.** It is off by default, and needs that provider's API key.

It applies to `auto` mode on `/count`, Responses and Anthropic Messages, for models listed under [`[[count_api]]`](../../crates/stopdividingbyfour-registry/families/README.md#provider-counting) in the catalog. `exact` and `estimate` never send anything. The response has the engine `api` and the mode `estimate`.

- **Provider endpoints** forward the body, without fields such as `max_tokens` that only affect the reply. Responses routes OpenAI and Mistral models by their catalog entry. Messages accepts Anthropic models.
- **`/count` with `messages`** sends one request for OpenAI, Mistral and Anthropic models. Messages with a `name` return `422` on this path. Gemini uses the local fallback for this input.
- **`/count` with `text` or `texts`** sends one request per text, 32 at most, and subtracts the model's `single_message_overhead`. A model without one returns `422`.

With `MISTRAL_API_KEY` and fallback enabled, `codestral-2508`, `codestral-latest`, `mistral-code-latest` and `mistral-code-fim-latest` use Mistral's Responses counter. For example, this request subtracts the three tokens measured for one user message. Use the Mistral passthrough route for a full Responses count on models that have local tokenizers.

```sh
curl -H 'Content-Type: application/json' \
  -d '{"model":"codestral-latest","text":"Hello, Mistral"}' \
  http://127.0.0.1:3000/count
```

Local messages, Chat Completions and Responses use Mistral role controls for Codestral 25.08, Medium 3.5, Small 4, Large 4 and Mistral 5 Flash and Nano. The first user turn adds 3 tokens for Codestral and 15 for the other models. Each additional assistant/user pair adds 3 plus content. Local Codestral estimates use substitute text weights. Framing and function schema costs are estimates even when a local tokenizer counts the text exactly.

With `GEMINI_API_KEY` and fallback enabled, `/count` uses v1beta for raw `text` or `texts` on [nine Gemini IDs](../../crates/stopdividingbyfour-registry/families/unknown/gemini.toml). For full Gemini requests with `contents` or `generateContentRequest`, use the [countTokens passthrough routes](#optional-upstream-passthrough-routes).

For example, `{"model":"gemini-4-carbon","text":"Hello, Gemini!"}` returned 4 tokens. The same text sent to countTokens as a single user turn returned 38 including framing.

## Engines

- **`estimate`** (`stopdividingbyfour`): Compiled linear-regression estimator; works for all compiled tokenizers including closed models. Small payloads run inline without spawning a blocking task.
- **`tiktoken`** (`tiktoken-rs`): Exact BPE for `o200k_base`, `o200k_harmony`, `cl100k_base`, `p50k_base`, `p50k_edit`, `r50k_base`, and `gpt2`.
- **`huggingface`** (`tokenizers`): Exact tokenization with the requested checkpoint’s `tokenizer.json`. Pinned files use SHA-256 verification and mirror fallback. Literal special-token strings count as text; padding, truncation, and chat templates are disabled.
- **`sentencepiece`** and **`tekken`** count raw text with Mistral’s pinned tokenizer files. The server skips chat templates and automatic beginning and end tokens.
- **`api`**: The provider's counting endpoint, only with the [fallback](#provider-counting-fallback) on.

## Cache and configuration

The server checks custom aliases, then bundled providers and pins, then public Hugging Face repositories. For an unlisted `owner/repo`, the first request sends the repository ID to the Hub and downloads metadata and tokenizer data at the resolved revision. The [catalog rules](../../crates/stopdividingbyfour-registry/families/README.md#adding-a-model) determine whether an estimator can be reused.

Concurrent requests share a load per pinned digest or discovered repository. The server caches missing repositories for up to 60 seconds, so a newly published repository may take a minute to appear. Parsed tokenizers expire after idle timeout or under capacity pressure. Pinned files stay on disk. After eviction the server resolves a discovered repository’s revision again.

Set the optional `HF_TOKEN` environment variable to use [authenticated Hub rate limits](https://huggingface.co/docs/hub/rate-limits) for metadata and file requests. The server and trainer use anonymous requests when the variable is absent or blank. Discovery accepts public, ungated repositories. A failed configuration request leaves the parsed tokenizer available for exact counting. Estimate requests retry verification with exponential backoff and jitter, starting at 5–10 seconds and increasing to at most a minute.

Set `TOKENIZER_SOURCES` to a TOML file to add private raw-text aliases or override [Hub configuration rules](../../crates/stopdividingbyfour-registry/families/sources.toml). An alias replaces any provider framing and counting endpoint associated with that ID.

```toml
[[source]]
kind = "alias"
models = ["acme/chat"]
tokenizer = "cl100k_base"
```

- `BIND_ADDR` defaults to `127.0.0.1:3000`.
- `TOKENIZER_CATALOG_DIR` defaults to the registry's `families` directory in the build checkout. Model IDs assigned to single-user request estimators must be compiled into the server binary. Media rules always come from the binary, including for Hub discoveries.
- `TOKENIZER_CACHE_DIR` defaults to `target/tokenizers`. Prepopulate files named by lowercase SHA-256 digest.
- `TOKENIZER_CACHE_BYTES` defaults to `134217728` (128 MiB).
- `TOKENIZER_CACHE_IDLE_SECS` defaults to `900` (15 minutes).
- `MAX_CONCURRENT_REQUESTS` defaults to `32`.
- `MAX_CONCURRENT_LOADS` defaults to `2`.
- `BODY_LIMIT_BYTES` defaults to `2097152` (2 MiB).
- `BODY_TIMEOUT_SECS` defaults to `30`.
- `COUNT_API_FALLBACK` defaults to `false`.

## Container

[`Dockerfile`](Dockerfile) includes the tokenizers for common Qwen, Llama, DeepSeek, and GLM models. Others download on first use. Build from the repository root:

```sh
docker build -f apps/server/Dockerfile -t stopdividingbyfour-server .
docker run --rm -p 3000:3000 stopdividingbyfour-server
```

[`apps/server-worker`](../server-worker) runs this image on [Cloudflare Containers](https://developers.cloudflare.com/containers/). One `basic` instance handles every request and stops after 10 minutes without traffic. It has no public URL. These tasks need Docker, and deploying also needs a Workers Paid plan:

```sh
mise exec -- pnpm nx run @stopdividingbyfour/server-worker:dev
mise exec -- pnpm nx run @stopdividingbyfour/server-worker:deploy
```

[`server.yaml`](../../.github/workflows/server.yaml) deploys it when a push to `main` changes the server, its crates, or the Worker. It uploads the `OPENAI_API_KEY` and `ANTHROPIC_API_KEY` Actions secrets and the optional `GEMINI_API_KEY`, `MISTRAL_API_KEY`, `GROK_API_KEY`, and `HF_TOKEN`. Removing an optional secret from Actions clears its value on the next deployment. The Worker passes these secrets to the container at startup. A running container picks up a changed key the next time it starts.

While the container starts, HTTP requests wait up to 25 seconds and then get a `503` with `Retry-After`. The startup continues for the next request. A container that is still unhealthy after 60 seconds is stopped, and the next request starts a new one. The Worker logs each startup with its duration and image, and each failure with its reason.

Call it from another Worker in the same account by adding a service binding to that Worker's `cloudflare.config.ts`:

```ts
env: { TOKENIZER: bindings.worker({ worker: 'stopdividingbyfour-server' }) }
```

The binding has a typed RPC method for exact counts. Its types are in [`packages/tokenizer-contract`](../../packages/tokenizer-contract/src/index.ts):

```ts
const result = await env.TOKENIZER.countExact({ model: 'Qwen/Qwen3-8B', text }, { startupWaitMs: 2000 });
```

It also serves the HTTP API. The URL's host is ignored:

```ts
const response = await env.TOKENIZER.fetch('http://tokenizer/count', {
  method: 'POST',
  headers: { 'Content-Type': 'application/json' },
  body: JSON.stringify({ model: 'Qwen/Qwen3-8B', mode: 'exact', text }),
});
```
