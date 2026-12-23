# Tokenizer registry

The [model catalog](families/README.md) in `families/` maps model IDs (`ModelId`) to tokenizer IDs (`TokenizerId`) and assigns their estimators (`EstimatorId`). The trained weights are in `tokenizers/`, with one directory per published fit. The `stopdividingbyfour-registry` crate packages both. It owns the ID types, `TokenizerFamily`, and the `ModelResolver` and `EstimatorAssignment` traits. Its `catalog` feature gives the runtime build script and the trainer the validated entries and their sources.

| Path in `tokenizers/<id>/` | Contents |
|---|---|
| `tokenizer.toml` | The tokenizer's algorithm, and the pinned source whose counts trained the weights. |
| `generated/model.toml` | The weights. |
| `generated/golden.toml` | The expected estimates for the runtime's fixed test texts. |
| `generated/report.json` | The error on the held-out splits, by domain and text length. Not in the crate. |
| `counts.json` | The labels of a request fit. Not in the crate. |

[Training](../stopdividingbyfour-train/data/README.md#train) adds, updates and removes these directories. Do not edit them, except for the `tokenizer.toml` and `counts.json` of a [request fit](#request-fits).

For raw text, the directory name is the tokenizer ID that callers pass to `TextTokenizer::from_name`. A tokenizer that [reuses another one's weights](families/README.md#shared-weights) has a directory only if their counts differ. Its `tokenizer.toml` then pins the other tokenizer's source, and its report measures the weights on its own counts.

A Hugging Face source looks like this:

```toml
family = "bpe"

[source]
type = "huggingface"
repo = "NousResearch/Meta-Llama-3.1-8B"
revision = "<commit sha>"
file = "tokenizer.json"
sha256 = "…"
```

The other source types are `tiktoken`, `sentencepiece`, `raw_text_counts` for hosted raw counts, and `single_user_counts` for request totals.

The runtime build fails if a directory has no weights, or if `source.sha256` differs from the `source_sha256` recorded with them.

Use `Registry::by_family(TokenizerFamily::Bpe)` for family-specific experiments. Embedded tokenizers expose the same classification through Rust’s `TextTokenizer::family()` and Python’s `TextTokenizer.family`.

## Request fits

A model with an undisclosed algorithm can use request totals instead of raw-text counts, as in the [Claude manifest](tokenizers/claude-4.7-5.x/tokenizer.toml). A `single_user_counts` source names the provider model that was counted in `model` and records the framing of the counted requests in `[source.trained]`. Rust and Python select the estimator by that model ID.

`claude-4.7-5.x` covers the vocabulary family introduced with Opus 4.7 and is calibrated for `claude-sonnet-5-5`. The other models in the family use the same weights and report `calibrated: false`. The fixed tokens each model adds around messages, a system prompt and tools are under `[source.framing]` in the [family file](families/unknown/claude-4.7-5.x.toml).

The keys of `counts.json` are SHA-256 hashes of exact UTF-8 corpus texts. Its values are positive input counts for one nonempty user message with default settings and no system prompt, tools or media. The trainer verifies the pin, joins the counts to the corpus splits, fits on train and reports the error on calibration and test. The Sonnet file has the 440 individual-document examples from the [counting experiment](../stopdividingbyfour-train/research/claude_counts/README.md).
