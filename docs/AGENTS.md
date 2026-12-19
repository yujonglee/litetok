# docs

- This Astro site is the litetok docs consumer: it wires `@litetok/notebook-core`, `@litetok/notebook-react`, `@litetok/ui`, and the litetok WASM build together.
- All `.astro` components live here under `src/components/` (`ThemeManager.astro`, `ThemeToggle.astro`, and `src/components/notebook/`), keeping `packages/notebook-react` pure React.
- Dark/light theme state is initialized synchronously in `<head>` via `ThemeManager.astro` (`window.theme`, `localStorage`, `prefers-color-scheme`, `data-theme`, and `.dark`) and toggled by `ThemeToggle.astro` without React hydration.
- Keep litetok-specific kernel modules, mocked provider endpoints (`src/lib/kernel.ts`, `src/lib/fetch.ts`), benchmark data (`data/`), and site layout (`src/layouts/Notebook.astro`) in `docs/`.
- Verify site changes with `mise exec -- npx nx run litetok-docs:test` and `mise exec -- npx nx run litetok-docs:build`.
