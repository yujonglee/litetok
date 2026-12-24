# stopdividingbyfour

Estimate token usage locally with learned text weights, model-specific media formulas and request framing.
Image estimates depend on the dimensions and detail level. With `auto`, the model’s default rule can differ from the provider’s choice.

Estimate raw text by model ID, including models without dedicated weights.

```rust
use stopdividingbyfour::{estimate_text, TextFallback};

let result = estimate_text("gemini-3.8-flash", "Hello, world!")?;
assert_eq!(result.count, 5);
assert_eq!(result.estimator, "o200k_base");
assert_eq!(result.fallback, Some(TextFallback::NoEstimator));
```

`fallback` is `None` for assigned weights, `NoEstimator` for a known model without raw-text weights, and `UnknownModel` for an unrecognized ID. The default substitute is `o200k_base`. Reduced builds without `qwen3` prefer `llama3` for that family. A reduced build uses the first available raw-text estimator if the preferred weights are missing. Invalid IDs and builds without any raw-text weights return an error.

Use `TextTokenizer` for strict lookup by model ID or tokenizer name.

```rust
use stopdividingbyfour::TextTokenizer;

let tokenizer = TextTokenizer::from_model("gpt-4o")?;    // resolves to o200k_base
let tokenizer = TextTokenizer::from_name("o200k_base")?; // or look up by tokenizer name directly
let n = tokenizer.count_estimate("Hello, world!");   // feature `estimate`, on by default
```

An unknown tokenizer name or model ID returns an error. A build knows only the models it can count, so a model whose tokenizer is not compiled in returns `Error::UnknownModel` too, without falling back to another tokenizer. Claude models have request estimates but no text tokenizer, so `TextTokenizer::from_model` returns `Error::UnsupportedTokenizer` for them.

## Estimating text and messages

`count_estimate` takes any `Countable`: a text, several texts, or chat messages
with the framing you choose. Each text is counted on its own and the counts are added, which is
not the count of the texts joined together.

```rust
use stopdividingbyfour::{Framing, Message, Messages};

tokenizer.count_estimate(["part one", "part two"]);

let messages = [
    Message { role: "system", name: None, content: "You are helpful." },
    Message { role: "user", name: Some("ana"), content: "Hello, world!" },
];
// Role, content and name of every message, plus 3 per message, 1 per name and 3 for the reply.
tokenizer.count_estimate(Messages { messages: &messages, framing: Framing::OPENAI });
```

stopdividingbyfour does not know which framing a model uses, so the caller passes it. To count your own
request type in one call, implement `Countable` on it:

```rust
impl stopdividingbyfour::Countable for MyRequest {
    fn texts(&self, each: &mut dyn FnMut(&str)) {
        each(&self.system);
        self.turns.iter().for_each(|turn| each(&turn.text));
    }
    fn overhead(&self) -> usize { 3 * self.turns.len() + 3 }
}
```

## Static Gemini video

```rust
use stopdividingbyfour::{ContentPart, Model, VideoInput, VideoResolution};

let model = Model::from_id("gemini-3.5-flash").unwrap();
let clip = VideoInput::from_secs(60);
assert_eq!(model.count_video(clip).unwrap(), 6000);
let parts = [ContentPart::Text("Summarize"), ContentPart::Video(clip)];
let tokens = model.count_estimate(parts).unwrap();
assert_eq!((tokens.video, tokens.audio), (6000, 0));

let frames = clip.with_resolution(VideoResolution::High)
    .with_audio(false).with_fps(0.5).unwrap();
assert_eq!(model.count_video(frames).unwrap(), 8550);
```

Use `VideoInput::from_ms` for the duration in milliseconds after clipping. Static sampling
defaults to one frame per second and includes the soundtrack once. For silent video or
separately counted audio, use `.with_audio(false)`. The sampling rate accepts 0.001 to 24 FPS
in steps of 0.001.

Pass the effective FPS after capping it at the source frame rate. If the provider redirects
a retired model ID, use the model that processes the clip. These estimates use the model's
per-frame budget and about five tokens per timestamp.
Long clips and subsecond timestamps can cost more. Auto routing, agentic sampling and
transcripts require information beyond the clip duration.
[Google's video processing guide](https://ai.google.dev/gemini-api/docs/video-understanding)

`VideoCounter::from_model` resolves supported IDs in the bundled SDK. Video counting uses
the SDK's bundled rules even with a fetched registry, because v1 has no video field.
A custom `ModelSpec` can opt into a counter with `with_video`.
Partial frames and fractional audio tokens round up independently.

| Gemini | Default | Low | Medium | High | Soundtrack per second |
| --- | ---: | ---: | ---: | ---: | ---: |
| 2.0 / 2.5 | 258 | 66 | 258 | 258 | 32 |
| 3 / 4 | 70 | 70 | 70 | 280 | 25 |

Frame budgets exclude the timestamp allowance. For Gemini 2.x the counter follows the
[Google Cloud video guide](https://docs.cloud.google.com/gemini/platform/models/capabilities/video-understanding).
The [Gemini API resolution table](https://aistudio.google.com/docs/media-resolution?generate-content=true#token-counts)
lists two fewer tokens per frame for 2.5 (256 or 64). The counter uses the resolution
table for Gemini 3 and 4, including the audio rate.

## Video sampling by model

```rust
use stopdividingbyfour::{VideoCounter, VideoInput};

let nova = VideoCounter::from_model("amazon.nova-pro-v1:0").unwrap();
assert_eq!(nova.count_ms(60_000).unwrap(), 17_280);

let qwen = VideoCounter::from_model("qwen3-vl-plus").unwrap();
let file = VideoInput::from_ms(10_600).with_dimensions(1280, 720).with_source_frames(318);
assert_eq!(qwen.count(file).unwrap(), 6536);

let astra = VideoCounter::from_model("gpt-6.3-astra").unwrap();
let read = VideoInput::from_secs(2).with_dimensions(768, 432).with_sampled_frames(4);
assert_eq!(astra.count(read).unwrap(), 1656);
```

Use the clipped duration. For a file, `source_frames` is the number of frames before
sampling. For a frame array or tool read, set `sampled_frames` and omit both FPS and
`source_frames`. Supply width and height together. Incomplete inputs return an error.
In C, pass zero for FPS to use the model default in both `stopdividingbyfour_video_count`
and `stopdividingbyfour_video_count_with_metadata`. Use the latter for models that
require dimensions or frame counts, with zero for each omitted field.

| Model or processor | Inputs and estimate |
| --- | --- |
| Nova Lite and Pro v1 | 288 tokens per second up to 960 sampled frames, then a uniform 960. Embedded audio is ignored. |
| Nova Premier and Nova 2 Lite | One FPS through 3,200 and 960 frames respectively. Longer clips return an error because AWS leaves their sampling unclear. |
| MiMo v2.6 | Source dimensions, default 2 FPS. High selects the max budget. Includes timestamps, markers and optional audio. |
| Qwen3-VL Plus, 3.5–3.8 and Omni | Source dimensions and frame count for files. Native FPS is inferred from duration. Preselected frames also work. Uses DashScope default per-frame limits and the published maximum total pixel budget. Only Omni adds audio. |
| Perceptron Mk1 and BytePlus Seed | Source dimensions. Seed also needs source frame count. Estimates the adaptive visual budget before compression and timestamp text. Seed Lite and Mini can include audio. |
| GPT-6.3 Astra | One actual read at its returned dimensions, before compression. Use the audio duration and count repeated reads separately. |
| Gemini Embedding 2 | Developer API caps at 32 frames over at most 120 seconds and ignores audio. Use the SDK alias `vertex_ai/gemini-embedding-2` for Cloud, up to 120 frames with optional audio and timestamps. |
| Voyage multimodal 3.5 | Submitted dimensions and frame count or FPS after optimization. The basic client estimate drops an unpaired last frame. |
| Jina Omni | File dimensions and source count capped at 32 frames, or dimensions and supplied frame count for arrays. |
| Marengo 3.5 | Duration and optional soundtrack, using the Twelve Labs embedding pricing calculator. |
| Local checkpoints | Actual sampled frames. Fixed-size processors such as InternVL and LLaVA assume default preprocessing. Gemma 4 uses source dimensions. Grid processors such as Kimi, Qwen, MiniMax, GLM, Muse, Cosmos, Nemotron Omni and Hy4 require aligned processed dimensions. |

Local processor counts cover visual positions before pruning. Count timestamp text, chat
wrappers and separate audio inputs independently. Hosted services can use different
preprocessing. For dynamic keyframes, unknown reads or provider-specific compression,
use the provider's token counter or reported usage. Duration-billed services have no
input-token conversion here.

## Provider request bodies

With the `providers` feature, pass the JSON body of an OpenAI, Anthropic or Gemini request. Gemini also takes the bare model ID from the URL.

```rust
use stopdividingbyfour::providers;

let count = providers::estimate_messages(&body)?; // POST /v1/messages
providers::estimate_chat_completions(&body)?;     // POST /v1/chat/completions
providers::estimate_responses(&body)?;            // POST /v1/responses
let gemini: providers::GenerateContent = serde_json::from_str(&body)?;
gemini.estimate("gemini-4-carbon")?;             // Gemini countTokens (text only)

count.total();    // count.tokens has text, image, audio and overhead
count.calibrated; // false when the estimator was not measured on this model and shape of request
```

Requests use the model's trained request fit or raw weights when available. Missing weights and
unknown model IDs use the same substitutes as `estimate_text` and return `calibrated: false`.
An explicit registry exclusion still prevents text estimation. Framing and media resolve
independently. Gemini uses one role token per turn when measured framing is unavailable.

Images sent as base64 are counted. Content whose tokens cannot be
known from the body, such as an image URL, is an error naming its place: `messages[0].content[1]`.

For Mistral, use `estimate_text("mistral-large-4", "x")` for raw text and
`providers::estimate_responses(r#"{"model":"mistral-large-4","input":"x"}"#)` for a user turn.
The latter adds 15 tokens of framing. The bundled Responses estimator uses substitute raw-text
weights for Codestral 25.08 and adds its measured 3-token user frame.

For Chat Completions, use `{"type":"input_audio","input_audio":{"format":"wav","data":"<base64>"}}`
in message content. The estimator reads WAV (integer PCM or IEEE float) and MP3 clips and
applies the model's audio rule to each duration. Stored audio IDs require the original clip.
To count your own request type with message boundaries, implement `Request` and call `Model::estimate_request`.

To use a model that is not built in, or to correct one that is, add it to an `Estimator`. The numbers here are made up:

```rust
use stopdividingbyfour::{providers::Estimator, CustomModel};

let mut model = CustomModel::new("claude-next", "claude-sonnet-5-5")?;
model.framing.reply = 7;
model.framing.tools.present = 310;
let estimator = Estimator::builder().model(model).build()?;
estimator.estimate_messages(&body)?;
```

The second ID is the base, one of `request_models()`. It supplies the text and image counts and the
starting `framing`. To correct a built-in model, pass its ID twice. `calibrated` is always `false` for
a custom model.

A release has the model data of its day. With the `fetch` feature, `Registry::fetch` downloads the
newest data, so fixes and new models arrive without an upgrade:

```rust
use stopdividingbyfour::providers::{Estimator, Registry};

let mut builder = Estimator::builder();
match Registry::fetch() {
    Ok(registry) => builder = builder.registry(registry),
    Err(error) => eprintln!("using the built-in model data: {error}"),
}
let estimator = builder.build()?;
```

The top-level `estimate_text` uses only the release's bundled data and ignores fetched registries
and custom models. `estimator.count_estimate("gpt-4o", "Hello world")` uses the selected catalog
and custom models and returns an error when no weights are assigned.

A successful fetch selects one complete v1 catalog. `estimator.model(id)` returns an owned handle
with the same framing and media formulas, even after a later fetch.
Models added with `model` take precedence. For capabilities covered by v1, only a missing ID
falls back to the bundled catalog. `Registry::fetch` uses `ureq` and blocks for up to
3 seconds. `Registry::request` chooses the base URL and HTTP client:

```rust
let request = Registry::request().url("https://models.internal/v1");
let registry = request.fetch_with(&|url: &str| my_get(url))?;
```

- `fetch_with` takes a closure, a `ureq::Agent` (with the `fetch` feature), or your own `HttpClient`.
  It does not need the `fetch` feature.
- The SDK downloads `latest.json` from the base URL. `registry.version()` identifies the loaded revision.
- For an async client, download `request.target()?` and pass the body to `Registry::from_json`.
- `registry.json()` is the file, to save. `Registry::from_json` reads it without the network.

Set these variables to control every download in the process, including those of your dependencies:

| Variable | Effect |
|---|---|
| `STOPDIVIDINGBYFOUR_REGISTRY_URL` | The base URL when the code gives none |
| `STOPDIVIDINGBYFOUR_OFFLINE` | Any nonempty value other than `0` stops every download, even with your own HTTP client |

New counting algorithms require SDK support.

## Features

| Feature | Adds |
|---|---|
| `std` (default) | The standard library. Without it the crate is `no_std` and needs `alloc`. `providers`, `fetch`, `pyo3` and `napi` turn it on |
| `estimate` (default) | `count_estimate`, `prefix` and the estimator weights, 92 bytes per tokenizer |
| `sniff` (default) | `image_dimensions` and `sniff_step` for image headers, and `AudioFormat::duration_ms` for WAV and MP3 clips |
| `all-tokenizers` (default) | every tokenizer in the registry |
| `albert`, `arctic`, `baichuan2`, `bert-cased`, `bert-multilingual-cased`, `bert-uncased`, `bge-m3`, `bloom`, `cl100k_base`, `claude-4.7-5.x`, `cohere-command-a`, `cohere-rerank-english-v3`, `cohere-rerank-multilingual-v3`, `cohere-tiny-aya`, `command-a-plus`, `deberta-v3`, `deepseek-coder`, `deepseek-llm`, `deepseek-v2`, `deepseek-v3`, `ergo`, `ernie-4.5`, `ernie-5.5`, `falcon`, `falcon-h1`, `falcon3`, `flan-t5`, `flint`, `gemma2-sp`, `gemma3-sp`, `gemma4-json`, `glm-4`, `glm-5`, `gpt-neox`, `granite3`, `granite4.2`, `grok-4.20`, `grok-4.7`, `hunyuan`, `hy-mt2`, `hy4`, `inkling2`, `internlm2.5`, `lfm2`, `lfm3`, `ling3`, `llama-sp`, `llama3`, `minimax-m2`, `mistral-7b`, `mistral-large-2411`, `mistral-large-4`, `mistral-nemo`, `mistral-small-2501`, `mistral-sp-v1`, `motif3`, `mt5`, `muse-spark`, `nemochonk`, `o200k_base`, `p50k_base`, `phi-2`, `qwen3`, `qwen3.5`, `qwen4-compat`, `r50k_base`, `smollm`, `smollm3`, `starcoder2`, `t5`, `voyage-finance-2`, `xlm-roberta`, `yi-1.5` | that tokenizer alone, when `all-tokenizers` is off |
| `providers` | `stopdividingbyfour::providers`: estimates for OpenAI and Anthropic request bodies |
| `fetch` | `providers::Registry::fetch` and `HttpClient` for `ureq::Agent` |
| `pyo3` | `stopdividingbyfour::pyo3`: the Python classes, to register in your own PyO3 extension |
| `napi` | `stopdividingbyfour::napi`: the JavaScript classes, to export from your own napi-rs addon |

```toml
stopdividingbyfour = { version = "0.0.1", default-features = false, features = ["estimate", "o200k_base"] }
```

Use `TextTokenizer::all()` for raw-text models. For one nonempty Claude user message with default
settings, use `request_model` to include the requested model's message overhead.
`request_estimator` uses the training model's overhead, which can differ across Claude models.

```rust
let model = stopdividingbyfour::request_model("claude-opus-4-7").unwrap();
let input_tokens = model.try_estimate_bytes(b"Summarize this paragraph.").unwrap();
```

Building the Rust library requires Rust 1.89 or newer. On x86-64, `fearless_simd` selects 32-byte ASCII blocks when it detects its AVX2 or AVX-512 level and 16-byte blocks otherwise. AArch64 NEON uses 16 bytes. The scalar path handles mixed UTF-8 blocks and short inputs.

## Growing conversations

Keep a checkpoint for the exact text prefix your gateway has already serialized. Append each new suffix, including the same separators you use for a full request.

```rust
let tokenizer = stopdividingbyfour::TextTokenizer::from_name("llama3")?;
let mut history = tokenizer.prefix();
history.append("System instructions\n");
let mut branch = history.clone();
branch.append("User: hello\nAssistant:");
assert_eq!(branch.estimate(), tokenizer.count_estimate("System instructions\nUser: hello\nAssistant:"));
```

The checkpoint has fixed size. It carries word, digit and script runs across appends. After an edit, resume from a checkpoint before the first changed byte or rebuild from the serialized text. Keep a separate checkpoint for each tokenizer. In Python, use `tokenizer.prefix()`, `append(text)`, `estimate()` and `fork()`.

Claude’s automatic prompt cache advances a breakpoint as message history grows. A gateway can use the same append-only structure with stopdividingbyfour’s supported tokenizers. Provider cache usage and billing come from the provider response. [Claude prompt caching](https://platform.claude.com/docs/en/build-with-claude/prompt-caching)

## Embedding in a PyO3 extension

With the `pyo3` feature, `stopdividingbyfour::pyo3` holds the same `TextTokenizer`, `PrefixEstimate` and functions
as the `stopdividingbyfour` Python package. The `tokenizers()` function lists only the tokenizers compiled in.
It supports pyo3 0.29.2 through 0.30.x and leaves `abi3` and other build options to your extension.

```toml
stopdividingbyfour = { version = "0.0.1", default-features = false, features = ["pyo3", "estimate", "cl100k_base", "o200k_base"] }
```

```rust
use pyo3::prelude::*;

// The classes as plain Rust types in your own functions.
#[pyfunction]
fn count(tokenizer: stopdividingbyfour::pyo3::TextTokenizer, text: &str) -> usize {
    tokenizer.inner().count_estimate(text)
}

#[pymodule]
fn _rust(m: &Bound<'_, PyModule>) -> PyResult<()> {
    // As a submodule: mypkg._rust.stopdividingbyfour.TextTokenizer
    m.add_submodule(&stopdividingbyfour::pyo3::submodule(m.py(), "mypkg._rust.stopdividingbyfour")?)?;
    // Or straight into this module: stopdividingbyfour::pyo3::register(m)?;
    m.add_function(wrap_pyfunction!(count, m)?)
}
```

An extension that is only stopdividingbyfour can use `stopdividingbyfour::pyo3::pymodule!(fn _stopdividingbyfour, module = "stopdividingbyfour");`,
as the `stopdividingbyfour` Python package does. Errors raise `ValueError`; `stopdividingbyfour::pyo3::Error` converts into the same `PyErr`, and `From<stopdividingbyfour::Error>` lets `?` reach it from your code.

Both binding layers get their validation and error messages from `stopdividingbyfour::binding`, so a new binding that calls it behaves the same.

## Embedding in a napi-rs addon

With the `napi` feature, `stopdividingbyfour::napi` holds the same `TextTokenizer`, `PrefixEstimate` and functions
as the `stopdividingbyfour` npm package, following the features you enable on `stopdividingbyfour` in the same way.
It is built against napi-rs 3 and leaves the Node-API version to your addon.

```toml
stopdividingbyfour = { version = "0.0.1", default-features = false, features = ["napi", "estimate", "cl100k_base", "o200k_base"] }
```

```rust
use napi_derive::napi;

// napi-rs exports every `#[napi]` item linked into the addon. This line links them.
pub use stopdividingbyfour::napi::*;

#[napi]
fn count(tokenizer: &stopdividingbyfour::napi::TextTokenizer, text: &[u8]) -> u32 {
    tokenizer.inner().count_estimate_bytes(text) as u32
}
```

The exports land on your addon's own module object, named in camelCase: `countEstimate`, `estimateText`.
Text to count is a `Uint8Array` of UTF-8, never a string, because Node transcodes a string for an addon far slower than `TextEncoder` writes the same bytes: call `tokenizer.countEstimate(new TextEncoder().encode(text))`.
Errors throw an `Error` whose `code` is `"InvalidArg"`.
`stopdividingbyfour::napi::Error` converts into the same `napi::Error`, and `From<stopdividingbyfour::Error>` lets `?` reach it from your code.

With the `providers` feature, pass `JSON.stringify(body)` to `estimateMessages`, `estimateChatCompletions`
and `estimateResponses`, including the methods on `Estimator`. The constructor takes a JSON array of custom models
as a string and an optional registry JSON string, as in `new Estimator(JSON.stringify(models), registryJson)`.
