# ui

- Pure React + CSS design-system tokens and domain-agnostic components (`scope:ui`, `type:ui`, `lang:ts`, `runtime:react`, `release:private`).
- Owns all semantic CSS design tokens (`--background`, `--surface`, `--card`, `--muted`, `--foreground`, `--muted-foreground`, `--primary-foreground`, `--border`, `--border-strong`, `--primary`, `--destructive`, `--success`, `--warning`, `--chart-1..5`, `--code-string..special`, `--radius`) in `src/styles/globals.css`.
- May only depend on `scope:ui` projects; no imports from `scope:notebook`, `scope:docs`, or `scope:bindings` (enforced by `nx.json`).
- Export public entrypoints explicitly in `package.json#exports`; avoid importing internal paths from consumers.
- Typecheck and lint are inferred by `@nx/js/typescript` and `@nx/oxlint`: verify with `mise exec -- pnpm nx run-many -t lint typecheck -p @stopdividingbyfour/ui`.
