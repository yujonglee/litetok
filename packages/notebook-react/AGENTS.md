# notebook-react

- Pure React notebook components (`src/components/`) and workbench blocks (`src/blocks/`) (`scope:notebook`, `type:ui`, `lang:ts`, `runtime:react`, `release:private`).
- May only depend on `@litetok/notebook-core` and `@litetok/ui` — no `@litetok/notebook-markdown`, no `.astro` files, no Astro APIs, no Shiki/satteri build-time helpers, and no litetok-specific content or data.
- Build-time Markdown/Shiki helpers (`code-fence.ts`, `code-fences.ts`, `highlight.ts`) live in `packages/notebook-markdown` (`@litetok/notebook-markdown`).
- Style exclusively with semantic CSS tokens owned by `@litetok/ui/globals.css` (`--background`, `--surface`, `--card`, `--muted`, `--foreground`, `--muted-foreground`, `--primary-foreground`, `--border`, `--border-strong`, `--primary`, `--destructive`, `--success`, `--warning`, `--chart-1..5`, `--code-string..special`).
- Compose components with `data-slot` attributes, `cn(...)`, and native HTML prop forwarding.
- Verify changes with `mise exec -- pnpm nx run-many -t lint typecheck -p litetok-notebook-react`.
