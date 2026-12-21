# Token counting server

Run from the repository root with `cargo run --locked --release -p stopdividingbyfour-server`.

```sh
curl -H 'Content-Type: application/json' \
  -d '{"model":"meta-llama/Llama-3.1-8B","mode":"exact","text":"Hello, world!"}' \
  http://127.0.0.1:3000/count
```

```json
{"tokenizer":"llama3","mode":"exact","count":4}
```

`POST /count` takes raw UTF-8 `text`, a `mode`, and exactly one of `model` or `tokenizer`.
The JSON body limit is 2 MiB with a 30-second read timeout. Literal special-token strings count as text. Counts exclude chat templates, padding, truncation and automatically inserted tokens.

- `estimate` uses the compiled Rust estimator.
- `exact` uses the model's pinned Hugging Face JSON when available. Selecting a tokenizer directly or using an alias without its own pin uses the bundled encoder or the [catalog](../../crates/stopdividingbyfour-registry/families/README.md)'s group source. For example, `Qwen/Qwen2.5-7B` and `Qwen/Qwen3-8B` share the `qwen3` estimator but count `<think>` differently.

Unknown IDs return 404. A known tokenizer without the requested mode returns 422. A failed load or a busy server returns 503 and the caller can retry.

## Cache and configuration

The first Hugging Face request checks the file on disk and downloads it if missing or corrupt. If a repository requires authentication or returns 404, the server tries other catalog pins for the same file. It verifies SHA-256 before parsing. Concurrent requests for one digest share a load, with at most two loads and 32 requests in progress. Parsed tokenizers expire after 15 idle minutes. In-flight requests retain their handles and the files stay on disk.

- `BIND_ADDR` defaults to `127.0.0.1:3000`.
- `TOKENIZER_CATALOG_DIR` defaults to the registry's `families` directory in the build checkout. Copy that directory and set this variable when running the binary elsewhere.
- `TOKENIZER_CACHE_DIR` defaults to `target/tokenizers`. To prepopulate it, name each verified file by its lowercase SHA-256 digest.
- `TOKENIZER_CACHE_BYTES` defaults to 134217728 (128 MiB). The cache weights each parsed Hugging Face tokenizer by its serialized file size. Actual process memory can be higher.
