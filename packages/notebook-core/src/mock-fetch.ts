export type Handler = (request: Request) => Response | Promise<Response>;
export type Routes = Readonly<Record<string, Handler>>;

// A `fetch` that never touches the network. A request goes to the handler registered for its
// method and URL, as in 'POST https://api.example.com/v1/count', and any other request fails.
export function mockFetch(routes: Routes): typeof fetch {
  return async (input, init) => {
    const request = new Request(input, init);
    const route = `${request.method} ${request.url}`;
    if (!Object.hasOwn(routes, route)) {
      const known = Object.keys(routes)
        .map((name) => `'${name}'`)
        .join(', ');
      throw new TypeError(`the notebook's fetch answers only ${known}, not '${route}'`);
    }
    return routes[route](request);
  };
}
