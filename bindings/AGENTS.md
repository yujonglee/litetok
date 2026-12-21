# bindings

- Language bindings (`scope:bindings`, `type:binding`) may only depend on `type:facade` (`stopdividingbyfour`) and `type:bridge` crates (`stopdividingbyfour-napi`, `stopdividingbyfour-pyo3`) — never directly on `type:core` or `type:data`.
- `stopdividingbyfour-node` (`bindings/node`) is `runtime:isomorphic` and `release:npm`; it depends on `stopdividingbyfour-wasm` (`bindings/wasm`) and `stopdividingbyfour-napi` (`crates/stopdividingbyfour-napi`).
- `stopdividingbyfour-python` (`bindings/python`) is `lang:python`, `runtime:std`, and `release:pypi`; it depends on `stopdividingbyfour-pyo3` and `stopdividingbyfour`.
- `stopdividingbyfour-node:test` depends directly on `build:wasm` and `build:node` so Nx hashes both artifacts; keep `build:node` uncached (`cache: false`) for cross-target safety.
- Never run `nx release publish` on `stopdividingbyfour-node`; publishing is gated to `.github/workflows/publish.yaml`.
- Verify binding changes with `mise exec -- pnpm nx run stopdividingbyfour-node:test` or `mise exec -- pnpm nx run stopdividingbyfour-python:test`.
