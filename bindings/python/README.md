# stopdividingbyfour

Estimate raw text locally by model ID, including models without dedicated weights.

```python
import stopdividingbyfour

result = stopdividingbyfour.estimate_text("gemini-3.8-flash", "Hello, world!")
print(result.count, result.estimator, result.fallback)  # 5 o200k_base no_estimator
```

`fallback` is `None` for assigned weights, `"no_estimator"` for a known model without raw-text weights, and `"unknown_model"` for an unrecognized ID. The default substitute is `o200k_base`. Use `TextTokenizer.from_model(id)` for strict lookup or choose a tokenizer by name.

```python
import stopdividingbyfour

tokenizer = stopdividingbyfour.TextTokenizer("o200k_base")
tokenizer.count_estimate("Hello, world!")  # fast, approximate
stopdividingbyfour.tokenizers()  # every supported name
```

Pass the body of an OpenAI or Anthropic request to estimate all of it, including base64 images and tools.
Type checkers recognize `Messages`, `ChatCompletions`, and `Responses` as annotation-only types.
Use a quoted annotation when storing a request in a variable.

```python
import stopdividingbyfour

body: "stopdividingbyfour.Messages" = {
    "model": "claude-sonnet-5-5",
    "messages": [{"role": "user", "content": "Hello!"}],
}
estimate = stopdividingbyfour.estimate_messages(body)
stopdividingbyfour.estimate_chat_completions({
    "model": "gpt-4o",
    "messages": [{"role": "user", "content": "Hello!"}],
})
stopdividingbyfour.estimate_responses({"model": "gpt-4o", "input": "Hello!"})

estimate.total       # also .text, .image, .audio and .overhead
estimate.calibrated  # False when the estimator was not measured on this model and shape of request
```

The model comes from the body. Missing text weights and unknown model IDs use the same substitutes as `estimate_text` and return `calibrated=False`. An explicit registry exclusion still prevents text estimation. Framing and media resolve independently. Content whose tokens cannot be known from the body, such as an image URL, raises a `ValueError` naming its place.

In Chat Completions, send `{"type": "input_audio", "input_audio": {"format": "wav", "data": base64_string}}` in message content. WAV (integer PCM or IEEE float) and MP3 clips contribute to `.audio` and `.total` using the model's audio rule for each clip.

Use `stopdividingbyfour.request_models()` to list provider models. For a single Claude message, pass one user entry in `messages`. The result includes message overhead in `.total`.

### Static Gemini video

```python
from stopdividingbyfour import Model, VideoCounter

model = Model.from_id("gemini-3.5-flash")
model.count_video(60_000)  # 6,000 tokens
video = VideoCounter.from_model(model.id)
video.count(60_000, "high", fps=0.5, include_audio=False)  # 8,550 tokens for 30 frames
```

Pass the duration in milliseconds after clipping. Static sampling defaults to one frame per
second and includes the soundtrack once. For silent video or separately counted audio, set
`include_audio` to `False`. The sampling rate accepts 0.001 to 24 FPS in steps of 0.001.

Pass the effective FPS after capping it at the source frame rate. If the provider redirects
a retired model ID, use the model that processes the clip. These estimates use the model's
per-frame budget and about five tokens per timestamp.
Long clips and subsecond timestamps can cost more. Auto routing, agentic sampling and
transcripts require information beyond the clip duration.
[Google's video processing guide](https://ai.google.dev/gemini-api/docs/video-understanding)

### Video sampling by model

```python
from stopdividingbyfour import VideoCounter

VideoCounter.from_model("amazon.nova-pro-v1:0").count(60_000)  # 17,280
qwen = VideoCounter.from_model("qwen3-vl-plus")
qwen.count(10_600, width=1280, height=720, source_frames=318)  # 6,536
read = VideoCounter.from_model("gpt-6.3-astra")
read.count(2000, width=768, height=432, sampled_frames=4)  # 1,656
```

`Model.count_video` takes the same arguments. Omit FPS for the model default. Supply
`source_frames` before sampling or `sampled_frames` for actual frames with FPS omitted.
MiMo needs source dimensions. Qwen files and BytePlus Seed also need the source frame
count. Count each OpenAI read separately at the returned dimensions before compression.
Local checkpoints count visual positions from selected frames. For grid processors, use
the aligned dimensions after resizing. Unsupported models and missing inputs raise errors.
See the [model guide](https://github.com/yujonglee/stopdividingbyfour/tree/main/crates/stopdividingbyfour#video-sampling-by-model)
for sampling limits and embedding models.

### Custom models

To use a model that is not built in, or to correct one that is, make an estimator with your own values. The numbers here are made up:

```python
estimator = stopdividingbyfour.Estimator(
    models=[{"id": "claude-next", "base": "claude-sonnet-5-5", "framing": {"reply": 7, "tools": {"present": 310}}}]
)
estimator.estimate_messages({**body, "model": "claude-next"})
```

`base` is a model in `request_models()`. It supplies the text and image counts, and every `framing` value you leave out. Leave `base` out to correct a built-in model, such as `claude-mythos-5`. The estimator supports all three request methods and keeps its custom models local to that instance. `calibrated` is always `False` for a custom model. Each value is an integer from 0 to 65535:

| Field | Tokens added |
|---|---|
| `per_message` | for every message |
| `per_name` | for every message with a name |
| `reply` | once per request |
| `system` | once, when there is a system prompt |
| `tools.present` | once, when the request has tools |
| `tools.present_serial` | in place of `present`, when `tool_choice` is `auto` with parallel calls turned off |
| `tools.choice_any`, `tools.choice_tool` | on top of `present`, when `tool_choice` is `any` or names a tool |
| `tools.single_call` | for every message with one tool call |
| `tools.parallel_turn`, `tools.parallel_call` | for every message with several tool calls, and for each of those calls |
| `tools.per_input` | for every top-level input of a tool call |

To measure a Claude model you have access to, send pairs of requests that differ in one thing to Anthropic's `/v1/messages/count_tokens`, and use the difference in `input_tokens`. For example, adding one tool gives `tools.present` plus the tokens of the tool itself, so subtract the `text` we estimate for it. A second one-word message gives `per_message` plus the tokens of the word. For `reply`, take `per_message` and the text from the total of a request with one message.

### Current model data

A release has the model data of its day. `Estimator.fetch` downloads the newest data, so fixes and new models arrive without an upgrade:

```python
estimator = stopdividingbyfour.Estimator.fetch(models=[])
estimator.registry_version  # None if the download failed
estimator.count_estimate("gpt-4o", "Hello world")
```

- The top-level `estimate_text` uses only the release's bundled data and ignores fetched registries and custom models. `estimator.count_estimate` uses the selected catalog and custom models and raises an error when no weights are assigned.
- A successful fetch selects a complete v1 catalog, including tokenizer mappings, weights, framing and media parameters. Custom models override it and can use a fetched `base`. Only a missing ID falls back to the bundled catalog. Existing estimators keep their original data.
- `registry_version` identifies the loaded revision. Save the downloaded JSON to reuse the same catalog later.
- A failed download leaves the built-in data in use, and `registry_error` says why.
- The SDK validates the entire snapshot before use. A model may support only some operations.
- Pass `url` to use a copy you serve at `<url>/latest.json`.
- By default, `urllib` uses a 3-second timeout per network operation. Pass `http_client` for other limits, headers, a proxy or retries. It can be an `httpx.Client`, a `requests.Session`, or any object with a similar `get(url)`.

`Registry` is the data on its own. `Registry.fetch` takes the same `url` and `http_client`, and always raises on a failure. `Registry.from_json` uses no network, for a file you bundle, save, or download with an async client:

```python
from pathlib import Path
from stopdividingbyfour import Estimator, Registry

registry = Registry.fetch(
    url="https://models.internal/v1",
    http_client=httpx.Client(headers={"Authorization": token}, timeout=10),
)
Path("registry.json").write_text(registry.json, encoding="utf-8")

estimator = Estimator(registry=Registry.from_json(Path("registry.json").read_text(encoding="utf-8")))
```

Set these variables to control every download in the process, including those of your dependencies:

| Variable | Effect |
|---|---|
| `STOPDIVIDINGBYFOUR_REGISTRY_URL` | The base URL when the code gives none |
| `STOPDIVIDINGBYFOUR_OFFLINE` | Any nonempty value other than `0` stops every download, even with your own HTTP client |

The constructors and the rest of the package never use the network. New counting algorithms require SDK support.

## Growing conversations

For a growing conversation, `tokenizer.prefix()` returns a checkpoint with `append(text)`, `estimate()` and `fork()`.

The wheel estimates tokens locally using learned text weights and model-specific media formulas.
