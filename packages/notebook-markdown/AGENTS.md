# notebook-markdown

- Isomorphic build-time Markdown and Shiki highlighting helpers (`scope:notebook`, `type:core`, `lang:ts`, `runtime:isomorphic`, `release:private`).
- No React, Astro, or Node-only imports (`runtime:isomorphic` is enforced by `nx.json` and `.oxlintrc.json`).
- Owns `code-fence.ts`, `code-fences.ts`, and `highlight.ts` (extracted from `packages/notebook-react` so Astro and React share the `HighlightedHtml` contract without runtime bleed).
- Verify changes with `mise exec -- pnpm nx run-many -t lint typecheck -p litetok-notebook-markdown`.
