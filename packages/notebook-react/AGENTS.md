# notebook-react

- Pure React notebook components (`src/components/`) and workbench blocks (`src/blocks/`) (`scope:notebook`, `type:ui`, `lang:ts`, `runtime:react`, `release:private`).
- May only depend on `@stopdividingbyfour/notebook-core` and `@stopdividingbyfour/ui` — no `@stopdividingbyfour/notebook-markdown`, no `.astro` files, no Astro APIs, no Shiki/satteri build-time helpers, and no stopdividingbyfour-specific content or data.
- Build-time Markdown/Shiki helpers (`code-fence.ts`, `code-fences.ts`, `highlight.ts`) live in `packages/notebook-markdown` (`@stopdividingbyfour/notebook-markdown`).
- Style exclusively with semantic CSS tokens owned by `@stopdividingbyfour/ui/globals.css` (`--background`, `--surface`, `--card`, `--muted`, `--foreground`, `--muted-foreground`, `--primary-foreground`, `--border`, `--border-strong`, `--primary`, `--destructive`, `--success`, `--warning`, `--chart-1..5`, `--code-string..special`).
- Compose components with `data-slot` attributes, `cn(...)`, and native HTML prop forwarding.
- Verify changes with `mise exec -- pnpm nx run-many -t lint typecheck -p @stopdividingbyfour/notebook-react`.
