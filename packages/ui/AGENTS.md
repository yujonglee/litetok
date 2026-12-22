# ui

- Pure React + CSS design-system tokens and domain-agnostic components (`scope:ui`, `type:ui`, `lang:ts`, `runtime:react`, `release:private`).
- Owns all semantic CSS design tokens in `src/styles/globals.css`, named by role and never by component:
  - Surfaces: `--background` (page), `--card` (content), `--popover` (floating), `--muted` (recessed fills, hover). For a softer strip use `bg-muted/50`; do not add `dark:` overrides.
  - Text: `--foreground`, `--muted-foreground`, `--primary-foreground`.
  - Lines: `--border` (separators, frames), `--input` (form-control edges), `--ring` (focus; never use `primary` for focus).
  - Intent: `--primary`, `--destructive`, `--success`, `--warning`. Data: `--chart-1..5`, `--code-string..special`. Shape: `--radius`.
  - All colors are steps of the Flexoki extended palette; take new ones from it. `apps/docs/public/favicon.svg` and `apps/docs/public/favicon-256.png` cannot read tokens and repeat `--primary`; update both with it. Keep text at 4.5:1 contrast on `--card` in both themes, and keep `--chart-1..4` distinguishable under color blindness.
  - Aliases that exist only for shadcn output (`--secondary`, `--accent`, `--*-foreground` for card/popover/secondary/accent) are declared once; do not use them in hand-written code.
  - Add a token only for a role none of these cover, with a value that differs from the existing tokens in at least one theme.
- Diagrams compose `Diagram.*` parts and pick a `tone` and `size`; they never set font sizes or colors (`apps/docs/src/lib/diagrams.test.ts`). For custom SVG inside a node, use `Diagram.Text` and `Diagram.toneVariants`.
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
