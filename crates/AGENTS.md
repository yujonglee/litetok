# crates

- Every workspace crate must declare `[package.metadata.nx]` (`scope`, `type`, `runtime`) in `Cargo.toml`, validated against closed Zod enums in `tools/lib/tags.mts`. For both Clippy and tests, use optional `testInputs` for extra paths or exclusions and `testFeatures` for Cargo features to enable alongside defaults.
- Respect the Cargo layer order enforced by `nx.json`: `type:data` (`stopdividingbyfour-registry`) -> `type:core` (`stopdividingbyfour-text`, `stopdividingbyfour-core`, `stopdividingbyfour-runtime`, `stopdividingbyfour-providers`) -> `type:bridge` (`stopdividingbyfour-ffi`, `stopdividingbyfour-napi`, `stopdividingbyfour-pyo3`) -> `type:facade` (`stopdividingbyfour`).
- `runtime:nostd` crates (`stopdividingbyfour-registry`, `stopdividingbyfour-text`, `stopdividingbyfour-core`, `stopdividingbyfour-runtime`, `stopdividingbyfour`) may only depend on other `runtime:nostd` crates.
- `release:crates` packages may only depend on other `release:crates` packages; `type:app` crates (`stopdividingbyfour-train`, `stopdividingbyfour-bench`) are `release:private` and never depended on.
- `stopdividingbyfour-bench` (`scope:bench`) may only depend on `type:facade` (`stopdividingbyfour`); `stopdividingbyfour-train` (`scope:training`) may not depend on `type:facade` or `type:bridge`.
- Verify crate changes with `mise exec -- pnpm nx run <crate>:lint` and `mise exec -- pnpm nx run <crate>:test`.
