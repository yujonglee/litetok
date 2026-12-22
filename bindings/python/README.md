# stopdividingbyfour

Fast token count estimates selected by tokenizer name, such as `cl100k_base`, `o200k_base` or `llama3`.

```python
import stopdividingbyfour

tokenizer = stopdividingbyfour.TextTokenizer("o200k_base")
tokenizer.count_estimate("Hello, world!")  # fast, approximate
stopdividingbyfour.tokenizers()  # every supported name
```

Pass the exact body of an OpenAI or Anthropic request to estimate all of it, including base64 images and tools:

```python
estimate = stopdividingbyfour.estimate_messages(body)    # POST /v1/messages
stopdividingbyfour.estimate_chat_completions(body)       # POST /v1/chat/completions
stopdividingbyfour.estimate_responses(body)              # POST /v1/responses

estimate.total       # also .text, .image, .audio and .overhead
estimate.calibrated  # False when the estimator was not measured on this model and shape of request
```

The model comes from the body. Content whose tokens cannot be known from the body, such as an image URL, raises a `ValueError` naming its place.

Use `stopdividingbyfour.request_models()` to list provider models. For a single nonempty Claude user message with default settings, call `stopdividingbyfour.estimate_single_user("claude-sonnet-5-5", "Summarize this paragraph.")`. The result includes message overhead.

For a growing conversation, `tokenizer.prefix()` returns a checkpoint with `append(text)`, `estimate()` and `fork()`.

The wheel is estimate-only. Exact encoding is in the Rust crate, behind its `exact` feature.
