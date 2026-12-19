# bindings

- Language bindings (`scope:bindings`, `type:binding`) may only depend on `type:facade` (`litetok`) and `type:bridge` crates (`litetok-napi`, `litetok-pyo3`) — never directly on `type:core` or `type:data`.
- `litetok-node` (`bindings/node`) is `runtime:isomorphic` and `release:npm`; it depends on `litetok-wasm` (`bindings/wasm`) and `litetok-napi` (`crates/litetok-napi`).
- `litetok-python` (`bindings/python`) is `lang:python`, `runtime:std`, and `release:pypi`; it depends on `litetok-pyo3` and `litetok`.
- `litetok-node:test` depends directly on `build:wasm` and `build:node` so Nx hashes both artifacts; keep `build:node` uncached (`cache: false`) for cross-target safety.
- Never run `nx release publish` on `litetok-node`; publishing is gated to `.github/workflows/publish.yaml`.
- Verify binding changes with `mise exec -- pnpm nx run litetok-node:test` or `mise exec -- pnpm nx run litetok-python:test`.
