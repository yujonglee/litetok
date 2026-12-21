# tools

- `tools/lib/*.mts` holds zero-devDep shared modules (`cargo`, `catalog`, `manifests`, `packages`, `tags`); they may only import `./*`, `node:*`, and root `package.json#dependencies` (enforced by `tools/release.test.mts`).
- Dependency flow is strictly one-way: `.github/scripts/*.mts` and `tools/*.mts` import from `tools/lib/*.mts`; `tools/*.mts` must never import from `.github/scripts/` (enforced by `tools/release.test.mts`).
- `tools/lib/tags.mts` is the single source of truth for the five closed Nx tag dimensions and `[package.metadata.nx]` Zod validation.
- `tools/cargo.mts` must keep `createNodes` and `createDependencies` cache keys normalized (`./Cargo.toml` -> `Cargo.toml`) and validate disk cache envelopes with Zod.
- If adding a file under `tools/lib/`, keep `.github/workflows/publish.yaml` `sparse-checkout` in sync (already includes `tools/lib`).
- Verify tooling changes with `mise exec -- pnpm nx run @stopdividingbyfour/workspace:tooling` and `mise exec -- pnpm nx run @stopdividingbyfour/workspace:lint-tools`.
