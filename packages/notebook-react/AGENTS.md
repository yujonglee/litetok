# notebook-react

- Pure React notebook UI components and CSS tokens (`scope:notebook`, `type:ui`, `lang:ts`, `runtime:react`, `release:private`).
- May only depend on `@litetok/notebook-core`, `@litetok/notebook-markdown`, and `@litetok/ui` — no `.astro` files, no Astro APIs, no Shiki/build-time Markdown helpers, and no litetok-specific content or data.
- Build-time Markdown/Shiki helpers (`code-fence.ts`, `code-fences.ts`, `highlight.ts`) live in `packages/notebook-markdown` (`@litetok/notebook-markdown`).
- Style exclusively with semantic CSS tokens (`--background`, `--surface`, `--card`, `--muted`, `--foreground`, `--subtle-foreground`, `--border`, `--border-strong`, `--primary`, `--destructive`, `--chart-1..5`, `--code-*`) that adapt across `:root` and `.dark`.
- Compose primitives with `data-slot` attributes, `cn(...)`, and native HTML prop forwarding.
- Verify changes with `mise exec -- pnpm nx run-many -t lint typecheck -p litetok-notebook-react`.
