# notebook-markdown

- Isomorphic build-time Markdown and Shiki highlighting helpers (`scope:notebook`, `type:core`, `lang:ts`, `runtime:isomorphic`, `release:private`).
- No React, Astro, or Node-only imports (`runtime:isomorphic` is enforced by `nx.json` and `.oxlintrc.json`).
- Owns `code-fence.ts`, `code-fences.ts`, and `highlight.ts` (build-time Markdown/Shiki helpers; `HighlightedHtml` lives in `@stopdividingbyfour/notebook-core` so `@stopdividingbyfour/notebook-react` never depends on this package).
- Verify changes with `mise exec -- pnpm nx run-many -t lint typecheck -p @stopdividingbyfour/notebook-markdown`.
