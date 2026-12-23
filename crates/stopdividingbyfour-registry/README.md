# Tokenizer registry

The [model catalog](families/README.md) maps model IDs (`ModelId`) to tokenizer IDs (`TokenizerId`) for both runtime `TextTokenizer::from_model` lookup and raw-text data generation. The trainer writes [one count file per measured tokenizer ID](../stopdividingbyfour-train/data/labels). The `[estimator]` tables in `families/*/*.toml` assign estimators (`EstimatorId`) to tokenizer IDs. The published crate packages these files alongside the trained weights in `tokenizers/`.

The `stopdividingbyfour-registry` crate owns `ModelId`, `TokenizerId`, `EstimatorId`, `TokenizerFamily`, the `ModelResolver` and `EstimatorAssignment` boundary traits, and one directory per estimator, `tokenizers/<name>/`. Its hand-written `tokenizer.toml` pins the source, and the trainer writes the weights into `tokenizers/<name>/generated/`. For raw text, the directory name is the encoding or model family that callers pass to
`TextTokenizer::from_name`, so adding a tokenizer never edits a shared list and two additions
cannot conflict. The crate’s `catalog` feature exposes the validated entries and their source types to the runtime build script and trainer. Training can discover a new entry before its model exists.

Raw-text entries use tokenizer names. Single-user-message entries live in the tokenizer family’s directory. Their `source.model` identifies the provider model used to collect the counts and select the estimator in Rust or Python. For example, `claude-4.7-5.x` covers the vocabulary family introduced with Opus 4.7. Its request estimator is calibrated for `claude-sonnet-5-5`. The other models in the family use the same weights and report `calibrated: false`. The fixed tokens each model adds around messages, a system prompt and tools are under `[source.framing]` in the [family file](families/unknown/claude-4.7-5.x.toml).

A tiktoken encoding:

```toml
# One line on what uses this tokenizer.
family = "bpe"

[source]
type = "tiktoken"
encoding = "o200k_base"
url = "https://openaipublic.blob.core.windows.net/encodings/o200k_base.tiktoken"
sha256 = "…"
```

A Hugging Face `tokenizer.json`, pinned to a commit:

```toml
family = "bpe"

[source]
type = "huggingface"
repo = "NousResearch/Meta-Llama-3.1-8B"
revision = "<commit sha>"
file = "tokenizer.json"
sha256 = "…"
```

The raw-text trainer reads byte pieces for BPE and original byte offsets for WordPiece and Unigram. It checks the declared family against the pinned artifact. WordLevel is available as registry metadata. Legacy `backend = "specialized"` entries resolve to BPE.

For a model with an undisclosed algorithm, use request totals as in the [Claude manifest](tokenizers/claude-4.7-5.x/tokenizer.toml). A `single_user_counts` source requires `[source.trained]` to record the framing used when collecting the labels.

Put the labels next to the manifest as `tokenizers/<family-name>/counts.json`. Its keys are SHA-256 hashes of exact UTF-8 corpus texts and its values are positive integer input counts for one nonempty user message, default settings, no system prompt, tools or media. The trainer verifies the pin, joins labels to the corpus's existing document splits, fits on train, calibrates on the calibration split and evaluates on test. The runtime uses one weight per SDK feature, in [`FEATURE_NAMES`](../stopdividingbyfour-core/src/features/class.rs) order. The Sonnet file is the 440 individual-document examples from the [counting experiment](../stopdividingbyfour-train/research/claude_counts/README.md).

Use `Registry::by_family(TokenizerFamily::Bpe)` for family-specific experiments or `stopdividingbyfour-train tokenizer --family bpe` to train that group. Embedded tokenizers expose the same classification through Rust’s `TextTokenizer::family()` and Python’s `TextTokenizer.family`.

Names use lowercase letters, digits, `_`, `-` and `.`. Training (`cargo run --release -p stopdividingbyfour-train --
tokenizer <name>`) downloads the source, checks its sha256 and writes `model.toml`, `golden.toml` and `report.json` into `tokenizers/<name>/generated/`. The build fails if a
registered tokenizer has no data or if a
tokenizer's `source.sha256` no longer matches the `source_sha256` its weights were trained from.
Record other releases with matching counts in the model catalog.
