# Training data

| Path | Contents |
| --- | --- |
| `corpus/*.jsonl` | The frozen corpus, one file per language or kind of text: `english`, `korean`, `japanese`, `chinese`, `arabic`, `russian`, `python`, `javascript`, `json`, `prompts`. |
| `fixtures.jsonl` | The original handwritten samples, added to the corpus after it is read. |

Provider-reported counts for tokenizers that cannot be run locally live with their registry entry, in `crates/litetok-registry/tokenizers/<name>/counts.json`.

The trainer reads every `*.jsonl` file in `corpus/`. Ordinary Cargo builds and tests use the packaged weights and never read it.

## Corpus format

Run these commands from the repository root. The workspace check and CI run the first command on the checked-in corpus, regardless of `LITETOK_CORPUS`.

```sh
npx nx run litetok-train:check-corpus
npx nx run litetok-train:fmt-corpus
```

Each file must contain at least one document. Use one UTF-8 JSON object per line, with an LF after every record and no blank lines. Use exactly these four fields in the order shown.

```json
{"source": "doc-42", "domain": "support", "split": "train", "samples": [["excerpt", "How do I change my account settings?"]]}
```

Use non-blank strings for `source`, `domain`, and both parts of each `[kind, text]` pair. Every document needs at least one sample. Across all files, sources must be unique and sample texts must be unique after collapsing whitespace and lowercasing. Supply documents for all four splits (`train`, `validation`, `calibration`, `test`).

`fmt-corpus` validates the whole corpus before rewriting any files. It uses the collection script's field order, spacing and escaping, preserving sample text and record order. Review the diff before committing because the digest includes JSON formatting.

File names only organize the documents: the `domain` field is what reports group by. To add a kind of text, add a file such as `agent.jsonl`. The trainer orders documents by the SHA-256 of their `source` and digests their lines in that order, so moving documents between files changes neither the fit nor the digest. Adding, removing or editing a document changes both.

Nothing pins a trained tokenizer to a corpus. After changing the corpus, run `tokenizer --all` to retrain every registered tokenizer, or `tokenizer NAME` to retrain only some.

## Training on another corpus

Set `LITETOK_CORPUS` to a directory of JSONL files or to an `s3://bucket/prefix` holding them, and optionally `LITETOK_CORPUS_SHA256` to the expected digest. S3 uses the AWS CLI with the job's credentials and removes the temporary download afterwards.

```sh
export LITETOK_CORPUS="s3://${CORPUS_BUCKET}/snapshots/${CORPUS_REVISION}/"
export LITETOK_CORPUS_SHA256="${CORPUS_SHA256:?set the expected corpus digest}"
cargo run --locked --release -p litetok-train -- tokenizer --all
cargo build --locked --release -p litetok-runtime
```

## Reference benchmark

The frozen corpus contains 96 documents from each of ten domains. Each JSONL record stores the original source URL (with an archive member or row number where applicable), split, domain, and sampled text. The records include excerpts, Wikipedia page titles, and whole Dolly instructions. The sampled text is UTF-8. For Wikipedia and code, different-length excerpts of a given document can overlap within its split.

- English, Arabic, Japanese, Korean, Russian, and Chinese articles come from the [November 2023 Wikimedia Wikipedia snapshot](https://huggingface.co/datasets/wikimedia/wikipedia). The source URL on each record credits the article and links to its contributor history. The snapshot lists CC BY-SA 3.0 and GFDL.
- English instructions come from [Databricks Dolly 15k](https://huggingface.co/datasets/databricks/databricks-dolly-15k), licensed CC BY-SA 3.0. The sample uses standalone brainstorming, open QA, and creative writing instructions.
- Python source comes from the top-level standard library in [CPython 3.13.1](https://www.python.org/downloads/release/python-3131/) under the PSF license.
- JavaScript source comes from [npm CLI 11.4.2](https://github.com/npm/cli/tree/v11.4.2). JSON records are individual bundled dependency manifests from the same release. Source member names identify the packages and their upstream license notices.

The builder samples article IDs from five fixed blocks per language, orders candidate documents by SHA-256 of the source ID, assigns the split within each domain, and draws seeded excerpts of up to 950 Unicode code points. It removes normalized exact duplicates. Each domain contributes 60 training documents and 12 each for validation, calibration, and test. The [collection script](../scripts/collect_corpus.py) rewrites `corpus/`. To reproduce the shipped models, use the exact corpus named by the `corpus` digest in each tokenizer's `crates/litetok-registry/tokenizers/<name>/generated/report.json`.
