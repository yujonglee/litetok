---
name: benchmark
description: Run, add, or update stopdividingbyfour benchmarks across Rust, Node/WASM, and Python, and maintain CodSpeed CI reporting. Use when measuring performance changes, investigating CodSpeed regressions, or editing benchmark suites.
---

Run commands from the repository root with the tool versions in [mise.toml](../../../mise.toml).

## Entry points

- **Rust regression suite (Criterion wall time)**: `cargo bench-regressions` or `mise exec -- pnpm nx run stopdividingbyfour-bench:criterion`
- **Rust CodSpeed build & discovery check**: `cargo codspeed-build && cargo codspeed run -p stopdividingbyfour-bench --bench api --bench count`
- **Rust CodSpeed instrumented local run**: `mise exec -- pnpm nx run stopdividingbyfour-bench:codspeed`
- **Node & WASM bindings (`tinybench` + `@codspeed/tinybench-plugin`)**: `mise exec -- pnpm nx run stopdividingbyfour-node:bench`
- **Python bindings (`pytest-codspeed`)**:
  ```sh
  mise exec -- python -m pip install --group bindings/python/pyproject.toml:bench
  mise exec -- pnpm nx run stopdividingbyfour-python:bench
  ```
- **Cross-engine comparisons and docs snapshots**: see [crates/stopdividingbyfour-bench/README.md](../../../crates/stopdividingbyfour-bench/README.md)

## Comparing before and after locally

- For Rust changes, save a Criterion baseline on the base commit and compare on the same machine:
  ```sh
  cargo bench-regressions -- --save-baseline before
  # switch to your branch
  cargo bench-regressions -- --baseline before
  ```
- Filter single cases with `cargo bench-regressions -- 'repeat/1024'` or `cargo codspeed run -p stopdividingbyfour-bench --bench api --bench count 'repeat::1024$'`.
- After running `stopdividingbyfour-node:bench`, check `git status` and restore `bindings/node/native.js` if the native build regenerated it.

## Writing and maintaining CodSpeed benchmarks

- **Single workflow**: keep all CodSpeed jobs (`benchmarks`, `benchmarks-node`, `benchmarks-python`) inside [.github/workflows/bench.yaml](../../../.github/workflows/bench.yaml). CodSpeed only aggregates results within one workflow, and each benchmark URI must run once per instrument.
- **Rust** ([api.rs](../../../crates/stopdividingbyfour-bench/benches/api.rs), [count.rs](../../../crates/stopdividingbyfour-bench/benches/count.rs), [support/mod.rs](../../../crates/stopdividingbyfour-bench/benches/support/mod.rs)):
  - Keep deterministic inputs in [fixtures.rs](../../../crates/stopdividingbyfour-bench/src/fixtures.rs) and wrap inputs and outputs in `std::hint::black_box`.
  - Keep expensive setup and warm-up inside the benchmark callback before `b.iter(...)` because `codspeed-criterion-compat >= 6.0.0` runs each benchmark in a fresh process (process isolation).
  - Preserve file, function, group, and case IDs when refactoring so CodSpeed history stays continuous; give changed workloads a new ID and update [apps/docs/src/microbench.mjs](../../../apps/docs/src/microbench.mjs) when measured groups change.
- **Node & WASM** ([bindings/node/bench.js](../../../bindings/node/bench.js)):
  - Wrap `new Bench(...)` with `withCodSpeed(...)` from `@codspeed/tinybench-plugin >= 5.2.0` (supports `simulation,memory`).
  - Measure ASCII, Latin-1, UTF-16 strings, and `Uint8Array` separately because V8's internal string layout determines FFI crossing cost.
- **Python** ([bindings/python/benchmarks/test_bench.py](../../../bindings/python/benchmarks/test_bench.py)):
  - Use the `benchmark` fixture from `pytest-codspeed >= 4.3.0` (supports `simulation,memory`) and pass the callable directly (`benchmark(fn, arg)`).
  - Measure ASCII, Latin-1, and wider Unicode strings separately to cover CPython PEP 393 string representations.

## CI instruments and Macro Runners

- Standard CI jobs run on `ubuntu-24.04` (Linux kernel >= 6.8, required for Peak Physical Memory / RSS) with `CodSpeedHQ/action@v5`, `mode: simulation,memory`, and job-scoped OIDC (`id-token: write`).
- CPU simulation runs under Valgrind and cannot execute AVX-512 or measure real hardware SIMD/NEON throughput in [ascii.rs](../../../crates/stopdividingbyfour-core/src/features/ascii.rs).
- CodSpeed Macro Runners (`mode: walltime`) require a GitHub **organization** (personal accounts cannot register org-level self-hosted runners). Once the repository is under an organization, add a bare-metal walltime job to `.github/workflows/bench.yaml`:
  ```yaml
  benchmarks-walltime:
    runs-on: codspeed-macro-x64-ryzen-9950x-ubuntu-24-04 # or codspeed-macro-arm64-graviton-ubuntu-22-04
    permissions:
      contents: read
      id-token: write
    steps:
      - uses: actions/checkout@v6
        with:
          persist-credentials: false
      - uses: moonrepo/setup-rust@v1
        with:
          channel: stable
          cache-target: release
          bins: cargo-codspeed
      - run: cargo codspeed build --locked -p stopdividingbyfour-bench --no-default-features --features stopdividingbyfour --bench api --bench count -m walltime
      - uses: CodSpeedHQ/action@v5
        with:
          mode: walltime
          run: cargo codspeed run -p stopdividingbyfour-bench --bench api --bench count -m walltime
  ```
  Include `${{ runner.arch }}` in any custom cache keys when mixing x86_64 and arm64 runners.
