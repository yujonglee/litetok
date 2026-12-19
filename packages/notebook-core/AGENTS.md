# notebook-core

- This package is the generic notebook engine: the cell kernel, the display types, and the `mockFetch` router.
- It knows no litetok API, no provider, no endpoint URL, and no notebook's content. If a change needs one of those, it belongs in the consumer.
- The consumer registers everything specific when it builds its kernel: the modules cells may import, and the `fetch` routes with their mock responses. For the docs site that is `docs/src/lib/kernel.ts` and `docs/src/lib/fetch.ts`.
- Cells never reach the network. Their only `fetch` is the one the consumer passes to `javascriptKernel`, and a request with no registered route must fail.
- Tests follow the same split. Engine behavior is tested here against made-up modules and routes, and a consumer's handlers are tested in the consumer.
