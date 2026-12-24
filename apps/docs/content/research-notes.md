# Research notes

The [conversation replay](conversation-replay.md) tests table-free heads and divide-by-four baselines on public chats, coding agents and long documents with Linux ARM64 timings.

The [byte-pattern and nonlinear study](feature-candidates.md) compares five estimators on accuracy, undercounts, CPU time and parameter size.

The [training study](https://stopdividingbyfour.com/docs/training#findings) of December 2026 covers tuning, sharing, features and coverage. Its [chart values](../data/training-study.json) are recorded, but its scripts were not kept.

The code of the first two studies, and of the [weight sharing](https://github.com/yujonglee/stopdividingbyfour/blob/393a9a0/crates/stopdividingbyfour-train/research/weight_sharing.rs), [linear adapter](https://github.com/yujonglee/stopdividingbyfour/blob/393a9a0/crates/stopdividingbyfour-train/research/linear_adapters.rs) and [reference selection](https://github.com/yujonglee/stopdividingbyfour/blob/393a9a0/crates/stopdividingbyfour-train/research/reference_selection.rs)
experiments, was removed after commit `393a9a0`.

The historical sections below cover experiments run before the Rust trainer. The scripts and raw results were
removed; they targeted earlier layouts and no longer ran.

## Estimator kind

Four kinds were compared on cl100k_base and o200k_base, on 599 test inputs from 120 held-out
documents. Runs + byte context had the lowest error on both: its MAPE reduction over the
refit seven-weight baseline had 95% bootstrap intervals of 7.1–9.2 points (cl100k) and 7.1–9.5
points (o200k). It is slower than byte context alone (303 vs 821 MB/s through Python) and the
same size. The crate now ships run and script counts alone, with no byte-context table.

## Loss

Fitting the linear weights for MAPE (IRLS) instead of squared error improved test MAPE from
5.77% / 7.72% to 5.52% / 7.34% (cl100k / o200k, measured on the earlier table model). The problem is convex and has a few dozen weights, so the
trainer solves it directly; no gradient descent or ML framework is involved.

## One shared model for any tokenizer (not pursued)

A single gradient-boosted model, fed a small compiled profile of each tokenizer (fragment and pair
counts from its `tokenizer.json`), reached 7.32% MAPE averaged over 25 tokenizer profiles, and
9.97% on BLOOM, a tokenizer added after fitting (about 6 KiB per profile, 0.09 s to compile). On
the shipped tokenizers it scored 6.00% / 8.51% against 5.52% / 7.34% for the specialized models,
and the model was about 380 KB plus Python-side profile compilation. Loss, depth, regularization
and target sweeps (relative vs log-ratio RMSE, MAE, Huber; depth 4–8; 600–6,000 trees) moved
held-out error by at most a few tenths of a point, within the per-tokenizer spread. stopdividingbyfour
trains one specialized model per tokenizer instead.

## Exact labels from tokenizer files

Tokenizers.js 0.2.0 and the Rust Hugging Face Tokenizers engine 0.22.2 produced identical token
IDs on all 615 texts for Qwen3-8B, DeepSeek-V3, LFM2-1.2B and BERT-base-uncased; T5-small differed
on two. A pinned `tokenizer.json` is enough to label the corpus locally, with no model weights or
provider calls, which is what the `huggingface` registry source relies on.

## Hosted counts

Anthropic, Gemini, Bedrock, Cohere, xAI and BytePlus expose counting endpoints for requests, not
local tokenizer files. Their totals include message framing and can change server-side. They need
a request-level estimator trained on versioned request totals, which is out of scope for
tokenizer-level stopdividingbyfour.
