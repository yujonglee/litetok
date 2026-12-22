# docs

- Astro consumer application (`scope:docs`, `type:app`, `lang:ts`, `runtime:astro`, `release:private`) that wires `@stopdividingbyfour/notebook-core`, `@stopdividingbyfour/notebook-markdown`, `@stopdividingbyfour/notebook-react`, `@stopdividingbyfour/ui`, `stopdividingbyfour-node` (WASM), and `stopdividingbyfour-registry` generated reports.
- All `.astro` components live under `src/components/` (`ThemeManager.astro`, `ThemeToggle.astro`, `src/components/notebook/`), keeping `packages/notebook-react` pure React.
- Dark/light theme state initializes synchronously in `<head>` via `ThemeManager.astro` and toggles via `ThemeToggle.astro` without React hydration.
- Keep stopdividingbyfour-specific kernel modules, mocked provider endpoints (`src/lib/kernel.ts`, `src/lib/fetch.ts`), benchmark data (`data/`), and site layout (`src/layouts/Notebook.astro`) here.
- `/api/python` and `/api/typescript` are one page each, server-rendered from the JSON that `packages/doc-python` and `packages/doc-typescript` generate. Fix wording in the binding sources, not here.
- Guides live in `src/guides/*.mdx` and render as sections of `/api`. Each `<Example name>` needs `src/guides/examples/<name>.ts` and `.py`, and `crates/stopdividingbyfour/examples/<name>.rs`. The JavaScript is derived from the TypeScript.
- Set `rustDocsLive` in `project.mjs` once the crates are on docs.rs.
- Verify site changes with `mise exec -- pnpm nx run-many -t lint typecheck test build -p @stopdividingbyfour/docs`.
