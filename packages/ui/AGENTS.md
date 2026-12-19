# ui

- Pure React + CSS design-system primitives (`scope:ui`, `type:ui`, `lang:ts`, `runtime:react`, `release:private`).
- May only depend on `scope:ui` projects; no imports from `scope:notebook`, `scope:docs`, or `scope:bindings` (enforced by `nx.json`).
- Export public entrypoints explicitly in `package.json#exports`; avoid importing internal paths from consumers.
- Typecheck and lint are inferred by `@nx/js/typescript` and `@nx/oxlint`: verify with `mise exec -- pnpm nx run-many -t lint typecheck -p litetok-ui`.
