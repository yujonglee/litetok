# Model IDs and tokenizer IDs

Each `<kind>/<tokenizer_id>.toml` names one tokenizer for counting raw text. The folder identifies the algorithm or input representation. The filename supplies a globally unique tokenizer ID. A file can list many checkpoint IDs, provider model IDs, and SDK prefixes.

Resolve model IDs from the repository root with the trainer CLI.

```sh
cargo run --locked --release -p stopdividingbyfour-train -- resolve Qwen/Qwen2.5-7B Qwen/Qwen3-8B
```

```text
Qwen/Qwen2.5-7B    qwen3
Qwen/Qwen3-8B      qwen3
```

`ModelResolver::resolve` (implemented by `ModelCatalog` and the runtime's `BundledCatalog`) looks up full, case-sensitive model IDs before trying the longest SDK prefix. An explicit namespace prefix such as `acme/ft-` can match a repository ID. An ordinary provider prefix cannot. `ModelCatalog::get` looks up a tokenizer ID directly. The two namespaces can overlap. For example, the SDK model ID `mistral-large-2411` maps to [mistral-sp-v7](bpe/mistral-sp-v7.toml), while [mistral-large-2411](bpe/mistral-large-2411.toml) names the Hugging Face export.

## Generating raw counts

Measured families that train their own estimator pin the label source with `[estimator].train_on`. Other measured families use `label_source`, including those that reuse another family's estimator. The pin selects a checkpoint, tiktoken encoding, or native SentencePiece or Tekken URL. A second model using this tokenizer needs only a mapping. The source stays fixed when new aliases are added.

```sh
cargo run --locked --release -p stopdividingbyfour-train -- labels --out target/labels --model Qwen/Qwen2.5-7B Qwen/Qwen3-8B
cargo run --locked --release -p stopdividingbyfour-train -- labels --out target/labels qwen3
```

Both commands write `target/labels/qwen3.json` once per invocation. The [training data guide](../../stopdividingbyfour-train/data/README.md) covers the full export and split order. Entries without a measured source can resolve to an ID but cannot produce raw counts. Request counts stay keyed to the specific provider model and message shape that produced them.

This catalog drives runtime model-to-tokenizer lookup (`TextTokenizer::from_model`), but stays separate from the [shipped registry](../tokenizers). The runtime embeds only the models its build can count. The build validates each `[estimator]` against its training source and generates the offline `EstimatorAssignment`. Multiple tokenizer IDs can share one estimator.

## Findings from 20 December 2026

I compared 148 local encodings on 4,826 inputs. They produced 65 distinct sequences of token counts. The counts agree on every input within a measured group. This is evidence for evaluating a shared estimator. It cannot establish identical IDs, chat formatting, or billed usage.

| Group | What the comparison found |
|---|---|
| [Qwen3](bpe/qwen3.toml) | 55 checkpoints, including Qwen2.5, Qwen3, the Qwen R1 distills, and several Voyage models. Qwen2.5 counts the literal `<think>` as three tokens and Qwen3 counts it as one. |
| [Qwen3.5](bpe/qwen3.5.toml) | 3.5, 3.6, and 3.8 agree. Qwen3 differs on 3,564 corpus samples. The [Qwen4 compatibility export](bpe/qwen4-compat.toml) differs from 3.8 on 61. |
| [DeepSeek V3](bpe/deepseek-v3.toml) | V3, R1, V4, and V4.1 agree on text. The Llama R1 distills group with [Llama 3](bpe/llama3.toml). |
| [GLM 4](bpe/glm-4.toml) and [GLM 5](bpe/glm-5.toml) | The earlier [596-input survey](../../../apps/docs/content/tokenizer-candidates.md) missed 18 differences in the full corpus. GLM 4.7 Flash groups with GLM 5. GLM 4.7 groups with GLM 4.5. |
| [Gemma SentencePiece](bpe/gemma3-sp.toml) | Gemma 3, 3n, and 4 agree on text. Gemma 4 handles turn markers differently. Google's local SDK selects [the E4B JSON](bpe/gemma4-json.toml) for three Gemini IDs. |
| [Claude](unknown/claude-4.7-5.x.toml) | The provider identifies a tokenizer generation. Only `claude-sonnet-5-5` supplied the single-user counts for the shipped estimator. |

The survey allows literal strings to match special tokens already in Hugging Face files. The trainer counts them as ordinary text. In the frozen corpus this changes two Nemotron Omni counts containing `<ref>` and one Yi 1.5 count containing HTML tags. Nemotron Omni and Mistral Nemo therefore have equal training labels on this snapshot but retain separate IDs and source pins.

## Adding a model

The server and trainer resolve public Hugging Face IDs on demand. The adapter reads the Hub revision, then fetches that revision’s `tokenizer.json`. A known SHA-256 selects its tokenizer immediately. For new bytes, `cardData.base_model` or a `model_type` and `vocab_size` rule in [sources.toml](sources.toml) can nominate a family. Candidates must agree, use the same algorithm, and match every generated raw count probe. Probes distinguish known count patterns but cannot guarantee identical behavior on unseen text. Exact counting always uses the requested checkpoint’s bytes.

To make a checkpoint available for training or offline lookup, run the following from the repository root.

```sh
mise exec -- cargo run --locked --release -p stopdividingbyfour-train -- sources Xenova/bert-base-uncased
```

The generator deduplicates identical files and checks new files against the full frozen corpus. For ties, use `OWNER/REPO=TOKENIZER` to select a matching tokenizer. Unmatched files get an exact-only ID. Running `sources` without arguments refreshes probes and preserves existing pins in [sources.lock.toml](sources.lock.toml). Use `identify PATH` to check a local tokenizer file.

For example, [Llama 3.3](bpe/llama3.3.toml) shares the Llama 3 estimator through this declaration.

```toml
[estimator]
id = "llama3"
scope = "raw_text"
train_on = "NousResearch/Meta-Llama-3.1-8B"
reuse = "matching_raw_counts"
```

| `evidence` | What membership means |
|---|---|
| `measured` | The variants agreed on the survey’s text inputs. Each bundled family has generated probe counts in [sources.lock.toml](sources.lock.toml). Compare the separate control digests before reusing a tokenizer. |
| `provider_counts` | A hosted tokenizer supplied raw counts for the frozen corpus. The estimator pins the training model and label file. This enables offline text estimates only. |
| `file` | The listed checkpoints expose the same selected file. A digest can also identify a single untested file. |
| `ranks`, `vocabulary` | Only part of the tokenizer is pinned. [Kimi](bpe/kimi-k2.toml) illustrates why its wrapper matters. |
| `documented` | A provider or SDK identifies a tokenizer. Check the linked reference for its scope. |

A snapshot’s `exact.checkpoint` identifies a complete tokenizer by digest. Hosted support also depends on the source. The trainer can read Hugging Face `.model` files such as [mT5](unigram/mt5.toml) as SentencePiece when the evidence is `measured` or `file`. The server returns HTTP 422 (`mode_unavailable`) in exact mode for these checkpoints. Rank-only pins such as [Kimi K2](bpe/kimi-k2.toml) and [GLM-4-9B](bpe/glm-4-9b.toml) fall back to estimates in auto mode.

For hosted SentencePiece counts, set `serve = true` on a direct `sentencepiece` URL, as in [Mistral](bpe/mistral-sp-v7.toml). The [Gemma](bpe/gemma3-sp.toml) URLs are for labels only. The trainer and server both use the Tekken file’s split pattern and reserve the configured number of special tokens before selecting ordinary ranks.

Each `[[source]]` declares a `kind`. Use `tiktoken` for an encoding, `sentencepiece` or `tekken` for a direct URL, `huggingface` for repository files, and `provider` for documented model IDs. `sha256` hashes file bytes. `git_blob` is the Git object ID for metadata-only evidence.

Declare explicit `models` and a `reference` for a `provider` source. Use `prefixes` on a `tiktoken` source for SDK prefix rules. Group models with the same request overhead under one `[source.framing]`. A `single_user_request` estimator trains on an explicit provider model and keeps each model’s framing separate.

Use `kind = "count_match"` for explicit provider IDs whose measured text counts agree with a local tokenizer. Record the date, samples and endpoint above the source and link the endpoint in `reference`. This source requires a raw text estimator with `reuse = "matching_raw_counts"`. It shares the estimate while keeping the family’s exact encoder unavailable for those IDs. See [o200k_base](bpe/o200k_base.toml).

For a hosted tokenizer with its own raw-text fit, use `evidence = "provider_counts"` and list the training ID and verified aliases as explicit `provider` models. The [Grok 4.20](unknown/grok-4.20.toml) and [Grok 4.7](unknown/grok-4.7.toml) groups record the token ID comparisons. Recheck aliases against xAI's model list and tokenizer before publishing a changed assignment.

Unknown fields are errors, so a misspelled one fails the build.

## Provider counting

A `[[count_api]]` table lists models that their provider's endpoint can count. `provider` is `openai`, `anthropic`, `mistral` or `gemini`, and every model must be mapped in the same file. The v1 snapshot recognizes the Gemini and Mistral model IDs but omits their provider metadata because existing readers reject unknown provider names.

```toml
[[count_api]]
provider = "anthropic"
reference = "https://platform.claude.com/docs/en/build-with-claude/token-counting"
models = ["claude-sonnet-4-6"]

[count_api.single_message_overhead]
"claude-sonnet-4-6" = 8 # example value: for a request with one user message
```

`single_message_overhead` is what the endpoint adds to a request with one user message and nothing else, so subtracting it counts the text alone. A model with `[source.framing]` derives that value from `per_message + reply`.

Group Gemini IDs with the same measured text framing under one [`[count_api.gemini_framing]`](unknown/gemini.toml). The first role includes request overhead. Each additional turn uses the cost for its previous and current role. Add `system` once for a system instruction, regardless of its number of parts. For example, a user → model → user chat on Carbon adds `34 + 1 + 9 = 44` tokens plus 5 if it has a system instruction. The server subtracts only `first_user` for raw texts and keeps Google's full total for conversations.

To measure models without framing or single-message overhead, set `OPENAI_API_KEY`, `ANTHROPIC_API_KEY`, `MISTRAL_API_KEY` or `GEMINI_API_KEY` and run this from the repository root. It sends four fixed sentences, each once and then doubled, and saves a value only if all four agree.

```sh
mise exec -- python crates/stopdividingbyfour-train/scripts/calibrate_overhead.py --write
```

`ModelCatalog::resolve_text` returns the tokenizer, its sources and the model's framing and provider endpoint. The published snapshot records the tokenizer's estimator assignment and each model's exact-count and provider capabilities. A model with none of them is known but unsupported, such as [Amazon Nova 2 Lite](unknown/nova-2-lite.toml).

## Reproducing a measurement

[probes.toml](probes.toml) pins the inputs and library versions. Read [the corpus](../../stopdividingbyfour-train/data/corpus) at `corpus_revision`, in filename order, then line order, then sample order. Use the second element of every sample pair. Keep duplicate strings. Take the 596 validation samples first, then all other samples in their original order, then `edge_cases`. Do not include fixtures. For the 68 control inputs, use all `controls` in order, then each again with `x` prepended and ` y` appended.

Count each string independently with no padding, truncation, or automatic special tokens. Use `encode_ordinary` for tiktoken, `encode(text, add_special_tokens=False).ids` for Hugging Face Tokenizers, and `encode(text, out_type=int, add_bos=False, add_eos=False)` for SentencePiece. Added tokens in a JSON file can still match literal text. The comparison excludes repository Python wrappers and chat templates.

Hash the ordered list of counts for each set separately as SHA-256 over compact UTF-8 JSON, equivalent to `json.dumps(counts, separators=(",", ":")).encode()`. The survey’s text digests are in Git history. Record `controls_sha256` on each variant. The input digest uses the same serialization with `ensure_ascii=False` on the concatenated list of text and control strings.

The trainer records a digest of the reference counts, training source, corpus, fixtures and counting version for each file that shares weights. Run the `sources` command after changing an assignment. It verifies new files against every reference count before writing the snapshot. A file with matching counts still needs its own encoder for exact counting. The SDK uses the assigned weights for local estimates. The server resolves the encoder separately.
