# notebook-core

- Generic isomorphic notebook engine (`scope:notebook`, `type:core`, `lang:ts`, `runtime:isomorphic`): cell kernel, display types, `HighlightedHtml` contract, and `mockFetch` router.
- Library code (`tsconfig.lib.json`) compiles with `"types": []` and `"lib": ["ES2022", "DOM"]` — no Node, React, or Astro APIs (tests use `tsconfig.spec.json` with `"types": ["node"]`).
- Knows no stopdividingbyfour API, provider, endpoint URL, or notebook content; consumers inject modules and `fetch` routes when building their kernel (e.g. `apps/docs/src/lib/kernel.ts` and `apps/docs/src/lib/fetch.ts`).
- Cells never reach the network: their only `fetch` is the consumer-supplied router, and unregistered routes must fail.
- Verify changes with `mise exec -- pnpm nx run-many -t lint typecheck test -p @stopdividingbyfour/notebook-core`.
