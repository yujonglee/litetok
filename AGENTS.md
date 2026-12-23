<!-- nx configuration start-->
<!-- Leave the start & end comments to automatically receive updates. -->

# General Guidelines for working with Nx

- For navigating/exploring the workspace, invoke the `nx-workspace` skill first - it has patterns for querying projects, targets, and dependencies
- When running tasks (for example build, lint, test, e2e, etc.), always prefer running the task through `nx` (i.e. `nx run`, `nx run-many`, `nx affected`) instead of using the underlying tooling directly
- Prefix nx commands with the workspace's package manager (e.g., `pnpm nx build`, `npm exec nx test`) - avoids using globally installed CLI
- You have access to the Nx MCP server and its tools, use them to help the user
- For Nx plugin best practices, check `node_modules/@nx/<plugin>/PLUGIN.md`. Not all plugins have this file - proceed without it if unavailable.
- NEVER guess CLI flags - always check nx_docs or `--help` first when unsure

## Scaffolding & Generators

- For scaffolding tasks (creating apps, libs, project structure, setup), ALWAYS invoke the `nx-generate` skill FIRST before exploring or calling MCP tools

## When to use nx_docs

- USE for: advanced config options, unfamiliar flags, migration guides, plugin configuration, edge cases
- DON'T USE for: basic generator syntax (`nx g @nx/react:app`), standard commands, things you already know
- The `nx-generate` skill handles generator discovery internally - don't call nx_docs just to look up generator syntax

<!-- nx configuration end-->

# Workspace Invariants

- Run all Nx tasks via `mise exec -- pnpm nx ...` (never `npx nx`).
- Every Nx project must carry exactly one tag from each closed dimension in `tools/lib/tags.mts`: `scope:*`, `type:*`, `lang:*`, `runtime:*`, `release:*` (enforced by `tools/graph.test.mts`).
- Inter-project dependency boundaries live solely in `nx.json` (`@nx/conformance/enforce-project-boundaries`); `.oxlintrc.json` enforces JS/TS external, runtime, and entry-point rules.
- The `type:app` tag and `"projectType": "application"` must agree. The Cargo plugin infers the project type from `[package.metadata.nx]` in `Cargo.toml`. Declare both the tag and project type in `project.json` for other apps. No project may depend on a `type:app` project.
- Never publish directly via `nx release publish`; all releases go through `.github/workflows/publish.yaml`.
- Before finishing changes, verify `mise exec -- pnpm nx conformance:check`, `mise exec -- pnpm nx sync:check`, and `mise exec -- pnpm nx run @stopdividingbyfour/workspace:tooling`.

# Registry invariants

- Keep feature order and meaning, the pair table, arithmetic and rounding in the SDK. Validate each fit’s weights against its inference contract, including coefficient count, finiteness and digest.
- Keep raw-text and single-user request fits distinct. Pin the request fit’s training model, source digest and `TrainedFrame` independently of the editable `TargetFrame`.
- Validate the entire snapshot before runtime binding. Resolve estimator, exact, media and provider capabilities independently. Keep existing handles bound to their original immutable generation.
- Bump `version` for compatible data edits. Changed semantics require a new contract ID and SDK support. Breaking wire changes require a new `schema_major` and URL namespace. See the [registry guide](apps/registry/README.md).
