# Byte patterns or a nonlinear model?

We tested whether a count estimator gains more from seeing short byte sequences or from learning a more flexible relationship between the existing 26 text features and token count. All candidates fit a separate output head for each tokenizer. This is an offline experiment.

## Results

The shared boundary table had the lowest mean error on both validation and test and the lowest rate of large undercounts. It improved test MAPE on all 11 open tokenizers relative to text alone. The additive head had the best validation score among the three new candidates, with a small increase in measured CPU cost. The hashed model narrowly led the new candidates on test MAPE but had a slightly higher rate of large undercounts than text alone. Given the small margins and repeated use of this public snapshot, we would keep text alone as the low-cost baseline and carry the additive head and boundary table forward to fresh gateway data.

| Model | Validation MAPE | Test MAPE | Test undercount >10% | Test p95 undercount |
|---|---:|---:|---:|---:|
| Text only | 10.05% | 9.38% | 17.12% | 22.12% |
| Additive | 9.92% | 9.23% | 16.94% | 21.10% |
| ReLU network | 10.03% | 9.32% | 16.72% | 21.80% |
| Hashed pairs and triples | 10.06% | 9.22% | 17.29% | 22.49% |
| Shared boundary table | 8.90% | 8.45% | 13.75% | 20.33% |

MAPE and the undercount rate are averaged equally over 11 target tokenizer IDs. The undercount rate is the fraction of prompts estimated more than 10% below the true count. At the 95th percentile, undercount is measured per tokenizer and then averaged across IDs. Claude is a separate request-count task and is excluded from those averages.

| Claude single-user message | Test MAPE | Test undercount >10% |
|---|---:|---:|
| Text only | 6.94% | 11.67% |
| Additive | 6.88% | 10.83% |
| ReLU network | 6.83% | 9.17% |
| Hashed pairs and triples | 6.59% | 11.67% |
| Shared boundary table | 6.29% | 9.17% |

## How much evidence is there for byte patterns?

Compared with text only, the hashed pairs and triples improved test MAPE for 7 of 11 target IDs. The change in mean MAPE was **−0.161 percentage points** (paired 95% bootstrap interval **−0.319 to −0.002**). Validation went the other way at **+0.012 points** (−0.165 to +0.194). The test rate of undercounts greater than 10% changed by **+0.167 points** (−0.276 to +0.623). The trial supports a small possible accuracy gain from this hash configuration. It provides little reason to pay its roughly 54% higher measured CPU cost on this laptop. On the separate Claude task the test MAPE change was −0.348 points (−0.809 to +0.114).

The boundary table improved MAPE for all 11 IDs on both splits. Its paired test changes were **−0.935 points** for MAPE (−1.352 to −0.528) and **−3.369 points** for large-undercount rate (−4.779 to −2.008).

The ReLU hidden layer reduced mean test MAPE by **0.059 points** (change −0.126 to +0.004) and reduced the large-undercount rate by **0.395 points** (change −0.696 to −0.105). Nine of the 11 target IDs improved on that undercount metric. Its validation undercount interval included zero (−0.425 to +0.195).

Each interval uses 20,000 seeded percentile bootstrap draws of whole source documents, stratified by the ten domains. Each draw retains all excerpts and all tokenizer predictions from a sampled document. Each split has 120 documents, 12 per domain. The intervals describe variation across documents for these fitted models and fixed tokenizer IDs. Repeated use of this public benchmark, selection among multiple candidates, variation from retraining and shifts in gateway traffic are outside their scope.

To reproduce the intervals, add `STOPDIVIDINGBYFOUR_REPORT_ROW_ERRORS=1` to the experiment command, redirect stdout to a log file, then run `python3 crates/stopdividingbyfour-train/research/paired_errors.py PATH_TO_LOG` from the same checkout with NumPy installed ([script](https://github.com/yujonglee/stopdividingbyfour/blob/393a9a0/crates/stopdividingbyfour-train/research/paired_errors.py)). Use `--corpus` to supply a local copy of the same pinned archive if it is outside the default cache.

## What was fitted

- **Text only.** The production feature extractor yields 26 measurements including the intercept. The trainer fits a linear count predictor on each target.
- **Additive.** For each of the 25 non-intercept features, one extra coefficient can change its slope when that feature exceeds 10% of the text's measured mass. Mass is the sum of character-class counts and digit groups. All 51 inputs derive from the same 26 values. The knot was fixed before evaluation.
- **ReLU network.** A shared hidden layer of 12 units predicts the counts of five reference tokenizers from the 26 inputs. Training uses 250 deterministic, full-batch Adam steps on a smoothed relative loss. A new target fits its own weights on the original 26 features and the five reference predictions. At activation we collapse the two adjacent linear layers into 12 coefficients.
- **Hashed byte pairs and triples.** Each adjacent pair and triple maps to one of 128 buckets for its sequence length. For each reference tokenizer, relative-error ridge regression learns bucket weights against the residual of its text-only estimate. This yields five sets of 256 signed weights using count labels alone. A target fits 31 coefficients, then activation combines the five reference tables into one 256-entry array for direct lookup. Many byte sequences collide at this size. The experiment measures one specific hash width and regularization setting.
- **Boundary table.** A single table averages byte-context probabilities from the same five references, rounded to bytes before use. It uses token-start labels from the references. The target fits one extra coefficient from total counts.

The two shared count-trained representations and the boundary table use the same reference IDs (cl100k, o200k, Llama 3, BERT uncased, and T5 small). None of the 11 targets contributed labels to the shared representations. Each training row's shared features exclude its entire document fold. All five target heads use the same 3,015 training counts, regularized percentage-error fit, unit calibration scale, and rounding. We evaluated 596 validation and 599 test texts from ten domains. Nine target IDs use BPE, one uses WordPiece, and one uses Unigram. Claude uses 240 cached single-user-message training counts and 120 test counts without additional API calls.

## Cost

| Model | Shared weights and keys | Per-ID weights | CPU ns/byte |
|---|---:|---:|---:|
| Text only | 0 | 104 B | 1.176 |
| Additive | 0 | 204 B | 1.232 |
| ReLU network | 1,488 B | 124 B | 1.279 |
| Hashed pairs and triples | 5,120 B | 124 B | 1.815 |
| Shared boundary table | 224 KiB | 108 B | 2.169 |

Sizes are uncompressed parameter bytes. They exclude code and metadata. The byte-pattern scorer also materializes 1,024 bytes per active ID and the ReLU scorer materializes 48 bytes. CPU measures complete single-threaded Rust estimates with a warm Qwen3 adapter, including text extraction and all candidate-specific work. Nine measured rounds follow one warm-up round. Methods rotate order, each scoring 50 passes over the same 599 test inputs (204,314 bytes per pass, maximum prompt 2,715 bytes). We report median thread CPU time per input byte on an Apple M5 Max using a native release build with Rust 1.98.0. These are short-input laptop measurements. Linux server throughput, long-context undercount and hot-prefix reuse need separate measurements.

## Reproduce

The study code was removed after commit `393a9a0`. Check out `5ab02ab`, the last commit with the corpus pinned below, and run from the workspace root.

```sh
STOPDIVIDINGBYFOUR_CORPUS_SHA256=541a0a101cfd8f53097861174e108df24bc7ffb2a0963526467126761f261297 \
  cargo test --locked --release -p stopdividingbyfour-train compare_feature_candidates -- --ignored --nocapture
```

The `metric` rows give per-ID MAPE, rate of undercounts greater than 10%, and 95th percentile undercount, all in percent. The `cpu` rows give thread nanoseconds per byte. [Rust experiment](https://github.com/yujonglee/stopdividingbyfour/blob/5ab02ab/crates/stopdividingbyfour-train/research/feature_candidates.rs)
