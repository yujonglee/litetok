# Table-free estimates for complete chat requests

The highest-return change was fitting on complete, rendered conversations. On 19,965 held-out WildChat requests, the same 104-byte linear head went from 16.84% to 5.84% mean absolute percentage error for Qwen3 and from 23.06% to 6.06% for Llama 3.1. The additive model spent 100 more bytes per tokenizer for a further 0.29 and 0.28 percentage points. This experiment uses zero boundary tables. No candidate weights were installed in the runtime.

## Workloads and accuracy

Each independent request is a full prompt. We scored the same content under Qwen3-8B and Llama-3.1-8B-Instruct chat templates, including their generation prompts, then obtained ground truth with their pinned native tokenizers. Overlength stress requests were counted locally. We did not send requests to hosted models. Raw data and transcripts stay in the local benchmark directory.

| Workload | Tokenizer | Requests | Median / maximum true tokens | Characters ÷ 4 | Bytes ÷ 4 | Frozen text | Chat-fit text | Chat-fit additive |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| WildChat | qwen3 | 19,965 | 1,050 / 96,775 | 24.02% | 20.30% | 16.84% | 5.84% | 5.55% |
| SWE-agent | qwen3 | 6,654 | 11,470 / 71,544 | 7.16% | 7.15% | 4.57% | 3.37% | 3.24% |
| LongBench v2 | qwen3 | 203 | 120,030 / 806,438 | 13.43% | 13.35% | 4.72% | 5.45% | 5.90% |
| WildChat | llama3 | 19,965 | 1,077 / 96,758 | 26.42% | 24.47% | 23.06% | 6.06% | 5.78% |
| SWE-agent | llama3 | 6,654 | 10,576 / 70,440 | 6.05% | 6.04% | 9.64% | 3.30% | 2.79% |
| LongBench v2 | llama3 | 203 | 118,022 / 589,820 | 11.20% | 11.20% | 4.44% | 6.27% | 5.85% |

Each percentage is the mean of absolute relative errors across requests. The frozen heads use the 3,015-example reference training split. The chat-fit heads use 21,847 WildChat conversations. Both use the existing training objective and feature extractor. Text only uses 26 floats (104 bytes); additive uses 51 (204 bytes). The two heuristics divide Unicode scalar count or UTF-8 byte length by four, round to nearest integer (half up) and clamp to at least one. All four score the identical rendered string. All timings cover estimation on the rendered string; exact tokenization happens outside the timed section.

- **WildChat.** We took all qualifying rows in the first and last shards of a pinned 14-shard release. Each replay ends at the last user message and has at least two user turns. Deduplicating identical histories yielded 51,773 requests. A hash of the normalized opening user message keeps conversation branches together across training, calibration (9,961), and test (19,965 from 18,360 opening groups). These are replays of real conversations originally collected with other models. The two shards and their language mix may differ from deployed traffic. [WildChat-1M](https://huggingface.co/datasets/allenai/WildChat-1M)
- **SWE-agent.** An entirely external test of 6,654 recorded coding-agent histories across 307 issues from one pinned shard. We map the dataset’s AI role to assistant and keep its system instructions and user-role tool observations through the final user turn. [SWE-agent trajectories](https://huggingface.co/datasets/nebius/SWE-agent-trajectories)
- **LongBench v2.** A separate single-user long-document stress test of 203 unique original contexts between 200,000 and 900,000 UTF-8 bytes. We retain the intact context, question and choices, and use one question per context. This deliberately length-selected cohort tests 128-Ki-token decisions. It does not measure gateway prevalence. [LongBench v2](https://huggingface.co/datasets/zai-org/LongBench-v2)

The chat test improvement of additive over linear has a paired 95% bootstrap interval of 0.21–0.39 percentage points for Qwen and 0.21–0.36 for Llama (4,000 resamples of whole opening groups). On the independent long-document test, additive increased Qwen error by 0.45 points and reduced Llama error by 0.42. For an initial implementation, use the linear model and keep a separate budget calibration per tokenizer.

## How much training data helped?

The feature extractor, 26 coefficients, optimizer and 19,965 held-out chats were fixed across training-set sizes. The samples were deterministic nested random subsets of the chat training split. The figures are median MAPE across five sample orderings, with a single fit on the entire split. The same prompt IDs were used for both tokenizers.

| Training chats | Qwen3 test MAPE | Llama 3.1 test MAPE |
|---:|---:|---:|
| 128 | 19.15% | 32.93% |
| 512 | 6.77% | 7.47% |
| 2,048 | 6.07% | 6.38% |
| 8,192 | 5.89% | 6.14% |
| 21,847 | 5.84% | 6.06% |

This curve measures average error under the observed chat mix. Rare languages, long prompts and budget calibration can require more coverage. To reproduce it, run the Rust command below with the test filter `table_free_learning_curve`.

## English and CJK

WildChat supplies one language label per conversation. These sets can contain code and mixed-language content. Signed bias is the mean of (estimate − truth) / truth; negative values indicate undercounting.

| Model | Language | Test chats | Characters ÷ 4 error | Characters ÷ 4 bias | Bytes ÷ 4 error | Chat-fit text error | Chats undercounted >10%, chars ÷ 4 / chat-fit text |
|---|---|---:|---:|---:|---:|---:|---:|
| qwen3 | English | 9,458 | 19.39% | +13.89% | 19.77% | 4.10% | 10.3% / 4.2% |
| qwen3 | Chinese | 4,778 | 41.64% | -40.86% | 19.14% | 5.05% | 93.2% / 5.9% |
| qwen3 | Japanese | 73 | 43.06% | -43.06% | 12.81% | 7.19% | 89.0% / 9.6% |
| qwen3 | Korean | 132 | 48.42% | -48.23% | 9.53% | 5.42% | 99.2% / 7.6% |
| llama3 | English | 9,458 | 25.65% | +22.40% | 26.33% | 4.41% | 6.2% / 5.2% |
| llama3 | Chinese | 4,778 | 43.30% | -38.65% | 13.70% | 5.24% | 89.4% / 7.5% |
| llama3 | Japanese | 73 | 42.19% | -37.44% | 15.77% | 6.53% | 80.8% / 9.6% |
| llama3 | Korean | 132 | 39.05% | -37.42% | 11.67% | 5.44% | 92.4% / 9.8% |

As a separate prose check, the existing Llama 3 reference report measured characters ÷ 4 at 16.25% MAPE on 70 English Wikipedia excerpts, versus 67.49% on Chinese, 61.53% on Japanese, and 62.08% on Korean. The Japanese and Korean chat slices are small enough that their exact percentages warrant caution. [Reference evaluation](../../../crates/stopdividingbyfour-registry/tokenizers/llama3/generated/report.json)

## Budget decisions

Treat the threshold as the available input-token budget after reserving any output allowance. A false fit means the estimate admitted a request whose true count exceeded the threshold. The guarded policy multiplies the estimated count by the 99th-percentile ratio of true to estimated counts on the separate WildChat calibration split (ceil after multiplication). When the upper estimate exceeds budget, this replay simulates an exact check. Direct admission can still miss an overage. Each margin below was fixed before scoring either external cohort. Coverage of individual counts and the fraction of over-budget requests incorrectly admitted answer different questions.

| Workload | Model | Budget | Truly over | False fits, chars ÷ 4 | False fits, text | False fits, guarded text | Exact checks, guarded text |
|---|---|---:|---:|---:|---:|---:|---:|
| WildChat | qwen3 | 4,096 | 2,289 | 281 | 120 | 4 | 3,906 / 19,965 (19.6%) |
| WildChat | qwen3 | 8,192 | 880 | 199 | 76 | 3 | 1,426 / 19,965 (7.1%) |
| WildChat | qwen3 | 32,768 | 95 | 34 | 11 | 1 | 148 / 19,965 (0.7%) |
| WildChat | llama3 | 4,096 | 2,212 | 215 | 113 | 7 | 3,891 / 19,965 (19.5%) |
| WildChat | llama3 | 8,192 | 843 | 175 | 63 | 5 | 1,366 / 19,965 (6.8%) |
| WildChat | llama3 | 32,768 | 93 | 31 | 13 | 1 | 149 / 19,965 (0.7%) |
| SWE-agent | qwen3 | 16,384 | 2,473 | 144 | 63 | 0 | 3,146 / 6,654 (47.3%) |
| SWE-agent | qwen3 | 32,768 | 167 | 98 | 38 | 0 | 1,953 / 6,654 (29.4%) |
| SWE-agent | llama3 | 16,384 | 2,345 | 34 | 59 | 0 | 2,934 / 6,654 (44.1%) |
| SWE-agent | llama3 | 32,768 | 6 | 1 | 3 | 0 | 1,812 / 6,654 (27.2%) |
| LongBench v2 | qwen3 | 131,072 | 88 | 24 | 9 | 0 | 137 / 203 (67.5%) |
| LongBench v2 | llama3 | 131,072 | 71 | 9 | 6 | 0 | 131 / 203 (64.5%) |

The linear calibration multipliers were 1.387 for Qwen and 1.379 for Llama. At 8,192 tokens, among chats 0–10% above budget, the unguarded head missed 53/124 for Qwen and 32/96 for Llama; the guard reduced this to 1/124 and 0/96. At 131,072 tokens the long-document set contains only 88 over-budget Qwen prompts and 71 Llama prompts. Zero observed guarded misses there gives limited evidence about rare failures. The costs of sending an exact fallback to a provider, output reservation policy and handling rich message formats are outside this measurement.

## Linux CPU

Median single-thread CPU time across seven measured rounds after one warm-up. The Rust release binary ran in a local Linux ARM64 OrbStack container on an Apple M5 Max. Each method scans complete, pre-rendered prompts with a warm adapter, up to 512 held-out chats per byte-length bucket and at least 8 MiB of input per timing pass. The byte-length heuristic reads an existing string length in constant time. For it, loop and timing overhead dominate. Streaming, prefix reuse, rendering, and end-to-end gateway latency are outside the timed section.

| Qwen prompt bytes | Mean request size | Text µs/request | Additive µs/request | Characters ÷ 4 µs/request | Bytes ÷ 4 µs/request |
|---|---:|---:|---:|---:|---:|
| <4 KiB | 1,794 B | 1.683 | 1.683 | 0.058 | 0.001 |
| 4–16 KiB | 8,670 B | 9.175 | 9.137 | 0.296 | 0.001 |
| 16–64 KiB | 22,412 B | 17.287 | 17.233 | 0.899 | 0.003 |
| ≥64 KiB | 122,762 B | 126.097 | 126.085 | 4.023 | 0.005 |

## Reproduce

The study code was removed after commit `393a9a0`. Check out `5ab02ab`, the last commit with the corpus pinned below, and run from the workspace root.

Use Python 3.12 with PyArrow, NumPy and Transformers 4.57.6 for data preparation. The scripts download immutable revisions; WildChat, SWE-agent and LongBench inputs are SHA-256 checked. The Rust harness runs on the host for which CPU results are needed. The directory argument holds large local artifacts and must be mounted read/write when running inside a container.

```sh
workdir=/tmp/stopdividingbyfour-conversation-study
study=crates/stopdividingbyfour-train/research/conversations
python3 "$study/prepare.py" "$workdir"
python3 "$study/prepare.py" "$workdir" --agents
python3 "$study/prepare.py" "$workdir" --longbench
STOPDIVIDINGBYFOUR_CONVERSATIONS="$workdir" \
STOPDIVIDINGBYFOUR_CORPUS_SHA256=541a0a101cfd8f53097861174e108df24bc7ffb2a0963526467126761f261297 \
  cargo test --locked --release -p stopdividingbyfour-train compare_table_free_conversations -- --ignored --nocapture
python3 "$study/report.py" "$workdir"
```

The report includes results for every measured head, the 2,048 through 131,072 input budgets, length and language strata, and fallback decisions. [Preparation](https://github.com/yujonglee/stopdividingbyfour/blob/393a9a0/crates/stopdividingbyfour-train/research/conversations/prepare.py) · [Native scorer](https://github.com/yujonglee/stopdividingbyfour/blob/393a9a0/crates/stopdividingbyfour-train/research/conversations/replay.rs) · [Evaluation](https://github.com/yujonglee/stopdividingbyfour/blob/393a9a0/crates/stopdividingbyfour-train/research/conversations/report.py)
