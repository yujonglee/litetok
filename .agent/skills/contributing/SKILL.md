---
name: contributing
description: Use when making changes to litetok, choosing local checks, or preparing a pull request.
---

- **Set up the workspace**
  - Start a branch from `main` and run commands from the repository root.
  - Install [mise](https://mise.jdx.dev/getting-started.html), review [mise.toml](../../../mise.toml), then run `mise trust` and `mise install`.
  - Run `mise exec -- pnpm install --frozen-lockfile` to install the workspace dependencies.
- **Check your change**
  - For Rust changes, run `mise exec -- npx nx run litetok-workspace:lint` and test the affected crate, for example `mise exec -- npx nx run litetok-runtime:test`.
  - If estimates change, inspect the runtime golden test failures. For intentional model changes, [retrain the affected tokenizers](../../../README.md#reproduce) and review the generated weights, golden results, and accuracy reports together.
  - For binding changes, run `mise exec -- npx nx run litetok-python:test` or `mise exec -- npx nx run litetok-node:test`. The Node tests cover both WASM and the native addon.
  - For site changes, run `mise exec -- npx nx run litetok-docs:test` and `mise exec -- npx nx run litetok-docs:build`. For Markdown edits, verify the links and command examples.
  - For performance changes, compare the base and branch on the same machine using the [regression benchmarks](../../../crates/litetok-bench/README.md#regression-suite).
- **Open a pull request**
  - Run `mise exec -- npx nx run litetok-workspace:check --output-style=static` for the full local check. See [workspace tasks](../../../README.md#workspace-tasks) for individual targets.
  - Review the diff and open a PR against `main`. Explain the change, list the checks you ran, and include before-and-after measurements for performance or accuracy changes.
