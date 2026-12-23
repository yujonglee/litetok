# Estimating Claude Sonnet 5.5 request counts locally

This experiment uses the total returned by Anthropic's `/v1/messages/count_tokens` for `claude-sonnet-5-5`. Each request contains exactly one user message with string content and the default API settings. The fitted intercept includes the cost of that message format. The experiment uses no Claude vocabulary, token IDs, or segmentation labels.

## Observed results

Across 120 held-out messages (9–878 reference tokens, median 43), the combined predictor averaged 5.53 tokens of absolute error. The feature-only model averaged 5.84, a rescaled o200k estimate 12.81, and a fitted byte-length baseline 19.69. The combined estimate undercounted 48 times. Its calibrated upper estimate undercounted nine times, by up to 21 tokens.

On the 20 longer stress messages (80–3,976 tokens), the combined predictor had 1.0% median absolute error and an average absolute miss of 30.4 tokens. The upper estimate undercounted three messages, one Japanese and two Korean, by up to 38 tokens. This pilot supports a local estimate for rough routing. Hard context limits, multi-turn chat and tool schemas need separate evaluation.

On the test set, a successful count request took 237 ms at the median from the measurement client. In-process Rust scoring averaged 0.82 µs per message in the median batch. [Full results](results.json)

## Workload

The study uses the ten original groups of the [public corpus](../../data/README.md). Six contain Wikipedia excerpts (`english`, `arabic`, `japanese`, `korean`, `russian`, `chinese`). The other four are `prompts`, `python`, `javascript`, and `json`. The collector checks the digest of just these files so later additions to the corpus stay outside the study.

With a fixed seed we sampled one passage per document, using 24 documents per domain to fit coefficients, eight to calibrate a one-sided margin, and twelve for testing. The separate length stress set contains two messages per domain. Each joins the longest available excerpt from six unused documents with blank lines. The corpus digest and message digests pin the exact inputs.

## Fitting and scoring

We fit four linear predictors against the same 240 Claude counts. One uses UTF-8 byte length, one uses the shipped stopdividingbyfour estimate for `o200k_base`, one uses stopdividingbyfour's 26 character and run features, and one combines those features with the shipped estimate. All include an intercept. Each minimizes squared token residuals weighted by the inverse of the reference count, with a small ridge penalty on scaled non-intercept coefficients. We round the central estimates to the nearest integer.

For the combined predictor, calibration uses the 77th smallest of 80 signed residuals divided by the square root of the predicted count. We add this multiplier times the square root of each prediction and round up. The nominal target is 95% coverage on similar inputs. The stress messages test how that allowance behaves on longer inputs.

API timing measures successful HTTP attempts from this client with connection reuse and up to four concurrent requests. Local timing measures the combined Rust scorer in process on an Apple M5 Max, with preloaded test strings. It reports the median batch time divided by the number of messages.

## Reproduce

The recorded `results.json` used the earlier 26-feature SDK. The current SDK has 23 features, so running the evaluation at HEAD gives different estimates for the same messages.

For a 26-feature replay, run the evaluation at commit `5ab02ab`, just before the corpus expanded. Both that revision and the original import (`c20d17e`) reproduced the feature-only test error of 5.84 tokens. The combined predictor, which also uses the SDK's `o200k_base` estimate, averaged 5.78 tokens of absolute error in both replays. The study omits the exact SDK revision that produced the recorded 5.53. Local timing varies by machine.

The cached CSV provides all 460 labels for offline replay. From the repository root at HEAD or `5ab02ab`, run the following with Python 3, NumPy, and the checkout's Rust dependencies cached. The script prints the results to standard output.

```sh
python3 crates/stopdividingbyfour-train/research/claude_counts/evaluate.py
```

To check the sample hashes and split sizes at HEAD with Python alone, run

```sh
python3 -m unittest discover -s crates/stopdividingbyfour-train/research/claude_counts
```

To collect missing labels, run `collect.py` with `ANTHROPIC_API_KEY` in the environment. It verifies the study digest before sending excerpts and checkpoints successful requests. The CSV contains only content hashes, counts, and timings.

Anthropic describes the endpoint's count as an estimate of actual message usage. [Token counting](https://platform.claude.com/docs/en/build-with-claude/token-counting)
