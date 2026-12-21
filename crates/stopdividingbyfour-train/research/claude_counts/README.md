# Estimating Claude Sonnet 5.5 request counts locally

This experiment uses the total returned by Anthropic's `/v1/messages/count_tokens` for `claude-sonnet-5-5`. Each request contains exactly one user message with string content and the default API settings. The fitted intercept includes the cost of that message format. The experiment uses no Claude vocabulary, token IDs, or segmentation labels.

## Observed results

Across 120 held-out messages (9–878 reference tokens, median 43), the combined predictor averaged 5.53 tokens of absolute error. The feature-only model averaged 5.84, a rescaled o200k estimate 12.81, and a fitted byte-length baseline 19.69. The combined estimate undercounted 48 times. Its calibrated upper estimate undercounted nine times, by up to 21 tokens.

On the 20 longer stress messages (80–3,976 tokens), the combined predictor had 1.0% median absolute error and an average absolute miss of 30.4 tokens. The upper estimate undercounted three messages, one Japanese and two Korean, by up to 38 tokens. This pilot supports a local estimate for rough routing. Hard context limits, multi-turn chat and tool schemas need separate evaluation.

On the test set, a successful count request took 237 ms at the median from the measurement client. In-process Rust scoring averaged 0.82 µs per message in the median batch. [Full results](results.json)

## Workload

The [frozen public corpus](../../data/README.md) has ten domains covering six Wikipedia languages, Python, JavaScript, JSON, and English instructions. With a fixed seed we sampled one passage per document, using 24 documents per domain to fit coefficients, eight to calibrate a one-sided margin, and twelve for testing. The separate length stress set contains two messages per domain. Each joins the longest available excerpt from six unused documents with blank lines. The corpus digest and message digests pin the exact inputs.

## Fitting and scoring

We fit four linear predictors against the same 240 Claude counts. One uses UTF-8 byte length, one uses the shipped stopdividingbyfour estimate for `o200k_base`, one uses stopdividingbyfour's 26 character and run features, and one combines those features with the shipped estimate. All include an intercept. Each minimizes squared token residuals weighted by the inverse of the reference count, with a small ridge penalty on scaled non-intercept coefficients. We round the central estimates to the nearest integer.

For the combined predictor, calibration uses the 77th smallest of 80 signed residuals divided by the square root of the predicted count. We add this multiplier times the square root of each prediction and round up. The nominal target is 95% coverage on similar inputs. The stress messages test how that allowance behaves on longer inputs.

API timing measures successful HTTP attempts from this client with connection reuse and up to four concurrent requests. Local timing measures the combined Rust scorer in process on an Apple M5 Max, with preloaded test strings. It reports the median batch time divided by the number of messages.

## Reproduce

The cached CSV provides all labels for offline replay. From the repository root, with Python 3, NumPy, and the Rust dependencies available:

```sh
python3 crates/stopdividingbyfour-train/research/claude_counts/evaluate.py
```

To collect missing labels, run `collect.py` with `ANTHROPIC_API_KEY` in the environment. It verifies the public corpus digest before sending excerpts and checkpoints successful requests. The CSV contains only content hashes, counts, and timings.

Anthropic describes the endpoint's count as an estimate of actual message usage. [Token counting](https://platform.claude.com/docs/en/build-with-claude/token-counting)
