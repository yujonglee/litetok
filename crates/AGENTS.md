# crates

- Every workspace crate must declare `[package.metadata.nx]` (`scope`, `type`, `runtime`) in `Cargo.toml`, validated against closed Zod enums in `tools/lib/tags.mts`. For both Clippy and tests, use optional `testInputs` for extra paths or exclusions and `testFeatures` for Cargo features to enable alongside defaults.
- Follow the dependency rules in `nx.json`. `type:data` may depend only on `type:data`. `type:core` may depend on core and data, `type:bridge` only on core, and `type:facade` on core and bridge.
- `runtime:nostd` crates may depend only on other `runtime:nostd` crates. The `stopdividingbyfour` facade is `runtime:std` and may depend on both `runtime:std` and `runtime:nostd`.
- `release:crates` packages may depend only on other `release:crates` packages. Keep `type:app` crates `release:private` and free of incoming dependencies.
- Outside `scope:bench`, benchmarks may depend only on `type:facade`. `scope:training` may depend only on training and core projects and must exclude `type:facade` and `type:bridge`.
- Verify crate changes with `mise exec -- pnpm nx run <crate>:lint` and `mise exec -- pnpm nx run <crate>:test`.
