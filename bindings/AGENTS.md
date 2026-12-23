# bindings

- Declare language bindings in `project.json` with `scope:bindings` and `type:binding`. They may depend only on `type:facade` and `type:bridge` projects in `scope:core` or `scope:bindings`.
- The Node binding (`runtime:isomorphic`, `release:npm`) consumes the WASM bridges and depends on the `stopdividingbyfour` facade with the `napi` feature.
- The Python binding (`lang:python`, `runtime:std`, `release:pypi`) depends on the facade with the `pyo3` feature.
- `stopdividingbyfour-node:test` depends directly on `build:wasm` and `build:node` so Nx hashes both artifacts; keep `build:node` uncached (`cache: false`) for cross-target safety.
- Never run `nx release publish` on `stopdividingbyfour-node`; publishing is gated to `.github/workflows/publish.yaml`.
- Verify binding changes with `mise exec -- pnpm nx run stopdividingbyfour-node:test` or `mise exec -- pnpm nx run stopdividingbyfour-python:test`.
