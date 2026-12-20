# Tokenizer families

Use this index to find models that might share a plain-text estimator. The runtime and trainer read the [shipped registry](../tokenizers) separately. Adding a file here creates no alias and ships no weights.

Each `<algorithm>/<name>.toml` describes one group. The directory names distinguish BPE, WordPiece, Unigram, and WordLevel. The research index also covers bytes, characters, and byte patches. `unknown` means we have no verified segmentation algorithm.

From the repository root, find the group for a checkpoint or model with `git grep -l -F 'Qwen/Qwen3-8B' -- 'crates/litetok-registry/families/*/*.toml'`.

## Findings from 20 December 2026

I compared 148 local encodings on 4,826 inputs. They produced 65 distinct sequences of token counts. The counts agree on every input within a measured group. This is evidence for evaluating a shared estimator. It cannot establish identical IDs, chat formatting, or billed usage.

| Group | What the comparison found |
|---|---|
| [Qwen3](bpe/qwen3.toml) | 55 checkpoints, including Qwen2.5, Qwen3, the Qwen R1 distills, and several Voyage models. Qwen2.5 counts the literal `<think>` as three tokens and Qwen3 counts it as one. |
| [Qwen3.5](bpe/qwen3.5.toml) | 3.5, 3.6, and 3.8 agree. Qwen3 differs on 3,564 corpus samples. The [Qwen4 compatibility export](bpe/qwen4-compat.toml) differs from 3.8 on 61. |
| [DeepSeek V3](bpe/deepseek-v3.toml) | V3, R1, V4, and V4.1 agree on text. The Llama R1 distills group with [Llama 3](bpe/llama3.toml). |
| [GLM 4](bpe/glm-4.toml) and [GLM 5](bpe/glm-5.toml) | The earlier [596-input survey](../../../docs/content/tokenizer-candidates.md) missed 18 differences in the full corpus. GLM 4.7 Flash groups with GLM 5. GLM 4.7 groups with GLM 4.5. |
| [Gemma SentencePiece](bpe/gemma3-sp.toml) | Gemma 3, 3n, and 4 agree on text. Gemma 4 handles turn markers differently. Google's local SDK selects [the E4B JSON](bpe/gemma4-json.toml) for three Gemini IDs. |
| [Claude](unknown/claude-4.7-5.x.toml) | The provider identifies a tokenizer generation. Only `claude-sonnet-5-5` supplied the single-user counts for the shipped estimator. |

## Adding a model

Look for its tokenizer file hash first. If it matches a variant, add the Hugging Face repository ID and full revision under `[variant.checkpoints]`. A checkpoint's source is `https://huggingface.co/<repository>/blob/<revision>/<file>`. A different file gets its own `[[variant]]`, even if the measured counts match. Keep different text counts in separate files.

| `evidence` | What membership means |
|---|---|
| `measured` | Each variant has the same text count digest. Compare the separate control digests before reusing a tokenizer. |
| `file` | The listed checkpoints expose the same selected file. A digest can also identify a single untested file. |
| `ranks`, `vocabulary` | Only part of the tokenizer is pinned. [Kimi](bpe/kimi-k2.toml) illustrates why its wrapper matters. |
| `documented` | A provider or SDK identifies a tokenizer. Check the linked reference for its scope. |

A variant identifies a tiktoken `encoding`, a direct `url`, or a repository `file`. `sha256` hashes the file bytes. `git_blob` is the Git object ID when only metadata was used. Models under `[[mapping]]` rely on the linked documentation independently of any measured variants. A variant's `models` and `prefixes` record the SDK's local selection rules. For tiktoken, match exact IDs first, then the most specific listed prefix. These rules say nothing about whether a model is available.

## Reproducing a measurement

[probes.toml](probes.toml) pins the inputs and library versions. Read [the corpus](../../litetok-train/data/corpus) at `corpus_revision`, in filename order, then line order, then sample order. Use the second element of every sample pair. Keep duplicate strings. Take the 596 validation samples first, then all other samples in their original order, then `edge_cases`. Do not include fixtures. For the 68 control inputs, use all `controls` in order, then each again with `x` prepended and ` y` appended.

Count each string independently with no padding, truncation, or automatic special tokens. Use `encode_ordinary` for tiktoken, `encode(text, add_special_tokens=False).ids` for Hugging Face Tokenizers, and `encode(text, out_type=int, add_bos=False, add_eos=False)` for SentencePiece. Added tokens in a JSON file can still match literal text. The comparison excludes repository Python wrappers and chat templates.

Hash the ordered list of counts for each set separately as SHA-256 over compact UTF-8 JSON, equivalent to `json.dumps(counts, separators=(",", ":")).encode()`. The text digest goes on the group and the control digest goes on each variant. The input digest uses the same serialization with `ensure_ascii=False` on the concatenated list of text and control strings.
