# ui

- Pure React + CSS design-system tokens and domain-agnostic components (`scope:ui`, `type:ui`, `lang:ts`, `runtime:react`, `release:private`).
- Owns all semantic CSS design tokens (`--background`, `--toolbar`, `--surface`, `--card`, `--card-foreground`, `--popover`, `--popover-foreground`, `--muted`, `--foreground`, `--muted-foreground`, `--primary-foreground`, `--secondary`, `--secondary-foreground`, `--accent`, `--accent-foreground`, `--divider`, `--border`, `--border-strong`, `--input`, `--ring`, `--primary`, `--destructive`, `--success`, `--warning`, `--chart-1..5`, `--code-string..special`, `--radius`) in `src/styles/globals.css`.
- May only depend on `scope:ui` projects; no imports from `scope:notebook`, `scope:docs`, or `scope:bindings` (enforced by `nx.json`).
- Export public entrypoints explicitly in `package.json#exports`; avoid importing internal paths from consumers.
- Typecheck and lint are inferred by `@nx/js/typescript` and `@nx/oxlint`: verify with `mise exec -- pnpm nx run-many -t lint typecheck -p @stopdividingbyfour/ui`.

## Shadcn/ui component maintenance

- Keep two directories: `src/generated/` is CLI-owned (`components.json#aliases.ui` points to `#/generated`), and `src/components/` is the public API (`@stopdividingbyfour/ui/components/*`). Never hand-edit files in `src/generated/`.
- Expose each shadcn component through a matching module in `src/components/`. Default to a direct re-export (`export * from "../generated/<name>"`); add a wrapper only for custom behavior, defaults, styling, or API compatibility.
- Application code must import from `@stopdividingbyfour/ui/components/*`. Only `src/generated/*` and `src/components/*` may import from `generated/*` (`./generated/*` is omitted from `package.json#exports`, and `.oxlintrc.json` blocks internal imports from `src/lib/*`).
- When updating a component (e.g. `button`), run from repo root with `mise exec -- pnpm --filter @stopdividingbyfour/ui exec shadcn ...`:
  1. Run `shadcn add button --dry-run` to list every affected file.
  2. Review each file with `shadcn add button --diff <file>` (e.g. `--diff button.tsx`). Check shared dependencies and files outside `src/generated/` too (restore `catalog:` specs in `package.json` if the CLI rewrites them).
  3. If local edits exist in generated files, preserve their behavior in `src/components/` before regenerating; flag anything that cannot be preserved for review.
  4. Get explicit approval before running `shadcn add button --overwrite`. Always use the CLI for upstream code; never copy raw files from GitHub.
  5. Review the resulting diff, check public exports and wrapper props against the updated component, then run type checks and relevant tests.
