# notebook-react

- This package provides pure React notebook UI components, Shiki/CodeMirror helpers, and notebook CSS tokens (`src/styles.css`).
- Keep it framework-agnostic beyond React and `@litetok/ui`: no `.astro` files, no Astro runtime APIs, and no litetok-specific content or data.
- Style exclusively with semantic CSS tokens (`--background`, `--surface`, `--card`, `--muted`, `--foreground`, `--subtle-foreground`, `--border`, `--border-strong`, `--primary`, `--destructive`, `--chart-1..5`, `--code-*`) that adapt across light (`:root`) and dark (`.dark`) modes.
- Compose primitives with `data-slot` attributes, `cn(...)`, and native HTML prop forwarding so consumers can override layout and behavior cleanly.
- Build-time Markdown/fence helpers (`code-fence.ts`, `code-fences.ts`, `highlight.ts`) stay plain TypeScript so any consumer framework can call them.
