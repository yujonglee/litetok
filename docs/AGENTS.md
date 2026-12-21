# docs

- Astro consumer application (`scope:docs`, `type:app`, `lang:ts`, `runtime:astro`, `release:private`) that wires `@stopdividingbyfour/notebook-core`, `@stopdividingbyfour/notebook-markdown`, `@stopdividingbyfour/notebook-react`, `@stopdividingbyfour/ui`, `stopdividingbyfour-node` (WASM), and `stopdividingbyfour-registry` generated reports.
- All `.astro` components live under `src/components/` (`ThemeManager.astro`, `ThemeToggle.astro`, `src/components/notebook/`), keeping `packages/notebook-react` pure React.
- Dark/light theme state initializes synchronously in `<head>` via `ThemeManager.astro` and toggles via `ThemeToggle.astro` without React hydration.
- Keep stopdividingbyfour-specific kernel modules, mocked provider endpoints (`src/lib/kernel.ts`, `src/lib/fetch.ts`), benchmark data (`data/`), and site layout (`src/layouts/Notebook.astro`) here.
- Verify site changes with `mise exec -- pnpm nx run-many -t lint typecheck test build -p @stopdividingbyfour/docs`.
