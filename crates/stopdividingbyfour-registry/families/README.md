# Model IDs and tokenizer IDs

Each `<kind>/<tokenizer_id>.toml` names one tokenizer for counting raw text. The folder identifies the algorithm or input representation. The filename supplies a globally unique tokenizer ID. A file can list many checkpoint IDs, provider model IDs, and SDK prefixes.

`resolve` prints how a model is counted. `none` marks a missing part. `framing=none` and `count_api=none` are normal for open checkpoints. `hf-<sha256>` is a public tokenizer that is not in the catalog, so [add it](#add-a-tokenizer) with `train OWNER/REPO=TOKENIZER_ID`. Run the command from the repository root.

```sh
mise exec -- cargo run --locked --release -p stopdividingbyfour-train -- resolve Qwen/Qwen3-8B claude-sonnet-5-5
```

```text
Qwen/Qwen3-8B  qwen3  estimator=qwen3  framing=none  count_api=none  media=none
claude-sonnet-5-5  claude-4.7-5.x  estimator=claude-4.7-5.x  framing=request  count_api=anthropic  media=image
```

`ModelResolver::resolve` (implemented by `ModelCatalog` and the runtime's `BundledCatalog`) looks up full, case-sensitive model IDs before trying the longest SDK prefix. An explicit namespace prefix such as `acme/ft-` can match a repository ID. An ordinary provider prefix cannot. `ModelCatalog::get` looks up a tokenizer ID directly. The two namespaces can overlap. For example, the SDK model ID `mistral-large-2411` maps to [mistral-sp-v7](bpe/mistral-sp-v7.toml), while [mistral-large-2411](bpe/mistral-large-2411.toml) names the Hugging Face export.

## Raw counts

`label_source` names the source whose raw counts are in the tokenizer's [label file](../../stopdividingbyfour-train/data/README.md#raw-text-labels). It is a checkpoint, a tiktoken encoding, the URL of a SentencePiece, Tekken or `tokenizer.json` file, or a hosted model. A second model that uses the tokenizer needs only a mapping. A tokenizer without a `label_source` can resolve model IDs, but has no raw-text estimator.

This catalog drives runtime model-to-tokenizer lookup (`TextTokenizer::from_model`), but stays separate from the [shipped weights](../tokenizers). The runtime embeds only the models its build can count. The build checks each estimator against its pinned training source.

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

The Hub adapter resolves public Hugging Face IDs on demand. It reads the Hub revision, then fetches that revision’s `tokenizer.json`. A known SHA-256 selects its tokenizer immediately. For new bytes, `cardData.base_model` or a `model_type` and `vocab_size` rule in [sources.toml](sources.toml) can nominate a tokenizer. Candidates must agree, use the same algorithm, and match every generated raw count probe. Probes distinguish known count patterns but cannot guarantee identical behavior on unseen text. Exact counting always uses the requested checkpoint’s bytes.

Add a model in one of the following ways when it needs offline lookup, or when its tokenizer is new.

### Add a tokenizer

```sh
mise exec -- pnpm nx run stopdividingbyfour-train:train --output-style=static OWNER/REPO=TOKENIZER_ID
```

This downloads `tokenizer.json`, or `tekken.json` if there is none, and compares it with the known tokenizers. Then it [trains](../../stopdividingbyfour-train/data/README.md#train). Review the printed decision and commit the changed files.

| The file | Result |
|---|---|
| Is already pinned by a tokenizer, or has the same algorithm and equal counts on the whole corpus | The repository is attached to that tokenizer in [sources.lock.toml](sources.lock.toml). Among several equal tokenizers, it picks the one whose weights they share. `=TOKENIZER_ID` picks another equal one. An ID with other counts is an error. |
| Matches no tokenizer | `=TOKENIZER_ID` must be a new ID. The command adds a family file and a label file, and decides which weights the tokenizer uses. |

If a new tokenizer misses the error limit, nothing is written. The message has a family file with an `exclude` line. Save it and train again to keep the labels without an estimator.

Some files need a family file written by hand, followed by `train` without arguments:

- **A Hub `.model` file or a direct SentencePiece URL.** Set `evidence = "measured"`, pin the SHA-256 (and the revision of a Hub file), and name the source in `label_source`, as in [mT5](unigram/mt5.toml) and [Gemma](bpe/gemma3-sp.toml). An existing tokenizer without labels needs the same fields.
- **A `tokenizer.json` that the provider hosts itself.** Use `kind = "tokenizer_json"` with the `url` and `sha256`, set `label_source` to the URL, and list the model IDs, as in [Command A](bpe/cohere-command-a.toml).
- **A gated or private repository.** `train` refuses it. Use a public mirror, as in [Muse Spark](bpe/muse-spark.toml).

Files that hold only ranks, such as [Kimi's](bpe/kimi-k2.toml), cannot be counted.

### Add a model ID

1. Add the ID to `models` of a source in the tokenizer's family file, with a `reference`. [Fields](#fields) lists the source kinds.
2. If its provider can count it, add the ID to a [`[[count_api]]`](#provider-counting) table and measure the overhead.
3. If the model accepts images, audio or video, add the ID to the matching files in [`media/image`](../media/image), [`media/audio`](../media/audio) and [`media/video`](../media/video).
4. Run `resolve` with the ID to see what is still missing, then run `train`.

### Add a hosted tokenizer

Use this for a model whose tokenizer is not public and matches no local one.

1. Write a family file with `evidence = "provider_counts"`. Name the counted model in `label_source`, and list it and its verified aliases as `models` of a `provider` source without framing. [Grok 4.20](unknown/grok-4.20.toml) and [Grok 4.7](unknown/grok-4.7.toml) record how the aliases were compared. Recheck them against xAI's model list and tokenizer before changing an assignment.
2. Unless it is a Grok model, add a [`[[count_api]]`](#provider-counting) table and measure the overhead.
3. [Collect the counts](../../stopdividingbyfour-train/data/README.md#hosted-labels). A provider without a supported endpoint needs a new function in `collect_hosted.py`.
4. Run `train`.
5. If the vendor is new, add a pattern for its IDs to [model-catalog.ts](../../../apps/docs/src/lib/model-catalog.ts), which groups the models in the docs.

## Shared weights

The `[fits]` table in [sources.lock.toml](sources.lock.toml) maps each tokenizer to the one whose labels trained its raw-text weights. [Llama 3.3](bpe/llama3.3.toml) uses the Llama 3 weights, and Llama 3 has a fit of its own.

```toml
[fits]
"llama3.3" = "llama3"
llama3 = "llama3"
```

`train` writes the table by the [sharing rule](../../stopdividingbyfour-train/data/README.md#sharing). Edit it by hand only to delete rows:

- **To have a tokenizer decided again**, delete its row and train.
- **To remove a tokenizer**, delete its family file, its label file, its `[fits]` row and `[[artifact]]` blocks in `sources.lock.toml`, and any rule for it in [sources.toml](sources.toml), then train. If other rows use its weights, delete those too so that they are decided again.

These rules apply to the table:

- A tokenizer in `[fits]` needs a `label_source`, and the tokenizer on the right must have a fit of its own.
- For each local tokenizer in `[fits]`, `[raw_counts]` holds a digest of the full-corpus counts of its label source and of every pinned file. All of them must be equal. If `train` reports a file with other counts, remove its pin and add the repository again as a new tokenizer.
- Tokenizers with equal digests share one published estimator, under the ID on the right. Otherwise the tokenizer on the left publishes the same weights under its own ID.
- To ship no estimator for a tokenizer with labels, state the reason in `exclude = "..."` and delete its row, if it has one.

A family file can declare an `[estimator]` only for single-user request counts. Private catalogs also need a `sources.lock.toml` with `[fits]` for raw-text estimators.

## Fields

| `evidence` | What membership means |
|---|---|
| `measured` | The `label_source` was counted on the frozen corpus, and its counts are in the [label files](../../stopdividingbyfour-train/data/labels). Each tokenizer with labels has generated probe counts in [sources.lock.toml](sources.lock.toml). `controls_sha256` covers the control inputs, where tokenizers with equal counts can still differ. |
| `provider_counts` | A hosted tokenizer supplied raw counts for the frozen corpus. `label_source` is the counted model, and the registry entry pins the label file. This enables offline text estimates only. |
| `file` | The listed checkpoints expose the same selected file. A digest can also identify a single untested file. |
| `ranks`, `vocabulary` | Only part of the tokenizer is pinned. [Kimi](bpe/kimi-k2.toml) illustrates why its wrapper matters. |
| `documented` | A provider or SDK identifies a tokenizer. Check the linked reference for its scope. |

A snapshot’s `exact.checkpoint` identifies a complete tokenizer by digest. The trainer reads a Hugging Face `.model` file as SentencePiece only when the evidence is `measured` or `file`. The HTTP server uses local estimates for these checkpoints.

To mark a SentencePiece file as servable, set `serve = true` on a direct `sentencepiece` URL, as in [Mistral](bpe/mistral-sp-v7.toml). The [Gemma](bpe/gemma3-sp.toml) URLs are for labels only. The trainer uses the Tekken file’s split pattern and reserves the configured number of special tokens before selecting ordinary ranks.

Each `[[source]]` declares a `kind`. Use `tiktoken` for an encoding, `sentencepiece`, `tekken` or `tokenizer_json` for a direct URL, `huggingface` for repository files, and `provider` for documented model IDs. `sha256` hashes file bytes. `git_blob` is the Git object ID for metadata-only evidence.

Declare explicit `models` and a `reference` for a `provider` source. Use `prefixes` on a `tiktoken` source for SDK prefix rules. Group models with the same request overhead under one `[source.framing]`. A `single_user_request` estimator trains on an explicit provider model and keeps each model’s framing separate.

Use `kind = "count_match"` for explicit provider IDs whose measured text counts agree with a local tokenizer. Record the date, samples and endpoint above the source and link the endpoint in `reference`. This source requires a row in `[fits]`. It shares the estimate while keeping the family’s exact encoder unavailable for those IDs. See [o200k_base](bpe/o200k_base.toml).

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

Group Gemini IDs with the same measured text framing under one [`[count_api.gemini_framing]`](unknown/gemini.toml). The first role includes request overhead. Each additional turn uses the cost for its previous and current role. Add `system` once for a system instruction, regardless of its number of parts. For example, a user → model → user chat on Carbon adds `34 + 1 + 9 = 44` tokens plus 5 if it has a system instruction. The local Gemini route uses this framing for conversations. Raw text on `/count` has no role overhead.

Measure `gemini_framing` by hand. Without it, conversations use one role token per turn.

To measure the other models without framing or single-message overhead, set `OPENAI_API_KEY`, `ANTHROPIC_API_KEY`, `MISTRAL_API_KEY` or `GEMINI_API_KEY` and run this from the repository root. It sends four fixed sentences, each once and then doubled, and saves a value only if all four agree.

```sh
mise exec -- python crates/stopdividingbyfour-train/scripts/calibrate_overhead.py --write
```

For OpenAI and Mistral models, `single_message_overhead` also supplies the framing. An optional `[[raw_frame]]` table (`models`, `frame`) holds framing measured by hand, for these cases:

- Grok models, as in [Grok 4.7](unknown/grok-4.7.toml).
- Anthropic models without a request estimator, as in [Claude 4.0–4.6](unknown/claude-4.0-4.6.toml).
- OpenAI conversations and tools, with `open_ai_chat`, as in [o200k_base](bpe/o200k_base.toml).
- Cohere Chat models, with `cohere`, as in [Command A](bpe/cohere-command-a.toml).

Never copy these values from a sibling model without measuring.

`ModelCatalog::resolve_text` returns the tokenizer, its sources and the model's framing and provider endpoint. The published snapshot records the tokenizer's estimator assignment and each model's exact-count and provider capabilities. A model with none of them is known but unsupported, such as [Amazon Nova 2 Lite](unknown/nova-2-lite.toml).

## Reproducing a measurement

[probes.toml](probes.toml) pins the inputs and library versions. Read [the corpus](../../stopdividingbyfour-train/data/corpus) at `corpus_revision`, in filename order, then line order, then sample order. Use the second element of every sample pair. Keep duplicate strings. Take the 596 validation samples first, then all other samples in their original order, then `edge_cases`. Do not include fixtures. For the 68 control inputs, use all `controls` in order, then each again with `x` prepended and ` y` appended.

Count each string independently with no padding, truncation, or automatic special tokens. Use `encode_ordinary` for tiktoken, `encode(text, add_special_tokens=False).ids` for Hugging Face Tokenizers, and `encode(text, out_type=int, add_bos=False, add_eos=False)` for SentencePiece. Added tokens in a JSON file can still match literal text. The comparison excludes repository Python wrappers and chat templates.

Hash the ordered list of counts for each set separately as SHA-256 over compact UTF-8 JSON, equivalent to `json.dumps(counts, separators=(",", ":")).encode()`. The survey’s text digests are in Git history. Record `controls_sha256` on each variant. The input digest uses the same serialization with `ensure_ascii=False` on the concatenated list of text and control strings.

[Train](../../stopdividingbyfour-train/data/README.md#train) after changing a label file or a pin. This refreshes `[raw_counts]`, whose digests cover the corpus, fixtures and counts, and first counts any new file against the labels of its tokenizer. A file with matching counts still needs its own encoder for exact counting. The SDK uses the assigned weights for local estimates.
