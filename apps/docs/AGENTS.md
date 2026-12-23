# docs

- Astro consumer application (`scope:docs`, `type:app`, `lang:ts`, `runtime:astro`, `release:private`) that wires `@stopdividingbyfour/notebook-core`, `@stopdividingbyfour/notebook-markdown`, `@stopdividingbyfour/notebook-react`, `@stopdividingbyfour/ui`, `stopdividingbyfour-node` (WASM), and `stopdividingbyfour-registry` generated reports.
- All `.astro` components live under `src/components/` (`ThemeManager.astro`, `ThemeToggle.astro`, `src/components/notebook/`), keeping `packages/notebook-react` pure React.
- Dark/light theme state initializes synchronously in `<head>` via `ThemeManager.astro` and toggles via `ThemeToggle.astro` without React hydration.
- Keep stopdividingbyfour-specific kernel modules, mocked provider endpoints (`src/lib/kernel.ts`, `src/lib/fetch.ts`), benchmark data (`data/`), and site layout (`src/layouts/Notebook.astro`) here.
- Build plugins live in `plugins/{astro,vite,markdown}/` by the API they implement, in typed TypeScript that Node runs directly. `astro.config.mjs` registers them.
- `/docs` and `/docs/registry` are the getting started and registry guides. `/docs/python` and `/docs/typescript` are prerendered from the JSON that `packages/doc-python` and `packages/doc-typescript` generate. Fix reference wording in the binding sources.
- List every docs page in `src/lib/docs-pages.ts`. The navigation, link check and route tests read it.
- Guide snippets live in `src/guides/<name>.{py,ts}`, one file per language. `tests/guides.test.ts` runs them against the built SDKs and a local registry, so add the expected output there.
- Keep draft URL and history rules in `src/lib/draft-url.ts`, which has no browser globals. `estimator-draft.ts` only connects them to `window`.
- The notebook is prerendered once. For a share, the Worker renders only `src/pages/notebook/estimator.astro` and puts it into that page.
- Describe what a request changes in the notebook as data in `src/lib/notebook-pages.ts`. Only `apply-changes.ts` uses `HTMLRewriter`.
- Prerendered docs pages take cache headers from `public/_headers` (one block per page). Worker routes use `routeRules` in `astro.config.mjs`.
- Examples live in `src/examples/<name>.ts` and show on `/docs/typescript` at the first symbol that uses them. The JavaScript is derived from the TypeScript.
- Set `rustDocsLive` in `project.mjs` once the crates are on docs.rs.
- Verify site changes with `mise exec -- pnpm nx run-many -t lint typecheck test build -p @stopdividingbyfour/docs`.
