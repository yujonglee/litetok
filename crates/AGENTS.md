# crates

- Every workspace crate must declare `[package.metadata.nx]` (`scope`, `type`, `runtime`, optional `testInputExclusions`) in `Cargo.toml`, validated against closed Zod enums in `tools/lib/tags.mts`.
- Respect the Cargo layer order enforced by `nx.json`: `type:data` (`litetok-registry`) -> `type:core` (`litetok-core`, `litetok-runtime`) -> `type:bridge` (`litetok-ffi`, `litetok-napi`, `litetok-pyo3`) -> `type:facade` (`litetok`).
- `runtime:nostd` crates (`litetok-registry`, `litetok-core`, `litetok-runtime`, `litetok`) may only depend on other `runtime:nostd` crates.
- `release:crates` packages may only depend on other `release:crates` packages; `type:app` crates (`litetok-train`, `litetok-bench`) are `release:private` and never depended on.
- `litetok-bench` (`scope:bench`) may only depend on `type:facade` (`litetok`); `litetok-train` (`scope:training`) may not depend on `type:facade` or `type:bridge`.
- Verify crate changes with `mise exec -- pnpm nx run <crate>:lint` and `mise exec -- pnpm nx run <crate>:test`.
