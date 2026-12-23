# docs

- Astro consumer application (`scope:docs`, `type:app`, `lang:ts`, `runtime:astro`, `release:private`) that wires `@stopdividingbyfour/notebook-core`, `@stopdividingbyfour/notebook-markdown`, `@stopdividingbyfour/notebook-react`, `@stopdividingbyfour/ui`, `stopdividingbyfour-node` (WASM), and `stopdividingbyfour-registry` generated reports.
- All `.astro` components live under `src/components/` (`ThemeManager.astro`, `ThemeToggle.astro`, `src/components/notebook/`), keeping `packages/notebook-react` pure React.
- Dark/light theme state initializes synchronously in `<head>` via `ThemeManager.astro` and toggles via `ThemeToggle.astro` without React hydration.
- Keep stopdividingbyfour-specific kernel modules, mocked provider endpoints (`src/lib/kernel.ts`, `src/lib/fetch.ts`), benchmark data (`data/`), and site layout (`src/layouts/Notebook.astro`) here.
- Build plugins live in `plugins/{astro,vite,markdown}/` by the API they implement, in typed TypeScript that Node runs directly. `astro.config.mjs` registers them.
- `/api/python` and `/api/typescript` are one page each, prerendered from the JSON that `packages/doc-python` and `packages/doc-typescript` generate. Fix wording in the binding sources, not here.
- Prerendered API pages take cache headers from `public/_headers` (one block per language). Worker routes use `routeRules` in `astro.config.mjs`.
- Examples live in `src/examples/<name>.ts` and show on `/api/typescript` at the first symbol that uses them. The JavaScript is derived from the TypeScript.
- Set `rustDocsLive` in `project.mjs` once the crates are on docs.rs.
- Verify site changes with `mise exec -- pnpm nx run-many -t lint typecheck test build -p @stopdividingbyfour/docs`.
