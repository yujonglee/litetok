# Training data

| Path | Contents |
| --- | --- |
| `corpus/*.jsonl` | The frozen corpus, one file per language or kind of text, listed in [`groups.py`](../scripts/groups.py). |
| `fixtures.jsonl` | The original handwritten samples, added to the corpus after it is read. |
| `labels/<tokenizer_id>.json` | Exact raw-text counts for one measured tokenizer ID across all splits. Raw-text weights are fitted from the corpus and these files, without the tokenizer. |

Provider-reported single-user request counts live with their registry entry in `crates/stopdividingbyfour-registry/tokenizers/<name>/counts.json`. Hosted raw-text counts use the same split order and label directory as local encodings.

The trainer reads every `*.jsonl` file in `corpus/`. Its tests refit every bundled model and require the committed weights, golden results and reports byte for byte. A change to the corpus, the labels or the recipe therefore fails the tests until you [train](#train). Ordinary Cargo builds and the tests of other crates use the packaged weights and never read the corpus. The docs build shows one `test` sample per file with its exact counts, and fails if a label file does not match the corpus.

## Reproduce the feature selection study

Run the offline refits from the repository root. They always use the checked-in corpus. The study covers the 14 raw-text tokenizers listed in `STUDIED` in the [experiment](../research/ablation.rs) and the request fit. The ignored test verifies the corpus and fixture hashes, reads the label files and pinned request totals, and checks each full refit against the installed coefficient bits. It writes the [training guide’s feature selection data](../../../apps/docs/src/components/reference/FeatureSelection.astro) to the build directory. Review the comparison before refreshing the docs copy.

```sh
mise exec -- cargo test --locked --release -p stopdividingbyfour-train feature_ablation -- --ignored
diff -u apps/docs/data/feature-ablation.json target/feature-ablation.json
```

The experiment omits one column at a time and refits on training rows only. It also tests joint removals and shared script coefficients. Each split reports ordinary MAPE in percent, averaged equally over the studied tokenizers. `check` uses validation for raw counts and calibration for request totals. `worstValidation` is the largest increase across individual tokenizer and domain pairs. `worstTest` first averages across tokenizers within each domain. Both changes use percentage points.

## Add a group

A group is one file in `corpus/` with one `domain`, such as a language or a kind of code. Each group is sampled and split on its own, and reports show its error separately. Run these from the repository root.

1. Append a `Group` to [`groups.py`](../scripts/groups.py). Use `wikipedia(lang)`, `archive(url, pattern)`, or any function that returns candidates with a stable `https://` source URL.
2. Collect it. This only writes groups that have no file yet. To collect an existing group again, use `collect-corpus NAME --replace`.

   ```sh
   mise exec -- pnpm nx run stopdividingbyfour-train:collect-corpus
   ```
3. Follow the steps for a [changed corpus](#refresh). The diff of each `generated/report.json` shows the error of every group.

Models fitted from provider request counts only use samples listed in their `counts.json`, so a new group has no effect on them until its samples are counted.

## Train

```sh
mise exec -- pnpm nx run stopdividingbyfour-train:train --output-style=static [OWNER/REPO[=TOKENIZER_ID] ...]
```

One command brings every generated file up to date. The [catalog guide](../../stopdividingbyfour-registry/families/README.md#adding-a-model) explains when to name repositories. The command:

1. Counts the corpus with each local tokenizer whose labels are missing or stale.
2. Pins the given Hugging Face repositories.
3. Decides which tokenizers [share weights](#sharing).
4. Counts pinned files that have not been compared with their tokenizer's labels yet.
5. Fits all weights, checks the error limits, and writes the changed files.
6. Updates the published snapshot, the Cargo features and the feature list in the facade README.

A raw-text fit needs a validation MAPE of at most 20%. Its test error is reported and decides nothing. A request fit has no validation samples and needs a test MAPE of at most 25%.

A failure before the files are written leaves the working tree unchanged. If the command is interrupted while it writes, undo its changes to `crates/stopdividingbyfour-registry` and `data/labels` with Git and run it again.

The trainer needs CMake and a C++ compiler for SentencePiece. It verifies the SHA-256 of each downloaded tokenizer file before it caches it.

### Sharing

A tokenizer reuses the weights of another one if this costs at most 0.25 percentage points of error overall and 1 point in every domain. Otherwise it gets its own weights. The rule is in [`sharing.rs`](../src/sharing.rs).

- The cost is the increase in error on training documents that neither fit has seen, from three document folds. Both limits apply to the upper end of a one-sided 95% interval, so an uncertain result leads to separate weights.
- The overall figure weights samples by `METRIC` in [`eval.rs`](../src/eval.rs). English Wikipedia, Python, JavaScript and JSON samples count three times, and standalone prompts ten times.
- Tokenizers with equal counts can always share, but a local tokenizer never uses weights trained on hosted counts.
- A tokenizer with its own weights keeps them. If it could now reuse others, the command prints a note, and [deleting its row](../../stopdividingbyfour-registry/families/README.md#shared-weights) has it decided again.

### Refresh

Every run refits all tokenizers with one recipe per kind of label, so the committed labels reproduce every shipped weight. Unchanged inputs give unchanged files. Changed inputs replace the weights even where the error rises, as long as it stays within the limits. Review the old and new error that the command prints for each changed fit, and the reports by domain.

- **Changed corpus or fixtures.** Run `check-corpus`, [collect](#hosted-labels) the counts of every hosted tokenizer again, then train once.
- **Minimum cost.** `RAW.min_cost` makes every fit charge at least 3 tokens for each repeat of `getUserNameById`. The corpus has little camelCase, so its error alone does not show when identifiers are undercounted. Other names at the same rate can cost far more accuracy, so measure on real identifiers before changing the text or the number.
- **Changed recipe.** Change only `RAW` in [`fit.rs`](../src/fit.rs), on unchanged data, and compare the error of each domain. `RAW` weights samples by `METRIC`. To change those weights, give `RAW` its own table, because `METRIC` also decides which tokenizers share. Request fits use `REQUEST`, which counts every sample once.

The pair table is frozen under `linear-v1`. A new table requires a new contract ID, SDK support and retraining.

## Raw-text labels

Each file records `tokenizer_id`, the source, `corpus_sha256`, `fixtures_sha256`, and `counts`. Within each split, `counts[split][i]` labels `corpus.split(split)[i]` from the trainer. The frozen corpus comes first, then the supplemental fixtures in file order after duplicate removal. The two hashes cover the corpus snapshot and the exact fixture file respectively. A zero count is valid if the tokenizer normalizes a sample away.

The trainer encodes each sample independently without padding, truncation, added BOS/EOS, or chat formatting. It counts literal special strings such as `<|endoftext|>` as plain text, and stops if a tokenizer adds special tokens or a count is impossible for its text. The [survey](../../stopdividingbyfour-registry/families/probes.toml) has separate edge cases and control probes, which are excluded from the training files.

### Hosted labels

The trainer never contacts a provider. It stops before counting anything if hosted labels are missing or belong to another corpus, and prints the command for each one. The [collector](../scripts/collect_hosted.py) takes the tokenizer ID, reads `label_source` from the family file and sends each corpus and fixture text to the provider in its own request, about 17,000 in total.

```sh
mise exec -- python crates/stopdividingbyfour-train/scripts/collect_hosted.py grok-4.7
```

Grok models need `GROK_API_KEY`. The collector counts them with xAI's `/v1/tokenize-text` and verifies that the returned bytes reproduce the input.

Other models need a [`[[count_api]]`](../../stopdividingbyfour-registry/families/README.md#provider-counting) entry with a measured overhead, which the collector subtracts from the endpoint's total. Anthropic models are rejected because their counts train request fits. Before trusting the first file from an endpoint, compare a sample of its counts, including texts with outer whitespace. Nobody has verified that the overhead is the same for every text.

The collector writes to `data/labels/`. If the file exists, every text that has not changed must keep its count. Otherwise the collector saves nothing and prints how many counts differ and their mean ratio. Pass `--replace` to accept the new counts, then train.

## Corpus format

Run these commands from the repository root. The workspace check and CI run the first command on the checked-in corpus, regardless of `STOPDIVIDINGBYFOUR_CORPUS`.

```sh
mise exec -- pnpm nx run stopdividingbyfour-train:check-corpus
mise exec -- pnpm nx run stopdividingbyfour-train:fmt-corpus
```

Each file must contain at least one document. Use one UTF-8 JSON object per line, with an LF after every record and no blank lines. Use exactly these four fields in the order shown.

```json
{"source": "doc-42", "domain": "support", "split": "train", "samples": [["excerpt", "How do I change my account settings?"]]}
```

Use non-blank strings for `source`, `domain`, and both parts of each `[kind, text]` pair. Every document needs at least one sample. Across all files, sources must be unique and sample texts must be unique after collapsing whitespace and lowercasing. Every domain needs documents in all four splits (`train`, `validation`, `calibration`, `test`). The check and the trainer both reject a corpus where one is missing. The check also requires 20 training documents in every domain, so that errors can be compared domain by domain.

`fmt-corpus` validates the whole corpus before rewriting any files. It uses the collection script's field order, spacing and escaping, preserving sample text and record order. Review the diff before committing because the digest includes JSON formatting.

File names only organize the documents: the `domain` field is what reports group by. The trainer orders documents by the SHA-256 of their `source` and digests their lines in that order, so moving documents between files changes neither the fit nor the digest. Adding, removing or editing a document changes both.

## Training on another corpus

Set `STOPDIVIDINGBYFOUR_CORPUS` to a directory of JSONL files or to an `s3://bucket/prefix` holding them, and optionally `STOPDIVIDINGBYFOUR_CORPUS_SHA256` to the expected digest. S3 uses the AWS CLI with the job's credentials and removes the temporary download afterwards. The command replaces the label files of local tokenizers and the registry's generated files in the working tree. Fits of provider counts that do not cover the corpus stay as they are.

```sh
export STOPDIVIDINGBYFOUR_CORPUS="s3://${CORPUS_BUCKET}/snapshots/${CORPUS_REVISION}/"
export STOPDIVIDINGBYFOUR_CORPUS_SHA256="${CORPUS_SHA256:?set the expected corpus digest}"
cargo run --locked --release -p stopdividingbyfour-train -- train
cargo build --locked --release -p stopdividingbyfour-runtime
```

## Reference benchmark

The frozen corpus contains 96 documents from each group in [`scripts/groups.py`](../scripts/groups.py). Each JSONL record stores the original source URL (with an archive member or row number where applicable), split, domain, and sampled text. The records include excerpts, Wikipedia page titles, and whole Dolly instructions. The sampled text is UTF-8. For Wikipedia and code, different-length excerpts of a given document can overlap within its split.

- Every `wikipedia(...)` group draws articles from the [November 2023 Wikimedia Wikipedia snapshot](https://huggingface.co/datasets/wikimedia/wikipedia). The source URL on each record credits the article and links to its contributor history. The snapshot lists CC BY-SA 3.0 and GFDL.
- English instructions come from [Databricks Dolly 15k](https://huggingface.co/datasets/databricks/databricks-dolly-15k), licensed CC BY-SA 3.0. Standalone prompts use brainstorming, open QA and creative writing instructions. For summarization, the collector joins the instruction and its complete context with a blank line. It takes the first instruction for each distinct normalized context and excludes responses. These prompts can exceed the 950-code-point excerpt limit.
- [CPython 3.13.1](https://www.python.org/downloads/release/python-3131/) supplies three groups under the PSF license. Python files come from the top-level standard library, C files from Modules, Objects, Python and Parser, and reStructuredText from the library reference.
- JavaScript source comes from [npm CLI 11.4.2](https://github.com/npm/cli/tree/v11.4.2). JSON records are individual bundled dependency manifests from the same release. Source member names identify the packages and their upstream license notices.

The builder samples article IDs from five fixed blocks per language, orders candidate documents by SHA-256 of the source ID, assigns the split within each domain, and draws seeded excerpts of up to 950 Unicode code points. It removes normalized exact duplicates. Each domain contributes 60 training documents and 12 each for validation, calibration, and test. The [collection script](../scripts/collect_corpus.py) reproduces these files from an empty `corpus/`. To reproduce the shipped models, use the exact corpus named by the `corpus` digest in each tokenizer's `crates/stopdividingbyfour-registry/tokenizers/<name>/generated/report.json`.
