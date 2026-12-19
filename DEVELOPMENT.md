# Developing litetok

litetok estimates ordinary text token counts by tokenizer name. One scan of the text computes 26 run and script counts, and a 104-byte linear model per tokenizer turns them into a count. There is no lookup table. The Rust crate [`crates/litetok/`](crates/litetok) is published to crates.io as `litetok`. It is a facade over the runtime in [`crates/litetok-runtime/`](crates/litetok-runtime) and, with its `pyo3` feature, the PyO3 classes in [`crates/litetok-pyo3/`](crates/litetok-pyo3), which other extensions can embed. The Python package in [`bindings/python/`](bindings/python) is those classes built by maturin for PyPI, also as `litetok`. The napi-rs classes in [`crates/litetok-napi/`](crates/litetok-napi), behind the `napi` feature, are the same API for Node. The `litetok` npm package in [`bindings/node/`](bindings/node) ships them as its `litetok/node` entry, next to a WebAssembly build of [`bindings/wasm/`](bindings/wasm) that is the default entry and runs in browsers too. The Python and npm packages are estimate-only. The trainer in [`crates/litetok-train/`](crates/litetok-train), also Rust, produces the model data that the crate embeds. It lives beside each tokenizer's pinned source in [`crates/litetok-registry/`](crates/litetok-registry), where the runtime build script reads it.

Raw-text estimates use tokenizer names. Provider request estimates use a model ID and a fixed message format. The supported tokenizers are the files in [`crates/litetok-registry/tokenizers/`](crates/litetok-registry/tokenizers/), one per tokenizer, so adding one never edits a shared list.

## Design

One shared feature extractor and one 104-byte linear model per tokenizer ID. No boundary table.

| | |
|---|---|
| Input | The prompt as rendered for the target model, plus the tokenizer ID. |
| Shared logic | One scan computes 26 text features, including an intercept, character and script counts, word runs, punctuation, and digit groups. |
| Per-tokenizer data | 26 learned `f32` weights × 4 bytes = **104 bytes**. |
| Prediction | The ID selects the weights. Multiply by the features, sum, and round to an estimated token count. |
| Adding a tokenizer | Fit its 26 weights from representative prompts and exact counts. The tokenizer's vocabulary, family, and token boundaries are unnecessary for fitting. |

Training on representative conversations made the biggest difference. On 19,965 held-out chats, the 104-byte model reached 5.84% mean absolute percentage error for Qwen3 and 6.06% for Llama 3.1. A 204-byte additive model improved those results by only 0.29 and 0.28 percentage points. A boundary table improved accuracy in an earlier short-text study but required 224 KiB of shared data, so the table-free design was chosen. [Conversation replay](docs/content/conversation-replay.md) · [Boundary-table study](docs/content/feature-candidates.md)

The weights shipped today are fitted on the frozen reference corpus described below, not yet on rendered conversations, so the chat figures above describe the design and not the embedded models.

## Tokenizers

A count means the number of tokens for raw text: no BOS/EOS, no chat template, and special-token strings such as `<|endoftext|>` counted as plain text. Test MAPE is on the 599 held-out inputs; each tokenizer's `report.json` has per-domain and length results.

| Tokenizer | Used by | Test MAPE | Unicode length / 4 |
|---|---|---:|---:|
| `cl100k_base` | GPT-3.5, GPT-4; Phi-4, OLMo-2 count identically | 8.31% | 46.48% |
| `llama3` | Llama 3.1–3.3; R1-Distill-Llama, SmolLM3 count identically | 9.41% | 36.98% |
| `o200k_base` | GPT-4o, GPT-4.1, GPT-5 | 9.40% | 35.54% |

For `claude-sonnet-5-5`, use `litetok::request_estimator("claude-sonnet-5-5")?.estimate(text)` in Rust or `litetok.estimate_single_user("claude-sonnet-5-5", text)` in Python. It estimates total input tokens for one nonempty user text message with default settings, including message overhead. The shipped estimator achieved 6.94% mean absolute percentage error on 120 held-out messages. [Training report](crates/litetok-registry/tokenizers/claude-4.7-5.x/generated/report.json)

A tokenizer ships only if its test MAPE is at most 10%. Without the boundary table, `bert-uncased` (10.75%) and `t5` (15.21%) miss that gate, so their registry files moved to [`crates/litetok-train/research/tokenizers/`](crates/litetok-train/research/tokenizers/).

### What is shared and what is per tokenizer

Everything that depends only on the text is shared code: the 26 run and script features and the fit recipe. Everything that depends on a tokenizer's labels is its own data: the 26 weights. So training one tokenizer writes only `crates/litetok-registry/tokenizers/<name>/generated/` and cannot change another tokenizer's estimates. There is no shared trained data.

Each tokenizer also stores golden results for the fixed texts in `crates/litetok-runtime/tests/golden.toml`: its estimates and the exact unrounded model output. `cargo test` checks every tokenizer against them bit for bit, so a runtime change that alters any output fails until the data is retrained. The trainer and runtime both use [`litetok-core`](crates/litetok-core) for feature extraction and scoring. The trainer evaluates candidates in memory, then runs the runtime's golden tests against the staged artifacts.

The fit reads only each text's exact token count. The trainer still checks its labels: BPE token pieces must reproduce every input byte, and WordPiece and Unigram offsets must lie inside the original text. Provider request totals train the same kind of model from labeled counts alone. The estimator has no exact rules; inputs of digits or whitespace alone go through the same 26 weights.

## Accuracy and speed

The single-page benchmark site lives in [`docs/`](docs). From the repository root, run `npx nx run litetok-docs:dev` to view it locally, or `npx nx run litetok-docs:build` to generate the static site in `docs/dist/`. Its `docs/data/bench.json` was measured with the earlier table model and has not been regenerated.

The test set contains 599 inputs from 120 held-out documents. The table gives mean absolute percentage error (MAPE) for all inputs, from the [kind-selection study](docs/content/research-notes.md#estimator-kind) that compared estimator kinds on this corpus. Speed is decimal MB/s for cl100k on 253 passages of at least 128 Unicode code points, measured on an Apple M5 Max through each candidate's Python extension. Timings include the Python call and UTF-8 access. Times are medians of five warm batches. Extension size is the whole module, including PyO3.

| Model | cl100k MAPE | o200k MAPE | Python, MB/s | Extension size |
|---|---:|---:|---:|---:|
| Unicode length / 4 | 46.48% | 35.54% | — | — |
| Original seven weights | 15.95% | 17.47% | 438 | 437 KiB |
| Seven weights refit on expanded data | 13.68% | 15.57% | 431 | 437 KiB |
| **Run and script counts (shipped)** | **8.31%** | **9.40%** | **494** | **438 KiB** |
| Byte-context lookup | 6.69% | 8.27% | 821 | 761 KiB |
| Runs + byte context | 5.52% | 7.34% | 303 | 761 KiB |

The retrained shipped models reproduce the study's 8.31% and 9.40%. Speed and extension size are the study's measurements of the same model kind and were not re-measured after the table was removed. Exact tiktoken through Python measured 17.8 MB/s for cl100k and 20.4 MB/s for o200k in that run. The scanner takes an ASCII fast path. Library loading and first-call setup are excluded.

| Shipped model | cl100k | o200k |
|---|---:|---:|
| Short inputs, at most 32 code points, 187 rows, mean absolute error in tokens | 1.15 | 0.91 |
| Passages, at least 128 code points, 253 rows, MAPE | 5.20% | 6.03% |
| Same passages, 90th percentile absolute percentage error | 10.40% | 12.00% |
| All 599 inputs, fraction that overestimate | 32.9% | 35.4% |

Accuracy varies with source and length. In the corpus, the JavaScript test files come from one repository and the JSON files are package manifests. Short greetings still expose missing lexical information. On the original nine short fixtures the shipped models' MAPE is 54.6% and 47.6%.

## Model selection

The frozen corpus includes 960 documents in ten domains. Training uses 600 documents plus the original 35 training fixtures, for 3,015 rows. Validation, calibration, and test each use 120 different documents, yielding 596, 601, and 599 rows respectively. Each source document belongs to one split. Exact duplicate normalized excerpts were removed. Original handwritten test fixtures are evaluated separately. See [corpus sources](crates/litetok-train/data/README.md).

The validation score averages `abs(estimate - truth) / max(5, truth)` within each domain, then gives equal weight to each domain and encoding. This limits the influence of individual one-token misses. The shipped models score 8.72% and 9.09% on validation. The ordinary MAPE reported above uses the actual token count as its denominator.

A linear model combines 26 counts, including an intercept, script, word boundaries, punctuation, spaces, and digit groups. It is fitted to minimize training MAPE, `sum |y - x·b| / max(1, y)`, by iteratively reweighted least squares, with a small ridge penalty (λ = 0.01) on columns scaled to unit weighted RMS and no penalty on the bias. Residuals are floored at 5% of the label to bound the weights. The seven-bucket baseline uses the same objective with a nonnegativity constraint inside the solve.

## Use

```bash
pip install litetok
python -c "import litetok; print(litetok.Tokenizer('o200k_base').count_estimate('Hello, world!'))"
```

```rust
// cargo add litetok
let tokenizer = litetok::Tokenizer::from_name("o200k_base")?;
let n = tokenizer.count_estimate("Hello, world!");
let n = tokenizer.count_exact("Hello, world!")?; // with the `exact` feature
```

`count_exact` and `encode` use the tokenizer's real vocabulary and are available for `cl100k_base` and `o200k_base`, in the Rust crate only. See the [crate features](crates/litetok/README.md#features).

For growing conversations, keep a tokenizer checkpoint and append each new turn. The estimate matches a full rescan. See the [checkpoint API](crates/litetok/README.md#growing-conversations).

For local Python development, run `npx nx run litetok-python:build` in the project virtual environment.

```js
import { Tokenizer } from 'litetok' // WebAssembly: Node, Bun, Deno, browsers, Workers
// import { Tokenizer } from 'litetok/node' // the native addon, same API
new Tokenizer('o200k_base').countEstimate('Hello, world!')
```

## Workspace tasks

[mise.toml](mise.toml) pins Rust, Node, pnpm, npm, Python, and maturin for development and CI. Mise installs the WASM target, rustfmt, and Clippy and creates a local Python virtual environment. Nx runs the tasks. The root pnpm lockfile pins Nx, napi-rs, Binaryen, and the site dependencies.

Install [mise](https://mise.jdx.dev/getting-started.html), review the config, and run from the root.

```sh
mise trust
mise install
mise exec -- pnpm install --frozen-lockfile
mise exec -- npx nx run litetok-workspace:check --output-style=static
```

The examples below assume [mise is activated in your shell](https://mise.jdx.dev/getting-started.html). Otherwise prefix each command with `mise exec --`. The optional Gigatoken comparison still needs a separate nightly Rust toolchain.

The check runs rustfmt and Clippy for Rust, Oxfmt and Oxlint for TypeScript and JavaScript, TypeScript checks, the workspace and tooling tests, both binding tests, and the static docs build. The Node test builds the default WASM entry and the native addon. Python uses an editable build with the stable ABI for CPython 3.10 and later.

| Task | Command |
| --- | --- |
| Explore projects and tasks | `npx nx graph` or `npx nx show project litetok-workspace` |
| Regenerate the root README from the [notebook](docs/src/pages/index.mdx) | `pnpm readme` or `pnpm readme --base-url https://example.com/litetok/` |
| Test changed projects and their dependents | `npx nx affected -t test --base=origin/main` |
| Run the default Cargo tests | `npx nx run litetok-workspace:test-default` |
| Test a crate or binding | `npx nx run litetok-runtime:test`, `npx nx run litetok-python:test`, or `npx nx run litetok-node:test` |
| Format or lint Rust, TypeScript, and JavaScript | `npx nx run litetok-workspace:fmt` or `npx nx run litetok-workspace:lint` |
| Format or lint TypeScript and JavaScript only | `npx nx run litetok-workspace:fmt-js` or `npx nx run litetok-workspace:lint-js` |
| Format or lint Rust only | `npx nx run litetok-workspace:fmt-rust` or `npx nx run litetok-workspace:lint-rust` |
| Check or format the [training corpus](crates/litetok-train/data/README.md) | `npx nx run litetok-train:check-corpus` or `npx nx run litetok-train:fmt-corpus` |
| Run [regression benchmarks](crates/litetok-bench/README.md) | `npx nx run litetok-bench:criterion` for wall time or `npx nx run litetok-bench:codspeed` for CPU simulation and memory |
| Measure native CPU and request latency | `npx nx run litetok-bench:bench` |
| Refresh site data | `npx nx run litetok-docs:microbench` for Criterion, `npx nx run litetok-docs:bench` for engine comparisons, `npx nx run litetok-docs:size --run-id=<check-run-id>` for packages |
| Clean Cargo outputs | `npx nx run litetok-workspace:clean` |

Nx reads workspace members and local dependencies from Cargo, including optional dependencies. The Node package also consumes WASM, and the docs read the generated tokenizer data. The root pnpm install links the docs to the local Node package.

Nx caches Rust and JS lint checks separately, along with Rust tests, tooling type checks, the WASM files, and the Astro site. Cargo owns the shared `target/` directory. Changing the model registry or corpus through an environment override forces fresh Rust tasks. Append `--skip-nx-cache` to rerun a check. Installs, editable builds, benchmarks, version changes, packaging, and uploads always run when requested.

Run `npx nx run litetok-workspace:package-crates` to package and verify the six public crates without uploading them. GitHub Actions handles releases to crates.io, PyPI, and npm in [publish.yaml](.github/workflows/publish.yaml).

## Prepare a release

- Follow the [publish checklist](.agent/skills/publish/SKILL.md) for the version PR, artifact review, first release, and retries. Merging a version PR does not publish packages.

For a regular release, start a branch from the latest `main` with full Git history. Pick a stable version greater than the one in `[workspace.package]` in `Cargo.toml`. From the root, preview the change and the commit subjects since the current version was introduced.

```sh
npx nx run litetok-workspace:prepare-release 0.0.2 --output-style=static
```

The command calls the version phase of [Nx Release](https://nx.dev/docs/guides/nx-release/programmatic-api). The workspace has one version in Cargo. Its [version action](tools/version-actions.mts) updates the Cargo and Node files in a temporary checkout, verifies the result, and gives Nx the four changed files. The preview lists the PyPI project, six npm packages, and six Rust crates. Use the output to draft the release notes. Once the preview looks right, write the changes to the release branch.

```sh
npx nx run litetok-workspace:prepare-release 0.0.2 --output-style=static --write
git diff -- Cargo.toml Cargo.lock bindings/node/package.json bindings/node/native.js
npx nx run litetok-workspace:check
```

The command updates the workspace version and exact local pins, refreshes the Cargo lockfile, and updates the Node manifest and version checks in the generated native loader. Python inherits the workspace version through maturin. Neither mode commits, tags, or publishes anything.

Open a PR with those four files. [Check](.github/workflows/check.yaml) runs workspace checks and tests the Python wheels and npm packages on Linux, macOS, and Windows. Review the artifacts before merging. [Docs](.github/workflows/doc.yaml) builds Astro on documentation changes and deploys the generated site to GitHub Pages from `main`.

The [release catalog](.github/scripts/catalog.mts) maps each native target to a hosted runner. The planner checks it against the napi-rs targets and reads the tool versions from mise. Linux x64 runs `litetok-node:pack` to build both entries and test them together. The other runners run `litetok-node:pack-native`. Only the publish jobs receive registry credentials. They use the tested npm tarballs and wheels, and Cargo publishes the verified crates from the tagged commit.

### First release

- Allow `v*.*.*` tags alongside `main` in the `release` environment. Use GitHub Actions with repository `yujonglee/litetok`, workflow `publish.yaml`, and environment `release` for all three registries.
- For `0.0.1`, run Publish manually on `main` for PyPI only and bootstrap npm and crates.io locally. Pushing `v0.0.1` would trigger all three publishers.

[crates.io](https://crates.io/docs/trusted-publishing) requires the first release of each crate to be published with a local API token. From a clean checkout of the approved commit on `main`, run the dry run and review the packaged source and model data. These will be public even while the repository is private.

```sh
mise exec -- npx nx run litetok-workspace:package-crates --output-style=static
for archive in target/package/tmp-crate/litetok*-0.0.1.crate; do tar -tf "$archive"; done
```

After approval, authenticate locally with a short-lived token that can publish new crates. Enter it at the Cargo prompt. The following command publishes all six crates in dependency order.

```sh
mise exec -- cargo login
mise exec -- npx nx run litetok-workspace:publish-crates --output-style=static
```

If a rate limit interrupts the upload, wait for the indicated retry time and rerun the same command from the same commit. Revoke the bootstrap token and remove it locally with `mise exec -- cargo logout`. Add the same trusted publisher to each crate on crates.io before the next tag. The crates are `litetok-registry`, `litetok-core`, `litetok-runtime`, `litetok-napi`, `litetok-pyo3`, and `litetok`. The trainer, dataset, benchmarks, and binding crates are excluded.

### Subsequent releases

For a regular release, tag the merged commit on `main` with the matching workspace version, for example:

```sh
git fetch origin main
git tag -a v0.0.2 origin/main -m "v0.0.2"
git push origin v0.0.2
```

[Publish](.github/workflows/publish.yaml) verifies the tag against the Cargo and npm versions and checks that the commit belongs to `main`. It reruns Check and publishes to all three registries before creating the GitHub Release. Rerun failed jobs on the same commit. Rust retries compare the SHA-256 of each existing version with the local archive, stop on mismatches or yanked versions, and publish only the missing crates.

## Reproduce

### Package sizes

Check measures the tested wheel and npm tarballs offline. [The size manifest](tools/size/size.toml) selects the platform, Python version, install profiles, byte budgets and comparison versions. The default npm profile includes the matching native package. The WASM-only profile uses `--omit=optional`. The `package-sizes` artifact contains the exact byte counts, including raw and gzip level 9 sizes for both binaries.

To refresh [the docs snapshot](docs/data/size.json), use the pinned tools on Linux x64 with glibc and an authenticated GitHub CLI. Set `CHECK_RUN_ID` to a successful Check run for the current package version.

```sh
gh run list --workflow check.yaml --status success
npx nx run litetok-docs:size --run-id="$CHECK_RUN_ID"
```

Each refresh installs the comparison packages separately. The manifest pins their top-level versions. npm and pip resolve their dependencies at refresh time, so sizes can change between snapshots.

Downloads sum the selected archives once each. Installed bytes sum regular files in a fresh install, including package metadata, excluding npm's generated lock index, symlinks and Python bytecode. npm lifecycle scripts are disabled. Runtime downloads such as vocabularies are outside the measurement.

To reproduce the CI gate locally, put the Check artifact directories `npm-tarballs/` and `wheel-linux-x64-gnu/` under `target/size/` and run `python tools/size/measure.py`.

### Native performance and training

Measure native token-count CPU cost, throughput and request latency with the [Rust benchmark harness](crates/litetok-bench/README.md).

The corpus is versioned as JSONL files in `crates/litetok-train/data/corpus/`; set `LITETOK_CORPUS` to another directory or an `s3://bucket/prefix` to train on a different one. See the [corpus layout and format](crates/litetok-train/data/README.md). For each tokenizer, the trainer downloads the pinned file and checks its sha256, labels the corpus with the tokenizer's own implementation (`tiktoken-rs` or Hugging Face's `tokenizers` crate), fits the weights, evaluates in memory and applies the ship gate. It then runs `cargo test -p litetok-runtime` against the staged data, which must reproduce the golden results, and installs the data into `crates/litetok-registry/tokenizers/`.

```bash
npx nx run litetok-train:train --args="llama3"
npx nx run litetok-train:train --args="--family bpe"
npx nx run litetok-train:train --args="--all"
```

The fit is plain Rust: iteratively reweighted least squares, each round an exact 26×26 solve, with no ML framework. The trainer is a workspace member outside `default-members`, so plain `cargo build` and `cargo test` skip it and its tokenizer dependencies.

To add a tokenizer, write `crates/litetok-registry/tokenizers/<name>/tokenizer.toml` with its pinned source (see the [registry README](crates/litetok-registry/README.md)) and run `npx nx run litetok-train:train --args="<name>"`. If it fails the gate, its data is not installed and the crate will not build until its registry directory is removed. Downloads are cached in `crates/litetok-train/cache/`.

### Model data

Under `crates/litetok-registry/tokenizers/`, everything the trainer writes is in a tokenizer's `generated/` folder. Next to its hand-written `tokenizer.toml`, each `<name>/generated/` contains `model.toml` (the sha256 of the registry source it was trained from and a `[weights]` table of 26 f32 values keyed by feature name, which the build checks against `litetok_core::FEATURE_NAMES`), `golden.toml` and `report.json` (source, gate, test metrics; deterministic, no timings). Every hand-written and generated text file is TOML except the report. `build.rs` fails unless every registered tokenizer has data that matches its registry entry's current source pin and names exactly the current features. `LITETOK_REGISTRY_DIR` points the build at another directory. The runtime multiplies and adds in f32, left to right, without fused multiply-add.

## Research

[Tokenizer candidates](docs/content/tokenizer-candidates.md) lists the surveyed tokenizers with pinned revisions, the groups that count identically, and which ones the trainer can accept. [Research notes](docs/content/research-notes.md) record why the estimator, loss and per-tokenizer design were chosen, including the shared any-tokenizer model that litetok does not pursue. The boundary table those studies compare against lives on in [`research/boundary_table.rs`](crates/litetok-train/research/boundary_table.rs), for the research tests only.
