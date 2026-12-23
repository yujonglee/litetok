---
name: contributing
description: Use when making changes to stopdividingbyfour, choosing local checks, or preparing a pull request.
---

- **Set up the workspace**
  - Start a branch from `main` and run commands from the repository root.
  - Install [mise](https://mise.jdx.dev/getting-started.html), review [mise.toml](../../../mise.toml), then run `mise trust` and `mise install`.
  - Run `mise exec -- pnpm install --frozen-lockfile` to install the workspace dependencies.
- **Check your change**
  - Discover projects and boundaries declaratively with `mise exec -- pnpm nx show projects --projects=tag:<dimension>:<value>` (dimensions: `scope`, `type`, `lang`, `runtime`, `release`) and inspect impact with `mise exec -- pnpm nx affected -t lint typecheck test build --explain`.
  - Verify boundaries and TypeScript project references with `mise exec -- pnpm nx conformance:check` and `mise exec -- pnpm nx sync:check`.
  - For Rust changes, run `mise exec -- pnpm nx run @stopdividingbyfour/workspace:lint` and test the affected crate, for example `mise exec -- pnpm nx run stopdividingbyfour-runtime:test`.
  - If estimates change, inspect the runtime golden test failures. For intentional model changes, [retrain the affected tokenizers](../../../crates/stopdividingbyfour-train/data/README.md) and review the generated weights, golden results, and accuracy reports together.
  - For binding changes, run `mise exec -- pnpm nx run stopdividingbyfour-python:test` or `mise exec -- pnpm nx run stopdividingbyfour-node:test`. The Node tests cover both WASM and the native addon. For Python API changes, define aliases and TypedDicts in `__init__.py` and run `mise exec -- pnpm nx run stopdividingbyfour-python:typecheck` to compare `_stopdividingbyfour.pyi` with the built extension.
  - For provider request changes, run `mise exec -- pnpm nx run-many -t generate-types` and commit both generated declarations. Nx exports JSON Schema from the Rust provider types once, then generates the Node signatures and Python TypedDict stubs. Run `mise exec -- pnpm nx run-many -t check-generated-types` to check for drift without writing either file.
  - For site changes, run `mise exec -- pnpm nx run-many -t lint typecheck test build -p @stopdividingbyfour/docs`. For Markdown edits, verify the links and command examples.
  - For performance changes, follow the [benchmark skill](../benchmark/SKILL.md) to compare base and branch on the same machine and maintain CodSpeed suites.
- **Open a pull request**
  - Run `mise exec -- pnpm nx run @stopdividingbyfour/workspace:check --output-style=static` for the full local check. List individual targets with `mise exec -- pnpm nx show project @stopdividingbyfour/workspace`.
  - Review the diff and open a PR against `main`. Explain the change, list the checks you ran, and include before-and-after measurements for performance or accuracy changes.
