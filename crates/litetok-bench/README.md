# Native token-count benchmarks

Run from the repository root. The default command benchmarks litetok on deterministic mixed prose, code and multilingual prompts. Each line of stdout is a JSON result for one case and round.

```sh
cargo run --locked --release -p litetok-bench -- --rounds 3
```

| Engine | Native operation | Model |
| --- | --- | --- |
| `litetok` | Estimate token count | Embedded registry name |
| `tiktoken` | tiktoken-rs ordinary token count | Built-in `cl100k_base` or `o200k_base` |
| `hf` | Hugging Face Tokenizers fast encode, then encoding length | Local tokenizer.json |
| `tokie` | Tokie count_tokens | Local tokenizer.json supported by Tokie |
| `gigatoken` | Gigatoken memoized ByteLevel BPE encode into a reusable ID buffer | Local ByteLevel BPE tokenizer.json |
| `noop` | Return zero | Measures the worker and harness overhead |

Compare file-backed engines using the same tokenizer.json. Supply its name with `--tokenizer` so the result records which file you used. Use plain text without special-token markers for exact-count comparisons. Chat templates and automatic BOS/EOS insertion are outside the benchmark.

```sh
# A Llama 3 training run caches the registry-pinned tokenizer here.
model=crates/litetok-train/cache/76e48799b099d43365bd24ccd8ecc5aedac831718da780552f03b0a6eb4412aa
for engine in hf tokie; do
  cargo run --locked --release -p litetok-bench -- \
    --engine "$engine" --tokenizer llama3 --model "$model"
done
cargo run --locked --release -p litetok-bench -- --engine litetok --tokenizer llama3
```

Gigatoken's upstream Rust crate uses nightly portable SIMD and links PyO3. Its executable has a separate Cargo workspace and lockfile. Building it requires nightly and a linkable Python development installation. The benchmark loop calls Rust directly.

```sh
cargo +nightly -Zprofile-rustflags run --locked --release \
  --manifest-path crates/litetok-bench/gigatoken/Cargo.toml -- \
  --tokenizer llama3 --model "$model"
```

## Throughput regressions with Criterion

Run the same command on each revision with a shared Cargo target directory. Save a named baseline on the first revision and compare against it on the second.

```sh
cargo bench --locked -p litetok-bench --bench count -- --save-baseline before
cargo bench --locked -p litetok-bench --bench count -- --baseline before
```

The default engine is litetok with `cl100k_base`. Each benchmark warms its tokenizer, then measures either one repeated prompt (`repeat`) or a pass through the same 32 prompts (`replay`). Criterion reports wall time per iteration and throughput for the actual bytes in that iteration. Both cases run at 256 B, 1 KiB and 16 KiB prompt limits. Pass a filter such as `repeat/1024` after `--` to select one case.

```sh
LITETOK_BENCH_ENGINE=tiktoken cargo bench --locked -p litetok-bench --bench count
# Use an absolute path since Cargo runs benchmarks from their package directory.
LITETOK_BENCH_ENGINE=hf LITETOK_BENCH_TOKENIZER=llama3 LITETOK_BENCH_MODEL="$PWD/$model" \
  cargo bench --locked -p litetok-bench --bench count
LITETOK_BENCH_TOKENIZER=llama3 LITETOK_BENCH_MODEL="$PWD/$model" \
  cargo +nightly -Zprofile-rustflags bench --locked \
    --manifest-path crates/litetok-bench/gigatoken/Cargo.toml --bench count
```

Use `LITETOK_BENCH_ENGINE=tokie` with the same file to benchmark Tokie. The CLI below handles first-pass cache behavior, process CPU and scheduled arrivals.

## Continuous benchmarks

The Criterion suites run on every pull request and every push to `main` from `.github/workflows/bench.yaml`. The workflow builds `litetok-bench` once with `--no-default-features --features litetok` (skipping the third-party comparison engines) and runs CPU simulation and memory instrumentation on `ubuntu-24.04` via CodSpeed. `count` runs with its defaults: litetok and `cl100k_base`. `api` covers exact counting with `cl100k_base` and `o200k_base` at 1 KiB and 16 KiB, the `claude-sonnet-5-5` request estimator, a 16-message chat with OpenAI framing, and ASCII/Latin-1/CJK text shapes at 1 KiB and 16 KiB to isolate the SIMD ASCII fast path from multibyte UTF-8.

To refresh the docs snapshot locally or run the instrumented CI runner locally:

```sh
npx nx run litetok-docs:microbench
npx nx run litetok-bench:codspeed
```

## Workloads

Each case and round gets a fresh engine. Model loading, prompt generation, warm-up and reporting are outside the timed interval.

| Case | Before timing | Timed requests |
| --- | --- | --- |
| `varied` | No warm-up | One pass over successive prompts |
| `replay` | One pass over those same prompts | Replay in the same order |
| `repeat` | Count the first prompt once | Repeat that prompt |
| `shared-prefix` | Count the common prefix once | Common prefix followed by successive suffixes |

Use `varied` and `replay` to compare first and second passes with identical text. A tokenizer can reuse subword pieces even on the first pass, and a replay can exceed its cache capacity.

Set `--bytes` for the maximum request size. The shared prefix uses up to 75% of the budget. Set `--input prompts.txt` to read local UTF-8 text, one nonempty prompt per line, clipped on character boundaries. Use a file ending in `.jsonl` with one JSON string per line to retain embedded newlines. For N requests, varied and replay need N lines, repeat needs one, and shared-prefix needs N+1. By default all four cases run. Output includes the number of bytes actually processed and the sum of returned counts.

## CPU and request latency

For CPU cost per request or per decimal MB, use an unpaced run. To model counting inline on a single worker, set an arrival rate and a baseline CPU cost. Compare against `noop` with identical settings. For example, this sweep simulates 500 µs of other CPU work per request across two prompt sizes and two arrival rates.

```sh
cargo build --locked --release -p litetok-bench
for bytes in 256 16384; do
  for rps in 800 1750; do
    for engine in noop litetok tiktoken; do
      target/release/litetok-bench --engine "$engine" --case varied \
        --bytes "$bytes" --rps "$rps" --work-us 500 --requests 2000 --rounds 3
    done
  done
done > runs.jsonl
```

Process CPU includes all threads and the simulated work. `cpu_pct_one_core` is 100 × CPU seconds / wall seconds. Under sustained load, CPU µs/request and MB/s distinguish engines that both saturate a core. In paced runs, p50/p95/p99 latency runs from each scheduled arrival through completion, including scheduler delay and any backlog. Unpaced latency starts at dispatch. Run sequentially on an idle host. Production impact also depends on your request distribution and worker concurrency.

## Refresh the docs snapshot

From the repository root, run `npm --prefix docs ci` then `npm --prefix docs run bench` on a quiet host. The script builds the stable and nightly release binaries, reads the registry-pinned Llama 3 tokenizer from the training cache, and runs the engines sequentially. Set `LITETOK_BENCH_MODEL` to use another local copy of that same tokenizer.json. The script verifies its SHA-256 before measuring.

The held-out run reads the training corpus in `crates/litetok-train/data/corpus/` or the local directory in `LITETOK_CORPUS`. Only aggregate measurements are published.

The resulting `docs/bench.json` holds individual rounds, engine versions, host details and workload settings. The scheduled-load comparison uses a single simulated worker. `npm --prefix docs run build` renders the snapshot alongside the shipped accuracy reports and model sizes.

## Growing conversations

Filter Criterion with `growing` to measure 1, 8, 32 and 64 turns. Timing covers a complete conversation, including the first count of the 8 KiB prefix. Each turn adds up to 1 KiB of mixed UTF-8 text. Full mode passes the preassembled history at every turn. Append mode starts a fresh litetok checkpoint per conversation and receives only the new suffix. The verified-prefix prototype receives each full prompt and keeps an owned copy of the previous turn plus its checkpoint. It compares prefix bytes, appends and copies the suffix on a match, and rebuilds on an edit or truncation. Each mode returns the cumulative count at each turn. Verification and copying are timed in verified mode. The synthetic history only grows, and all modes exclude serialization and session lookup.

```sh
LITETOK_BENCH_TOKENIZER=llama3 cargo bench -p litetok-bench --bench count -- growing
LITETOK_BENCH_TOKENIZER=llama3 LITETOK_BENCH_MODEL="$PWD/$model" \
  cargo +nightly -Zprofile-rustflags bench --manifest-path crates/litetok-bench/gigatoken/Cargo.toml --bench count -- growing
```

Gigatoken keeps its native pretoken cache warm across conversations and encodes the full request through its Rust API.

## Full requests with request-local caches

For an equal-input comparison, the `request_local` example passes the entire prompt to each counter. Every call starts with a loaded model and no state learned from earlier requests. Within-call reuse and vocabulary-derived tables are available. litetok uses its ordinary one-shot estimator.

```sh
cargo run --locked --release -p litetok-bench --example request_local -- \
  --tokenizer llama3 --model "$model"
cargo +nightly -Zprofile-rustflags run --locked --release \
  --manifest-path crates/litetok-bench/gigatoken/Cargo.toml --example request_local -- \
  --tokenizer llama3 --model "$model"
```

Gigatoken's `fork()` shares model tables and seeds a new pretoken cache. Its cache byte limit has a vocabulary-dependent floor. Tokie's `fork()` copies the parent's piece cache, so the harness forks an untouched loader. Tokie's BPE scanner also keeps a thread-local pair memo. Each request therefore runs on a fresh thread for all three engines.

Each JSON row summarizes 51 deterministic mixed-text requests at one size. `median_count_us` times counting inside the worker. `median_lifecycle_us` also includes forking, starting and joining the worker, and dropping its state. Model loading is outside both timers. The growing-conversation benchmark measures cross-request reuse both when the gateway supplies a suffix and when it receives the full prompt.

## SIMD feature extraction

These Apple M5 Max measurements compare the original 16-byte `wide` scanner with the scalar Llama 3 estimator. Values are median process CPU milliseconds per decimal MB. Each of 11 paired runs used the same release settings, inputs, and tokenizer. The order of the scalar and SIMD binaries alternated between runs. Every pair returned the same sum of estimates.

| Input | Scalar | SIMD |
| --- | ---: | ---: |
| 253 held-out passages cycled eight times | 2.708 | 2.361 |
| Varied synthetic prompts, 256 B | 2.628 | 2.200 |
| Varied synthetic prompts, 4 KiB | 2.410 | 1.902 |
| Varied synthetic prompts, 16 KiB | 2.398 | 1.872 |
| Repeated ASCII prose with digits | 2.270 | 1.409 |
| Repeated Japanese/Korean text | 1.995 | 2.003 |

The varied synthetic cases used 6,000, 2,000 and 600 requests respectively. The dedicated language cases used 2,000 requests each. These runs used one-shot estimation without a prefix checkpoint or a content cache.

In a separate nine-run comparison on one pass through the same 253 held-out passages, the SIMD estimator used 2.53 CPU ms/MB and exact Gigatoken used 18.69. After warming each engine on those passages, replay took 2.37 and 2.40 CPU ms/MB respectively. These timings cover native counting on this host.
