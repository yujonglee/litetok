# Training data

| Path | Contents |
| --- | --- |
| `corpus/*.jsonl` | The frozen corpus, one file per language or kind of text, listed in [`groups.py`](../scripts/groups.py). |
| `fixtures.jsonl` | The original handwritten samples, added to the corpus after it is read. |
| `labels/<tokenizer_id>.json` | Exact raw-text counts for one measured tokenizer ID across all splits. |

Provider-reported single-user request counts live with their registry entry in `crates/stopdividingbyfour-registry/tokenizers/<name>/counts.json`. Hosted raw-text counts use the same split order and label directory as local encodings.

The trainer reads every `*.jsonl` file in `corpus/`. Ordinary Cargo builds and tests use the packaged weights and never read it. The docs build shows one `test` sample per file with its exact counts, and fails if a label file does not match the corpus.

## Reproduce the feature selection study

Run the offline refits from the repository root with the default corpus. The ignored test verifies the corpus and fixture hashes, reads the bundled raw label vectors and pinned request totals, and checks the full refits against every installed coefficient bit. It writes the [training guide’s feature selection data](../../../apps/docs/src/components/reference/FeatureSelection.astro) to the build directory. Review the comparison before refreshing the docs copy.

```sh
mise exec -- cargo test --locked --release -p stopdividingbyfour-train feature_ablation -- --ignored
diff -u apps/docs/data/feature-ablation.json target/feature-ablation.json
```

The [experiment](../research/ablation.rs) omits one column at a time and refits on training rows only. It also tests joint removals and shared script coefficients. Each split reports ordinary MAPE in percent, averaged equally over bundled tokenizers. `check` uses validation for raw counts and calibration for request totals. `worstValidation` is the largest increase across individual tokenizer and domain pairs. `worstTest` first averages across tokenizers within each domain. Both changes use percentage points.

## Add a group

A group is one file in `corpus/` with one `domain`, such as a language or a kind of code. Each group is sampled and split on its own, and reports show its error separately. Run these from the repository root.

1. Append a `Group` to [`groups.py`](../scripts/groups.py). Use `wikipedia(lang)`, `archive(url, pattern)`, or any function that returns candidates with a stable `https://` source URL.
2. Collect it. This only writes groups that have no file yet. To collect an existing group again, use `collect-corpus NAME --replace`.

   ```sh
   mise exec -- pnpm nx run stopdividingbyfour-train:collect-corpus
   ```
3. Score the installed weights on the test split, then retrain. Both commands print the error of each group, worst first.

   The pair table is frozen under `linear-v1`. Keep it when the corpus changes. A new table requires a new contract ID, SDK support and retraining.

   ```sh
   mise exec -- pnpm nx run stopdividingbyfour-train:evaluate --all
   mise exec -- pnpm nx run stopdividingbyfour-train:train --all
   ```
   The `importance` function in [`training.rs`](../src/training.rs) gives English Wikipedia, Python, JavaScript and JSON samples triple weight and standalone prompts tenfold weight in raw-text fits. Single-user request fits give each labeled training row equal weight because the sample is balanced across domains.
4. Rebuild the raw-text labels as described below, including the hosted counts. Refresh the [catalog probes](../../stopdividingbyfour-registry/families/README.md#adding-a-model) and verify that checkpoints sharing an estimator still agree on the expanded corpus.

   ```sh
   mise exec -- cargo run --locked --release -p stopdividingbyfour-train -- sources
   ```

Models fitted from provider request counts only use samples listed in their `counts.json`, so a new group has no effect on them until its samples are counted.

## Rebuild the raw-text labels

The offline `labels` command verifies and copies pinned hosted counts. To refresh either Grok label file, supply `GROK_API_KEY` in the environment and run the collector with `grok-4.20` or `grok-4.7`. It sends each frozen sample to xAI's `/v1/tokenize-text` and verifies that the returned bytes reproduce the input.

```sh
mise exec -- python crates/stopdividingbyfour-train/scripts/collect_grok.py grok-4.7 --out target/labels
```

Review the counts, copy the new file to `data/labels/`, pin the printed SHA-256 in the corresponding `tokenizer.toml` and retrain the estimator.

The trainer needs CMake and a C++ compiler for SentencePiece. Run from the repository root with `STOPDIVIDINGBYFOUR_CORPUS` and `STOPDIVIDINGBYFOUR_CORPUS_SHA256` unset to reproduce the checked-in files.

```sh
cargo run --locked --release -p stopdividingbyfour-train -- labels --out crates/stopdividingbyfour-train/data/labels --all
```

`--all` selects the [catalog](../../stopdividingbyfour-registry/families/README.md) entries with a measured label source. To generate a subset, replace `--all` with tokenizer IDs or `--model` followed by full model IDs. An explicit selection that includes an unknown or unmeasured entry fails before generation. Each output file is replaced atomically. An interrupted batch can be resumed by naming the remaining IDs. Use a separate output directory for a different corpus.

Each file records `tokenizer_id`, the source, `corpus_sha256`, `fixtures_sha256`, and `counts`. Within each split, `counts[split][i]` labels `corpus.split(split)[i]` from the trainer. The frozen corpus comes first, then the supplemental fixtures in file order after duplicate removal. The two hashes cover the corpus snapshot and the exact fixture file respectively. A zero count is valid if the tokenizer normalizes a sample away.

The generator uses the encoding bundled with tiktoken-rs or verifies the SHA-256 of a downloaded tokenizer before caching it. It encodes each sample independently without padding, truncation, added BOS/EOS, or chat formatting. It preserves the trainer's handling of literal special strings in Hugging Face tokenizers. The [survey](../../stopdividingbyfour-registry/families/probes.toml) has separate edge cases and control probes, which are excluded from the training files.

This command only generates counts. The existing `tokenizer` command still labels its inputs, fits weights, and checks accuracy separately.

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

Use non-blank strings for `source`, `domain`, and both parts of each `[kind, text]` pair. Every document needs at least one sample. Across all files, sources must be unique and sample texts must be unique after collapsing whitespace and lowercasing. Every domain needs documents in all four splits (`train`, `validation`, `calibration`, `test`). The check and the trainer both reject a corpus where one is missing.

`fmt-corpus` validates the whole corpus before rewriting any files. It uses the collection script's field order, spacing and escaping, preserving sample text and record order. Review the diff before committing because the digest includes JSON formatting.

File names only organize the documents: the `domain` field is what reports group by. The trainer orders documents by the SHA-256 of their `source` and digests their lines in that order, so moving documents between files changes neither the fit nor the digest. Adding, removing or editing a document changes both.

After a corpus or fixture change, `evaluate --all`, `tokenizer --all` and `labels --all` skip hosted raw counts collected for a different snapshot and print the affected IDs. Explicit selections require matching counts. Refresh and pin both Grok label files before rebuilding the docs, then retrain those estimators.

## Training on another corpus

Set `STOPDIVIDINGBYFOUR_CORPUS` to a directory of JSONL files or to an `s3://bucket/prefix` holding them, and optionally `STOPDIVIDINGBYFOUR_CORPUS_SHA256` to the expected digest. S3 uses the AWS CLI with the job's credentials and removes the temporary download afterwards.

```sh
export STOPDIVIDINGBYFOUR_CORPUS="s3://${CORPUS_BUCKET}/snapshots/${CORPUS_REVISION}/"
export STOPDIVIDINGBYFOUR_CORPUS_SHA256="${CORPUS_SHA256:?set the expected corpus digest}"
cargo run --locked --release -p stopdividingbyfour-train -- tokenizer --all
cargo build --locked --release -p stopdividingbyfour-runtime
```

## Reference benchmark

The frozen corpus contains 96 documents from each group in [`scripts/groups.py`](../scripts/groups.py). Each JSONL record stores the original source URL (with an archive member or row number where applicable), split, domain, and sampled text. The records include excerpts, Wikipedia page titles, and whole Dolly instructions. The sampled text is UTF-8. For Wikipedia and code, different-length excerpts of a given document can overlap within its split.

- Every `wikipedia(...)` group draws articles from the [November 2023 Wikimedia Wikipedia snapshot](https://huggingface.co/datasets/wikimedia/wikipedia). The source URL on each record credits the article and links to its contributor history. The snapshot lists CC BY-SA 3.0 and GFDL.
- English instructions come from [Databricks Dolly 15k](https://huggingface.co/datasets/databricks/databricks-dolly-15k), licensed CC BY-SA 3.0. Standalone prompts use brainstorming, open QA and creative writing instructions. For summarization, the collector joins the instruction and its complete context with a blank line. It takes the first instruction for each distinct normalized context and excludes responses. These prompts can exceed the 950-code-point excerpt limit.
- [CPython 3.13.1](https://www.python.org/downloads/release/python-3131/) supplies three groups under the PSF license. Python files come from the top-level standard library, C files from Modules, Objects, Python and Parser, and reStructuredText from the library reference.
- JavaScript source comes from [npm CLI 11.4.2](https://github.com/npm/cli/tree/v11.4.2). JSON records are individual bundled dependency manifests from the same release. Source member names identify the packages and their upstream license notices.

The builder samples article IDs from five fixed blocks per language, orders candidate documents by SHA-256 of the source ID, assigns the split within each domain, and draws seeded excerpts of up to 950 Unicode code points. It removes normalized exact duplicates. Each domain contributes 60 training documents and 12 each for validation, calibration, and test. The [collection script](../scripts/collect_corpus.py) reproduces these files from an empty `corpus/`. To reproduce the shipped models, use the exact corpus named by the `corpus` digest in each tokenizer's `crates/stopdividingbyfour-registry/tokenizers/<name>/generated/report.json`.
