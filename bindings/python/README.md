# litetok

Fast token count estimates selected by tokenizer name, such as `cl100k_base`, `o200k_base` or `llama3`.

```python
import litetok

tokenizer = litetok.Tokenizer("o200k_base")
tokenizer.count_estimate("Hello, world!")  # fast, approximate
litetok.tokenizers()  # every supported name
```

Use `litetok.request_models()` to list provider models. For a single nonempty Claude user message with default settings, call `litetok.estimate_single_user("claude-sonnet-5-5", "Summarize this paragraph.")`. The result includes message overhead.

For a growing conversation, `tokenizer.prefix()` returns a checkpoint with `append(text)`, `estimate()` and `fork()`.

The wheel is estimate-only. Exact encoding is in the Rust crate, behind its `exact` feature.
